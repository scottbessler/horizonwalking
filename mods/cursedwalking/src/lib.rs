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
//! Slice 2:
//! - **Noise**: zombies walk towards blocks being broken and explosions.
//! - **Special zombies**: screamers call the others, bloaters burst, juggernauts soak up hits.
//! - **Medical supplies**: bandages and medkits, crafted or found in chests with antidotes.
//!
//! Slice 3:
//! - **Guns**: shots are loud, so gunfire draws zombies. Ammo turns up in chests and on
//!   military zombies.
//!
//! Slice 4, guns as Timeless and Classics Zero has them ([`guns`]): twelve guns over seven
//! calibres, magazines and reloading, aiming down the sights, full auto, recoil, attachments
//! and an ammo counter. [`gunclient`] takes the player's input, [`gunplay`] carries it out.
//!
//! The rules live in [`rules`] and [`config`] as pure functions; this file wires them to hooks.

mod config;
mod gunclient;
mod gunplay;
mod guns;
mod rules;
mod backpack;
mod city;
mod gunsmith;
mod gunsmith_recipes;
mod labyrinth;
mod survival;
mod void;

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, OnceLock};

use mod_api::{
    self, ActiveEffect, AttachmentCodec, AttachmentError, AttachmentType,
    AttributeModifier, AttributeOperation, BossBarColor, BossBarRef, BreakBlockEvent, Compound,
    Config as ApiConfig, ContainerLootFilledEvent, ExplosionDetonateEvent, ExplosionInteraction,
    ExplosionSettings, ItemKey, LevelHost, ItemPart, LootDropsEvent, ParticleKey, Registrar,
    RegistrationContext, ClientHost, InteractionKeyMappingTriggeredEvent, AttackEntityEvent, LeftClickBlockEvent, OnEntitySwingEvent, ClientTickPostEvent, ComputeFovModifierEvent,
    RenderGuiPostEvent, ServerTickEvent, LivingIncomingDamageEvent, UseDurationEvent, ItemBarEvent,
    TooltipEvent, ShouldCauseReequipAnimationEvent, KeyRegistration, KeyConflictContext,
    ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, EntityJoinLevelEvent, EntityRef,
    EquipmentSlot, Holder, HostSide, Hooks, Identifier, ItemStack, LevelLoadEvent, LevelRef,
    LevelTickPostEvent, LivingDamagePostEvent, LivingDeathEvent, LivingEntityUseItemFinishEvent, LivingEntityUseItemStartEvent, FoodLevelChangedEvent, PlayerLoggedInEvent, ChunkLoadEvent,
    RightClickBlockEvent, RightClickItemEvent, MenuClickedEvent, MenuClosedEvent, InteractionResult,
    MobSpawnPlacementCheckEvent, ModifierLifetime, PlayerRef, PlayerRespawnedEvent,
    RegisterConfigsEvent, ServerHost, Host, LevelRandomHost, LivingRef, GameMode, Hand, LightLayer, Heightmap, SpawnCheck, SpawnReason, Tag, Text, Flow,
};

use config::Config;
use guns::{Ammo, Attachment, Gun, Tier};
use rules::{Rng, Stage, Variant};

const MOD_ID: &str = "cursedwalking";
const OVERWORLD: &str = "minecraft:overworld";
/// Tag every zombie this mod has set up, so loading it again does not stack bonuses.
const READY_TAG: &str = "cursedwalking.ready";
const HORDE_TAG: &str = "cursedwalking.horde";
const ANTIDOTE: &str = "cursedwalking:antidote";
const BANDAGE: &str = "cursedwalking:bandage";
const MEDKIT: &str = "cursedwalking:medkit";
const BOSS_BAR_ID: &str = "cursedwalking:horde";

/// Muzzle smoke and the spark where a shot lands, requested at registration.
static PARTICLES: OnceLock<(ParticleKey, ParticleKey)> = OnceLock::new();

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
struct Mod;

/// The mod's state, shared by its hooks and its item parts.
static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);

#[derive(Default)]
struct State {
    cfg: Config,
    rng: Option<Rng>,
    /// Zombie hits on players since the last tick: (player entity id, attacker entity id).
    pending_bites: Vec<(i32, i32)>,
    /// Infected players who died: where to raise their zombie, and its name.
    pending_risen: Vec<([f64; 3], String, String)>,
    /// Players who drank the antidote since the last tick.
    pending_cures: Vec<u128>,
    /// The horde night running, if any, and its boss bar.
    horde: Option<u32>,
    boss_bar: Option<BossBarRef>,
    /// Horde zombies alive, by the player they were sent for.
    horde_mobs: HashMap<u128, HashSet<u32>>,
    /// Game time of the last horde wave tonight.
    last_wave: Option<i64>,
    /// Zombies near players, refreshed every second, that the sun may not burn.
    near_zombies: Vec<EntityRef>,
    /// Last day the horde warning went out.
    warned_day: i64,
    /// Last stage each player was told about.
    told_stage: HashMap<u128, Stage>,
    /// Players who used a medkit since the last tick.
    pending_treatments: Vec<u128>,
    /// Sounds zombies will walk towards: dimension, where, how far it carries.
    noises: Vec<(String, [f64; 3], f64)>,
    /// Bloaters that died since the last tick: dimension and where.
    blasts: Vec<(String, [f64; 3])>,
    /// When each screamer last screamed (game time), by entity id.
    screamed: HashMap<u32, i64>,
    /// Bandage, medkit and antidote, looked up once the server has started.
    loot_keys: Option<[ItemKey; 3]>,
    /// Ammo, guns and attachments, looked up once the server has started.
    gun_keys: Option<GunKeys>,
    /// The game time each player's gun may fire again.
    next_shot: HashMap<u128, i64>,
    reloads: Vec<gunplay::Reload>,
    /// The item each player last started using, so a rise in their food level can be put
    /// down to it.
    eating: HashMap<u128, String>,
    /// Server ticks since the mod loaded, for work done every few ticks.
    ticks: u64,
    /// The gunsmith table menu each player has open, by window id.
    gunsmith: HashMap<u128, i32>,
    /// The backpack each player has open.
    backpacks: HashMap<u128, backpack::Open>,
    /// New Void chunks still to get their ores.
    void_chunks: Vec<[i32; 2]>,
    /// Players who reached a level before its ground loaded, waiting to be put on it.
    void_landing: Vec<u128>,
}

