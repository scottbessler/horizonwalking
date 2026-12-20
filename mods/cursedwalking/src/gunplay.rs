//! Guns on the server: the trigger, reloads and attachments a client asks for over the
//! `cursedwalking:gun` channel, checked and carried out here. `gunclient.rs` sends them.

use std::sync::Arc;

use mod_api::{
    ClipBlock, ClipFluid, Compound, EntityRef, Hand, IPayloadContext, IPayloadHandler, ItemStack,
    ParticleOptions, PayloadBytes, PayloadHandleError, PayloadId, PlayerRef, ServerHost, SoundSource, Tag,
    Text,
};

use crate::guns::{self, Ammo, Attachment, FireMode, Gun, GunData, Slot};
use crate::{dist, State, PARTICLES, STATE};

pub const CHANNEL: &str = "cursedwalking:gun";
pub const BULLET: &str = "cursedwalking:bullet";

/// What a client asks for: the first byte of the payload.
pub const FIRE: u8 = 1;
pub const RELOAD: u8 = 2;
pub const FIT: u8 = 3;
/// Debug lines from both sides go to chat. Off in a release.
pub const DEBUG: bool = false;

pub fn channel() -> PayloadId {
    PayloadId(CHANNEL.to_owned())
}

/// A reload under way: the rounds go in when the time is up, if the gun is still in hand.
#[derive(Clone, Debug)]
pub struct Reload {
    pub player: u128,
    pub slot: usize,
    pub gun: Gun,
    pub done_at: i64,
}

/// Receives the client's requests, on the server's main thread.
pub struct ServerGunHandler;

