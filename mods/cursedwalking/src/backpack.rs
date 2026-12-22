//! Backpacks, after the pack's Sophisticated Backpacks: an item that holds a chest's worth of
//! items. Using one opens its contents in a chest menu; what it holds is kept on the item
//! (`custom_data`), so it travels with the backpack, dropped, traded or stored.
//!
//! A mod's chest menu moves nothing when clicked: the game reports the click and the mod moves
//! the items. [`Model`] does what vanilla's `AbstractContainerMenu.clicked` does for a chest, on
//! the backpack's slots and the player's inventory below them, with two rules of its own: the
//! open backpack stays where it is, and no backpack goes into a backpack.

use mod_api::{Compound, HostTransaction, ItemResource, ItemStack, MenuReplace, MenuRef, PlayerRef, ServerHost, Tag, Text};

use crate::gunplay::CustomData;

/// The backpacks and their rows.
pub const KINDS: [(&str, u8); 2] = [("cursedwalking:backpack", 3), ("cursedwalking:military_backpack", 6)];

/// Where in `custom_data` a backpack keeps what it holds.
const KEY: &str = "cw_backpack";

/// The player's inventory slots below the backpack's: 27 main slots, then the hotbar.
const PLAYER_SLOTS: usize = 36;

pub fn rows_of(id: &str) -> Option<u8> {
    KINDS.iter().find(|(k, _)| *k == id).map(|&(_, rows)| rows)
}

// ---------------------------------------------------------------- the click model

/// A stack, as the click model needs to know it.
pub trait Pile: Clone {
    fn count(&self) -> u32;
    fn with_count(&self, n: u32) -> Self;
    /// Same item and components: the two can share a slot.
    fn stacks_with(&self, other: &Self) -> bool;
    fn max(&self) -> u32;
    fn is_backpack(&self) -> bool;
}

/// Vanilla's click types (`ClickType`'s ids).
pub mod mode {
    pub const PICKUP: i32 = 0;
    pub const QUICK_MOVE: i32 = 1;
    pub const SWAP: i32 = 2;
    pub const THROW: i32 = 4;
    pub const PICKUP_ALL: i32 = 6;
}

/// An open backpack's menu: its own slots, then the player's (27 main, then 9 hotbar), and the
/// cursor.
#[derive(Clone, Debug, PartialEq)]
pub struct Model<P> {
    pub slots: Vec<Option<P>>,
    pub cursor: Option<P>,
    /// How many of `slots` are the backpack's.
    pub size: usize,
    /// The menu slot of the open backpack itself, which stays put.
    pub locked: usize,
    /// Stacks thrown out of the menu, to drop at the player.
    pub drops: Vec<P>,
    /// A click tried to put a backpack in the backpack.
    pub nested: bool,
}

/// `n` of `p`, or nothing for none.
fn of<P: Pile>(p: &P, n: u32) -> Option<P> {
    (n > 0).then(|| p.with_count(n))
}

impl<P: Pile> Model<P> {
    pub fn new(slots: Vec<Option<P>>, cursor: Option<P>, size: usize, hotbar: usize) -> Self {
        Self { slots, cursor, size, locked: size + 27 + hotbar, drops: Vec::new(), nested: false }
    }

    /// Whether `p` may go in slot `slot`.
    fn allowed(&mut self, slot: usize, p: &P) -> bool {
        if slot < self.size && p.is_backpack() {
            self.nested = true;
            return false;
        }
        slot != self.locked
    }

    /// One click, as vanilla handles it.
    pub fn click(&mut self, slot: i32, button: i32, mode: i32) {
        if slot == -999 {
            if mode == mode::PICKUP {
                self.drop_cursor(button);
            }
            return;
        }
        let Ok(slot) = usize::try_from(slot) else { return };
        if slot >= self.slots.len() || slot == self.locked {
            return;
        }
        match mode {
            mode::PICKUP => self.pickup(slot, button),
            mode::QUICK_MOVE => self.quick_move(slot),
            mode::SWAP => self.swap(slot, button),
            mode::THROW => self.throw(slot, button),
            mode::PICKUP_ALL => self.pickup_all(button),
            _ => {}
        }
    }

    fn drop_cursor(&mut self, button: i32) {
        let Some(c) = self.cursor.take() else { return };
        let n = if button == 0 { c.count() } else { 1 };
        self.drops.push(c.with_count(n));
        self.cursor = of(&c, c.count() - n);
    }