#[derive(Clone)]
struct GunKeys {
    ammo: Vec<(Ammo, ItemKey)>,
    guns: Vec<(Gun, ItemKey)>,
    attachments: Vec<ItemKey>,
}

impl State {
    fn rng(&mut self, seed: i64) -> &mut Rng {
        self.rng.get_or_insert_with(|| Rng::new(seed as u64 ^ 0x5EED_C0DE))
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        let _ = PARTICLES.set((r.particle_key("minecraft:smoke"), r.particle_key("minecraft:crit")));
        for gun in Gun::ALL {
            let key = r.item_key(gun.spec().item);
            r.item_part(key, GunPart(gun));
        }
        for (id, key) in [(gunclient::RELOAD_KEY, "key.keyboard.r"), (gunclient::FIT_KEY, "key.keyboard.z")] {
            r.register_key_mapping(
                KeyRegistration::new(id, key)
                    .label(&format!("key.cursedwalking.{id}"))
                    .category("key.categories.cursedwalking")
                    .context(KeyConflictContext::InGame),
            );
        }
        r.register_dimension("void", void::settings());
        let city = city::RuinedCity::new(r);
        r.register_structure_type("ruined_city", city);
        let labyrinth = labyrinth::Labyrinth::new(r);
        r.register_structure_type("labyrinth", labyrinth);
        let (server, client) = gunplay::handlers();
        r.payload_handlers().registrar("1").play_bidirectional(gunplay::channel(), server, Some(client));
    }

    // ------------------------------------------------------------ guns, client side

    /// A gun's left click fires it, and does nothing else: no digging, no swing.
    fn interaction_key_mapping_triggered(&self, host: &mut dyn ClientHost, event: &mut InteractionKeyMappingTriggeredEvent) -> Flow {
        if gunclient::swallow_attack(&*host, event.key, event.attempt) {
            event.swing_hand = false;
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        gunclient::tick(host);
    }

    fn compute_fov_modifier(&self, host: &dyn ClientHost, event: &mut ComputeFovModifierEvent<'_>) {
        gunclient::fov_modifier(host, &mut event.modifier);
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        gunclient::hud(host, event.draw);
    }

    // ------------------------------------------------------------ guns, server side

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(event.phase, mod_api::ServerTickPhase::ServerTickEnd { world_running: true }) {
            return;
        }
        let (tick, mut landing, chunks) = match STATE.try_lock() {
            Ok(mut state) => {
                gunplay::tick_reloads(host, &mut state);
                state.ticks += 1;
                let n = state.void_chunks.len().min(4);
                (state.ticks, std::mem::take(&mut state.void_landing), state.void_chunks.drain(..n).collect::<Vec<_>>())
            }
            Err(_) => return,
        };
        for chunk in chunks {
            void::place_ores(host, chunk);
        }
        if tick % 5 == 0 {
            void::move_players(host, &mut landing);
        }
        if tick % 100 == 0 {
            void::open_entrance(host);
        }
        STATE.lock().unwrap().void_landing.extend(landing);
    }

    /// A new Void chunk gets its ores on a later tick, as the hook asks.
    fn chunk_load(&self, _host: &mut dyn ServerHost, event: &mut ChunkLoadEvent<'_>) {
        if event.new && event.dimension == void::DIMENSION {
            if let Ok(mut state) = STATE.try_lock() {
                state.void_chunks.push(event.chunk);
            }
        }
    }

    /// The server's half of a gun's left click doing nothing, should a client's slip through.
    fn attack_entity(&self, host: &mut dyn ServerHost, _event: &mut AttackEntityEvent<'_>) -> Flow {
        if gunplay::acting_player_holds_gun(&*host) { Flow::Cancel } else { Flow::Continue }
    }

    fn left_click_block(&self, host: &mut dyn ServerHost, _event: &mut LeftClickBlockEvent) -> Flow {
        if gunplay::acting_player_holds_gun(&*host) { Flow::Cancel } else { Flow::Continue }
    }

