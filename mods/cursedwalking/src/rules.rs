//! The gameplay rules as pure functions: no host calls, so they are tested without the game.

use crate::config::Config;

pub const TICKS_PER_DAY: i64 = 24_000;
/// Time of day (ticks into the day) when a horde night starts and ends.
pub const NIGHT_START: i64 = 13_000;
pub const NIGHT_END: i64 = 23_000;
/// When the horde warning goes out on a horde day.
pub const WARNING_TIME: i64 = 11_000;

// ---------------------------------------------------------------- randomness

/// SplitMix64: small, fast and good enough for gameplay rolls.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in `[0, 1)`.
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn chance(&mut self, p: f64) -> bool {
        self.next_f64() < p
    }
}

/// A stable hash of a block position, for rolls that must give the same answer when a tick is
/// replayed (spawn checks are called again on replay, and must be pure).
pub fn pos_hash(pos: [i32; 3], salt: u64) -> u64 {
    let mut h = salt ^ 0xCBF2_9CE4_8422_2325;
    for c in pos {
        h ^= c as u32 as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    Rng::new(h).next_u64()
}

// ---------------------------------------------------------------- mob kinds

/// The zombie family the mod treats as "the walkers".
pub fn is_zombie(kind: &str) -> bool {
    matches!(
        kind,
        "minecraft:zombie" | "minecraft:husk" | "minecraft:zombie_villager" | "minecraft:drowned"
    )
}

/// Natural overworld hostiles that are thinned out so zombies fill the monster cap.
pub fn is_suppressed_hostile(kind: &str) -> bool {
    matches!(
        kind,
        "minecraft:skeleton"
            | "minecraft:creeper"
            | "minecraft:spider"
            | "minecraft:enderman"
            | "minecraft:witch"
            | "minecraft:slime"
            | "minecraft:stray"
            | "minecraft:bogged"
    )
}

// ---------------------------------------------------------------- variants

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Walker,
    Runner,
    Brute,
    Military,
    /// Special: frail and fast; its scream sends nearby zombies after its target.
    Screamer,
    /// Special: swollen and slow; it bursts when it dies.
    Bloater,
    /// Special: a slow giant that shrugs off knockback.
    Juggernaut,
}

impl Variant {
    pub const ALL: [Variant; 7] = [
        Variant::Walker,
        Variant::Runner,
        Variant::Brute,
        Variant::Military,
        Variant::Screamer,
        Variant::Bloater,
        Variant::Juggernaut,
    ];

    pub fn tag(self) -> &'static str {
        match self {
            Variant::Walker => "cursedwalking.walker",
            Variant::Runner => "cursedwalking.runner",
            Variant::Brute => "cursedwalking.brute",
            Variant::Military => "cursedwalking.military",
            Variant::Screamer => "cursedwalking.screamer",
            Variant::Bloater => "cursedwalking.bloater",
            Variant::Juggernaut => "cursedwalking.juggernaut",
        }
    }

    /// Multiplier bonuses (`add_multiplied_base`) and flat additions this variant gets.
    pub fn stats(self) -> Stats {
        match self {
            Variant::Walker => Stats { speed: -0.10, ..Stats::ZERO },
            Variant::Runner => Stats { speed: 0.45, health: -0.25, ..Stats::ZERO },
            Variant::Brute => Stats {
                health: 1.5,
                damage: 0.5,
                speed: -0.15,
                armor: 4.0,
                knockback_resistance: 0.6,
            },
            Variant::Military => Stats { health: 0.25, damage: 0.25, ..Stats::ZERO },
            Variant::Screamer => Stats { health: -0.4, speed: 0.25, ..Stats::ZERO },
            Variant::Bloater => Stats { health: 0.5, speed: -0.2, ..Stats::ZERO },
            Variant::Juggernaut => Stats {
                health: 3.0,
                damage: 0.75,
                speed: -0.3,
                armor: 6.0,
                knockback_resistance: 1.0,
            },
        }
    }

    /// Size change (a fraction of normal size) that marks a special zombie at a glance.
    pub fn scale(self) -> f64 {
        match self {
            Variant::Screamer => -0.1,
            Variant::Bloater => 0.25,
            Variant::Juggernaut => 0.45,
            _ => 0.0,
        }
    }

    pub fn is_special(self) -> bool {
        matches!(self, Variant::Screamer | Variant::Bloater | Variant::Juggernaut)
    }
}

/// Attribute bonuses: `health`, `damage` and `speed` are fractions of the base value;
/// `armor` and `knockback_resistance` are added as flat values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub health: f64,
    pub damage: f64,
    pub speed: f64,
    pub armor: f64,
    pub knockback_resistance: f64,
}

impl Stats {
    pub const ZERO: Stats = Stats { health: 0.0, damage: 0.0, speed: 0.0, armor: 0.0, knockback_resistance: 0.0 };
}

