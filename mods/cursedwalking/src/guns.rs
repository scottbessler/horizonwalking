//! Guns: what each one does, and the pure geometry of a shot. `lib.rs` fires them.
//!
//! Shots are hitscan: a ray from the shooter's eye that stops at the first block, hitting the
//! nearest living thing before that. Each gun eats its own ammo and is loud enough to draw
//! zombies from far around.

use crate::rules::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gun {
    Pistol,
    Shotgun,
    Rifle,
}

/// What a gun does per shot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunSpec {
    pub item: &'static str,
    pub ammo: &'static str,
    /// Damage per pellet, before the config's multiplier and headshots.
    pub damage: f32,
    pub pellets: u32,
    /// Largest angle (radians) a pellet strays from the aim.
    pub spread: f64,
    pub range: f64,
    /// Ticks before it fires again. At least 10, the time a mob ignores further hits, so no
    /// shot is lost to it.
    pub cooldown: i32,
    /// Blocks away zombies hear the shot.
    pub noise: f64,
    /// Pitch of the shot's sound: higher for smaller guns.
    pub pitch: f32,
}

impl Gun {
    pub const ALL: [Gun; 3] = [Gun::Pistol, Gun::Shotgun, Gun::Rifle];

    pub fn spec(self) -> GunSpec {
        match self {
            Gun::Pistol => GunSpec {
                item: "cursedwalking:pistol",
                ammo: "cursedwalking:pistol_ammo",
                damage: 7.0,
                pellets: 1,
                spread: 0.015,
                range: 48.0,
                cooldown: 10,
                noise: 48.0,
                pitch: 1.6,
            },
            Gun::Shotgun => GunSpec {
                item: "cursedwalking:shotgun",
                ammo: "cursedwalking:shotgun_shell",
                damage: 4.0,
                pellets: 8,
                spread: 0.10,
                range: 20.0,
                cooldown: 24,
                noise: 64.0,
                pitch: 0.9,
            },
            Gun::Rifle => GunSpec {
                item: "cursedwalking:rifle",
                ammo: "cursedwalking:rifle_ammo",
                damage: 18.0,
                pellets: 1,
                spread: 0.0,
                range: 96.0,
                cooldown: 30,
                noise: 80.0,
                pitch: 1.2,
            },
        }
    }

    pub fn from_item(id: &str) -> Option<Gun> {
        Gun::ALL.into_iter().find(|g| g.spec().item == id)
    }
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
    fn items_map_back_to_guns() {
        for g in Gun::ALL {
            assert_eq!(Gun::from_item(g.spec().item), Some(g));
            assert!(g.spec().cooldown >= 10, "{g:?} would lose shots to hurt immunity");
        }
        assert_eq!(Gun::from_item("minecraft:stick"), None);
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