    /// Bullets ignore the moment of invulnerability after a hit, so automatic fire lands.
    fn living_incoming_damage(&self, _level: &mut dyn LevelRandomHost, event: &mut LivingIncomingDamageEvent<'_>) -> Flow {
        if event.source.damage_type == gunplay::BULLET {
            event.container.set_post_attack_invulnerability_ticks(0);
        }
        Flow::Continue
    }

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
        let keys = [BANDAGE, MEDKIT, ANTIDOTE].map(|id| Identifier::parse(id).ok().and_then(|id| host.item_key(&id)));
        let mut state = STATE.lock().unwrap();
        if let [Some(a), Some(b), Some(c)] = keys {
            state.loot_keys = Some([a, b, c]);
        }
        let key = |id: &str| Identifier::parse(id).ok().and_then(|id| host.item_key(&id));
        state.gun_keys = Some(GunKeys {
            ammo: Ammo::ALL.into_iter().filter_map(|a| Some((a, key(a.item())?))).collect(),
            guns: Gun::ALL.into_iter().filter_map(|g| Some((g, key(g.spec().item)?))).collect(),
            attachments: Attachment::ALL.into_iter().filter_map(|a| key(a.item())).collect(),
        });
        let cap = state.cfg.monster_cap;
        drop(state);
        if let Some(level) = host.level(OVERWORLD) {
            if let Some(mut limits) = level.spawn_limits(&*host) {
                limits.monster = cap;
                level.set_spawn_limits(host, limits);
            }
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
        let p = STATE.lock().unwrap().cfg.suppress_other_hostiles;
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let roll = (rules::pos_hash(pos, 0xC0FFEE) >> 11) as f64 / (1u64 << 53) as f64;
        if roll < p {
            *event.result = SpawnCheck::Fail;
        }
    }

    /// Sets up each new zombie once: its variant, the day's scaling and its gear.
    fn entity_join_level(&self, host: &mut dyn ServerHost, event: &mut EntityJoinLevelEvent<'_>) -> Flow {
        // Zombies a ruined city placed join as if loaded from disk, never set up; the ready tag
        // keeps the ones already set up as they are.
        if !rules::is_zombie(event.kind) {
            return Flow::Continue;
        }
        // The mod's own spawns (hordes, the risen) join while the tick holds the state; those
        // are set up by the spawner right after, so a held lock just means "not ours to do".
        let Ok(mut state) = STATE.try_lock() else { return Flow::Continue };
        if let Some(entity) = host.entity(event.entity) {
            setup_zombie(host, &mut state, entity);
            // Shade it from its first tick, before the once-a-second scan finds it.
            state.near_zombies.push(entity);
        }
        Flow::Continue
    }

    // ------------------------------------------------------------ the tick

    fn level_tick_post(&self, host: HostSide, event: &mut LevelTickPostEvent) {
        let HostSide::Server(host) = host else { return };
        let level = event.level;
        let Some(game_time) = level.game_time(&*host) else { return };
        let mut state = STATE.lock().unwrap();
        state.rng(game_time);

        raise_the_dead(host, &mut state, level);
        hear_noises(host, &mut state, level);
        // A blast hurts and kills, and those hooks take the state: let go of it first.
        let dim = level_name(&*host, level);
        let dim = dim.as_str();
        let (blasts, later): (Vec<_>, Vec<_>) = std::mem::take(&mut state.blasts).into_iter().partition(|(d, _)| d == dim);
        state.blasts = later;
        let blast = (state.cfg.bloater_blast as f32, state.cfg.bloater_breaks_blocks);
        drop(state);
        for (_, at) in blasts {
            burst(host, level, at, blast.0, blast.1);
        }
        let mut state = STATE.lock().unwrap();
        if level_name(&*host, level) != OVERWORLD {
            return;
        }
        let Some(day_time) = level.day_time(&*host) else { return };
        if game_time % 20 == 0 {
            state.near_zombies = if state.cfg.zombies_ignore_sun {
                zombies_near_players(&*host, level, 96.0)
            } else {
                Vec::new()
            };
            hordes(host, &mut state, level, game_time, day_time);
            lights(host, &mut state, level, day_time);
            infection(host, &mut state);
            screamers(host, &mut state, game_time);
        }
        shade_zombies(host, &state.near_zombies, level, day_time);
    }

    // ------------------------------------------------------------ infection

    /// A damaging hit on a player: remember it; the tick checks the attacker and rolls.
    fn living_damage_post(&self, _level: &mut dyn LevelRandomHost, event: &mut LivingDamagePostEvent<'_>) {
        if event.kind != "minecraft:player" || event.source.causing <= 0 || event.container.health_damage() <= 0.0 {
            return;
        }
        // A shot holds the state while it hurts, and a zombie's bite is never a bullet.
        let Ok(mut state) = STATE.try_lock() else { return };
        if state.cfg.infection_enabled {
            state.pending_bites.push((event.entity, event.source.causing));
        }
    }