/// Picks a variant by the config's weights; specials only from `specials_from_day` on.
/// All-zero weights give walkers.
pub fn roll_variant(cfg: &Config, rng: &mut Rng, day: i64) -> Variant {
    let specials = day >= cfg.specials_from_day as i64;
    let special = |w: u32| if specials { w } else { 0 };
    let weights = [
        cfg.weight_walker,
        cfg.weight_runner,
        cfg.weight_brute,
        cfg.weight_military,
        special(cfg.weight_screamer),
        special(cfg.weight_bloater),
        special(cfg.weight_juggernaut),
    ];
    let total: u64 = weights.iter().map(|&w| w as u64).sum();
    if total == 0 {
        return Variant::Walker;
    }
    let mut pick = rng.next_u64() % total;
    for (variant, w) in Variant::ALL.into_iter().zip(weights) {
        if pick < w as u64 {
            return variant;
        }
        pick -= w as u64;
    }
    Variant::Walker
}

// ---------------------------------------------------------------- day scaling

/// The in-game day number (0 on the first day) from the overworld's day time.
pub fn day_number(day_time: i64) -> i64 {
    day_time.max(0) / TICKS_PER_DAY
}

pub fn time_of_day(day_time: i64) -> i64 {
    day_time.rem_euclid(TICKS_PER_DAY)
}

/// Whether it is dark out: from dusk (13000) to dawn (23000), as zombies stop burning.
pub fn is_night(day_time: i64) -> bool {
    (13_000..23_000).contains(&time_of_day(day_time))
}

/// Items that give light in the hand, which draw zombies at night.
pub fn is_light_item(id: &str) -> bool {
    matches!(
        id,
        "minecraft:torch" | "minecraft:soul_torch" | "minecraft:copper_torch" | "minecraft:lantern"
            | "minecraft:soul_lantern" | "minecraft:copper_lantern" | "minecraft:glowstone"
            | "minecraft:jack_o_lantern" | "minecraft:sea_lantern" | "minecraft:shroomlight"
            | "minecraft:lava_bucket"
    )
}

/// What is left of a stack of the game's own chest loot: none, or `share` of it rounded up.
pub fn thinned(count: u32, keep: bool, share: f64) -> u32 {
    if !keep || count == 0 {
        return 0;
    }
    ((count as f64 * share).ceil() as u32).clamp(1, count)
}

/// Bonuses for zombies that spawn on `day`: linear per day after the grace period, capped.
pub fn day_scaling(cfg: &Config, day: i64) -> Stats {
    let days = (day - cfg.scaling_grace_days as i64).max(0) as f64;
    Stats {
        health: (days * cfg.health_per_day).min(cfg.max_health_bonus),
        damage: (days * cfg.damage_per_day).min(cfg.max_damage_bonus),
        speed: (days * cfg.speed_per_day).min(cfg.max_speed_bonus),
        ..Stats::ZERO
    }
}

// ---------------------------------------------------------------- hordes

/// Which horde night `day` is (1 for the first), or `None` when it is not a horde day.
pub fn horde_number(cfg: &Config, day: i64) -> Option<u32> {
    if !cfg.hordes_enabled || day < cfg.horde_first_day as i64 {
        return None;
    }
    let since = day - cfg.horde_first_day as i64;
    (since % cfg.horde_interval_days as i64 == 0)
        .then(|| (since / cfg.horde_interval_days as i64) as u32 + 1)
}

/// The horde running at `day_time`, if any: horde night `n` lasts from dusk to just before dawn
/// of its day.
pub fn active_horde(cfg: &Config, day_time: i64) -> Option<u32> {
    let t = time_of_day(day_time);
    if !(NIGHT_START..NIGHT_END).contains(&t) {
        return None;
    }
    horde_number(cfg, day_number(day_time))
}

/// Zombies per wave per player on horde night `n`.
pub fn wave_size(cfg: &Config, n: u32) -> u32 {
    cfg.horde_base_size + cfg.horde_growth * n.saturating_sub(1)
}

/// Fraction of the horde night still to go, for the boss bar (1.0 at dusk, 0.0 at its end).
pub fn horde_remaining(day_time: i64) -> f64 {
    let t = time_of_day(day_time).clamp(NIGHT_START, NIGHT_END);
    (NIGHT_END - t) as f64 / (NIGHT_END - NIGHT_START) as f64
}

/// A point on the ring around `center` where a horde zombie appears.
pub fn ring_point(cfg: &Config, center: [f64; 3], rng: &mut Rng) -> [f64; 3] {
    let angle = rng.next_f64() * std::f64::consts::TAU;
    let r = cfg.horde_min_radius + rng.next_f64() * (cfg.horde_max_radius - cfg.horde_min_radius);
    [center[0] + angle.cos() * r, center[1], center[2] + angle.sin() * r]
}

