//! The server config, `config/cursedwalking-server.toml` (per world under `serverconfig/`).
//!
//! Parsed with a small reader for the flat `key = value` subset the default file uses, so the mod
//! needs no dependency beyond the mod API. Unknown keys and malformed lines are ignored and keep
//! their defaults.

/// Every option the mod reads. Defaults aim at Cursed Walking's feel, not exact parity.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    // -- Zombie world
    /// The overworld's natural monster cap (vanilla 70).
    pub monster_cap: u32,
    /// Chance (0..1) that a natural non-zombie hostile spawn in the overworld is refused.
    pub suppress_other_hostiles: f64,
    /// Zombies do not burn in daylight.
    pub zombies_ignore_sun: bool,

    // -- Variants (weights, any scale)
    pub weight_walker: u32,
    pub weight_runner: u32,
    pub weight_brute: u32,
    pub weight_military: u32,

    // -- Day scaling
    /// Days before scaling starts.
    pub scaling_grace_days: u32,
    /// Added health multiplier per day after the grace period (0.02 = +2% a day).
    pub health_per_day: f64,
    pub damage_per_day: f64,
    pub speed_per_day: f64,
    /// Caps on each bonus multiplier (1.0 = up to double).
    pub max_health_bonus: f64,
    pub max_damage_bonus: f64,
    pub max_speed_bonus: f64,

    // -- Horde nights
    pub hordes_enabled: bool,
    /// The first day that can be a horde night.
    pub horde_first_day: u32,
    /// Every Nth day after the first is a horde night.
    pub horde_interval_days: u32,
    /// Zombies per wave per player on the first horde night.
    pub horde_base_size: u32,
    /// Extra zombies per wave for each horde night survived.
    pub horde_growth: u32,
    /// Most horde zombies alive per player at once.
    pub horde_max_alive: u32,
    /// Ticks between waves.
    pub horde_wave_ticks: u32,
    /// Ring radius around the player where horde zombies appear.
    pub horde_min_radius: f64,
    pub horde_max_radius: f64,

    // -- Infection
    pub infection_enabled: bool,
    /// Chance (0..1) a damaging zombie hit infects a player.
    pub infection_chance: f64,
    /// Ticks from infection to the lethal stage (24000 = one in-game day).
    pub infection_ticks_to_death: u32,
    /// An infected player who dies rises as a zombie.
    pub infection_turns_on_death: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            monster_cap: 110,
            suppress_other_hostiles: 0.8,
            zombies_ignore_sun: true,
            weight_walker: 60,
            weight_runner: 20,
            weight_brute: 12,
            weight_military: 8,
            scaling_grace_days: 3,
            health_per_day: 0.03,
            damage_per_day: 0.02,
            speed_per_day: 0.005,
            max_health_bonus: 2.0,
            max_damage_bonus: 1.5,
            max_speed_bonus: 0.25,
            hordes_enabled: true,
            horde_first_day: 3,
            horde_interval_days: 3,
            horde_base_size: 6,
            horde_growth: 2,
            horde_max_alive: 30,
            horde_wave_ticks: 600,
            horde_min_radius: 24.0,
            horde_max_radius: 40.0,
            infection_enabled: true,
            infection_chance: 0.15,
            infection_ticks_to_death: 24000,
            infection_turns_on_death: true,
        }
    }
}

/// The file written when the world has none. Keep in step with [`Config::default`].
pub const DEFAULT_TEXT: &str = r#"# Cursed Walking for Horizon: server options.
# Edit and save; the game reloads this file while running.

# --- Zombie world
monster_cap = 110                # overworld natural monster cap (vanilla 70)
suppress_other_hostiles = 0.8    # chance a natural skeleton/creeper/spider/etc spawn is refused
zombies_ignore_sun = true

# --- Zombie variants (relative weights)
weight_walker = 60
weight_runner = 20
weight_brute = 12
weight_military = 8

# --- Difficulty scaling by days survived
scaling_grace_days = 3
health_per_day = 0.03
damage_per_day = 0.02
speed_per_day = 0.005
max_health_bonus = 2.0
max_damage_bonus = 1.5
max_speed_bonus = 0.25

# --- Horde nights
hordes_enabled = true
horde_first_day = 3
horde_interval_days = 3
horde_base_size = 6
horde_growth = 2
horde_max_alive = 30
horde_wave_ticks = 600
horde_min_radius = 24.0
horde_max_radius = 40.0

# --- Infection
infection_enabled = true
infection_chance = 0.15
infection_ticks_to_death = 24000
infection_turns_on_death = true
"#;