    /// An infected player who dies rises as a zombie with their name.
    fn living_death(&self, host: &mut dyn ServerHost, event: &mut LivingDeathEvent<'_>) -> Flow {
        if rules::is_zombie(event.kind) {
            // A bloater bursts; the tick sets the blast off once this death has finished.
            let Some(entity) = host.entity(event.entity) else { return Flow::Continue };
            if has_tag(&*host, entity, Variant::Bloater.tag()) {
                if let (Some(at), Some(level)) = (entity.position(&*host), entity.level(&*host)) {
                    STATE.lock().unwrap().blasts.push((level_name(&*host, level), at));
                }
            }
            return Flow::Continue;
        }
        if event.kind != "minecraft:player" {
            return Flow::Continue;
        }
        let Some(player) = player_by_entity(host, event.entity as i32) else { return Flow::Continue };
        let ticks = INFECTION.get(&mut *host, Holder::Player(player.uuid())).unwrap_or(0);
        if ticks == 0 {
            return Flow::Continue;
        }
        let _ = INFECTION.set(&mut *host, Holder::Player(player.uuid()), 0);
        let mut state = STATE.lock().unwrap();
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
        let cfg = {
            let mut state = STATE.lock().unwrap();
            state.told_stage.remove(&event.player);
            state.cfg.clone()
        };
        if let Some(player) = host.player(event.player) {
            survival::starting_kit(host, &cfg, player);
            survival::apply_hearts(host, &cfg, player);
        }
    }