// ---------------------------------------------------------------- infection

/// How far an infection has gone. Each stage keeps the effects of the ones before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Healthy,
    /// Bitten: hunger.
    Bitten,
    /// Fever: hunger and weakness.
    Fever,
    /// Delirium: slowness and nausea join in.
    Delirium,
    /// Turning: withering, which kills.
    Turning,
}

/// The stage of an infection `ticks` old (0 = not infected).
pub fn stage(cfg: &Config, ticks: u32) -> Stage {
    if ticks == 0 {
        return Stage::Healthy;
    }
    let f = ticks as f64 / cfg.infection_ticks_to_death as f64;
    match f {
        f if f >= 1.0 => Stage::Turning,
        f if f >= 0.6 => Stage::Delirium,
        f if f >= 0.25 => Stage::Fever,
        _ => Stage::Bitten,
    }
}

/// A medkit pushes an infection back by a share of its full course, but never cures it.
pub fn treated(cfg: &Config, ticks: u32) -> u32 {
    let back = (cfg.infection_ticks_to_death as f64 * cfg.medkit_infection_delay) as u32;
    ticks.saturating_sub(back).max(1)
}

/// The effects (`id`, amplifier) a stage keeps on the player.
pub fn stage_effects(stage: Stage) -> &'static [(&'static str, i32)] {
    match stage {
        Stage::Healthy => &[],
        Stage::Bitten => &[("minecraft:hunger", 0)],
        Stage::Fever => &[("minecraft:hunger", 0), ("minecraft:weakness", 0)],
        Stage::Delirium => &[
            ("minecraft:hunger", 1),
            ("minecraft:weakness", 1),
            ("minecraft:slowness", 0),
            ("minecraft:nausea", 0),
        ],
        Stage::Turning => &[
            ("minecraft:hunger", 2),
            ("minecraft:weakness", 1),
            ("minecraft:slowness", 1),
            ("minecraft:nausea", 0),
            ("minecraft:wither", 1),
        ],
    }
}