    fn pickup(&mut self, slot: usize, button: i32) {
        let here = self.slots[slot].clone();
        match (here, self.cursor.clone()) {
            (None, None) => {}
            // Take all, or half rounded up.
            (Some(s), None) => {
                let n = if button == 0 { s.count() } else { s.count().div_ceil(2) };
                self.cursor = of(&s, n);
                self.slots[slot] = of(&s, s.count() - n);
            }
            // Put down all that fits, or one.
            (None, Some(c)) => {
                if !self.allowed(slot, &c) {
                    return;
                }
                let n = if button == 0 { c.count().min(c.max()) } else { 1 };
                self.slots[slot] = of(&c, n);
                self.cursor = of(&c, c.count() - n);
            }
            (Some(s), Some(c)) if s.stacks_with(&c) => {
                let room = s.max().saturating_sub(s.count());
                let n = if button == 0 { c.count().min(room) } else { room.min(1) };
                self.slots[slot] = of(&s, s.count() + n);
                self.cursor = of(&c, c.count() - n);
            }
            // Different items trade places.
            (Some(s), Some(c)) => {
                if c.count() <= c.max() && self.allowed(slot, &c) {
                    self.slots[slot] = Some(c);
                    self.cursor = Some(s);
                }
            }
        }
    }

    /// Shift-click: from the backpack into the inventory (hotbar first, from the right, as
    /// vanilla's chest does), or from the inventory into the backpack.
    fn quick_move(&mut self, slot: usize) {
        let Some(s) = self.slots[slot].clone() else { return };
        let targets: Vec<usize> = if slot < self.size {
            (self.size..self.slots.len()).rev().collect()
        } else {
            if s.is_backpack() {
                self.nested = true;
                return;
            }
            (0..self.size).collect()
        };
        let mut left = s.count();
        // Onto stacks of the same first, then into empty slots.
        for t in targets.iter().copied() {
            if left == 0 {
                break;
            }
            if t == self.locked {
                continue;
            }
            if let Some(o) = self.slots[t].clone().filter(|o| o.stacks_with(&s)) {
                let n = left.min(o.max().saturating_sub(o.count()));
                self.slots[t] = of(&o, o.count() + n);
                left -= n;
            }
        }
        for t in targets {
            if left == 0 {
                break;
            }
            if t != self.locked && self.slots[t].is_none() {
                let n = left.min(s.max());
                self.slots[t] = of(&s, n);
                left -= n;
            }
        }
        self.slots[slot] = of(&s, left);
    }

    /// A number key over a slot: trade it with that hotbar slot. Not the off hand (button 40).
    fn swap(&mut self, slot: usize, button: i32) {
        let Ok(b) = usize::try_from(button) else { return };
        if b >= 9 {
            return;
        }
        let other = self.size + 27 + b;
        if other == self.locked || other == slot {
            return;
        }
        let (a, h) = (self.slots[slot].clone(), self.slots[other].clone());
        if let Some(h) = &h {
            if !self.allowed(slot, h) {
                return;
            }
        }
        self.slots[slot] = h;
        self.slots[other] = a;
    }

    /// Q over a slot: one, or with Ctrl the stack.
    fn throw(&mut self, slot: usize, button: i32) {
        if self.cursor.is_some() {
            return;
        }
        let Some(s) = self.slots[slot].clone() else { return };
        let n = if button == 0 { 1 } else { s.count() };
        self.drops.push(s.with_count(n));
        self.slots[slot] = of(&s, s.count() - n);
    }

    /// A double click: gather what matches the cursor, part stacks before full ones.
    fn pickup_all(&mut self, button: i32) {
        if button != 0 {
            return;
        }
        let Some(mut c) = self.cursor.clone() else { return };
        for full in [false, true] {
            for i in 0..self.slots.len() {
                if c.count() >= c.max() {
                    break;
                }
                if i == self.locked {
                    continue;
                }
                let Some(s) = self.slots[i].clone() else { continue };
                if !s.stacks_with(&c) || (s.count() >= s.max()) != full {
                    continue;
                }
                let n = s.count().min(c.max() - c.count());
                c = c.with_count(c.count() + n);
                self.slots[i] = of(&s, s.count() - n);
            }
        }
        self.cursor = Some(c);
    }
}

// ---------------------------------------------------------------- the game

/// A stack in the game, with what the model needs known.
#[derive(Clone)]
struct Real {
    stack: ItemStack,
    max: u32,
    backpack: bool,
}