    // ------------------------------------------------------------ survival start, food variety

    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        let cfg = STATE.lock().unwrap().cfg.clone();
        if let Some(player) = host.player(event.player) {
            survival::starting_kit(host, &cfg, player);
            survival::apply_hearts(host, &cfg, player);
        }
    }

    /// Notes what a player starts using: if their food level rises, it was this they ate.
    fn living_entity_use_item_start(&self, host: HostSide, event: &mut LivingEntityUseItemStartEvent<'_>) -> Flow {
        let HostSide::Server(host) = host else { return Flow::Continue };
        if event.entity.is_some() {
            return Flow::Continue;
        }
        if let Some(player) = host.players().acting_player() {
            let item = event.stack.item().id(&*host).to_string();
            if let Ok(mut state) = STATE.try_lock() {
                state.eating.insert(player.uuid(), item);
            }
        }
        Flow::Continue
    }

    /// A food eaten often fills less, and a new one counts towards an extra heart.
    fn food_level_changed(&self, host: &mut dyn ServerHost, event: &mut FoodLevelChangedEvent<'_>) -> Flow {
        if event.to <= event.from {
            return Flow::Continue;
        }
        let (cfg, food) = {
            let Ok(mut state) = STATE.try_lock() else { return Flow::Continue };
            if !state.cfg.food_variety_enabled {
                return Flow::Continue;
            }
            let Some(food) = state.eating.remove(&event.player) else { return Flow::Continue };
            (state.cfg.clone(), food)
        };
        let holder = Holder::Player(event.player);
        let mut log = survival::FOOD.get(&mut *host, holder).unwrap_or_default();
        let meal = log.eat(&food, cfg.food_history as usize);
        let different = log.eaten.len();
        let _ = survival::FOOD.set(&mut *host, holder, log);
        let factor = survival::variety_factor(meal.repeats);
        event.to = survival::scaled_level(event.from, event.to, factor);
        let Some(player) = host.player(event.player) else { return Flow::Continue };
        if factor < 1.0 {
            let pct = Text::literal(format!("{}", (factor * 100.0).round() as i32));
            let _ = player.action_bar(host, Text::translate("cursedwalking.food.tired", vec![survival::food_name(&food), pct]));
        }
        if meal.new {
            let (every, most) = (cfg.food_hearts_every, cfg.food_max_bonus_hearts);
            let hearts = survival::bonus_hearts(different, every, most);
            if hearts > survival::bonus_hearts(different - 1, every, most) {
                survival::apply_hearts(host, &cfg, player);
                let _ = player.tell(host, Text::literal(format!(
                    "A varied diet makes you hardier: +1 heart ({hearts} from {different} different foods)."
                )));
            }
        }
        Flow::Continue
    }

    /// Drinking the antidote cures the infection (applied on the next tick, with a server host).
    fn living_entity_use_item_finish(&self, host: HostSide, event: &mut LivingEntityUseItemFinishEvent<'_>) {
        let HostSide::Server(host) = host else { return };
        let item = event.stack.item().id(&*host);
        if item != ANTIDOTE && item != MEDKIT {
            return;
        }
        // `entity` is a mob's id; for a player it is None and the acting player is the drinker.
        let player = match event.entity {
            Some(id) => player_by_entity(&*host, id),
            None => host.players().acting_player(),
        };
        if let Some(player) = player {
            let mut state = STATE.lock().unwrap();
            if item == ANTIDOTE {
                state.pending_cures.push(player.uuid());
            } else {
                state.pending_treatments.push(player.uuid());
            }
        }
    }

    // ------------------------------------------------------------ noise

    /// A player breaking a block is heard by zombies nearby.
    fn break_block(&self, host: &mut dyn ServerHost, event: &mut BreakBlockEvent<'_>) -> Flow {
        if event.cancelled {
            return Flow::Continue;
        }
        let Some(dim) = host.players().acting_player().and_then(|p| p.dimension(&*host)) else {
            return Flow::Continue;
        };
        let Ok(mut state) = STATE.try_lock() else { return Flow::Continue };
        if state.cfg.noise_enabled && state.cfg.noise_block_break > 0.0 {
            let at = event.pos.map(|c| c as f64 + 0.5);
            let radius = state.cfg.noise_block_break;
            state.noises.push((dim.to_string(), at, radius));
        }
        Flow::Continue
    }

    /// An explosion is heard from far away.
    fn explosion_detonate(&self, _host: &mut dyn ServerHost, event: &mut ExplosionDetonateEvent<'_>) {
        let Ok(mut state) = STATE.try_lock() else { return };
        if state.cfg.noise_enabled && state.cfg.noise_explosion > 0.0 {
            let radius = state.cfg.noise_explosion;
            state.noises.push((event.dimension.to_owned(), event.center, radius));
        }
    }

    // ------------------------------------------------------------ gunsmith table

    /// Using a gunsmith table opens its menu.
    fn right_click_block(&self, host: HostSide, event: &mut RightClickBlockEvent<'_>) -> Flow {
        let HostSide::Server(host) = host else { return Flow::Continue };
        let click = event.click;
        if click.hand != mod_api::Hand::Main {
            return Flow::Continue;
        }
        let Some(player) = host.player(click.player) else { return Flow::Continue };
        let Some(level) = player.entity().level(&*host) else { return Flow::Continue };
        let table = host.block_key(gunsmith::TABLE);
        if table.is_none() || level.block_state(&*host, click.pos).map(|s| s.block()) != table {
            return Flow::Continue;
        }
        if let Some(window) = gunsmith::open(host, player) {
            STATE.lock().unwrap().gunsmith.insert(click.player, window);
        }
        *event.cancellation_result = InteractionResult::Success;
        Flow::Cancel
    }

    /// Using a backpack in the main hand opens it.
    fn right_click_item(&self, host: HostSide, event: &mut RightClickItemEvent<'_>) -> Flow {
        let HostSide::Server(host) = host else { return Flow::Continue };
        let click = event.click;
        if click.hand != mod_api::Hand::Main || backpack::rows_of(&click.stack.item().id(&*host)).is_none() {
            return Flow::Continue;
        }
        let Some(player) = host.player(click.player) else { return Flow::Continue };
        if let Some(open) = backpack::open(host, player) {
            STATE.lock().unwrap().backpacks.insert(click.player, open);
        }
        *event.cancellation_result = InteractionResult::Success;
        Flow::Cancel
    }

    fn menu_clicked(&self, host: &mut dyn ServerHost, event: &mut MenuClickedEvent) {
        let (table, pack) = {
            let state = STATE.lock().unwrap();
            (state.gunsmith.get(&event.uuid) == Some(&event.window), state.backpacks.get(&event.uuid).copied())
        };
        let Some(player) = host.player(event.uuid) else { return };
        if table {
            gunsmith::click(host, player, event.window, event.slot);
        } else if let Some(open) = pack.filter(|o| o.window == event.window) {
            backpack::click(host, player, open, event.slot, event.button, event.mode);
        }
    }

    fn menu_closed(&self, _host: &mut dyn ServerHost, event: &mut MenuClosedEvent) {
        let mut state = STATE.lock().unwrap();
        if state.gunsmith.get(&event.uuid) == Some(&event.window) {
            state.gunsmith.remove(&event.uuid);
        }
        if state.backpacks.get(&event.uuid).is_some_and(|o| o.window == event.window) {
            state.backpacks.remove(&event.uuid);
        }
    }

    // ------------------------------------------------------------ loot

    /// Freshly filled chests can hold medical supplies.
    fn container_loot_filled(&self, _level: &dyn LevelHost, event: &mut ContainerLootFilledEvent<'_>) {
        if !event.context.table.contains(":chests/") {
            return;
        }
        let Ok(mut state) = STATE.try_lock() else { return };
        let (cfg, Some(keys)) = (state.cfg.clone(), state.loot_keys) else { return };
        if !cfg.loot_enabled {
            return;
        }
        let o = event.context.origin;
        let seed = rules::pos_hash([o[0] as i32, o[1] as i32, o[2] as i32], 0x100D) as i64;
        // The world has been picked over: thin out the game's own loot first.
        let rng = state.rng(seed ^ 0x5CA2CE);
        event.drops.retain_mut(|stack| {
            let left = rules::thinned(stack.count(), rng.chance(cfg.loot_vanilla_keep), cfg.loot_vanilla_share);
            left > 0 && stack.set_count(left).is_ok()
        });
        let mut rolls = vec![(keys[0], cfg.loot_bandage, 3), (keys[1], cfg.loot_medkit, 1), (keys[2], cfg.loot_antidote, 1)];
        if let (true, Some(keys)) = (cfg.guns_enabled, state.gun_keys.clone()) {
            let rng = state.rng(seed);
            if let Some(&(ammo, key)) = pick(&keys.ammo, rng) {
                rolls.push((key, cfg.loot_ammo, ammo.loot_count()));
            }
            // Advanced guns turn up a quarter as often as the basic ones.
            let weighted: Vec<ItemKey> = keys
                .guns
                .iter()
                .flat_map(|&(g, k)| std::iter::repeat_n(k, if g.spec().tier == Tier::Advanced { 1 } else { 4 }))
                .collect();
            if let Some(&key) = pick(&weighted, rng) {
                rolls.push((key, cfg.loot_gun, 1));
            }
            if let Some(&key) = pick(&keys.attachments, rng) {
                rolls.push((key, cfg.loot_attachment, 1));
            }
        }
        let rng = state.rng(seed);
        for (key, chance, most) in rolls {
            if rng.chance(chance) {
                let count = 1 + (rng.next_u64() % most as u64) as u32;
                if let Some(stack) = ItemStack::new(key, count) {
                    event.drops.push(stack);
                }
            }
        }
    }

    /// Military zombies carry ammo.
    fn loot_drops(&self, host: &mut dyn ServerHost, event: &mut LootDropsEvent<'_>) {
        let Some((id, kind)) = event.context.entity else { return };
        if !rules::is_zombie(kind) {
            return;
        }
        let Some(entity) = host.entity(id) else { return };
        if !has_tag(&*host, entity, Variant::Military.tag()) {
            return;
        }
        let Ok(mut state) = STATE.try_lock() else { return };
        let (chance, enabled, Some(keys)) = (state.cfg.military_ammo_drop, state.cfg.guns_enabled, state.gun_keys.clone()) else { return };
        let rng = state.rng(id as i64);
        if !enabled {
            return;
        }
        // Soldiers carry the common calibres, and now and then a part off their rifle.
        let common: Vec<ItemKey> = keys
            .ammo
            .iter()
            .filter(|(a, _)| matches!(a, Ammo::Nine | Ammo::Nato556 | Ammo::Soviet762 | Ammo::TwelveGauge))
            .map(|&(_, k)| k)
            .collect();
        if rng.chance(chance) {
            let count = 2 + (rng.next_u64() % 7) as u32;
            if let Some(stack) = pick(&common, rng).and_then(|&k| ItemStack::new(k, count)) {
                event.drops.push(stack);
            }
        }
        if rng.chance(chance * 0.1) {
            if let Some(stack) = pick(&keys.attachments, rng).and_then(|&k| ItemStack::new(k, 1)) {
                event.drops.push(stack);
            }
        }
    }

}

