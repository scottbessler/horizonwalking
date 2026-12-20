//! Guns on the client: the trigger (left click, held for automatic guns), aiming (right click
//! held: a zoom), recoil, the reload and fit keys, and the ammo counter on the HUD. Every shot
//! is the server's to make; this side only asks, over `cursedwalking:gun`.

use std::sync::{LazyLock, Mutex};

use mod_api::{ClientHost, Hand, ItemStack, PayloadBytes, PlayerRef};

use crate::guns::{FireMode, Gun, GunData};
use crate::gunplay::{self, FIRE, FIT, RELOAD};
use crate::MOD_ID;

pub const RELOAD_KEY: &str = "reload";
pub const FIT_KEY: &str = "fit";

#[derive(Default)]
struct Client {
    /// The attack button is down over a gun.
    trigger: bool,
    /// The trigger has fired since it went down (one shot a click for non-automatic guns).
    fired: bool,
    tick: u64,
    /// The client tick the gun may fire again.
    ready_at: u64,
    seed: u64,
    /// A press of attack the game queued since the last tick: a click too quick for the tick
    /// to see the button down still fires.
    clicked: bool,
}

static CLIENT: LazyLock<Mutex<Client>> = LazyLock::new(Default::default);

impl Client {
    /// A number in -1..1 for the sideways part of recoil.
    fn jitter(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.seed >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }
}

fn local(host: &dyn ClientHost) -> Option<PlayerRef> {
    host.local_player()
}

/// The gun in the local player's main hand.
fn held(host: &dyn ClientHost) -> Option<(Gun, ItemStack)> {
    let player = local(host)?;
    let stack = host.living(player.entity())?.hand_item(host, Hand::Main)?;
    Some((Gun::from_item(&stack.item().id(host))?, stack))
}

fn aiming(host: &dyn ClientHost) -> bool {
    host.local_item_use().is_some_and(|u| matches!(u.hand, Hand::Main))
}

fn send(host: &mut dyn ClientHost, bytes: Vec<u8>) {
    let _ = host.send_payload_to_server(&gunplay::channel(), PayloadBytes(bytes));
}

/// Whether a click of `key` should be dropped: a gun's left click fires it, so it mines and
/// hits nothing. A fresh press is remembered for the next tick's trigger.
pub fn swallow_attack(host: &dyn ClientHost, key: mod_api::InteractionKey, attempt: mod_api::InteractionAttempt) -> bool {
    if !matches!(key, mod_api::InteractionKey::Attack) || held(host).is_none() {
        return false;
    }
    if matches!(attempt, mod_api::InteractionAttempt::Press) {
        if let Ok(mut c) = CLIENT.try_lock() {
            c.clicked = true;
        }
    }
    true
}

/// Once a client tick: the keys, and the trigger at the gun's rate of fire.
pub fn tick(host: &mut dyn ClientHost) {
    let Ok(mut c) = CLIENT.try_lock() else { return };
    c.tick += 1;
    if host.consume_click(MOD_ID, RELOAD_KEY) {
        send(host, vec![RELOAD]);
    }
    if host.consume_click(MOD_ID, FIT_KEY) {
        send(host, vec![FIT]);
    }
    let Some((gun, stack)) = held(&*host) else {
        c.trigger = false;
        return;
    };
    // The trigger follows the attack button, read each tick (`key_mapping_pre` doesn't reach
    // wasm mods in this build), and the clicks the game queued. A fresh press allows the next
    // shot of a gun that isn't automatic.
    let down = host.mapping("key.attack").ok().flatten().is_some_and(|m| m.down);
    let clicked = std::mem::take(&mut c.clicked);
    if gunplay::DEBUG && (down != c.trigger || clicked) {
        send(host, [vec![99u8], format!("client trigger {down} click {clicked} tick {}", c.tick).into_bytes()].concat());
    }
    if clicked || (down && !c.trigger) {
        c.fired = false;
    }
    c.trigger = down;
    let wants = if gun.spec().mode == FireMode::Auto { down || !c.fired } else { !c.fired };
    if !(down || clicked) || !wants || c.tick < c.ready_at {
        return;
    }
    let spec = gun.spec();
    let data = gunplay::gun_data(&stack);
    let aim = aiming(&*host);
    c.fired = true;
    c.ready_at = c.tick + spec.interval as u64;
    send(host, vec![FIRE, aim as u8]);
    // Kick the view up (less when aiming), and a little to one side. The server spends the
    // round; an empty gun only clicks, so it doesn't kick. A creative player's always fires.
    let creative = local(&*host).is_some_and(|p| p.is_creative(&*host) == Some(true));
    if data.loaded == 0 && !creative {
        return;
    }
    let stats = data.stats(gun);
    let kick = stats.recoil * if aim { 0.6 } else { 1.0 };
    let side = c.jitter() * kick * 0.35;
    if let Some(player) = local(&*host) {
        if let Some([yaw, pitch]) = player.entity().rotation(&*host) {
            let _ = host.set_local_rotation(yaw + side, pitch - kick);
        }
    }
}

/// Aiming down the sights narrows the view by the sight's zoom.
pub fn fov_modifier(host: &dyn ClientHost, modifier: &mut f32) {
    if !aiming(host) {
        return;
    }
    if let Some((gun, stack)) = held(host) {
        *modifier /= gunplay::gun_data(&stack).stats(gun).zoom;
    }
}

/// The rounds in the magazine and the rounds carried, by the hotbar's right end.
pub fn hud(host: &dyn ClientHost, draw: &mut dyn mod_api::DrawContext) {
    let Some((gun, stack)) = held(host) else { return };
    let Some(player) = local(host) else { return };
    let spec = gun.spec();
    let data = gunplay::gun_data(&stack);
    let magazine = data.stats(gun).magazine;
    let carried: u32 = player
        .inventory(host)
        .unwrap_or_default()
        .iter()
        .filter(|s| s.item().id(host) == spec.ammo.item())
        .map(|s| s.count())
        .sum();
    let [w, h] = draw.size();
    let counter = format!("{} / {}", data.loaded, carried);
    let colour = if data.loaded == 0 { 0xFFFF5555 } else if data.loaded * 4 <= magazine { 0xFFFFAA00 } else { 0xFFFFFFFF };
    let x = w / 2.0 + 98.0;
    draw.text(&counter, [x, h - 20.0], colour, true);
    let mode = match spec.mode {
        FireMode::Auto => "AUTO",
        FireMode::Semi => "SEMI",
        FireMode::Manual => if spec.one_by_one && spec.pellets > 1 { "PUMP" } else { "BOLT" },
    };
    draw.text(mode, [x, h - 10.0], 0xFFAAAAAA, true);
}

/// The magazine's fill as the item's bar: green, then amber, red when empty.
pub fn bar(gun: Gun, data: &GunData) -> (i32, u32) {
    let magazine = data.stats(gun).magazine.max(1);
    let width = ((13 * data.loaded) as f32 / magazine as f32).round() as i32;
    let colour = if data.loaded == 0 { 0xFF5555 } else if data.loaded * 4 <= magazine { 0xFFAA00 } else { 0x55FF55 };
    (width, colour)
}