impl Pile for Real {
    fn count(&self) -> u32 {
        self.stack.count()
    }
    fn with_count(&self, n: u32) -> Self {
        let mut s = self.clone();
        let _ = s.stack.set_count(n);
        s
    }
    fn stacks_with(&self, other: &Self) -> bool {
        self.stack.item() == other.stack.item() && self.stack.same_components(&other.stack)
    }
    fn max(&self) -> u32 {
        self.max
    }
    fn is_backpack(&self) -> bool {
        self.backpack
    }
}

fn real(host: &dyn ServerHost, stack: Option<ItemStack>) -> Option<Real> {
    let stack = stack?;
    let max = host.max_stack_size(stack.item()).unwrap_or(64).max(1);
    let backpack = rows_of(&stack.item().id(host)).is_some();
    Some(Real { stack, max, backpack })
}

/// A backpack open in a player's menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Open {
    pub window: i32,
    pub size: usize,
    /// The hotbar slot the backpack is in.
    pub hotbar: usize,
}

/// What a backpack holds, by slot.
pub fn contents(host: &dyn ServerHost, stack: &ItemStack, size: usize) -> Vec<Option<ItemStack>> {
    let mut out = vec![None; size];
    let Some(data) = stack.get(&CustomData) else { return out };
    let Some(Tag::List(list)) = data.get(&KEY.into()) else { return out };
    for entry in list {
        let Tag::Compound(c) = entry else { continue };
        let (Some(Tag::Int(slot)), Some(Tag::String(item))) = (c.get(&"Slot".into()), c.get(&"Item".into())) else {
            continue;
        };
        if let Some(cell) = usize::try_from(*slot).ok().and_then(|s| out.get_mut(s)) {
            *cell = host.item_from_snbt(&item.to_string_lossy());
        }
    }
    out
}

fn lore(text: Tag) -> Tag {
    let mut c = Compound::new();
    c.insert("text".into(), Tag::String("".into()));
    c.insert("color".into(), Tag::String("gray".into()));
    c.insert("italic".into(), Tag::Byte(0));
    c.insert("extra".into(), Tag::List(vec![text]));
    Tag::Compound(c)
}

/// The backpack `stack` holding `items`, with how full it is in its lore.
pub fn with_contents(host: &dyn ServerHost, mut stack: ItemStack, items: &[Option<ItemStack>]) -> ItemStack {
    let mut list = Vec::new();
    for (slot, item) in items.iter().enumerate() {
        let Some(snbt) = item.as_ref().and_then(|i| host.item_to_snbt(i)) else { continue };
        let mut c = Compound::new();
        c.insert("Slot".into(), Tag::Int(slot as i32));
        c.insert("Item".into(), Tag::String(snbt.as_str().into()));
        list.push(Tag::Compound(c));
    }
    let used = list.len();
    let mut data = stack.get(&CustomData).unwrap_or_default();
    data.insert(KEY.into(), Tag::List(list));
    let _ = stack.set(&CustomData, data);
    let mut text = Compound::new();
    if used == 0 {
        text.insert("translate".into(), Tag::String("cursedwalking.backpack.empty".into()));
    } else {
        text.insert("translate".into(), Tag::String("cursedwalking.backpack.holds".into()));
        let n = |v: usize| Tag::String(v.to_string().as_str().into());
        text.insert("with".into(), Tag::List(vec![n(used), n(items.len())]));
    }
    let mut patch = Compound::new();
    patch.insert("minecraft:lore".into(), Tag::List(vec![lore(Tag::Compound(text))]));
    let _ = stack.apply_components(&patch);
    stack
}

/// The stack in the player's inventory slot `slot`.
fn held(host: &dyn ServerHost, player: PlayerRef, slot: usize) -> Option<ItemStack> {
    player.inventory_slots(host)?.into_iter().find(|(s, _)| *s as usize == slot).map(|(_, stack)| stack)
}

/// Opens the backpack in the player's main hand, if it is one.
pub fn open(host: &mut dyn ServerHost, player: PlayerRef) -> Option<Open> {
    let hotbar = player.selected_slot(&*host)?;
    let stack = held(&*host, player, hotbar)?;
    let id = stack.item().id(&*host);
    let rows = rows_of(&id)?;
    let size = rows as usize * 9;
    let items = contents(&*host, &stack, size);
    let title = Text::translate(&format!("item.{}", id.replace(':', ".")), Vec::new());
    let window = host.open_menu(player.uuid(), rows, title, items, MenuReplace::CloseFirst).ok().flatten()?;
    if let (Some(level), Some(at)) = (player.entity().level(&*host), player.entity().position(&*host)) {
        level.play_sound(host, "minecraft:item.armor.equip_leather", at, mod_api::SoundSource::Players, 0.8, 1.1);
    }
    Some(Open { window, size, hotbar })
}

