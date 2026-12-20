//! Guns: what each one does, the attachments that change it, what a gun stack carries, and the
//! pure geometry of a shot. `gunplay.rs` fires them on the server, `gunclient.rs` aims them.
//!
//! Modelled on Timeless and Classics Zero, the gun mod of the Cursed Walking pack: left click
//! fires (held, for automatic guns), right click aims down the sights, R reloads the magazine
//! from the ammo you carry, Z fits the attachment in your off hand. Shots are hitscan: a ray
//! from the eye that stops at the first block, hitting the nearest living thing before it.

use mod_api::{Compound, Tag};

use crate::rules::Rng;

/// The rounds guns take. The first three keep their slice-3 item ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ammo {
    Nine,
    TwelveGauge,
    Rifle308,
    Acp45,
    Ae50,
    Nato556,
    Soviet762,
}

impl Ammo {
    pub const ALL: [Ammo; 7] =
        [Ammo::Nine, Ammo::TwelveGauge, Ammo::Rifle308, Ammo::Acp45, Ammo::Ae50, Ammo::Nato556, Ammo::Soviet762];

    pub fn item(self) -> &'static str {
        match self {
            Ammo::Nine => "cursedwalking:pistol_ammo",
            Ammo::TwelveGauge => "cursedwalking:shotgun_shell",
            Ammo::Rifle308 => "cursedwalking:rifle_ammo",
            Ammo::Acp45 => "cursedwalking:ammo_45acp",
            Ammo::Ae50 => "cursedwalking:ammo_50ae",
            Ammo::Nato556 => "cursedwalking:ammo_556",
            Ammo::Soviet762 => "cursedwalking:ammo_762",
        }
    }

    /// What players call it, as in "No 9mm rounds to load".
    pub fn name(self) -> &'static str {
        match self {
            Ammo::Nine => "9mm rounds",
            Ammo::TwelveGauge => "12 gauge shells",
            Ammo::Rifle308 => ".308 rounds",
            Ammo::Acp45 => ".45 ACP rounds",
            Ammo::Ae50 => ".50 AE rounds",
            Ammo::Nato556 => "5.56mm rounds",
            Ammo::Soviet762 => "7.62mm rounds",
        }
    }

    /// Most rounds of it one chest or zombie gives.
    pub fn loot_count(self) -> u32 {
        match self {
            Ammo::Nine | Ammo::Acp45 | Ammo::Nato556 | Ammo::Soviet762 => 16,
            Ammo::TwelveGauge | Ammo::Rifle308 => 6,
            Ammo::Ae50 => 5,
        }
    }

    #[cfg(test)]
    pub fn from_item(id: &str) -> Option<Ammo> {
        Ammo::ALL.into_iter().find(|a| a.item() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FireMode {
    /// One shot a click.
    Semi,
    /// Shots while the trigger is held.
    Auto,
    /// One shot a click, then a pump or bolt before the next (a long `interval`).
    Manual,
}

/// Where an attachment goes on a gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Sight = 0,
    Muzzle = 1,
    Grip = 2,
    Magazine = 3,
}

impl Slot {
    pub const ALL: [Slot; 4] = [Slot::Sight, Slot::Muzzle, Slot::Grip, Slot::Magazine];

    pub fn key(self) -> &'static str {
        ["sight", "muzzle", "grip", "magazine"][self as usize]
    }

    pub const fn bit(self) -> u8 {
        1 << self as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attachment {
    RedDot,
    Scope,
    Suppressor,
    Grip,
    ExtendedMag,
}

impl Attachment {
    pub const ALL: [Attachment; 5] =
        [Attachment::RedDot, Attachment::Scope, Attachment::Suppressor, Attachment::Grip, Attachment::ExtendedMag];

    pub fn item(self) -> &'static str {
        match self {
            Attachment::RedDot => "cursedwalking:red_dot",
            Attachment::Scope => "cursedwalking:scope",
            Attachment::Suppressor => "cursedwalking:suppressor",
            Attachment::Grip => "cursedwalking:grip",
            Attachment::ExtendedMag => "cursedwalking:extended_mag",
        }
    }

    pub fn slot(self) -> Slot {
        match self {
            Attachment::RedDot | Attachment::Scope => Slot::Sight,
            Attachment::Suppressor => Slot::Muzzle,
            Attachment::Grip => Slot::Grip,
            Attachment::ExtendedMag => Slot::Magazine,
        }
    }

    pub fn from_item(id: &str) -> Option<Attachment> {
        Attachment::ALL.into_iter().find(|a| a.item() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// Iron and gunpowder: the early game.
    Basic,
    /// Diamond and netherite: the pack's "advanced" guns, which hit harder.
    Advanced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gun {
    Pistol,
    M1911,
    DesertEagle,
    Mp5,
    Vector,
    M4a1,
    Ak47,
    M249,
    Shotgun,
    Aa12,
    M14,
    Rifle,
}

impl Gun {
    /// The sound event of its shot (`assets/cursedwalking/sounds.json`).
    pub fn shot_sound(self) -> &'static str {
        match self {
            Gun::Pistol | Gun::M1911 => "cursedwalking:gun.pistol",
            Gun::DesertEagle => "cursedwalking:gun.magnum",
            Gun::Mp5 | Gun::Vector => "cursedwalking:gun.smg",
            Gun::M4a1 | Gun::Ak47 | Gun::M249 => "cursedwalking:gun.rifle",
            Gun::M14 | Gun::Rifle => "cursedwalking:gun.marksman",
            Gun::Shotgun | Gun::Aa12 => "cursedwalking:gun.shotgun",
        }
    }
}

/// What a gun does, before attachments.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunSpec {
    pub item: &'static str,
    pub ammo: Ammo,
    pub mode: FireMode,
    pub tier: Tier,
    /// Damage per pellet, before the config's multiplier, headshots and falloff.
    pub damage: f32,
    pub pellets: u32,
    /// Ticks from one shot to the next.
    pub interval: u32,
    pub magazine: u32,
    /// Ticks a reload takes; for `one_by_one` guns, the time for each round.
    pub reload: u32,
    /// Loads a round at a time (a pump shotgun, a bolt rifle) instead of a whole magazine.
    pub one_by_one: bool,
    /// Largest angle (radians) a pellet strays from the aim, from the hip and aiming.
    pub hip_spread: f64,
    pub aim_spread: f64,
    /// Degrees a shot kicks the view up.
    pub recoil: f32,
    /// Full damage up to `effective` blocks, falling to half at `range`, where the shot ends.
    pub effective: f64,
    pub range: f64,
    /// Blocks away zombies hear the shot.
    pub noise: f64,
    /// The attachment slots it has, as `Slot::bit`s.
    pub slots: u8,
}

const SIGHT: u8 = Slot::Sight.bit();
const MUZZLE: u8 = Slot::Muzzle.bit();
const GRIP: u8 = Slot::Grip.bit();
const MAG: u8 = Slot::Magazine.bit();

impl Gun {
    pub const ALL: [Gun; 12] = [
        Gun::Pistol,
        Gun::M1911,
        Gun::DesertEagle,
        Gun::Mp5,
        Gun::Vector,
        Gun::M4a1,
        Gun::Ak47,
        Gun::M249,
        Gun::Shotgun,
        Gun::Aa12,
        Gun::M14,
        Gun::Rifle,
    ];

    pub fn spec(self) -> GunSpec {
        let base = GunSpec {
            item: "",
            ammo: Ammo::Nine,
            mode: FireMode::Semi,
            tier: Tier::Basic,
            damage: 6.0,
            pellets: 1,
            interval: 3,
            magazine: 17,
            reload: 30,
            one_by_one: false,
            hip_spread: 0.03,
            aim_spread: 0.008,
            recoil: 2.5,
            effective: 24.0,
            range: 48.0,
            noise: 48.0,
            slots: SIGHT | MUZZLE | MAG,
        };
        match self {
            Gun::Pistol => GunSpec { item: "cursedwalking:pistol", ..base },
            Gun::M1911 => GunSpec {
                item: "cursedwalking:m1911",
                ammo: Ammo::Acp45,
                damage: 8.0,
                interval: 4,
                magazine: 8,
                recoil: 3.5,
                ..base
            },
            Gun::DesertEagle => GunSpec {
                item: "cursedwalking:desert_eagle",
                ammo: Ammo::Ae50,
                tier: Tier::Advanced,
                damage: 15.0,
                interval: 8,
                magazine: 7,
                reload: 40,
                recoil: 8.0,
                effective: 32.0,
                range: 64.0,
                noise: 64.0,
                ..base
            },
            Gun::Mp5 => GunSpec {
                item: "cursedwalking:mp5",
                mode: FireMode::Auto,
                damage: 5.0,
                interval: 2,
                magazine: 30,
                reload: 40,
                hip_spread: 0.05,
                aim_spread: 0.015,
                recoil: 1.2,
                slots: SIGHT | MUZZLE | GRIP | MAG,
                ..base
            },
            Gun::Vector => GunSpec {
                item: "cursedwalking:vector",
                ammo: Ammo::Acp45,
                mode: FireMode::Auto,
                tier: Tier::Advanced,
                damage: 6.0,
                interval: 1,
                magazine: 25,
                reload: 40,
                hip_spread: 0.05,
                aim_spread: 0.015,
                recoil: 1.0,
                slots: SIGHT | MUZZLE | GRIP | MAG,
                ..base
            },
            Gun::M4a1 => GunSpec {
                item: "cursedwalking:m4a1",
                ammo: Ammo::Nato556,
                mode: FireMode::Auto,
                damage: 7.0,
                interval: 2,
                magazine: 30,
                reload: 50,
                hip_spread: 0.045,
                aim_spread: 0.006,
                recoil: 1.6,
                effective: 48.0,
                range: 96.0,
                noise: 64.0,
                slots: SIGHT | MUZZLE | GRIP | MAG,
                ..base
            },
            Gun::Ak47 => GunSpec {
                item: "cursedwalking:ak47",
                ammo: Ammo::Soviet762,
                mode: FireMode::Auto,
                damage: 9.0,
                interval: 2,
                magazine: 30,
                reload: 55,
                hip_spread: 0.05,
                aim_spread: 0.01,
                recoil: 2.4,
                effective: 48.0,
                range: 96.0,
                noise: 64.0,
                slots: SIGHT | MUZZLE | GRIP | MAG,
                ..base
            },
            Gun::M249 => GunSpec {
                item: "cursedwalking:m249",
                ammo: Ammo::Nato556,
                mode: FireMode::Auto,
                tier: Tier::Advanced,
                damage: 7.0,
                interval: 2,
                magazine: 100,
                reload: 100,
                hip_spread: 0.06,
                aim_spread: 0.02,
                recoil: 1.4,
                effective: 48.0,
                range: 96.0,
                noise: 80.0,
                slots: SIGHT | GRIP,
                ..base
            },
            Gun::Shotgun => GunSpec {
                item: "cursedwalking:shotgun",
                ammo: Ammo::TwelveGauge,
                mode: FireMode::Manual,
                damage: 4.0,
                pellets: 8,
                interval: 16,
                magazine: 6,
                reload: 10,
                one_by_one: true,
                hip_spread: 0.10,
                aim_spread: 0.07,
                recoil: 6.0,
                effective: 8.0,
                range: 24.0,
                noise: 64.0,
                slots: SIGHT | GRIP,
                ..base
            },
            Gun::Aa12 => GunSpec {
                item: "cursedwalking:aa12",
                ammo: Ammo::TwelveGauge,
                mode: FireMode::Auto,
                tier: Tier::Advanced,
                damage: 3.5,
                pellets: 8,
                interval: 4,
                magazine: 20,
                reload: 60,
                hip_spread: 0.11,
                aim_spread: 0.08,
                recoil: 3.0,
                effective: 8.0,
                range: 24.0,
                noise: 64.0,
                slots: SIGHT | GRIP | MAG,
                ..base
            },
            Gun::M14 => GunSpec {
                item: "cursedwalking:m14",
                ammo: Ammo::Rifle308,
                damage: 14.0,
                interval: 5,
                magazine: 20,
                reload: 50,
                hip_spread: 0.04,
                aim_spread: 0.003,
                recoil: 3.5,
                effective: 64.0,
                range: 112.0,
                noise: 80.0,
                slots: SIGHT | MUZZLE | GRIP | MAG,
                ..base
            },
            Gun::Rifle => GunSpec {
                item: "cursedwalking:rifle",
                ammo: Ammo::Rifle308,
                mode: FireMode::Manual,
                damage: 22.0,
                interval: 25,
                magazine: 5,
                reload: 14,
                one_by_one: true,
                hip_spread: 0.06,
                aim_spread: 0.0,
                recoil: 6.0,
                effective: 96.0,
                range: 128.0,
                noise: 80.0,
                slots: SIGHT | MUZZLE,
                ..base
            },
        }
    }

    pub fn from_item(id: &str) -> Option<Gun> {
        Gun::ALL.into_iter().find(|g| g.spec().item == id)
    }

    pub fn takes(self, attachment: Attachment) -> bool {
        self.spec().slots & attachment.slot().bit() != 0
    }
}

/// What a gun stack carries in its `minecraft:custom_data`: the rounds loaded and its
/// attachments, one a slot. A gun from before magazines reads as empty with none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GunData {
    pub loaded: u32,
    pub fitted: [Option<Attachment>; 4],
}

const LOADED_KEY: &str = "cw_loaded";

impl GunData {
    pub fn read(data: Option<&Compound>) -> GunData {
        let Some(data) = data else { return GunData::default() };
        let loaded = match data.get(&LOADED_KEY.into()) {
            Some(Tag::Int(n)) => (*n).max(0) as u32,
            _ => 0,
        };
        let mut fitted = [None; 4];
        for slot in Slot::ALL {
            if let Some(Tag::String(id)) = data.get(&format!("cw_{}", slot.key()).as_str().into()) {
                fitted[slot as usize] = Attachment::from_item(&id.to_string_lossy()).filter(|a| a.slot() == slot);
            }
        }
        GunData { loaded, fitted }
    }

    /// Writes this into `data`, keeping whatever else is there.
    pub fn write(&self, data: &mut Compound) {
        data.insert(LOADED_KEY.into(), Tag::Int(self.loaded as i32));
        for slot in Slot::ALL {
            let key = format!("cw_{}", slot.key());
            match self.fitted[slot as usize] {
                Some(a) => data.insert(key.as_str().into(), Tag::String(a.item().into())),
                None => data.remove(&key.as_str().into()),
            };
        }
    }

    pub fn has(&self, attachment: Attachment) -> bool {
        self.fitted[attachment.slot() as usize] == Some(attachment)
    }

    /// The `custom_model_data` flags the gun's model reads: one an attachment, in `flag` order.
    pub fn model_flags(&self) -> Vec<bool> {
        Attachment::ALL.into_iter().map(|a| self.has(a)).collect()
    }

    pub fn stats(&self, gun: Gun) -> Stats {
        Stats::of(gun.spec(), self)
    }
}

/// A gun's numbers with its attachments applied.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub magazine: u32,
    pub hip_spread: f64,
    pub aim_spread: f64,
    pub recoil: f32,
    pub noise: f64,
    pub damage: f32,
    /// How much aiming magnifies the view.
    pub zoom: f32,
    pub suppressed: bool,
}