impl IPayloadHandler for ServerGunHandler {
    fn handle(&self, payload: PayloadBytes, context: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        let Ok(player) = context.player() else { return Ok(()) };
        let Ok(host) = context.server_host() else { return Ok(()) };
        if DEBUG {
            let line = match payload.0.as_slice() {
                [99, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
                other => format!("server got {other:?}"),
            };
            let _ = host.messages().broadcast(Text::literal(format!("[cw-debug] {line}")));
        }
        let Ok(mut state) = STATE.try_lock() else {
            debug(host, "state busy");
            return Ok(());
        };
        match payload.0.as_slice() {
            [FIRE, aiming, ..] => fire(host, &mut state, player, *aiming != 0),
            [RELOAD, ..] => start_reload(host, &mut state, player),
            [FIT, ..] => fit(host, &state, player),
            _ => {}
        }
        Ok(())
    }
}

/// The client never receives on this channel.
pub struct ClientGunHandler;

impl IPayloadHandler for ClientGunHandler {
    fn handle(&self, _: PayloadBytes, _: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        Ok(())
    }
}

fn debug(host: &mut dyn ServerHost, line: &str) {
    if DEBUG {
        let _ = host.messages().broadcast(Text::literal(format!("[cw-debug] {line}")));
    }
}

pub fn handlers() -> (Arc<dyn IPayloadHandler>, Arc<dyn IPayloadHandler>) {
    (Arc::new(ServerGunHandler), Arc::new(ClientGunHandler))
}

// ---------------------------------------------------------------- stack data

/// `minecraft:custom_data`, where a gun keeps its magazine and attachments.
pub struct CustomData;

impl mod_api::Component for CustomData {
    type Value = Compound;
    fn id(&self) -> &str {
        "minecraft:custom_data"
    }
    fn decode(&self, value: &Tag) -> Option<Compound> {
        match value {
            Tag::Compound(c) => Some(c.clone()),
            _ => None,
        }
    }
    fn encode(&self, value: Compound) -> Tag {
        Tag::Compound(value)
    }
}

/// `minecraft:custom_model_data`, whose flags the gun models read to draw attachments.
struct ModelData;

impl mod_api::Component for ModelData {
    type Value = Vec<bool>;
    fn id(&self) -> &str {
        "minecraft:custom_model_data"
    }
    fn decode(&self, value: &Tag) -> Option<Vec<bool>> {
        let Tag::Compound(c) = value else { return None };
        match c.get(&"flags".into()) {
            Some(Tag::List(flags)) => Some(flags.iter().map(|f| matches!(f, Tag::Byte(b) if *b != 0)).collect()),
            _ => Some(Vec::new()),
        }
    }
    fn encode(&self, value: Vec<bool>) -> Tag {
        let flags = value.into_iter().map(|f| Tag::Byte(f as i8)).collect();
        Tag::Compound([("flags".into(), Tag::List(flags))].into())
    }
}

pub fn gun_data(stack: &ItemStack) -> GunData {
    GunData::read(stack.get(&CustomData).as_ref())
}

fn with_gun_data(mut stack: ItemStack, data: &GunData) -> ItemStack {
    let mut custom = stack.get(&CustomData).unwrap_or_default();
    data.write(&mut custom);
    let _ = stack.set(&CustomData, custom);
    let _ = stack.set(&ModelData, data.model_flags());
    stack
}

/// The gun in the player's main hand, and the stack it is.
fn held_gun(host: &dyn ServerHost, player: PlayerRef) -> Option<(Gun, ItemStack)> {
    let stack = host.living(player.entity())?.hand_item(host, Hand::Main)?;
    Some((Gun::from_item(&stack.item().id(host))?, stack))
}

fn put_held(host: &mut dyn ServerHost, player: PlayerRef, stack: ItemStack) {
    if let Some(living) = host.living(player.entity()) {
        let _ = living.set_hand_item(host, Hand::Main, Some(stack));
    }
}

fn say(host: &mut dyn ServerHost, player: PlayerRef, line: String) {
    let _ = player.action_bar(host, Text::literal(line));
}

/// Rounds of `ammo` the player carries.
pub fn carried(host: &dyn ServerHost, player: PlayerRef, ammo: Ammo) -> u32 {
    player
        .inventory_slots(host)
        .unwrap_or_default()
        .iter()
        .filter(|(_, s)| s.item().id(host) == ammo.item())
        .map(|(_, s)| s.count())
        .sum()
}

/// Takes up to `n` rounds of `ammo` from the inventory; how many it took.
fn take(host: &mut dyn ServerHost, player: PlayerRef, ammo: Ammo, n: u32) -> u32 {
    let mut left = n;
    for (slot, stack) in player.inventory_slots(&*host).unwrap_or_default() {
        if left == 0 {
            break;
        }
        if stack.item().id(&*host) != ammo.item() {
            continue;
        }
        let used = stack.count().min(left);
        if player.set_inventory_slot(host, slot, stack.shrink(used)).is_ok() {
            left -= used;
        }
    }
    n - left
}

// ---------------------------------------------------------------- the trigger

/// One trigger pull, if the gun is ready: a round out of the magazine (none in creative),
/// every pellet fired, the noise made. An empty magazine only clicks.
fn fire(host: &mut dyn ServerHost, state: &mut State, player: PlayerRef, aiming: bool) {
    if !state.cfg.guns_enabled {
        return debug(host, "guns off");
    }
    let Some((gun, stack)) = held_gun(&*host, player) else { return debug(host, "no gun held") };
    let spec = gun.spec();
    let shooter = player.entity();
    let (Some(level), Some(eye), Some(aim)) = (shooter.level(&*host), shooter.eye_position(&*host), shooter.view_vector(&*host)) else {
        return debug(host, "no level or eye");
    };
    let Some(now) = level.game_time(&*host) else { return debug(host, "no time") };

    // The client times the trigger; the server only refuses shots that come too fast, a tick
    // of slack for the two clocks.
    let ready = state.next_shot.get(&player.uuid()).copied().unwrap_or(now);
    if now < ready - 1 {
        return debug(host, &format!("too soon: now {now} ready {ready}"));
    }
    // A shot cuts a round-by-round reload short; a magazine change can't be.
    if let Some(i) = state.reloads.iter().position(|r| r.player == player.uuid()) {
        if !spec.one_by_one {
            return;
        }
        state.reloads.remove(i);
    }

    let mut data = gun_data(&stack);
    let stats = data.stats(gun);
    let creative = player.is_creative(&*host) == Some(true);
    if data.loaded == 0 && !creative {
        level.play_sound(host, "cursedwalking:gun.dry", eye, SoundSource::Players, 0.8, 1.0);
        state.next_shot.insert(player.uuid(), now + 6);
        say(host, player, "Empty: press R to reload".into());
        return;
    }
    state.next_shot.insert(player.uuid(), now.max(ready) + spec.interval as i64);
    if !creative {
        data.loaded -= 1;
        put_held(host, player, with_gun_data(stack, &data));
    }
    if spec.mode == FireMode::Manual {
        // The pump or bolt, drawn as the item cooldown.
        player.set_item_cooldown(host, spec.item, spec.interval as i32);
    }

    // A shot carries: volume 6 is heard 96 blocks off. A little pitch play keeps bursts alive.
    let pitch = 0.96 + (now % 7) as f32 * 0.013;
    if stats.suppressed {
        level.play_sound(host, "cursedwalking:gun.suppressed", eye, SoundSource::Players, 1.2, pitch);
    } else {
        level.play_sound(host, gun.shot_sound(), eye, SoundSource::Players, 6.0, pitch);
    }
    if spec.mode == FireMode::Manual {
        level.play_sound(host, "cursedwalking:gun.cycle", eye, SoundSource::Players, 0.9, 1.0);
    }
    let (smoke, spark) = PARTICLES.get().copied().unzip();
    let muzzle = [eye[0] + aim[0], eye[1] + aim[1] - 0.1, eye[2] + aim[2]];
    if let (Some(smoke), false) = (smoke, stats.suppressed) {
        level.send_particles(host, &ParticleOptions::simple(smoke), None, muzzle, [0.05; 3], 0.01, 4);
    }

    // Each pellet stops at the first block or body; a body's hits add up into one blow.
    let aim = guns::normalize(aim);
    let range = spec.range;
    let reach = [aim[0] * range, aim[1] * range, aim[2] * range];
    let (lo, hi) = (
        [eye[0].min(eye[0] + reach[0]) - 2.0, eye[1].min(eye[1] + reach[1]) - 2.0, eye[2].min(eye[2] + reach[2]) - 2.0],
        [eye[0].max(eye[0] + reach[0]) + 2.0, eye[1].max(eye[1] + reach[1]) + 2.0, eye[2].max(eye[2] + reach[2]) + 2.0],
    );
    let bodies: Vec<(EntityRef, [[f64; 3]; 2])> = level
        .entities_in(&*host, lo, hi)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.id() != shooter.id() && host.living(*e).is_some())
        .filter_map(|e| Some((e, e.bounding_box(&*host)?)))
        .collect();
    let (mult, head) = (state.cfg.gun_damage_multiplier as f32, state.cfg.headshot_multiplier as f32);
    let dirs = guns::pellet_directions(aim, spec.pellets, stats.spread(aiming), state.rng(now));
    let mut damage: Vec<(EntityRef, f32)> = Vec::new();
    for dir in dirs {
        let end = [eye[0] + dir[0] * range, eye[1] + dir[1] * range, eye[2] + dir[2] * range];
        let wall = level
            .clip(&*host, eye, end, ClipBlock::Collider, ClipFluid::None)
            .filter(|h| !h.miss)
            .map_or(range, |h| dist(eye, h.location));
        let hit = bodies
            .iter()
            .filter_map(|(e, b)| Some((*e, *b, guns::ray_box(eye, dir, b[0], b[1], wall)?)))
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let (t, body) = match hit {
            Some((e, b, t)) => (t, Some((e, b))),
            None => (wall, None),
        };
        let at = [eye[0] + dir[0] * t, eye[1] + dir[1] * t, eye[2] + dir[2] * t];
        if let Some(spark) = spark {
            level.send_particles(host, &ParticleOptions::simple(spark), None, at, [0.05; 3], 0.1, 3);
        }
        if let Some((e, b)) = body {
            let base = guns::falloff(stats.damage, t, spec.effective, spec.range);
            let amount = base * mult * if guns::is_headshot(at[1], b[0][1], b[1][1]) { head } else { 1.0 };
            match damage.iter_mut().find(|(d, _)| d.id() == e.id()) {
                Some((_, total)) => *total += amount,
                None => damage.push((e, amount)),
            }
        }
    }
    for (e, amount) in damage {
        e.hurt(host, BULLET, amount, Some(shooter), Some(shooter));
    }
    if state.cfg.noise_enabled && state.cfg.gunshots_heard {
        state.noises.push((crate::level_name(&*host, level), eye, stats.noise));
    }
}