/// The stack on the menu's cursor becomes `new`.
fn set_cursor(host: &mut dyn ServerHost, menu: MenuRef, old: Option<&ItemStack>, new: Option<&ItemStack>) {
    let place = menu.cursor();
    let _ = host.transaction(|host, tx| {
        if let Some(old) = old {
            if place.extract(host, tx, &ItemResource::of(old), old.count()) != old.count() {
                return Err(());
            }
        }
        if let Some(new) = new {
            if place.insert(host, tx, &ItemResource::of(new), new.count()) != new.count() {
                return Err(());
            }
        }
        Ok(())
    });
}

/// A click in an open backpack's menu: moves what it moves and saves the backpack.
pub fn click(host: &mut dyn ServerHost, player: PlayerRef, open: Open, slot: i32, button: i32, mode: i32) {
    let Some(menu) = host.menu(player.uuid(), open.window) else { return };
    let total = open.size + PLAYER_SLOTS;
    let read: Vec<Option<ItemStack>> = (0..total).map(|i| menu.slot(&*host, i).flatten()).collect();
    let cursor = menu.carried(&*host).flatten();
    let slots = read.iter().map(|s| real(&*host, s.clone())).collect();
    let mut model = Model::new(slots, real(&*host, cursor.clone()), open.size, open.hotbar);
    model.click(slot, button, mode);

    // The player's inventory, by its own numbers: menu slot size + i is 9 + i for the main
    // slots, and size + 27 + j is hotbar slot j.
    for i in 0..PLAYER_SLOTS {
        let menu_slot = open.size + i;
        let new = model.slots[menu_slot].as_ref().map(|r| r.stack.clone());
        if !same(&new, &read[menu_slot]) {
            let inv = if i < 27 { 9 + i } else { i - 27 };
            let _ = player.set_inventory_slot(host, inv as u32, new);
        }
    }
    let new_cursor = model.cursor.as_ref().map(|r| r.stack.clone());
    if !same(&new_cursor, &cursor) {
        set_cursor(host, menu, cursor.as_ref(), new_cursor.as_ref());
    }
    for drop in model.drops {
        let _ = player.drop_stack(host, drop.stack, true);
    }
    if model.nested {
        let _ = player.action_bar(host, Text::translate("cursedwalking.backpack.no_nesting", Vec::new()));
    }
    let items: Vec<Option<ItemStack>> = model.slots[..open.size].iter().map(|s| s.as_ref().map(|r| r.stack.clone())).collect();
    save(host, player, open, &items);
    // The client guessed at the click: send it everything as it now is.
    let _ = host.menu_set_items(player.uuid(), open.window, items);
}

fn same(a: &Option<ItemStack>, b: &Option<ItemStack>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.item() == b.item() && a.count() == b.count() && a.same_components(b),
        _ => false,
    }
}

