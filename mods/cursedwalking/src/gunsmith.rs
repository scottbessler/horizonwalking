//! The gunsmith table: TaCZ's gun smith table, in spirit. Guns, attachments and ammo are made
//! here, not at the crafting table. Using the table opens a menu of everything it makes, each
//! with its cost, marked with what you have and what you lack; clicking one takes the materials
//! from your inventory and hands you the item.
//!
//! The costs come from `tools/gen_guns.py`, which writes them to `gunsmith_recipes.rs`.

use mod_api::{Compound, Identifier, ItemStack, MenuReplace, PlayerRef, ServerHost, SoundSource, Tag, Text};

use crate::gunsmith_recipes::RECIPES;

pub const TABLE: &str = "cursedwalking:gunsmith_table";
const ROWS: u8 = 6;
/// The first menu slot of each group's rows: guns, attachments, ammo.
const GROUP_START: [usize; 3] = [0, 27, 45];

/// The menu slot of each recipe, by index into [`RECIPES`].
pub fn slots() -> Vec<usize> {
    let mut seen = [0usize; 3];
    RECIPES
        .iter()
        .map(|&(_, _, group, _)| {
            let g = group as usize;
            seen[g] += 1;
            GROUP_START[g] + seen[g] - 1
        })
        .collect()
}

/// The recipe shown in menu slot `slot`.
pub fn recipe_at(slot: i32) -> Option<usize> {
    slots().iter().position(|&s| s as i32 == slot)
}

/// Whether item `id` is ingredient `want`: an exact id, or `#ns:tag` for an id ending in `_tag`
/// (planks, wool), the way the vanilla tags of those materials are named.
pub fn matches(id: &str, want: &str) -> bool {
    match want.strip_prefix('#') {
        Some(tag) => {
            let tag = tag.rsplit(':').next().unwrap_or(tag);
            let path = id.rsplit(':').next().unwrap_or(id);
            path == tag || path.ends_with(&format!("_{tag}"))
        }
        None => id == want,
    }
}

fn have(host: &dyn ServerHost, player: PlayerRef, want: &str) -> u32 {
    player
        .inventory_slots(host)
        .unwrap_or_default()
        .iter()
        .filter(|(_, s)| matches(&s.item().id(host), want))
        .map(|(_, s)| s.count())
        .sum()
}

fn take(host: &mut dyn ServerHost, player: PlayerRef, want: &str, n: u32) {
    let mut left = n;
    for (slot, stack) in player.inventory_slots(&*host).unwrap_or_default() {
        if left == 0 {
            break;
        }
        if !matches(&stack.item().id(&*host), want) {
            continue;
        }
        let used = stack.count().min(left);
        if player.set_inventory_slot(host, slot, stack.shrink(used)).is_ok() {
            left -= used;
        }
    }
}

fn can_make(host: &dyn ServerHost, player: PlayerRef, recipe: usize) -> bool {
    RECIPES[recipe].3.iter().all(|&(want, n)| have(host, player, want) >= n)
}

/// The translation key of an ingredient's name, or the plain name of a tag.
fn ingredient_name(want: &str) -> (bool, String) {
    if let Some(tag) = want.strip_prefix('#') {
        let tag = tag.rsplit(':').next().unwrap_or(tag);
        let mut name = String::from("Any ");
        name.push_str(&tag[..1].to_uppercase());
        name.push_str(&tag[1..]);
        return (false, name);
    }
    let (ns, path) = want.split_once(':').unwrap_or(("minecraft", want));
    // Block items are named as blocks.
    let kind = if matches!(path, "tripwire_hook" | "glass_pane" | "crafting_table") { "block" } else { "item" };
    (true, format!("{kind}.{ns}.{path}"))
}

fn line(text: Tag, color: &str) -> Tag {
    let mut c = Compound::new();
    c.insert("text".into(), Tag::String("".into()));
    c.insert("color".into(), Tag::String(color.into()));
    c.insert("italic".into(), Tag::Byte(0));
    c.insert("extra".into(), Tag::List(vec![text]));
    Tag::Compound(c)
}

fn literal(s: &str) -> Tag {
    let mut c = Compound::new();
    c.insert("text".into(), Tag::String(s.into()));
    Tag::Compound(c)
}

fn translated(key: &str) -> Tag {
    let mut c = Compound::new();
    c.insert("translate".into(), Tag::String(key.into()));
    Tag::Compound(c)
}