impl Mod {
    fn load_config(&self, _host: HostSide, mod_id: &str, text: &str) {
        if mod_id != MOD_ID {
            return;
        }
        let (cfg, bad) = Config::parse(text);
        if !bad.is_empty() {
            let line = format!("ignored config entries: {}", bad.join(", "));
            // This SDK build has no mod console log; stderr reaches the game log.
            eprintln!("[{MOD_ID}] {line}");
        }
        STATE.lock().unwrap().cfg = cfg;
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
    let variant = rules::roll_variant(&cfg, state.rng(day), day);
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
    add("minecraft:scale", "variant_size", variant.scale(), Mult);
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
    if variant == Variant::Juggernaut {
        equip(host, living, EquipmentSlot::Chest, "minecraft:netherite_chestplate");
    }
    if variant.is_special() {
        let name = match variant {
            Variant::Screamer => "Screamer",
            Variant::Bloater => "Bloater",
            _ => "Juggernaut",
        };
        let _ = entity.set_custom_name(host, Some(Text::literal(name)));
    }
    entity.add_tag(host, variant.tag());
    entity.add_tag(host, READY_TAG);
}

fn equip(host: &mut dyn ServerHost, living: LivingRef, slot: EquipmentSlot, item: &str) {
    let Ok(id) = Identifier::parse(item) else { return };
    let Some(key) = host.item_key(&id) else { return };
    let _ = living.set_equipment(host, slot, ItemStack::new(key, 1));
}

/// Vanilla zombies burn in daylight; these don't. The sun sets a zombie alight during its own
/// tick, and fire hurts on a later one, so putting the fire out after every level tick cancels
/// the burn. Fire at night, or out of the sky's sight, is somebody else's and is left alone.
fn shade_zombies(host: &mut dyn ServerHost, zombies: &[EntityRef], level: LevelRef, day_time: i64) {
    if zombies.is_empty() || rules::time_of_day(day_time) >= rules::NIGHT_START {
        return;
    }
    for &entity in zombies {
        if entity.fire_ticks(&*host).unwrap_or(0) <= 0 || entity.is_in_lava(&*host) == Some(true) {
            continue;
        }
        let under_sky = entity.position(&*host).is_some_and(|p| {
            level.can_see_sky(&*host, [p[0].floor() as i32, (p[1] + 1.0).floor() as i32, p[2].floor() as i32])
                == Some(true)
        });
        if under_sky {
            entity.clear_fire(host);
        }
    }
}

fn zombies_near_players(host: &dyn Host, level: LevelRef, radius: f64) -> Vec<EntityRef> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for player in level.online_players(host).unwrap_or_default() {
        let Some(p) = player.entity().position(host) else { continue };
        let min = [p[0] - radius, p[1] - radius, p[2] - radius];
        let max = [p[0] + radius, p[1] + radius, p[2] + radius];
        for e in level.entities_in(host, min, max).unwrap_or_default() {
            if e.kind(host).is_some_and(|k| rules::is_zombie(&k.id(host))) && seen.insert(e.id()) {
                out.push(e);
            }
        }
    }
    out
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
            if host.living(e).and_then(|l| l.alive(&*host)) != Some(true) {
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
        state.near_zombies.push(e);
        if let Some(mob) = host.mob(e) {
            mob.set_persistence_required(host);
            mob.set_target(host, Some(target));
        }
        spawned.push(e.id());
    }
    state.horde_mobs.entry(player.uuid()).or_default().extend(spawned);
}