impl Stats {
    pub fn of(spec: GunSpec, data: &GunData) -> Stats {
        let mut s = Stats {
            magazine: spec.magazine,
            hip_spread: spec.hip_spread,
            aim_spread: spec.aim_spread,
            recoil: spec.recoil,
            noise: spec.noise,
            damage: spec.damage,
            zoom: 1.15,
            suppressed: false,
        };
        if data.has(Attachment::ExtendedMag) {
            s.magazine = (spec.magazine * 3).div_ceil(2);
        }
        if data.has(Attachment::Grip) {
            s.recoil *= 0.6;
            s.hip_spread *= 0.75;
        }
        if data.has(Attachment::RedDot) {
            s.zoom = 1.4;
            s.aim_spread *= 0.7;
        }
        if data.has(Attachment::Scope) {
            s.zoom = 3.5;
            s.aim_spread *= 0.4;
        }
        if data.has(Attachment::Suppressor) {
            s.noise *= 0.35;
            s.damage *= 0.95;
            s.suppressed = true;
        }
        s
    }

    pub fn spread(&self, aiming: bool) -> f64 {
        if aiming { self.aim_spread } else { self.hip_spread }
    }
}

/// Damage left after `distance` blocks: all of it to `effective`, then down to half at `range`.
pub fn falloff(damage: f32, distance: f64, effective: f64, range: f64) -> f32 {
    if distance <= effective || range <= effective {
        return damage;
    }
    let t = ((distance - effective) / (range - effective)).clamp(0.0, 1.0);
    damage * (1.0 - 0.5 * t as f32)
}

