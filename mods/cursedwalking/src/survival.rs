//! The survival start and food variety.
//!
//! - **Starting kit**: a new player joins with a fire axe, some bread, leather boots and a gas
//!   mask, as the pack starts you, once per player.
//! - **Food variety**, after the pack's Spice of Life: the same food eaten again and again fills
//!   less each time, by how often it is among the last foods you ate. Every few different foods
//!   you have ever eaten grant a lasting extra heart.

use mod_api::{
    self, AttachmentCodec, AttachmentError, AttachmentType, AttributeModifier, AttributeOperation, Compound,
    EquipmentSlot, Holder, Identifier, ItemStack, ModifierLifetime, PlayerRef, ServerHost, Tag, Text,
};

use crate::config::Config;

pub const FIRE_AXE: &str = "cursedwalking:fire_axe";
pub const GAS_MASK: &str = "cursedwalking:gas_mask";
const HEARTS_MODIFIER: &str = "cursedwalking:food_variety_hearts";

/// Whether a player has had the starting kit. Kept through death, so it comes once.
pub static KIT: AttachmentType<bool> = AttachmentType {
    namespace: "cursedwalking",
    name: "starting_kit",
    default: || false,
    codec: Some(AttachmentCodec {
        encode: |given| Ok([("given".into(), Tag::Byte(*given as i8))].into()),
        decode: |data: &Compound| match data.get(&"given".into()) {
            Some(Tag::Byte(b)) => Ok(*b != 0),
            _ => Err(AttachmentError::Decode),
        },
    }),
    copy_on_death: true,
    sync: false,
};

/// What a player has eaten, kept through death.
pub static FOOD: AttachmentType<FoodLog> = AttachmentType {
    namespace: "cursedwalking",
    name: "food_log",
    default: FoodLog::default,
    codec: Some(AttachmentCodec {
        encode: |log| {
            Ok([
                ("recent".into(), Tag::String(log.recent.join(",").as_str().into())),
                ("eaten".into(), Tag::String(log.eaten.join(",").as_str().into())),
            ]
            .into())
        },
        decode: |data: &Compound| {
            let list = |key: &str| match data.get(&key.into()) {
                Some(Tag::String(s)) => Ok(split(&s.to_string_lossy())),
                None => Ok(Vec::new()),
                _ => Err(AttachmentError::Decode),
            };
            Ok(FoodLog { recent: list("recent")?, eaten: list("eaten")? })
        },
    }),
    copy_on_death: true,
    sync: false,
};

