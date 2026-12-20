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
    /// Special zombies, rolled only from `specials_from_day` on.
    pub weight_screamer: u32,
    pub weight_bloater: u32,
    pub weight_juggernaut: u32,
    pub specials_from_day: u32,
    /// Blocks around a screamer whose zombies it sends after its target.
    pub screamer_radius: f64,
    /// Ticks between one screamer's screams.
    pub screamer_cooldown_ticks: u32,
    /// Blast power of a bloater bursting (a creeper is 3).
    pub bloater_blast: f64,
    pub bloater_breaks_blocks: bool,

    // -- Noise
    pub noise_enabled: bool,
    /// How far zombies hear a player break a block, and an explosion.
    pub noise_block_break: f64,
    pub noise_explosion: f64,
    /// At night, how far zombies see a player in the light or carrying one (0 turns it off).
    pub noise_light: f64,
    /// The block light, 0 to 15, a player must stand in to be seen from afar at night.
    pub light_level: u32,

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
    /// Share of the full course (0..1) a medkit pushes an infection back.
    pub medkit_infection_delay: f64,

    // -- Loot
    pub loot_enabled: bool,
    /// The game's own chest loot is scarce: each stack is kept with this chance, and then keeps
    /// this share of its items (rounded up).
    pub loot_vanilla_keep: f64,
    pub loot_vanilla_share: f64,
    /// Chance (0..1) each kind of medical item turns up in a freshly filled chest.
    pub loot_bandage: f64,
    pub loot_medkit: f64,
    pub loot_antidote: f64,
    /// Chance a freshly filled chest holds ammo, a gun, and a gun attachment.
    pub loot_ammo: f64,
    pub loot_gun: f64,
    pub loot_attachment: f64,

    // -- Guns
    pub guns_enabled: bool,
    /// Scales every gun's damage.
    pub gun_damage_multiplier: f64,
    /// Damage multiplier for a hit in the top quarter of a body.
    pub headshot_multiplier: f64,
    /// Zombies hear gunshots (each gun has its own range).
    pub gunshots_heard: bool,
    /// Chance a military zombie drops ammo.
    pub military_ammo_drop: f64,

    // -- Survival start and food variety
    /// New players get a fire axe, bread, leather boots and a gas mask, once.
    pub starting_kit: bool,
    pub starting_bread: u32,
    /// Eating the same food again and again fills less; different foods grant hearts.
    pub food_variety_enabled: bool,
    /// How many of the last foods eaten count as recent.
    pub food_history: u32,
    /// One extra heart for every this many different foods eaten.
    pub food_hearts_every: u32,
    pub food_max_bonus_hearts: u32,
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
            weight_screamer: 4,
            weight_bloater: 5,
            weight_juggernaut: 2,
            specials_from_day: 2,
            screamer_radius: 40.0,
            screamer_cooldown_ticks: 200,
            bloater_blast: 2.5,
            bloater_breaks_blocks: false,
            noise_enabled: true,
            noise_block_break: 12.0,
            noise_explosion: 64.0,
            noise_light: 24.0,
            light_level: 10,
            scaling_grace_days: 3,
            health_per_day: 0.02,
            damage_per_day: 0.015,
            speed_per_day: 0.0025,
            max_health_bonus: 2.0,
            max_damage_bonus: 1.5,
            max_speed_bonus: 0.25,
            hordes_enabled: true,
            horde_first_day: 10,
            horde_interval_days: 10,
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
            medkit_infection_delay: 0.25,
            loot_enabled: true,
            loot_vanilla_keep: 0.55,
            loot_vanilla_share: 0.5,
            loot_bandage: 0.35,
            loot_medkit: 0.10,
            loot_antidote: 0.06,
            loot_ammo: 0.30,
            loot_gun: 0.04,
            loot_attachment: 0.05,
            guns_enabled: true,
            gun_damage_multiplier: 1.0,
            headshot_multiplier: 1.5,
            gunshots_heard: true,
            military_ammo_drop: 0.35,
            starting_kit: true,
            starting_bread: 6,
            food_variety_enabled: true,
            food_history: 16,
            food_hearts_every: 5,
            food_max_bonus_hearts: 10,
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
# Special zombies appear from this day on.
weight_screamer = 4               # calls every zombie nearby onto you
weight_bloater = 5                # bursts when it dies
weight_juggernaut = 2             # huge, slow and very hard to kill
specials_from_day = 2
screamer_radius = 40.0
screamer_cooldown_ticks = 200
bloater_blast = 2.5
bloater_breaks_blocks = false

# --- Noise: zombies walk towards what they hear
noise_enabled = true
noise_block_break = 12.0          # blocks away a player breaking a block is heard
noise_explosion = 64.0
noise_light = 24.0                # at night, zombies this far away see a player who is lit up
light_level = 10                  # ...standing in at least this block light, or holding a torch or lantern

# --- Difficulty scaling by days survived
scaling_grace_days = 3
health_per_day = 0.02
damage_per_day = 0.015
speed_per_day = 0.0025
max_health_bonus = 2.0
max_damage_bonus = 1.5
max_speed_bonus = 0.25

# --- Horde nights
hordes_enabled = true
horde_first_day = 10
horde_interval_days = 10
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
medkit_infection_delay = 0.25     # share of the full course a medkit pushes the infection back