/// Writes `items` into the open backpack in the player's hotbar.
fn save(host: &mut dyn ServerHost, player: PlayerRef, open: Open, items: &[Option<ItemStack>]) {
    let Some(stack) = held(&*host, player, open.hotbar) else { return };
    if rows_of(&stack.item().id(&*host)).is_none() {
        return;
    }
    let stack = with_contents(&*host, stack, items);
    let _ = player.set_inventory_slot(host, open.hotbar as u32, Some(stack));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test stack: an item name, a count, a max.
    #[derive(Clone, Debug, PartialEq)]
    struct S(&'static str, u32, u32);

    impl Pile for S {
        fn count(&self) -> u32 {
            self.1
        }
        fn with_count(&self, n: u32) -> Self {
            S(self.0, n, self.2)
        }
        fn stacks_with(&self, o: &Self) -> bool {
            self.0 == o.0
        }
        fn max(&self) -> u32 {
            self.2
        }
        fn is_backpack(&self) -> bool {
            self.0 == "pack"
        }
    }

    fn dirt(n: u32) -> Option<S> {
        Some(S("dirt", n, 64))
    }

    /// A 9-slot backpack, the player's slots, and the backpack in hotbar slot 0.
    fn model() -> Model<S> {
        let mut slots = vec![None; 9 + 36];
        slots[9 + 27] = Some(S("pack", 1, 1));
        Model::new(slots, None, 9, 0)
    }

    #[test]
    fn pick_up_and_put_down() {
        let mut m = model();
        m.slots[0] = dirt(10);
        m.click(0, 1, mode::PICKUP);
        assert_eq!((m.slots[0].clone(), m.cursor.clone()), (dirt(5), dirt(5)));
        m.click(1, 1, mode::PICKUP);
        assert_eq!((m.slots[1].clone(), m.cursor.clone()), (dirt(1), dirt(4)));
        m.click(0, 0, mode::PICKUP);
        assert_eq!((m.slots[0].clone(), m.cursor.clone()), (dirt(9), None));
        m.click(0, 0, mode::PICKUP);
        m.click(20, 0, mode::PICKUP);
        assert_eq!((m.slots[0].clone(), m.slots[20].clone(), m.cursor.clone()), (None, dirt(9), None));
    }

    #[test]
    fn merging_stops_at_the_stack_limit_and_different_items_swap() {
        let mut m = model();
        m.slots[0] = dirt(60);
        m.cursor = dirt(10);
        m.click(0, 0, mode::PICKUP);
        assert_eq!((m.slots[0].clone(), m.cursor.clone()), (dirt(64), dirt(6)));
        m.slots[1] = Some(S("stone", 3, 64));
        m.click(1, 0, mode::PICKUP);
        assert_eq!((m.slots[1].clone(), m.cursor.clone()), (dirt(6), Some(S("stone", 3, 64))));
    }

    #[test]
    fn the_open_backpack_stays_and_no_backpack_goes_in() {
        let mut m = model();
        let before = m.clone();
        m.click(9 + 27, 0, mode::PICKUP);
        m.click(0, 0, mode::SWAP);
        m.click(9 + 27, 0, mode::THROW);
        m.click(9 + 27, 0, mode::QUICK_MOVE);
        assert_eq!(m, before);

        m.slots[10] = Some(S("pack", 1, 1));
        m.click(10, 0, mode::QUICK_MOVE);
        assert!(m.nested && m.slots[10].is_some() && m.slots[..9].iter().all(Option::is_none));
        m.nested = false;
        m.click(10, 0, mode::PICKUP);
        m.click(0, 0, mode::PICKUP);
        assert!(m.nested && m.slots[0].is_none() && m.cursor.is_some());
        // Into the inventory it goes.
        m.click(11, 0, mode::PICKUP);
        assert_eq!(m.slots[11], Some(S("pack", 1, 1)));
        // A number key can't bring one in either.
        m.slots[9 + 27 + 1] = Some(S("pack", 1, 1));
        m.click(2, 1, mode::SWAP);
        assert!(m.slots[2].is_none());
    }

    #[test]
    fn shift_click_fills_stacks_then_empty_slots() {
        let mut m = model();
        m.slots[9 + 5] = dirt(60);
        m.slots[9 + 30] = dirt(62);
        m.slots[3] = dirt(40);
        m.click(3, 0, mode::QUICK_MOVE);
        // The hotbar stack first (shift-click from a chest works from the right), then the main one.
        assert_eq!(m.slots[9 + 30], dirt(64));
        assert_eq!(m.slots[9 + 5], dirt(64));
        // The rest into the last empty slot, the hotbar's rightmost.
        assert_eq!(m.slots[9 + 35], dirt(34));
        assert_eq!(m.slots[3], None);
        // And back in.
        m.click(9 + 35, 0, mode::QUICK_MOVE);
        assert_eq!(m.slots[0], dirt(34));
    }

    #[test]
    fn throws_drops_and_double_clicks() {
        let mut m = model();
        m.slots[0] = dirt(5);
        m.click(0, 0, mode::THROW);
        m.click(0, 1, mode::THROW);
        assert_eq!(m.drops, vec![S("dirt", 1, 64), S("dirt", 4, 64)]);
        m.slots[1] = dirt(64);
        m.slots[2] = dirt(3);
        m.slots[9] = dirt(2);
        m.cursor = dirt(1);
        m.click(4, 0, mode::PICKUP_ALL);
        // The part stacks first, then the full one for what's left.
        assert_eq!(m.cursor, dirt(64));
        assert_eq!((m.slots[2].clone(), m.slots[9].clone(), m.slots[1].clone()), (None, None, dirt(6)));
        m.click(-999, 1, mode::PICKUP);
        m.click(-999, 0, mode::PICKUP);
        assert_eq!(m.cursor, None);
        assert_eq!(m.drops.len(), 4);
    }
}