/// The y above the highest motion-blocking block at (x, z), if its chunk is loaded.
fn surface_y(host: &dyn ServerHost, level: LevelRef, x: f64, z: f64) -> Option<f64> {
    let column = (x.floor() as i32, z.floor() as i32);
    let heights = host
        .surface_heights(&level_name(host, level), &[column], Heightmap::MotionBlockingNoLeaves)
        .ok()?;
    heights.first().copied().flatten().map(|h| h as f64)
}

// ---------------------------------------------------------------- infection

fn infection(host: &mut dyn ServerHost, state: &mut State) {
    let cfg = state.cfg.clone();

    for uuid in std::mem::take(&mut state.pending_cures) {
        if let Some(player) = host.player(uuid) {
            let holder = Holder::Player(player.uuid());
            if INFECTION.get(&mut *host, holder).unwrap_or(0) > 0 {
                let _ = INFECTION.set(&mut *host, holder, 0);
                state.told_stage.remove(&player.uuid());
                clear_infection_effects(host, player);
                let _ = player.tell(host, Text::literal("The fever breaks. You're cured."));
            }
        }
    }

    for uuid in std::mem::take(&mut state.pending_treatments) {
        if let Some(player) = host.player(uuid) {
            let holder = Holder::Player(uuid);
            let ticks = INFECTION.get(&mut *host, holder).unwrap_or(0);
            if ticks > 0 {
                let _ = INFECTION.set(&mut *host, holder, rules::treated(&cfg, ticks));
                // The worse stage's effects go; this stage's come back on the next pass.
                clear_infection_effects(host, player);
                let _ = player.tell(host, Text::literal("The medkit eases the infection, for now."));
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
    let dim = level_name(&*host, level);
    let dim = dim.as_str();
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

/// A level's dimension id. `LevelRef::dimension_id` knows only the game's own dimensions, and
/// panics on a mod's, such as the Void; the host knows them all.
pub(crate) fn level_name(host: &dyn Host, level: LevelRef) -> String {
    level.dimension().id(host).unwrap_or_default()
}

fn has_tag(host: &dyn Host, entity: EntityRef, tag: &str) -> bool {
    entity.tags(host).is_some_and(|t| t.iter().any(|t| t == tag))
}

// ---------------------------------------------------------------- noise

/// At night a player standing in the light, or carrying one, can be seen from afar: idle
/// zombies within `noise_light` walk over to look, as they do to a noise.
fn lights(host: &mut dyn ServerHost, state: &mut State, level: LevelRef, day_time: i64) {
    let radius = state.cfg.noise_light;
    if !state.cfg.noise_enabled || radius <= 0.0 || !rules::is_night(day_time) {
        return;
    }
    let dim = level_name(&*host, level);
    for player in host.players().server_players() {
        let entity = player.entity();
        if entity.level(&*host).map(|l| level_name(&*host, l)).as_deref() != Some(dim.as_str()) {
            continue;
        }
        let Some(at) = entity.position(&*host) else { continue };
        let Some(living) = host.living(entity) else { continue };
        let carried = [Hand::Main, Hand::Off]
            .into_iter()
            .filter_map(|h| living.hand_item(&*host, h))
            .any(|s| rules::is_light_item(&s.item().id(&*host)));
        let eye = [at[0].floor() as i32, (at[1] + 1.0).floor() as i32, at[2].floor() as i32];
        let lit = level.brightness(&*host, LightLayer::Block, eye).unwrap_or(0) >= state.cfg.light_level as i32;
        let hidden = player.is_spectator(&*host).unwrap_or(false) || entity.is_invisible(&*host).unwrap_or(false);
        if (carried || lit) && !hidden {
            state.noises.push((dim.clone(), at, radius));
        }
    }
}

/// Zombies that hear a noise and have nothing better to do walk over to look.
fn hear_noises(host: &mut dyn ServerHost, state: &mut State, level: LevelRef) {
    let dim = level_name(&*host, level);
    let dim = dim.as_str();
    let (here, later): (Vec<_>, Vec<_>) = std::mem::take(&mut state.noises).into_iter().partition(|(d, _, _)| d == dim);
    state.noises = later;
    for (_, at, radius) in here {
        let min = [at[0] - radius, at[1] - radius / 2.0, at[2] - radius];
        let max = [at[0] + radius, at[1] + radius / 2.0, at[2] + radius];
        for e in level.entities_in(&*host, min, max).unwrap_or_default() {
            if !e.kind(&*host).is_some_and(|k| rules::is_zombie(&k.id(&*host))) {
                continue;
            }
            let Some(mob) = host.mob(e) else { continue };
            let close = e.position(&*host).is_some_and(|p| {
                let (dx, dz) = (p[0] - at[0], p[2] - at[2]);
                dx * dx + dz * dz <= radius * radius
            });
            if close && mob.target(&*host).is_none() {
                mob.move_to(host, at, 1.0);
            }
        }
    }
}

// ---------------------------------------------------------------- special zombies

/// A screamer that has a player in its sights screams, and every idle zombie in earshot
/// joins the hunt.
fn screamers(host: &mut dyn ServerHost, state: &mut State, game_time: i64) {
    let radius = state.cfg.screamer_radius;
    let cooldown = state.cfg.screamer_cooldown_ticks as i64;
    state.screamed.retain(|_, t| game_time - *t < cooldown);
    let tag = Variant::Screamer.tag();
    let screamers: Vec<EntityRef> = state.near_zombies.iter().copied().filter(|&e| has_tag(&*host, e, tag)).collect();
    for screamer in screamers {
        if state.screamed.contains_key(&screamer.id()) {
            continue;
        }
        let Some(target) = host.mob(screamer).and_then(|m| m.target(&*host)) else { continue };
        let target_entity: EntityRef = target.into();
        if !target_entity.kind(&*host).is_some_and(|k| k.id(&*host) == "minecraft:player") {
            continue;
        }
        let (Some(at), Some(level)) = (screamer.position(&*host), screamer.level(&*host)) else { continue };
        state.screamed.insert(screamer.id(), game_time);
        screamer.play_sound(host, "minecraft:entity.ghast.scream", 3.0, 0.6);
        let min = [at[0] - radius, at[1] - radius / 2.0, at[2] - radius];
        let max = [at[0] + radius, at[1] + radius / 2.0, at[2] + radius];
        for e in level.entities_in(&*host, min, max).unwrap_or_default() {
            if e.id() == screamer.id() || !e.kind(&*host).is_some_and(|k| rules::is_zombie(&k.id(&*host))) {
                continue;
            }
            if let Some(mob) = host.mob(e) {
                if mob.target(&*host).is_none() {
                    mob.set_target(host, Some(target));
                }
            }
        }
    }
}

/// A bloater's burst: it hurts what is near, breaks blocks only if the config says so, and
/// is heard like any other explosion.
fn burst(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3], power: f32, breaks_blocks: bool) {
    if power <= 0.0 {
        return;
    }
    let interaction = if breaks_blocks { ExplosionInteraction::Mob } else { ExplosionInteraction::None };
    let _ = level.explode(host, None, at, power, false, interaction, ExplosionSettings::default());
}

// ---------------------------------------------------------------- guns

/// Behaviour attached to each gun item.
struct GunPart(Gun);

#[mod_api::horizon_part]
impl ItemPart for GunPart {
    /// A gun is not swung.
    fn on_entity_swing(&self, _host: HostSide, _event: &mut OnEntitySwingEvent<'_>) -> Flow {
        Flow::Cancel
    }

    /// Right click is held to aim, as long as the player likes.
    fn use_duration(&self, _host: &dyn Host, event: &mut UseDurationEvent<'_>) {
        event.duration = 72000;
    }

    /// Firing and reloading rewrite the stack: that is no reason to lower and raise the gun.
    fn should_cause_reequip_animation(&self, _host: &dyn ClientHost, event: &mut ShouldCauseReequipAnimationEvent<'_>) {
        if !event.slot_changed && event.old.is_some_and(|old| old.same_item(event.stack)) {
            event.reequip = false;
        }
    }

    fn item_bar(&self, _host: &dyn ClientHost, event: &mut ItemBarEvent<'_>) {
        *event.bar = Some(gunclient::bar(self.0, &gunplay::gun_data(event.stack)));
    }

    fn tooltip(&self, _host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        let spec = self.0.spec();
        let data = gunplay::gun_data(event.stack);
        let stats = data.stats(self.0);
        let mode = match spec.mode {
            guns::FireMode::Auto => "Automatic",
            guns::FireMode::Semi => "Semi-automatic",
            guns::FireMode::Manual => "Manual action",
        };
        let lines = [
            (format!("{} / {} rounds", data.loaded, stats.magazine), 0xFFFFFF),
            (format!("{mode}, {} damage{}", stats.damage, if spec.pellets > 1 { format!(" x{}", spec.pellets) } else { String::new() }), 0xAAAAAA),
            (format!("Takes {}", spec.ammo.name()), 0xAAAAAA),
        ];
        for (line, colour) in lines {
            event.lines.push((Text::literal(line), colour | 0xFF000000));
        }
        for name in gunplay::fitted_names(&data) {
            event.lines.push((Text::literal(format!("+ {name}")), 0xFF55FFFF));
        }
        if spec.tier == Tier::Advanced {
            event.lines.push((Text::literal("Advanced"), 0xFFAA55FF));
        }
    }
}

fn pick<'a, T>(items: &'a [T], rng: &mut Rng) -> Option<&'a T> {
    if items.is_empty() { None } else { items.get((rng.next_u64() % items.len() as u64) as usize) }
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn player_by_entity(host: &dyn ServerHost, entity: i32) -> Option<PlayerRef> {
    host.players()
        .server_players()
        .into_iter()
        .find(|p| p.entity().id() as i32 == entity)
}