/// Rounds a reload moves from `carried` into a magazine holding `loaded` of `magazine`.
pub fn reload_amount(loaded: u32, magazine: u32, carried: u32, one_by_one: bool) -> u32 {
    let room = magazine.saturating_sub(loaded);
    let want = if one_by_one { room.min(1) } else { room };
    want.min(carried)
}

/// Where each pellet goes: `aim` turned by a random angle up to `spread`, spread evenly
/// around it. `aim` must be a unit vector; the results are too.
pub fn pellet_directions(aim: [f64; 3], pellets: u32, spread: f64, rng: &mut Rng) -> Vec<[f64; 3]> {
    // Two unit vectors at right angles to the aim.
    let helper = if aim[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let u = normalize(cross(aim, helper));
    let v = cross(aim, u);
    (0..pellets.max(1))
        .map(|_| {
            if spread <= 0.0 {
                return aim;
            }
            // sqrt for an even spread over the cone's disc, not a cluster in the middle.
            let off = spread * rng.next_f64().sqrt();
            let turn = std::f64::consts::TAU * rng.next_f64();
            let (s, c) = (off.tan() * turn.sin(), off.tan() * turn.cos());
            normalize([aim[0] + u[0] * c + v[0] * s, aim[1] + u[1] * c + v[1] * s, aim[2] + u[2] * c + v[2] * s])
        })
        .collect()
}

/// How far along the ray `origin + t * dir` it first enters the box, if it does within
/// `max`. A ray that starts inside the box hits at 0.
pub fn ray_box(origin: [f64; 3], dir: [f64; 3], min: [f64; 3], max: [f64; 3], limit: f64) -> Option<f64> {
    let (mut near, mut far) = (0.0f64, limit);
    for axis in 0..3 {
        if dir[axis].abs() < 1e-12 {
            if origin[axis] < min[axis] || origin[axis] > max[axis] {
                return None;
            }
            continue;
        }
        let a = (min[axis] - origin[axis]) / dir[axis];
        let b = (max[axis] - origin[axis]) / dir[axis];
        near = near.max(a.min(b));
        far = far.min(a.max(b));
        if near > far {
            return None;
        }
    }
    Some(near)
}

/// A hit in the top quarter of a body is a headshot.
pub fn is_headshot(hit_y: f64, min_y: f64, max_y: f64) -> bool {
    hit_y >= max_y - (max_y - min_y) * 0.25
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn normalize(a: [f64; 3]) -> [f64; 3] {
    let len = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    if len == 0.0 { a } else { [a[0] / len, a[1] / len, a[2] / len] }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    #[test]
    fn items_map_back() {
        for g in Gun::ALL {
            assert_eq!(Gun::from_item(g.spec().item), Some(g));
            assert!(g.spec().interval >= 1 && g.spec().magazine >= 1);
            assert!(g.spec().effective < g.spec().range);
        }
        for a in Ammo::ALL {
            assert_eq!(Ammo::from_item(a.item()), Some(a));
            assert!(Gun::ALL.iter().any(|g| g.spec().ammo == a), "{a:?} fits no gun");
        }
        for a in Attachment::ALL {
            assert_eq!(Attachment::from_item(a.item()), Some(a));
            assert!(Gun::ALL.iter().any(|g| g.takes(a)), "{a:?} fits no gun");
        }
        assert_eq!(Gun::from_item("minecraft:stick"), None);
    }

    #[test]
    fn slice_three_ids_still_work() {
        assert_eq!(Gun::from_item("cursedwalking:pistol"), Some(Gun::Pistol));
        assert_eq!(Gun::from_item("cursedwalking:shotgun"), Some(Gun::Shotgun));
        assert_eq!(Gun::from_item("cursedwalking:rifle"), Some(Gun::Rifle));
        assert_eq!(Ammo::from_item("cursedwalking:pistol_ammo"), Some(Ammo::Nine));
    }

    #[test]
    fn gun_data_round_trips_and_keeps_other_data() {
        let mut data = Compound::new();
        data.insert("other".into(), Tag::Int(7));
        let gun = GunData { loaded: 12, fitted: [Some(Attachment::Scope), None, Some(Attachment::Grip), None] };
        gun.write(&mut data);
        assert_eq!(GunData::read(Some(&data)), gun);
        assert_eq!(data.get(&"other".into()), Some(&Tag::Int(7)));
        let stripped = GunData { loaded: 3, fitted: [None; 4] };
        stripped.write(&mut data);
        assert_eq!(GunData::read(Some(&data)), stripped);
        assert_eq!(GunData::read(None), GunData::default());
        assert_eq!(gun.model_flags(), vec![false, true, false, true, false]);
    }

    #[test]
    fn attachments_change_the_numbers() {
        let none = GunData::default().stats(Gun::M4a1);
        let all = GunData {
            loaded: 0,
            fitted: [Some(Attachment::Scope), Some(Attachment::Suppressor), Some(Attachment::Grip), Some(Attachment::ExtendedMag)],
        }
        .stats(Gun::M4a1);
        assert_eq!((none.magazine, all.magazine), (30, 45));
        assert!(all.recoil < none.recoil && all.hip_spread < none.hip_spread);
        assert!(all.aim_spread < none.aim_spread && all.zoom > none.zoom);
        assert!(all.noise < none.noise && all.suppressed && !none.suppressed);
        assert!(none.spread(true) < none.spread(false));
        // A pistol's odd magazine rounds up.
        let pistol = GunData { loaded: 0, fitted: [None, None, None, Some(Attachment::ExtendedMag)] };
        assert_eq!(pistol.stats(Gun::Pistol).magazine, 26);
        assert!(!Gun::Shotgun.takes(Attachment::Suppressor) && Gun::Rifle.takes(Attachment::Scope));
    }

    #[test]
    fn reloads_and_falloff() {
        assert_eq!(reload_amount(3, 30, 100, false), 27);
        assert_eq!(reload_amount(3, 30, 10, false), 10);
        assert_eq!(reload_amount(30, 30, 10, false), 0);
        assert_eq!(reload_amount(2, 6, 10, true), 1);
        assert_eq!(reload_amount(2, 6, 0, true), 0);
        assert_eq!(falloff(10.0, 5.0, 24.0, 48.0), 10.0);
        assert_eq!(falloff(10.0, 48.0, 24.0, 48.0), 5.0);
        assert_eq!(falloff(10.0, 36.0, 24.0, 48.0), 7.5);
    }

    #[test]
    fn pellets_stay_inside_the_cone() {
        let mut rng = Rng::new(9);
        for aim in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], normalize([0.3, -0.5, 0.8])] {
            let dirs = pellet_directions(aim, 50, 0.1, &mut rng);
            assert_eq!(dirs.len(), 50);
            for d in dirs {
                assert!((dot(d, d) - 1.0).abs() < 1e-9);
                assert!(dot(d, aim).acos() <= 0.1 + 1e-9);
            }
        }
        assert_eq!(pellet_directions([0.0, 0.0, 1.0], 1, 0.0, &mut rng), vec![[0.0, 0.0, 1.0]]);
    }

    #[test]
    fn ray_hits_boxes_in_front_within_range() {
        let (min, max) = ([4.0, -1.0, -0.5], [5.0, 1.0, 0.5]);
        assert_eq!(ray_box([0.0; 3], [1.0, 0.0, 0.0], min, max, 10.0), Some(4.0));
        assert_eq!(ray_box([0.0; 3], [-1.0, 0.0, 0.0], min, max, 10.0), None, "behind");
        assert_eq!(ray_box([0.0; 3], [1.0, 0.0, 0.0], min, max, 3.0), None, "out of range");
        assert_eq!(ray_box([0.0, 2.0, 0.0], [1.0, 0.0, 0.0], min, max, 10.0), None, "above");
        assert_eq!(ray_box([4.5, 0.0, 0.0], [1.0, 0.0, 0.0], min, max, 10.0), Some(0.0), "inside");
    }

    #[test]
    fn headshots_are_the_top_quarter() {
        assert!(is_headshot(1.9, 0.0, 2.0));
        assert!(!is_headshot(1.0, 0.0, 2.0));
    }
}
