//! Cursed Walking for Horizon: a zombie-apocalypse overhaul inspired by the Cursed Walking modpack.
//!
//! Slice 1, the core loop:
//! - **Zombie world**: a higher monster cap, other natural hostiles thinned out, no sunburn.
//! - **Variants**: walkers, runners, brutes and military zombies.
//! - **Day scaling**: zombies get tougher with every day survived.
//! - **Horde nights**: every few days, waves hunt each player from dusk to dawn.
//! - **Infection**: zombie hits can infect; it worsens over a day and kills, and the dead rise.
//!   The antidote (`cursedwalking:antidote`) cures it.
//!
//! The rules live in [`rules`] and [`config`] as pure functions; this file wires them to hooks.

mod config;
mod rules;

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use mod_api::{
    self, ActiveEffect, AttachmentCodec, AttachmentError, AttachmentType,
    AttributeModifier, AttributeOperation, BossBarColor, BossBarRef, Compound, Config as ApiConfig,
    ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, EntityJoinLevelEvent, EntityRef,
    EquipmentSlot, Holder, HostSide, Hooks, Identifier, ItemStack, LevelLoadEvent, LevelRef,
    LevelTickPostEvent, EntityTickPreEvent, LivingDamagePostEvent, LivingDeathEvent, LivingEntityUseItemFinishEvent,
    MobCategory, MobSpawnPlacementCheckEvent, ModifierLifetime, PlayerRef, PlayerRespawnedEvent,
    RegisterConfigsEvent, ServerHost, Host, LevelRandomHost, LivingRef, ConsoleLevel, GameMode, Heightmap, SpawnCheck, SpawnReason, Tag, Text, Flow,
};

use config::Config;
use rules::{Rng, Stage, Variant};

const MOD_ID: &str = "cursedwalking";
const OVERWORLD: &str = "minecraft:overworld";
/// Tag every zombie this mod has set up, so loading it again does not stack bonuses.
const READY_TAG: &str = "cursedwalking.ready";
const HORDE_TAG: &str = "cursedwalking.horde";
const ANTIDOTE: &str = "cursedwalking:antidote";
const BOSS_BAR_ID: &str = "cursedwalking:horde";

/// Ticks an infection has run on a player; 0 when healthy. Saved with the player.
static INFECTION: AttachmentType<u32> = AttachmentType {
    namespace: MOD_ID,
    name: "infection",
    default: || 0,
    codec: Some(AttachmentCodec {
        encode: |t| Ok([("ticks".into(), Tag::Int(*t as i32))].into()),
        decode: |data: &Compound| match data.get(&"ticks".into()) {
            Some(Tag::Int(n)) => Ok((*n).max(0) as u32),
            _ => Err(AttachmentError::Decode),
        },
    }),
    copy_on_death: false,
    sync: false,
};

#[derive(Default)]
struct Mod {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    cfg: Config,
    rng: Option<Rng>,
    /// Zombie hits on players since the last tick: (player entity id, attacker entity id).
    pending_bites: Vec<(i32, i32)>,
    /// Infected players who died: where to raise their zombie, and its name.
    pending_risen: Vec<([f64; 3], String, String)>,
    /// Players cured since the last tick (entity ids).
    pending_cures: Vec<i32>,
    /// The horde night running, if any, and its boss bar.
    horde: Option<u32>,
    boss_bar: Option<BossBarRef>,
    /// Horde zombies alive, by the player they were sent for.
    horde_mobs: HashMap<u128, HashSet<u32>>,
    /// Game time of the last horde wave tonight.
    last_wave: Option<i64>,
    /// Last day the horde warning went out.
    warned_day: i64,
    /// Last stage each player was told about.
    told_stage: HashMap<u128, Stage>,
}