# --- Chest loot. The game's own is scarce: each stack is kept with loot_vanilla_keep, then keeps
#     loot_vanilla_share of its items. Medical supplies, ammo and guns turn up on top.
loot_enabled = true
loot_vanilla_keep = 0.55
loot_vanilla_share = 0.5
loot_bandage = 0.35
loot_medkit = 0.10
loot_antidote = 0.06
loot_ammo = 0.30
loot_gun = 0.04
loot_attachment = 0.05

# --- Guns: twelve, over seven calibres. Left click fires, right click aims, R reloads,
#     Z fits the attachment in your off hand (Z with an empty off hand takes them all off).
guns_enabled = true
gun_damage_multiplier = 1.0
headshot_multiplier = 1.5         # a hit in the top quarter of a body
gunshots_heard = true             # zombies come to gunfire (48 to 80 blocks by gun)
military_ammo_drop = 0.35         # chance a military zombie drops ammo

# --- Survival start and food variety
starting_kit = true               # new players get a fire axe, bread, leather boots and a gas mask
starting_bread = 6
food_variety_enabled = true       # a food eaten often fills less; different foods grant hearts
food_history = 16                 # how many of the last foods eaten count as recent
food_hearts_every = 5             # one extra heart for every 5 different foods ever eaten
food_max_bonus_hearts = 10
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
            "weight_screamer" => u(v, &mut self.weight_screamer),
            "weight_bloater" => u(v, &mut self.weight_bloater),
            "weight_juggernaut" => u(v, &mut self.weight_juggernaut),
            "specials_from_day" => u(v, &mut self.specials_from_day),
            "screamer_radius" => f(v, &mut self.screamer_radius),
            "screamer_cooldown_ticks" => u(v, &mut self.screamer_cooldown_ticks),
            "bloater_blast" => f(v, &mut self.bloater_blast),
            "bloater_breaks_blocks" => b(v, &mut self.bloater_breaks_blocks),
            "noise_enabled" => b(v, &mut self.noise_enabled),
            "noise_block_break" => f(v, &mut self.noise_block_break),
            "noise_explosion" => f(v, &mut self.noise_explosion),
            "noise_light" => f(v, &mut self.noise_light),
            "light_level" => u(v, &mut self.light_level),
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
            "medkit_infection_delay" => f(v, &mut self.medkit_infection_delay),
            "loot_enabled" => b(v, &mut self.loot_enabled),
            "loot_bandage" => f(v, &mut self.loot_bandage),
            "loot_medkit" => f(v, &mut self.loot_medkit),
            "loot_antidote" => f(v, &mut self.loot_antidote),
            "loot_ammo" => f(v, &mut self.loot_ammo),
            "loot_gun" => f(v, &mut self.loot_gun),
            "loot_attachment" => f(v, &mut self.loot_attachment),
            "loot_vanilla_keep" => f(v, &mut self.loot_vanilla_keep),
            "loot_vanilla_share" => f(v, &mut self.loot_vanilla_share),
            "guns_enabled" => b(v, &mut self.guns_enabled),
            "gun_damage_multiplier" => f(v, &mut self.gun_damage_multiplier),
            "headshot_multiplier" => f(v, &mut self.headshot_multiplier),
            "gunshots_heard" => b(v, &mut self.gunshots_heard),
            "military_ammo_drop" => f(v, &mut self.military_ammo_drop),
            "starting_kit" => b(v, &mut self.starting_kit),
            "starting_bread" => u(v, &mut self.starting_bread),
            "food_variety_enabled" => b(v, &mut self.food_variety_enabled),
            "food_history" => u(v, &mut self.food_history),
            "food_hearts_every" => u(v, &mut self.food_hearts_every),
            "food_max_bonus_hearts" => u(v, &mut self.food_max_bonus_hearts),
            _ => false,
        }
    }

    /// Clamps values that would break the rules (a zero interval, an inverted ring).
    fn sanitize(&mut self) {
        self.suppress_other_hostiles = self.suppress_other_hostiles.clamp(0.0, 1.0);
        self.infection_chance = self.infection_chance.clamp(0.0, 1.0);
        for v in [
            &mut self.medkit_infection_delay,
            &mut self.loot_bandage,
            &mut self.loot_medkit,
            &mut self.loot_antidote,
            &mut self.loot_ammo,
            &mut self.loot_gun,
            &mut self.loot_attachment,
            &mut self.loot_vanilla_keep,
            &mut self.loot_vanilla_share,
            &mut self.military_ammo_drop,
        ] {
            *v = v.clamp(0.0, 1.0);
        }
        self.gun_damage_multiplier = self.gun_damage_multiplier.clamp(0.0, 10.0);
        self.headshot_multiplier = self.headshot_multiplier.clamp(1.0, 10.0);
        self.screamer_radius = self.screamer_radius.clamp(0.0, 128.0);
        self.screamer_cooldown_ticks = self.screamer_cooldown_ticks.max(20);
        self.bloater_blast = self.bloater_blast.clamp(0.0, 8.0);
        self.noise_block_break = self.noise_block_break.clamp(0.0, 128.0);
        self.noise_explosion = self.noise_explosion.clamp(0.0, 128.0);
        self.horde_interval_days = self.horde_interval_days.max(1);
        self.food_history = self.food_history.clamp(1, 256);
        self.starting_bread = self.starting_bread.min(64);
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