pub fn stage_message(stage: Stage) -> Option<&'static str> {
    match stage {
        Stage::Healthy => None,
        Stage::Bitten => Some("You've been bitten. The wound burns... find an antidote."),
        Stage::Fever => Some("A fever sets in. Your arms feel heavy."),
        Stage::Delirium => Some("The world swims. You don't have long."),
        Stage::Turning => Some("You're turning."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_weights_are_respected() {
        let cfg = Config::default();
        let mut rng = Rng::new(42);
        let mut counts = [0u32; 7];
        for _ in 0..10_000 {
            let v = roll_variant(&cfg, &mut rng, 0);
            counts[Variant::ALL.iter().position(|&x| x == v).unwrap()] += 1;
        }
        // 60/20/12/8 weights, within a generous margin.
        assert!((5500..6500).contains(&counts[0]), "{counts:?}");
        assert!((1600..2400).contains(&counts[1]), "{counts:?}");
        assert!((900..1500).contains(&counts[2]), "{counts:?}");
        assert!((550..1050).contains(&counts[3]), "{counts:?}");
    }

    #[test]
    fn only_one_variant_when_others_are_zero() {
        let cfg = Config { weight_walker: 0, weight_runner: 0, weight_brute: 5, weight_military: 0, ..Config::default() };
        let mut rng = Rng::new(1);
        assert!((0..100).all(|_| roll_variant(&cfg, &mut rng, 0) == Variant::Brute));
    }

    #[test]
    fn scaling_starts_after_grace_and_caps() {
        let cfg = Config::default();
        assert_eq!(day_scaling(&cfg, 0), Stats::ZERO);
        assert_eq!(day_scaling(&cfg, cfg.scaling_grace_days as i64), Stats::ZERO);
        let s = day_scaling(&cfg, cfg.scaling_grace_days as i64 + 10);
        assert!((s.health - 0.2).abs() < 1e-9);
        // As in the pack, zombies stop getting stronger at about day 100.
        let near_100 = day_scaling(&cfg, 95);
        assert!(near_100.health < cfg.max_health_bonus && near_100.damage < cfg.max_damage_bonus);
        let past_100 = day_scaling(&cfg, 104);
        assert_eq!(past_100.health, cfg.max_health_bonus);
        assert_eq!(past_100.speed, cfg.max_speed_bonus);
        let late = day_scaling(&cfg, 100_000);
        assert_eq!(late.health, cfg.max_health_bonus);
        assert_eq!(late.speed, cfg.max_speed_bonus);
    }

    #[test]
    fn horde_schedule() {
        let cfg = Config::default(); // first day 10, every 10 days, as in the pack
        assert_eq!(horde_number(&cfg, 9), None);
        assert_eq!(horde_number(&cfg, 10), Some(1));
        assert_eq!(horde_number(&cfg, 11), None);
        assert_eq!(horde_number(&cfg, 20), Some(2));
        assert_eq!(horde_number(&cfg, 30), Some(3));
        let d3 = 10 * TICKS_PER_DAY;
        assert_eq!(active_horde(&cfg, d3 + 12_999), None);
        assert_eq!(active_horde(&cfg, d3 + 13_000), Some(1));
        assert_eq!(active_horde(&cfg, d3 + 22_999), Some(1));
        assert_eq!(active_horde(&cfg, d3 + 23_000), None);
        let off = Config { hordes_enabled: false, ..Config::default() };
        assert_eq!(active_horde(&off, d3 + 15_000), None);
    }

    #[test]
    fn waves_grow() {
        let cfg = Config::default();
        assert_eq!(wave_size(&cfg, 1), 6);
        assert_eq!(wave_size(&cfg, 3), 10);
    }

    #[test]
    fn boss_bar_progress() {
        assert_eq!(horde_remaining(NIGHT_START), 1.0);
        assert_eq!(horde_remaining(NIGHT_END), 0.0);
        assert!((horde_remaining(18_000) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn ring_points_stay_in_ring() {
        let cfg = Config::default();
        let mut rng = Rng::new(7);
        for _ in 0..1000 {
            let p = ring_point(&cfg, [100.0, 64.0, -50.0], &mut rng);
            let d = ((p[0] - 100.0).powi(2) + (p[2] + 50.0).powi(2)).sqrt();
            assert!(d >= cfg.horde_min_radius - 1e-9 && d <= cfg.horde_max_radius + 1e-9);
        }
    }

    #[test]
    fn infection_stages_progress() {
        let cfg = Config::default();
        let t = cfg.infection_ticks_to_death;
        assert_eq!(stage(&cfg, 0), Stage::Healthy);
        assert_eq!(stage(&cfg, 1), Stage::Bitten);
        assert_eq!(stage(&cfg, t / 4), Stage::Fever);
        assert_eq!(stage(&cfg, t * 6 / 10), Stage::Delirium);
        assert_eq!(stage(&cfg, t), Stage::Turning);
        assert!(stage_effects(Stage::Turning).iter().any(|(id, _)| *id == "minecraft:wither"));
    }

    #[test]
    fn pos_hash_is_stable_and_spreads() {
        assert_eq!(pos_hash([1, 2, 3], 9), pos_hash([1, 2, 3], 9));
        assert_ne!(pos_hash([1, 2, 3], 9), pos_hash([1, 2, 4], 9));
    }

    #[test]
    fn kinds() {
        assert!(is_zombie("minecraft:husk"));
        assert!(!is_zombie("minecraft:zombified_piglin"));
        assert!(is_suppressed_hostile("minecraft:creeper"));
        assert!(!is_suppressed_hostile("minecraft:zombie"));
    }

    #[test]
    fn specials_wait_for_their_day() {
        let cfg = Config {
            weight_walker: 0,
            weight_runner: 0,
            weight_brute: 0,
            weight_military: 1,
            weight_screamer: 0,
            weight_bloater: 0,
            weight_juggernaut: 1000,
            specials_from_day: 5,
            ..Config::default()
        };
        let mut rng = Rng::new(3);
        assert!((0..200).all(|_| roll_variant(&cfg, &mut rng, 4) == Variant::Military));
        let late = (0..200).filter(|_| roll_variant(&cfg, &mut rng, 5) == Variant::Juggernaut).count();
        assert!(late > 190, "juggernauts on day 5: {late}");
    }

    #[test]
    fn only_specials_change_size() {
        for v in Variant::ALL {
            assert_eq!(v.scale() != 0.0, v.is_special(), "{v:?}");
        }
    }

    #[test]
    fn medkits_slow_but_never_cure() {
        let cfg = Config { infection_ticks_to_death: 1000, medkit_infection_delay: 0.25, ..Config::default() };
        assert_eq!(treated(&cfg, 900), 650);
        assert_eq!(treated(&cfg, 100), 1);
    }

    #[test]
    fn night_and_light() {
        assert!(!is_night(6000) && is_night(18000) && is_night(24000 * 5 + 13000) && !is_night(23500));
        assert!(is_light_item("minecraft:torch") && is_light_item("minecraft:lantern"));
        assert!(!is_light_item("minecraft:stick"));
    }

    #[test]
    fn vanilla_loot_thins() {
        assert_eq!(thinned(10, false, 0.5), 0);
        assert_eq!(thinned(10, true, 0.5), 5);
        assert_eq!(thinned(3, true, 0.5), 2);
        assert_eq!(thinned(1, true, 0.5), 1);
        assert_eq!(thinned(7, true, 1.0), 7);
        assert_eq!(thinned(7, true, 0.0), 1);
    }
}