impl State {
    fn rng(&mut self, seed: i64) -> &mut Rng {
        self.rng.get_or_insert_with(|| Rng::new(seed as u64 ^ 0x5EED_C0DE))
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    // ------------------------------------------------------------ config

    fn register_configs(&self, _host: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        event.configs.push(ApiConfig::new(MOD_ID, ConfigKind::Server, config::DEFAULT_TEXT));
    }

    fn config_loading(&self, host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        self.load_config(host, &event.config.mod_id, &event.config.text);
    }

    fn config_reloading(&self, host: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        self.load_config(host, &event.config.mod_id, &event.config.text);
    }

    // ------------------------------------------------------------ zombie world

    /// Raises the overworld's monster cap so zombies crowd the night.
    fn level_load(&self, host: &mut dyn ServerHost, event: &mut LevelLoadEvent<'_>) {
        if event.dimension != OVERWORLD {
            return;
        }
        let cap = self.state.lock().unwrap().cfg.monster_cap;
        if let Some(level) = host.level(OVERWORLD) {
            level.set_spawn_limit(host, MobCategory::Monster, cap);
        }
    }

    /// Thins out other natural hostiles so zombies take their share of the cap. A pure function
    /// of the position, as the check runs again when a tick is replayed.
    fn mob_spawn_placement_check(&self, _host: &dyn Host, event: &mut MobSpawnPlacementCheckEvent<'_>) {
        if event.dimension != OVERWORLD
            || !matches!(event.reason, SpawnReason::Natural)
            || !rules::is_suppressed_hostile(event.kind)
        {
            return;
        }
        let p = self.state.lock().unwrap().cfg.suppress_other_hostiles;
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let roll = (rules::pos_hash(pos, 0xC0FFEE) >> 11) as f64 / (1u64 << 53) as f64;
        if roll < p {
            *event.result = SpawnCheck::Fail;
        }
    }

    /// Sets up each new zombie once: its variant, the day's scaling and its gear.
    fn entity_join_level(&self, host: &mut dyn ServerHost, event: &mut EntityJoinLevelEvent<'_>) -> Flow {
        if event.loaded_from_disk || !rules::is_zombie(event.kind) {
            return Flow::Continue;
        }
        // The mod's own spawns (hordes, the risen) join while the tick holds the state; those
        // are set up by the spawner right after, so a held lock just means "not ours to do".
        let Ok(mut state) = self.state.try_lock() else { return Flow::Continue };
        if let Some(entity) = host.entity(event.entity) {
            setup_zombie(host, &mut state, entity);
        }
        Flow::Continue
    }

    // ------------------------------------------------------------ the tick

    fn level_tick_post(&self, host: HostSide, event: &mut LevelTickPostEvent) {
        let HostSide::Server(host) = host else { return };
        let level = event.level;
        let Some(game_time) = level.game_time(&*host) else { return };
        let mut state = self.state.lock().unwrap();
        state.rng(game_time);

        raise_the_dead(host, &mut state, level);
        if level.dimension_id() != OVERWORLD {
            return;
        }
        let Some(day_time) = level.day_time(&*host) else { return };
        if game_time % 20 == 0 {
            hordes(host, &mut state, level, game_time, day_time);
            infection(host, &mut state);
        }
    }

    /// Vanilla zombies burn in daylight; these don't. The sun sets a zombie alight during its
    /// tick, so putting the fire out before its next tick (before fire damage) cancels the burn.
    /// Fire at night, or out of the sky's sight, is somebody else's and is left alone.
    fn entity_tick_pre(&self, host: &mut dyn ServerHost, event: &mut EntityTickPreEvent<'_>) -> Flow {
        if !rules::is_zombie(event.kind) {
            return Flow::Continue;
        }
        if !self.state.try_lock().is_ok_and(|s| s.cfg.zombies_ignore_sun) {
            return Flow::Continue;
        }
        let Some(entity) = host.entity(event.entity) else { return Flow::Continue };
        if entity.is_on_fire(&*host) != Some(true) || entity.is_in_lava(&*host) == Some(true) {
            return Flow::Continue;
        }
        let Some(level) = host.level(event.dimension) else { return Flow::Continue };
        let daytime = level.day_time(&*host).is_some_and(|t| rules::time_of_day(t) < rules::NIGHT_START);
        let under_sky = entity.position(&*host).is_some_and(|p| {
            level.can_see_sky(&*host, [p[0].floor() as i32, (p[1] + 1.0).floor() as i32, p[2].floor() as i32])
                == Some(true)
        });
        if daytime && under_sky {
            entity.clear_fire(host);
        }
        Flow::Continue
    }

    // ------------------------------------------------------------ infection

    /// A damaging hit on a player: remember it; the tick checks the attacker and rolls.
    fn living_damage_post(&self, _level: &mut dyn LevelRandomHost, event: &mut LivingDamagePostEvent<'_>) {
        if event.kind != "minecraft:player" || event.source.causing <= 0 || event.container.health_damage() <= 0.0 {
            return;
        }
        let mut state = self.state.lock().unwrap();
        if state.cfg.infection_enabled {
            state.pending_bites.push((event.entity, event.source.causing));
        }
    }

    /// An infected player who dies rises as a zombie with their name.
    fn living_death(&self, host: &mut dyn ServerHost, event: &mut LivingDeathEvent<'_>) -> Flow {
        if event.kind != "minecraft:player" {
            return Flow::Continue;
        }
        let Some(player) = player_by_entity(host, event.entity as i32) else { return Flow::Continue };
        let ticks = INFECTION.get(&mut *host, Holder::Player(player.uuid())).unwrap_or(0);
        if ticks == 0 {
            return Flow::Continue;
        }
        let _ = INFECTION.set(&mut *host, Holder::Player(player.uuid()), 0);
        let mut state = self.state.lock().unwrap();
        state.told_stage.remove(&player.uuid());
        if state.cfg.infection_turns_on_death {
            let pos = player.entity().position(&*host);
            let dim = player.dimension(&*host).map(|d| d.to_string());
            let name = player.name(&*host).unwrap_or_default();
            if let (Some(pos), Some(dim)) = (pos, dim) {
                state.pending_risen.push((pos, dim, name));
            }
        }
        Flow::Continue
    }

    fn player_respawned(&self, host: &mut dyn ServerHost, event: &mut PlayerRespawnedEvent<'_>) {
        let _ = INFECTION.set(&mut *host, Holder::Player(event.player), 0);
        self.state.lock().unwrap().told_stage.remove(&event.player);
    }

    /// Drinking the antidote cures the infection (applied on the next tick, with a server host).
    fn living_entity_use_item_finish(&self, host: HostSide, event: &mut LivingEntityUseItemFinishEvent<'_>) {
        let HostSide::Server(host) = host else { return };
        let Some(entity) = event.entity else { return };
        if event.stack.item().id(&*host) == ANTIDOTE {
            self.state.lock().unwrap().pending_cures.push(entity);
        }
    }
}

impl Mod {
    fn load_config(&self, mut host: HostSide, mod_id: &str, text: &str) {
        if mod_id != MOD_ID {
            return;
        }
        let (cfg, bad) = Config::parse(text);
        if !bad.is_empty() {
            let line = format!("ignored config entries: {}", bad.join(", "));
            if let HostSide::Server(h) = &mut host {
                let _ = h.messages().console_log(MOD_ID, ConsoleLevel::Warn, &line);
            }
        }
        self.state.lock().unwrap().cfg = cfg;
    }
}

// ---------------------------------------------------------------- zombies

fn setup_zombie(host: &mut dyn ServerHost, state: &mut State, entity: EntityRef) {
    if entity.tags(&*host).is_some_and(|t| t.iter().any(|t| t == READY_TAG)) {
        return;
    }
    let Some(living) = host.living(entity) else { return };
    let day = host
        .level(OVERWORLD)
        .and_then(|l| l.day_time(&*host))
        .map_or(0, rules::day_number);
    let cfg = state.cfg.clone();
    let variant = rules::roll_variant(&cfg, state.rng(day));
    let v = variant.stats();
    let d = rules::day_scaling(&cfg, day);

    let mut add = |attr: &str, name: &str, amount: f64, op: AttributeOperation| {
        if amount != 0.0 {
            let id = Identifier::parse(&format!("{MOD_ID}:{name}")).expect("valid id");
            living.add_attribute_modifier(
                host,
                attr,
                AttributeModifier::new(id, amount, op),
                ModifierLifetime::Permanent,
            );
        }
    };
    use AttributeOperation::{AddMultipliedBase as Mult, AddValue as Flat};
    add("minecraft:max_health", "variant_health", v.health, Mult);
    add("minecraft:attack_damage", "variant_damage", v.damage, Mult);
    add("minecraft:movement_speed", "variant_speed", v.speed, Mult);
    add("minecraft:armor", "variant_armor", v.armor, Flat);
    add("minecraft:knockback_resistance", "variant_knockback", v.knockback_resistance, Flat);
    add("minecraft:max_health", "day_health", d.health, Mult);
    add("minecraft:attack_damage", "day_damage", d.damage, Mult);
    add("minecraft:movement_speed", "day_speed", d.speed, Mult);
    // Walkers smell you from further away.
    add("minecraft:follow_range", "senses", 16.0, Flat);

    // Start at full (new) health.
    if let Some(max) = living.attribute_value(&*host, "minecraft:max_health") {
        living.set_health(host, max as f32);
    }
    if variant == Variant::Military {
        equip(host, living, EquipmentSlot::Head, "minecraft:iron_helmet");
        equip(host, living, EquipmentSlot::Chest, "minecraft:chainmail_chestplate");
        equip(host, living, EquipmentSlot::Legs, "minecraft:iron_leggings");
    }
    entity.add_tag(host, variant.tag());
    entity.add_tag(host, READY_TAG);
}

fn equip(host: &mut dyn ServerHost, living: LivingRef, slot: EquipmentSlot, item: &str) {
    let Ok(id) = Identifier::parse(item) else { return };
    let Some(key) = host.item_key(&id) else { return };
    let _ = living.set_equipment(host, slot, ItemStack::new(key, 1));
}

// ---------------------------------------------------------------- hordes

fn hordes(host: &mut dyn ServerHost, state: &mut State, level: LevelRef, game_time: i64, day_time: i64) {
    let cfg = state.cfg.clone();
    let day = rules::day_number(day_time);
    let t = rules::time_of_day(day_time);

    // Dusk warning on a horde day.
    if rules::horde_number(&cfg, day).is_some() && t >= rules::WARNING_TIME && t < rules::NIGHT_START && state.warned_day != day {
        state.warned_day = day;
        let _ = host.messages().broadcast(Text::literal("The dead are restless. A horde is coming tonight."));
    }

    let active = rules::active_horde(&cfg, day_time);
    match (state.horde, active) {
        (None, Some(n)) => {
            state.horde = Some(n);
            let _ = host.messages().broadcast(Text::literal(format!("Horde night {n} has begun. Survive until dawn.")));
            state.boss_bar = host.boss_bar(BOSS_BAR_ID).or_else(|| {
                host.create_boss_bar(BOSS_BAR_ID, Text::literal(format!("Horde Night {n}"))).ok().flatten()
            });
            if let Some(bar) = state.boss_bar {
                bar.set_color(host, BossBarColor::Red);
            }
        }
        (Some(n), None) => {
            state.horde = None;
            state.last_wave = None;
            state.horde_mobs.clear();
            if let Some(bar) = state.boss_bar.take() {
                bar.remove(host);
            }
            let _ = host.messages().broadcast(Text::literal(format!("Dawn breaks. You survived horde night {n}.")));
        }
        (None, None) => {
            // A bar saved with the world from a horde that ended while it was closed.
            if let Some(bar) = host.boss_bar(BOSS_BAR_ID) {
                bar.remove(host);
            }
        }
        _ => {}
    }
    let Some(n) = state.horde else { return };

    let players = level.online_players(&*host).unwrap_or_default();
    if let Some(bar) = state.boss_bar {
        let _ = bar.set_name(host, Text::literal(format!("Horde Night {n}")));
        bar.set_value(host, (rules::horde_remaining(day_time) * 100.0).round() as i32);
        for p in &players {
            bar.add_player(host, *p);
        }
    }

    // Forget the dead; keep the living on their player.
    for (uuid, mobs) in state.horde_mobs.iter_mut() {
        let target = host.player(*uuid).and_then(|p| host.living(p.entity()));
        mobs.retain(|&id| {
            let Some(e) = host.entity(id) else { return false };
            if e.is_alive(&*host) != Some(true) {
                return false;
            }
            if let (Some(mob), Some(target)) = (host.mob(e), target) {
                if mob.target(&*host).is_none() {
                    mob.set_target(host, Some(target));
                }
            }
            true
        });
    }

    if state.last_wave.is_some_and(|last| game_time - last < cfg.horde_wave_ticks as i64) {
        return;
    }
    state.last_wave = Some(game_time);
    for player in players {
        spawn_wave(host, state, level, player, n);
    }
}

fn spawn_wave(host: &mut dyn ServerHost, state: &mut State, level: LevelRef, player: PlayerRef, n: u32) {
    if matches!(player.game_mode(&*host), Some(GameMode::Creative | GameMode::Spectator)) {
        return;
    }
    let Some(center) = player.entity().position(&*host) else { return };
    let Some(target) = host.living(player.entity()) else { return };
    let cfg = state.cfg.clone();
    let alive = state.horde_mobs.get(&player.uuid()).map_or(0, |m| m.len() as u32);
    let count = rules::wave_size(&cfg, n).min(cfg.horde_max_alive.saturating_sub(alive));
    let mut spawned = Vec::new();
    for _ in 0..count {
        let p = rules::ring_point(&cfg, center, state.rng(0));
        let Some(y) = surface_y(&*host, level, p[0], p[2]) else { continue };
        let kind = if state.rng(0).chance(0.15) { "minecraft:husk" } else { "minecraft:zombie" };
        let Some(e) = level.spawn_mob(host, kind, [p[0], y, p[2]], SpawnReason::Event) else { continue };
        e.add_tag(host, HORDE_TAG);
        setup_zombie(host, state, e);
        if let Some(mob) = host.mob(e) {
            mob.set_persistence_required(host);
            mob.set_target(host, Some(target));
        }
        spawned.push(e.id());
    }
    state.horde_mobs.entry(player.uuid()).or_default().extend(spawned);
}

/// The y above the highest motion-blocking block at (x, z), if its chunk is loaded.
fn surface_y(host: &dyn Host, level: LevelRef, x: f64, z: f64) -> Option<f64> {
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    let chunk = level.chunk_ref(host, [bx.div_euclid(16), bz.div_euclid(16)])?;
    let heights = chunk.heightmap(host, Heightmap::MotionBlockingNoLeaves)?;
    let i = (bx.rem_euclid(16) + bz.rem_euclid(16) * 16) as usize;
    heights.get(i).map(|&h| h as f64)
}

// ---------------------------------------------------------------- infection

fn infection(host: &mut dyn ServerHost, state: &mut State) {
    let cfg = state.cfg.clone();

    for id in std::mem::take(&mut state.pending_cures) {
        if let Some(player) = player_by_entity(host, id) {
            let holder = Holder::Player(player.uuid());
            if INFECTION.get(&mut *host, holder).unwrap_or(0) > 0 {
                let _ = INFECTION.set(&mut *host, holder, 0);
                state.told_stage.remove(&player.uuid());
                clear_infection_effects(host, player);
                let _ = player.tell(host, Text::literal("The fever breaks. You're cured."));
            }
        }
    }

    for (victim, attacker) in std::mem::take(&mut state.pending_bites) {
        let by_zombie = host
            .entity(attacker as u32)
            .and_then(|e| e.kind(&*host))
            .is_some_and(|k| rules::is_zombie(&k.id(&*host)));
        if !by_zombie || !state.rng(0).chance(cfg.infection_chance) {
            continue;
        }
        let Some(player) = player_by_entity(host, victim) else { continue };
        let holder = Holder::Player(player.uuid());
        if INFECTION.get(&mut *host, holder).unwrap_or(0) == 0 {
            let _ = INFECTION.set(&mut *host, holder, 1);
        }
    }

    if !cfg.infection_enabled {
        return;
    }
    for player in host.players().server_players() {
        let holder = Holder::Player(player.uuid());
        let ticks = INFECTION.get(&mut *host, holder).unwrap_or(0);
        if ticks == 0 {
            continue;
        }
        let ticks = ticks.saturating_add(20);
        let _ = INFECTION.set(&mut *host, holder, ticks);
        let stage = rules::stage(&cfg, ticks);
        if state.told_stage.get(&player.uuid()) != Some(&stage) {
            state.told_stage.insert(player.uuid(), stage);
            if let Some(msg) = rules::stage_message(stage) {
                let _ = player.tell(host, Text::literal(msg));
            }
        }
        let Some(living) = host.living(player.entity()) else { continue };
        for (id, amp) in rules::stage_effects(stage) {
            if let Some(key) = host.effect_key(id) {
                living.add_effect(host, &ActiveEffect::new(key, 60, *amp, true, false, true));
            }
        }
    }
}

fn clear_infection_effects(host: &mut dyn ServerHost, player: PlayerRef) {
    let Some(living) = host.living(player.entity()) else { return };
    for (id, _) in rules::stage_effects(Stage::Turning) {
        if let Some(key) = host.effect_key(id) {
            living.remove_effect(host, key);
        }
    }
}

/// Raises the zombies of infected players who died, in the level that is now ticking.
fn raise_the_dead(host: &mut dyn ServerHost, state: &mut State, level: LevelRef) {
    let dim = level.dimension_id();
    let (here, later): (Vec<_>, Vec<_>) = std::mem::take(&mut state.pending_risen).into_iter().partition(|(_, d, _)| d == dim);
    state.pending_risen = later;
    for (pos, _, name) in here {
        if let Some(e) = level.spawn_mob(host, "minecraft:zombie", pos, SpawnReason::Event) {
            setup_zombie(host, state, e);
            let _ = e.set_custom_name(host, Some(Text::literal(name)));
            if let Some(mob) = host.mob(e) {
                mob.set_persistence_required(host);
            }
        }
    }
}

fn player_by_entity(host: &dyn ServerHost, entity: i32) -> Option<PlayerRef> {
    host.players()
        .server_players()
        .into_iter()
        .find(|p| p.entity().id() as i32 == entity)
}