impl Config {
    /// Reads `text`, starting from the defaults. Returns the config and the keys it could not use.
    pub fn parse(text: &str) -> (Self, Vec<String>) {
        let mut c = Self::default();
        let mut bad = Vec::new();
        for raw in text.lines() {
            let line = strip_comment(raw).trim();
            if line.is_empty() || line.starts_with('[') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                bad.push(line.to_owned());
                continue;
            };
            let (key, value) = (key.trim(), value.trim().trim_matches('"'));
            if !c.set(key, value) {
                bad.push(key.to_owned());
            }
        }
        c.sanitize();
        (c, bad)
    }

    fn set(&mut self, key: &str, v: &str) -> bool {
        fn u(v: &str, out: &mut u32) -> bool {
            v.parse().map(|n| *out = n).is_ok()
        }
        fn f(v: &str, out: &mut f64) -> bool {
            v.parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| *out = n).is_some()
        }
        fn b(v: &str, out: &mut bool) -> bool {
            v.parse().map(|n| *out = n).is_ok()
        }
        match key {
            "monster_cap" => u(v, &mut self.monster_cap),
            "suppress_other_hostiles" => f(v, &mut self.suppress_other_hostiles),
            "zombies_ignore_sun" => b(v, &mut self.zombies_ignore_sun),
            "weight_walker" => u(v, &mut self.weight_walker),
            "weight_runner" => u(v, &mut self.weight_runner),
            "weight_brute" => u(v, &mut self.weight_brute),
            "weight_military" => u(v, &mut self.weight_military),
            "scaling_grace_days" => u(v, &mut self.scaling_grace_days),
            "health_per_day" => f(v, &mut self.health_per_day),
            "damage_per_day" => f(v, &mut self.damage_per_day),
            "speed_per_day" => f(v, &mut self.speed_per_day),
            "max_health_bonus" => f(v, &mut self.max_health_bonus),
            "max_damage_bonus" => f(v, &mut self.max_damage_bonus),
            "max_speed_bonus" => f(v, &mut self.max_speed_bonus),
            "hordes_enabled" => b(v, &mut self.hordes_enabled),
            "horde_first_day" => u(v, &mut self.horde_first_day),
            "horde_interval_days" => u(v, &mut self.horde_interval_days),
            "horde_base_size" => u(v, &mut self.horde_base_size),
            "horde_growth" => u(v, &mut self.horde_growth),
            "horde_max_alive" => u(v, &mut self.horde_max_alive),
            "horde_wave_ticks" => u(v, &mut self.horde_wave_ticks),
            "horde_min_radius" => f(v, &mut self.horde_min_radius),
            "horde_max_radius" => f(v, &mut self.horde_max_radius),
            "infection_enabled" => b(v, &mut self.infection_enabled),
            "infection_chance" => f(v, &mut self.infection_chance),
            "infection_ticks_to_death" => u(v, &mut self.infection_ticks_to_death),
            "infection_turns_on_death" => b(v, &mut self.infection_turns_on_death),
            _ => false,
        }
    }

    /// Clamps values that would break the rules (a zero interval, an inverted ring).
    fn sanitize(&mut self) {
        self.suppress_other_hostiles = self.suppress_other_hostiles.clamp(0.0, 1.0);
        self.infection_chance = self.infection_chance.clamp(0.0, 1.0);
        self.horde_interval_days = self.horde_interval_days.max(1);
        self.horde_wave_ticks = self.horde_wave_ticks.max(20);
        self.infection_ticks_to_death = self.infection_ticks_to_death.max(200);
        self.horde_min_radius = self.horde_min_radius.max(8.0);
        self.horde_max_radius = self.horde_max_radius.max(self.horde_min_radius + 1.0);
        for v in [&mut self.max_health_bonus, &mut self.max_damage_bonus, &mut self.max_speed_bonus] {
            *v = v.max(0.0);
        }
    }
}

fn strip_comment(line: &str) -> &str {
    // No option value contains '#', so the first one starts a comment.
    line.split_once('#').map_or(line, |(before, _)| before)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_text_parses_to_defaults() {
        let (c, bad) = Config::parse(DEFAULT_TEXT);
        assert!(bad.is_empty(), "unparsed keys: {bad:?}");
        assert_eq!(c, Config::default());
    }

    #[test]
    fn overrides_and_bad_keys() {
        let (c, bad) = Config::parse("horde_first_day = 7\nnope = 1\ninfection_chance = abc\n");
        assert_eq!(c.horde_first_day, 7);
        assert_eq!(bad, ["nope", "infection_chance"]);
        assert_eq!(c.infection_chance, Config::default().infection_chance);
    }

    #[test]
    fn sanitizes() {
        let (c, _) = Config::parse("horde_interval_days = 0\nhorde_min_radius = 50\nhorde_max_radius = 10\ninfection_chance = 3");
        assert_eq!(c.horde_interval_days, 1);
        assert!(c.horde_max_radius > c.horde_min_radius);
        assert_eq!(c.infection_chance, 1.0);
    }
}