/// How recipe `recipe` shows in the menu: the item, with its cost as lore.
fn display(host: &dyn ServerHost, player: PlayerRef, recipe: usize) -> Option<ItemStack> {
    let (id, count, _, cost) = RECIPES[recipe];
    let key = host.item_key(&Identifier::parse(id).ok()?)?;
    let mut stack = ItemStack::new(key, count)?;
    let mut lore = vec![line(translated("cursedwalking.gunsmith.cost"), "gray")];
    for &(want, n) in cost {
        let ok = have(host, player, want) >= n;
        let (translate, name) = ingredient_name(want);
        let mut c = Compound::new();
        c.insert("text".into(), Tag::String(format!(" {n} × ").as_str().into()));
        c.insert("extra".into(), Tag::List(vec![if translate { translated(&name) } else { literal(&name) }]));
        lore.push(line(Tag::Compound(c), if ok { "green" } else { "red" }));
    }
    let ready = can_make(host, player, recipe);
    lore.push(line(
        translated(if ready { "cursedwalking.gunsmith.click" } else { "cursedwalking.gunsmith.missing" }),
        if ready { "yellow" } else { "dark_red" },
    ));
    let mut patch = Compound::new();
    patch.insert("minecraft:lore".into(), Tag::List(lore));
    stack.apply_components(&patch).ok()?;
    Some(stack)
}

fn items(host: &dyn ServerHost, player: PlayerRef) -> Vec<Option<ItemStack>> {
    let mut out = vec![None; ROWS as usize * 9];
    for (recipe, slot) in slots().into_iter().enumerate() {
        out[slot] = display(host, player, recipe);
    }
    out
}

/// Opens the table's menu for the player; its window id.
pub fn open(host: &mut dyn ServerHost, player: PlayerRef) -> Option<i32> {
    let items = items(&*host, player);
    let title = Text::translate("container.cursedwalking.gunsmith", Vec::new());
    host.open_menu(player.uuid(), ROWS, title, items, MenuReplace::CloseFirst).ok().flatten()
}

/// A click in the table's menu `window`: makes the item clicked, if the player has what it takes.
pub fn click(host: &mut dyn ServerHost, player: PlayerRef, window: i32, slot: i32) {
    let Some(recipe) = recipe_at(slot) else { return };
    let entity = player.entity();
    let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { return };
    if !can_make(&*host, player, recipe) {
        level.play_sound(host, "cursedwalking:gun.dry", at, SoundSource::Players, 0.8, 1.0);
        let _ = player.action_bar(host, Text::translate("cursedwalking.gunsmith.missing", Vec::new()));
        return;
    }
    let (id, count, _, cost) = RECIPES[recipe];
    let Some(key) = Identifier::parse(id).ok().and_then(|i| host.item_key(&i)) else { return };
    let Some(stack) = ItemStack::new(key, count) else { return };
    for &(want, n) in cost {
        take(host, player, want, n);
    }
    if player.give_stack(host, stack.clone()).is_err() {
        let _ = player.drop_stack(host, stack, false);
    }
    level.play_sound(host, "minecraft:block.smithing_table.use", at, SoundSource::Blocks, 0.8, 1.0);
    let name = Text::translate(&format!("item.{}", id.replace(':', ".")), Vec::new());
    let _ = player.action_bar(host, Text::translate("cursedwalking.gunsmith.made", vec![name]));
    // What the player has changed: show the costs again.
    let items = items(&*host, player);
    let _ = host.menu_set_items(player.uuid(), window, items);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_recipe_has_its_own_slot_in_its_group() {
        let s = slots();
        assert_eq!(s.len(), RECIPES.len());
        let mut sorted = s.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), s.len());
        assert!(s.iter().all(|&x| x < ROWS as usize * 9));
        for (i, &(_, _, group, _)) in RECIPES.iter().enumerate() {
            assert!(s[i] >= GROUP_START[group as usize]);
            assert_eq!(recipe_at(s[i] as i32), Some(i));
        }
        assert_eq!(recipe_at(26), None);
    }

    #[test]
    fn tags_match_by_name() {
        assert!(matches("minecraft:oak_planks", "#minecraft:planks"));
        assert!(matches("minecraft:white_wool", "#minecraft:wool"));
        assert!(!matches("minecraft:oak_log", "#minecraft:planks"));
        assert!(matches("minecraft:iron_ingot", "minecraft:iron_ingot"));
        assert!(!matches("minecraft:iron_nugget", "minecraft:iron_ingot"));
    }

    #[test]
    fn every_gun_attachment_and_ammo_is_made_here() {
        for gun in ["pistol", "m4a1", "m249", "aa12", "rifle", "shotgun"] {
            assert!(RECIPES.iter().any(|r| r.0 == format!("cursedwalking:{gun}")), "{gun}");
        }
        assert!(RECIPES.iter().any(|r| r.0 == "cursedwalking:scope" && r.2 == 1));
        assert!(RECIPES.iter().any(|r| r.0 == "cursedwalking:ammo_556" && r.2 == 2 && r.1 > 1));
        assert!(RECIPES.iter().all(|r| !r.3.is_empty()));
    }
}