// ---------------------------------------------------------------- reloads

fn start_reload(host: &mut dyn ServerHost, state: &mut State, player: PlayerRef) {
    if !state.cfg.guns_enabled || state.reloads.iter().any(|r| r.player == player.uuid()) {
        return;
    }
    let Some((gun, stack)) = held_gun(&*host, player) else { return };
    let spec = gun.spec();
    let data = gun_data(&stack);
    if data.loaded >= data.stats(gun).magazine {
        return;
    }
    let creative = player.is_creative(&*host) == Some(true);
    if !creative && carried(&*host, player, spec.ammo) == 0 {
        say(host, player, format!("No {} to load", spec.ammo.name()));
        return;
    }
    let (Some(level), Some(at), Some(slot)) = (player.entity().level(&*host), player.entity().position(&*host), player.selected_slot(&*host)) else {
        return;
    };
    let Some(now) = level.game_time(&*host) else { return };
    let sound = if spec.one_by_one { "cursedwalking:gun.shell_in" } else { "cursedwalking:gun.mag_out" };
    level.play_sound(host, sound, at, SoundSource::Players, 0.9, 1.0);
    state.reloads.push(Reload { player: player.uuid(), slot, gun, done_at: now + spec.reload as i64 });
}

/// Finishes the reloads that are due, once a server tick.
pub fn tick_reloads(host: &mut dyn ServerHost, state: &mut State) {
    if state.reloads.is_empty() {
        return;
    }
    let mut keep = Vec::new();
    for mut r in std::mem::take(&mut state.reloads) {
        let Some(player) = host.player(r.player) else { continue };
        let (Some(level), Some(at)) = (player.entity().level(&*host), player.entity().position(&*host)) else { continue };
        let Some(now) = level.game_time(&*host) else { continue };
        // Switching away from the gun drops the reload.
        let Some((gun, stack)) = held_gun(&*host, player).filter(|(g, _)| *g == r.gun) else { continue };
        if player.selected_slot(&*host) != Some(r.slot) {
            continue;
        }
        if now < r.done_at {
            keep.push(r);
            continue;
        }
        let spec = gun.spec();
        let mut data = gun_data(&stack);
        let magazine = data.stats(gun).magazine;
        let creative = player.is_creative(&*host) == Some(true);
        let have = if creative { u32::MAX } else { carried(&*host, player, spec.ammo) };
        let want = guns::reload_amount(data.loaded, magazine, have, spec.one_by_one);
        let got = if creative { want } else { take(host, player, spec.ammo, want) };
        data.loaded += got;
        put_held(host, player, with_gun_data(stack, &data));
        let more = spec.one_by_one && data.loaded < magazine && (creative || have > got);
        level.play_sound(
            host,
            match (more, spec.one_by_one) {
                (true, _) => "cursedwalking:gun.shell_in",
                (false, true) => "cursedwalking:gun.cycle",
                (false, false) => "cursedwalking:gun.mag_in",
            },
            at,
            SoundSource::Players,
            0.9,
            1.0,
        );
        if more {
            r.done_at = now + spec.reload as i64;
            keep.push(r);
        }
    }
    state.reloads = keep;
}