fn split(s: &str) -> Vec<String> {
    s.split(',').filter(|p| !p.is_empty()).map(str::to_owned).collect()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FoodLog {
    /// The last foods eaten, oldest first.
    pub recent: Vec<String>,
    /// Every different food ever eaten, sorted.
    pub eaten: Vec<String>,
}

/// What eating one food meant.
#[derive(Debug, PartialEq)]
pub struct Meal {
    /// How many of the recent foods were this one, before it.
    pub repeats: usize,
    /// The first time this food was ever eaten.
    pub new: bool,
}

impl FoodLog {
    /// Notes `food` as eaten, keeping the last `keep` foods.
    pub fn eat(&mut self, food: &str, keep: usize) -> Meal {
        let repeats = self.recent.iter().filter(|f| *f == food).count();
        self.recent.push(food.to_owned());
        let over = self.recent.len().saturating_sub(keep);
        self.recent.drain(..over);
        let new = match self.eaten.binary_search_by(|f| f.as_str().cmp(food)) {
            Ok(_) => false,
            Err(at) => {
                self.eaten.insert(at, food.to_owned());
                true
            }
        };
        Meal { repeats, new }
    }
}

/// How filling a food is, by how many of the recent foods were the same: in full for the
/// first two, then less and less.
pub fn variety_factor(repeats: usize) -> f64 {
    match repeats {
        0 | 1 => 1.0,
        2 => 0.75,
        3 => 0.5,
        4 => 0.25,
        _ => 0.1,
    }
}

/// The food level after eating: what vanilla gave, scaled, at least 1 when it gave any.
pub fn scaled_level(from: i32, to: i32, factor: f64) -> i32 {
    let gain = to - from;
    if gain <= 0 || factor >= 1.0 {
        return to;
    }
    from + ((gain as f64 * factor).round() as i32).max(1)
}

/// Extra hearts for having eaten `different` foods: one every `every`, up to `most`.
pub fn bonus_hearts(different: usize, every: u32, most: u32) -> u32 {
    if every == 0 {
        return 0;
    }
    ((different as u32) / every).min(most)
}

/// A food's name, from the game's own language files.
pub fn food_name(item: &str) -> Text {
    let (ns, path) = item.split_once(':').unwrap_or(("minecraft", item));
    Text::translate(format!("item.{ns}.{path}"), Vec::new())
}

/// Sets a player's food-variety hearts as a max health modifier.
pub fn apply_hearts(host: &mut dyn ServerHost, cfg: &Config, player: PlayerRef) {
    let Some(living) = host.living(player.entity()) else { return };
    let log = FOOD.get(&mut *host, Holder::Player(player.uuid())).unwrap_or_default();
    let hearts = if cfg.food_variety_enabled {
        bonus_hearts(log.eaten.len(), cfg.food_hearts_every, cfg.food_max_bonus_hearts)
    } else {
        0
    };
    let id = Identifier::parse(HEARTS_MODIFIER).expect("valid id");
    if hearts == 0 {
        living.remove_attribute_modifier(host, "minecraft:max_health", &id);
    } else {
        living.replace_attribute_modifier(
            host,
            "minecraft:max_health",
            AttributeModifier::new(id, hearts as f64 * 2.0, AttributeOperation::AddValue),
            ModifierLifetime::Permanent,
        );
    }
}

/// Gives a player the starting kit, if they have never had it.
pub fn starting_kit(host: &mut dyn ServerHost, cfg: &Config, player: PlayerRef) {
    let holder = Holder::Player(player.uuid());
    if !cfg.starting_kit || KIT.get(&mut *host, holder).unwrap_or(false) {
        return;
    }
    // A player who quit on the death screen joins dead: the kit waits for their respawn.
    let alive = host.living(player.entity()).and_then(|l| l.alive(&*host));
    if alive != Some(true) {
        return;
    }
    let _ = KIT.set(&mut *host, holder, true);
    let stack = |host: &mut dyn ServerHost, id: &str, n: u32| {
        let id = Identifier::parse(id).ok()?;
        ItemStack::new(host.item_key(&id)?, n)
    };
    if let Some(living) = host.living(player.entity()) {
        for (slot, id) in [(EquipmentSlot::Head, GAS_MASK), (EquipmentSlot::Feet, "minecraft:leather_boots")] {
            if living.equipment(&*host, slot).is_none() {
                let item = stack(host, id, 1);
                let _ = living.set_equipment(host, slot, item);
            }
        }
    }
    for (id, n) in [(FIRE_AXE, 1), ("minecraft:bread", cfg.starting_bread)] {
        if n > 0 {
            if let Some(item) = stack(host, id, n) {
                let _ = player.give_stack(host, item);
            }
        }
    }
    let _ = player.tell(host, Text::literal("You wake with a fire axe, a little bread and a gas mask. Find shelter before dark."));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_food_fills_less() {
        let mut log = FoodLog::default();
        let mut factors = Vec::new();
        for _ in 0..6 {
            factors.push(variety_factor(log.eat("minecraft:bread", 16).repeats));
        }
        assert_eq!(factors, [1.0, 1.0, 0.75, 0.5, 0.25, 0.1]);
        // Other foods push the bread out of the recent list, and it fills again.
        for i in 0..16 {
            log.eat(&format!("minecraft:food{i}"), 16);
        }
        assert_eq!(log.eat("minecraft:bread", 16).repeats, 0);
        assert_eq!(log.recent.len(), 16);
    }

    #[test]
    fn different_foods_count_once() {
        let mut log = FoodLog::default();
        assert!(log.eat("minecraft:carrot", 4).new);
        assert!(!log.eat("minecraft:carrot", 4).new);
        assert!(log.eat("minecraft:apple", 4).new);
        assert_eq!(log.eaten, ["minecraft:apple", "minecraft:carrot"]);
    }

    #[test]
    fn levels_and_hearts() {
        assert_eq!(scaled_level(10, 15, 1.0), 15);
        assert_eq!(scaled_level(10, 15, 0.5), 13);
        assert_eq!(scaled_level(10, 11, 0.1), 11);
        assert_eq!(scaled_level(10, 8, 0.1), 8);
        assert_eq!(bonus_hearts(4, 5, 10), 0);
        assert_eq!(bonus_hearts(12, 5, 10), 2);
        assert_eq!(bonus_hearts(500, 5, 10), 10);
        assert_eq!(bonus_hearts(500, 0, 10), 0);
    }

    #[test]
    fn names_come_from_the_language_files() {
        assert_eq!(food_name("minecraft:bread"), Text::translate("item.minecraft.bread", Vec::new()));
    }
}