// ---------------------------------------------------------------- attachments

/// Fits the attachment in the off hand to the gun in the main hand, giving back the one it
/// replaces. With nothing in the off hand, takes every attachment off.
fn fit(host: &mut dyn ServerHost, state: &State, player: PlayerRef) {
    if !state.cfg.guns_enabled || state.reloads.iter().any(|r| r.player == player.uuid()) {
        return;
    }
    let Some((gun, stack)) = held_gun(&*host, player) else { return };
    let Some(living) = host.living(player.entity()) else { return };
    let off = living.hand_item(&*host, Hand::Off);
    let mut data = gun_data(&stack);
    let mut returned: Vec<Attachment> = Vec::new();
    let line = match off.as_ref().and_then(|s| Attachment::from_item(&s.item().id(&*host))) {
        Some(a) if !gun.takes(a) => {
            say(host, player, format!("That doesn't fit this gun"));
            return;
        }
        Some(a) if data.has(a) => return,
        Some(a) => {
            returned.extend(data.fitted[a.slot() as usize].replace(a));
            let off = off.and_then(|s| s.shrink(1));
            let _ = living.set_hand_item(host, Hand::Off, off);
            format!("Fitted {}", nice(a.item()))
        }
        None if off.is_none() => {
            returned.extend(data.fitted.iter_mut().filter_map(Option::take));
            if returned.is_empty() {
                return;
            }
            "Attachments removed".to_owned()
        }
        None => return,
    };
    // A smaller magazine gives back the rounds that no longer fit.
    let magazine = data.stats(gun).magazine;
    let spill = data.loaded.saturating_sub(magazine);
    data.loaded -= spill;
    put_held(host, player, with_gun_data(stack, &data));
    for a in returned {
        give(host, player, a.item(), 1);
    }
    if spill > 0 {
        give(host, player, gun.spec().ammo.item(), spill);
    }
    if let (Some(level), Some(at)) = (player.entity().level(&*host), player.entity().position(&*host)) {
        level.play_sound(host, "minecraft:item.armor.equip_iron", at, SoundSource::Players, 0.8, 1.4);
    }
    say(host, player, line);
}

fn give(host: &mut dyn ServerHost, player: PlayerRef, id: &str, count: u32) {
    let Some(key) = mod_api::Identifier::parse(id).ok().and_then(|id| host.item_key(&id)) else { return };
    if let Some(stack) = ItemStack::new(key, count) {
        let _ = player.give_stack(host, stack);
    }
}

fn nice(id: &str) -> String {
    let name = id.trim_start_matches("cursedwalking:").replace('_', " ");
    let mut c = name.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The slots in the order the tooltip lists them.
pub fn fitted_names(data: &GunData) -> Vec<String> {
    Slot::ALL.into_iter().filter_map(|s| data.fitted[s as usize]).map(|a| nice(a.item())).collect()
}

/// Whether the acting player holds a gun: their left clicks fire it, and do nothing else.
pub fn acting_player_holds_gun(host: &dyn ServerHost) -> bool {
    host.players().acting_player().is_some_and(|p| held_gun(host, p).is_some())
}
