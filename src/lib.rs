//! Create Big Cannons for Horizon (MIT code/data, CC BY-NC-SA art from Modrinth jar).
//! Standalone Horizon native mod connecting to `physblock::api`.

mod cannon;

use cannon::{FX, Fx, ShellKind};
use mod_api::{
    BlockPart, BlockState, BlockUpdateFlags, Direction, Hooks, HostSide, Identifier,
    InteractionResult, ItemStack, LevelHost, LevelTickPreEvent, LivingRef, Registrar,
    RegistrationContext, ServerHost, SoundSource, StateForPlacementEvent, Text, UseItemOnEvent,
    UseWithoutItemEvent,
};
use physblock::api as pb;
use physblock::api::kinetics::{Cog, KineticBlock};

const BIG_BREECHES: &[&str] = &[
    "cast_iron_sliding_breech",
    "cast_iron_quickfiring_breech",
    "cast_iron_cannon_end",
    "bronze_sliding_breech",
    "bronze_quickfiring_breech",
    "bronze_cannon_end",
    "steel_sliding_breech",
    "steel_quickfiring_breech",
    "steel_screw_breech",
    "nethersteel_screw_breech",
    "wrought_iron_cannon_end",
    "wrought_iron_drop_mortar_end",
    "log_cannon_end",
];

const AUTOCANNON_BREECHES: &[&str] = &[
    "cast_iron_autocannon_breech",
    "bronze_autocannon_breech",
    "steel_autocannon_breech",
];

const DIRECTIONAL_CANNON_PARTS: &[&str] = &[
    "cast_iron_cannon_barrel", "cast_iron_cannon_chamber",
    "bronze_cannon_barrel", "bronze_cannon_chamber",
    "steel_cannon_barrel", "steel_cannon_chamber", "thick_steel_cannon_chamber",
    "built_up_steel_cannon_barrel", "built_up_steel_cannon_chamber",
    "nethersteel_cannon_barrel", "nethersteel_cannon_chamber", "thick_nethersteel_cannon_chamber",
    "built_up_nethersteel_cannon_barrel", "built_up_nethersteel_cannon_chamber",
    "wrought_iron_cannon_chamber", "log_cannon_chamber",
    "cast_iron_autocannon_barrel", "cast_iron_autocannon_recoil_spring",
    "bronze_autocannon_barrel", "bronze_autocannon_recoil_spring",
    "steel_autocannon_barrel", "steel_autocannon_recoil_spring",
    "powder_charge", "big_cartridge", "solid_shot", "ap_shot", "he_shell", "ap_shell",
    "shrapnel_shell", "smoke_shell", "fluid_shell", "mortar_stone", "bag_of_grapeshot", "drop_mortar_shell",
    "ram_head", "worm_head", "cannon_drill_bit", "cannon_builder_head",
    "autocannon_ammo_container", "creative_autocannon_ammo_container",
];

const UNBORED_TO_BORED: &[(&str, &str)] = &[
    ("unbored_cast_iron_cannon_barrel", "cast_iron_cannon_barrel"),
    ("unbored_cast_iron_cannon_chamber", "cast_iron_cannon_chamber"),
    ("unbored_cast_iron_sliding_breech", "cast_iron_sliding_breech"),
    ("unbored_cast_iron_autocannon_barrel", "cast_iron_autocannon_barrel"),
    ("unbored_cast_iron_autocannon_breech", "cast_iron_autocannon_breech"),
    ("unbored_cast_iron_autocannon_recoil_spring", "cast_iron_autocannon_recoil_spring"),
    ("unbored_bronze_cannon_barrel", "bronze_cannon_barrel"),
    ("unbored_bronze_cannon_chamber", "bronze_cannon_chamber"),
    ("unbored_bronze_sliding_breech", "bronze_sliding_breech"),
    ("unbored_bronze_autocannon_barrel", "bronze_autocannon_barrel"),
    ("unbored_bronze_autocannon_breech", "bronze_autocannon_breech"),
    ("unbored_bronze_autocannon_recoil_spring", "bronze_autocannon_recoil_spring"),
    ("unbored_steel_cannon_barrel", "steel_cannon_barrel"),
    ("unbored_steel_cannon_chamber", "steel_cannon_chamber"),
    ("unbored_steel_sliding_breech", "steel_sliding_breech"),
    ("unbored_steel_screw_breech", "steel_screw_breech"),
    ("unbored_steel_autocannon_barrel", "steel_autocannon_barrel"),
    ("unbored_steel_autocannon_breech", "steel_autocannon_breech"),
    ("unbored_steel_autocannon_recoil_spring", "steel_autocannon_recoil_spring"),
    ("unbored_nethersteel_screw_breech", "nethersteel_screw_breech"),
];

fn dir_name(d: Direction) -> &'static str {
    match d {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

fn horiz_from_yaw(yaw: f32) -> &'static str {
    let y = yaw.rem_euclid(360.0);
    if !(45.0..315.0).contains(&y) { "south" }
    else if y < 135.0 { "west" }
    else if y < 225.0 { "north" }
    else { "east" }
}

fn place_facing(level: &dyn LevelHost, e: &StateForPlacementEvent<'_>, horizontal_only: bool) -> Option<Option<BlockState>> {
    let base = level.state_string(e.state)?;
    let st = pb::State::new(&base);
    if st.get("facing").is_some() {
        let f = if horizontal_only {
            horiz_from_yaw(e.context.yaw)
        } else {
            dir_name(e.context.face)
        };
        return level.block_state_id(&st.with("facing", f)).map(Some);
    }
    if st.get("axis").is_some() {
        let ax = match e.context.face {
            Direction::East | Direction::West => "x",
            Direction::Up | Direction::Down => "y",
            _ => "z",
        };
        return level.block_state_id(&st.with("axis", ax)).map(Some);
    }
    None
}

fn consume_one(host: &mut dyn ServerHost, player: mod_api::PlayerRef, hand: mod_api::Hand, held: &ItemStack) {
    if player.is_creative(&*host).unwrap_or(false) {
        return;
    }
    let living = LivingRef::new(player.entity());
    let _ = living.set_hand_item(host, hand, held.clone().shrink(1));
}

struct CannonPart {
    horizontal_only: bool,
}

#[mod_api::horizon_part]
impl BlockPart for CannonPart {
    fn state_for_placement(&self, level: &dyn LevelHost, e: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        place_facing(level, e, self.horizontal_only)
    }
}

struct UnboredPart(&'static str);

#[mod_api::horizon_part]
impl BlockPart for UnboredPart {
    fn state_for_placement(&self, level: &dyn LevelHost, e: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        place_facing(level, e, false)
    }

    fn use_item_on(&self, host: &mut dyn ServerHost, e: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let held = e.click.stack?.item().id(&*host).to_string();
        if !matches!(held.as_str(), "createbigcannons:cannon_crafting_wand" | "createbigcannons:cannon_welder") {
            return None;
        }
        let player = host.player(e.click.player)?;
        if player.may_build(&*host) != Some(true) {
            return Some(InteractionResult::Fail);
        }
        let level = player.entity().level(&*host)?;
        let cur = host.block_state_string(e.state)?;
        let facing = pb::State::new(&cur).get("facing").unwrap_or("north");
        let target = format!("createbigcannons:{}[facing={facing}]", self.0);
        let id = host.block_state_id(&target).or_else(|| host.block_state_id(&format!("createbigcannons:{}", self.0)))?;
        let _ = level.set_block(host, e.click.pos, id, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
        let at = [e.click.pos[0] as f64 + 0.5, e.click.pos[1] as f64 + 0.5, e.click.pos[2] as f64 + 0.5];
        pb::play_sound(host, level, "minecraft:block.anvil.use", at, SoundSource::Blocks, 0.8, 1.2);
        let _ = player.action_bar(host, Text::literal(format!("Bored {}", self.0.replace('_', " "))));
        Some(InteractionResult::Success)
    }
}

struct BigBreech;

#[mod_api::horizon_part]
impl BlockPart for BigBreech {
    fn state_for_placement(&self, level: &dyn LevelHost, e: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        place_facing(level, e, false)
    }

    fn use_item_on(&self, host: &mut dyn ServerHost, e: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let c = e.click;
        let held = c.stack?.clone();
        let held_id = held.item().id(&*host).to_string();
        let player = host.player(c.player)?;
        let level = player.entity().level(&*host)?;
        let dim = level.dimension().id(&*host)?.as_str().to_owned();
        let state = host.block_state_string(e.state)?;
        let facing = pb::State::new(&state).get("facing").unwrap_or("north").to_owned();
        let at = [c.pos[0] as f64 + 0.5, c.pos[1] as f64 + 0.5, c.pos[2] as f64 + 0.5];

        // 1. Load a shell
        if let Some(shell) = ShellKind::from_item(&held_id).filter(|s| !s.is_autocannon()) {
            let ok = cannon::with_load(&dim, c.pos, |load| {
                if load.shell.is_some() {
                    false
                } else {
                    load.shell = Some(shell);
                    load.rammed = false;
                    true
                }
            });
            if ok {
                consume_one(host, player, c.hand, &held);
                pb::play_sound(host, level, "minecraft:block.iron_trapdoor.close", at, SoundSource::Blocks, 0.8, 0.8);
                let _ = player.action_bar(host, Text::literal(format!("Loaded {} into breech", shell.label())));
                return Some(InteractionResult::Success);
            }
            let _ = player.action_bar(host, Text::literal("Breech already holds a shell"));
            return Some(InteractionResult::Success);
        }

        // 2. Load powder charges or big cartridge
        if matches!(held_id.as_str(), "createbigcannons:powder_charge" | "createbigcannons:big_cartridge") {
            let add = if held_id.ends_with("big_cartridge") { 2 } else { 1 };
            let next_count = cannon::with_load(&dim, c.pos, |load| {
                if load.charges >= 8 {
                    None
                } else {
                    load.charges = (load.charges + add).min(8);
                    Some(load.charges)
                }
            });
            if let Some(n) = next_count {
                consume_one(host, player, c.hand, &held);
                pb::play_sound(host, level, "minecraft:block.wool.place", at, SoundSource::Blocks, 0.8, 0.9);
                let _ = player.action_bar(host, Text::literal(format!("Loaded powder charge ({n}/8)")));
            } else {
                let _ = player.action_bar(host, Text::literal("Max powder charges (8) loaded"));
            }
            return Some(InteractionResult::Success);
        }

        // 3. Ram rod rams loaded shell & charges
        if held_id == "createbigcannons:ram_rod" {
            cannon::with_load(&dim, c.pos, |load| load.rammed = true);
            pb::play_sound(host, level, "minecraft:block.piston.extend", at, SoundSource::Blocks, 0.7, 1.1);
            let _ = player.action_bar(host, Text::literal("Rammed cannon breech — ready to fire!"));
            return Some(InteractionResult::Success);
        }

        // 4. Worm unloads breech
        if held_id == "createbigcannons:worm" {
            if let Some(old) = cannon::clear_load(&dim, c.pos) {
                if let Some(sh) = old.shell
                    && let Ok(ident) = Identifier::parse(sh.item_id())
                    && let Some(key) = host.item_key(&ident)
                    && let Some(st) = ItemStack::new(key, 1)
                {
                    let _ = level.pop_resource(host, [c.pos[0], c.pos[1] + 1, c.pos[2]], st);
                }
                if old.charges > 0
                    && let Ok(ident) = Identifier::parse("createbigcannons:powder_charge")
                    && let Some(key) = host.item_key(&ident)
                    && let Some(st) = ItemStack::new(key, old.charges)
                {
                    let _ = level.pop_resource(host, [c.pos[0], c.pos[1] + 1, c.pos[2]], st);
                }
                pb::play_sound(host, level, "minecraft:block.iron_trapdoor.open", at, SoundSource::Blocks, 0.8, 0.9);
                let _ = player.action_bar(host, Text::literal("Unloaded cannon breech"));
            }
            return Some(InteractionResult::Success);
        }

        // 5. Flint & steel / torch fires the cannon!
        if matches!(held_id.as_str(), "minecraft:flint_and_steel" | "minecraft:torch" | "minecraft:redstone_torch") {
            let loaded = cannon::clear_load(&dim, c.pos);
            let Some(load) = loaded.filter(|l| l.shell.is_some()) else {
                let _ = player.action_bar(host, Text::literal("Load a shell and powder charge first!"));
                return Some(InteractionResult::Success);
            };
            let shell = load.shell.unwrap();
            let charges = load.charges.max(1);
            cannon::fire(host, &dim, level, c.pos, &facing, shell, charges);
            let _ = player.action_bar(host, Text::literal(format!("Fired {} ({charges} charge(s))!", shell.label())));
            return Some(InteractionResult::Success);
        }

        None
    }

    fn use_without_item(&self, host: &mut dyn ServerHost, e: &mut UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        let player = host.player(e.click.player)?;
        let level = player.entity().level(&*host)?;
        let dim = level.dimension().id(&*host)?.as_str().to_owned();
        let state = host.block_state_string(e.state)?;
        let facing = pb::State::new(&state).get("facing").unwrap_or("north").to_owned();

        // Sneak + empty hand fires if loaded; otherwise displays status
        if player.entity().is_shift_key_down(&*host) == Some(true) {
            if let Some(load) = cannon::clear_load(&dim, e.click.pos).filter(|l| l.shell.is_some()) {
                let shell = load.shell.unwrap();
                let charges = load.charges.max(1);
                cannon::fire(host, &dim, level, e.click.pos, &facing, shell, charges);
                let _ = player.action_bar(host, Text::literal(format!("Fired {}!", shell.label())));
                return Some(InteractionResult::Success);
            }
        }
        let msg = cannon::with_load(&dim, e.click.pos, |l| match l.shell {
            Some(s) => format!("Breech: {} + {} charge(s) (sneak-click or flint & steel to fire)", s.label(), l.charges),
            None => format!("Breech empty ({} charge(s)) — right-click with shell & powder charge", l.charges),
        });
        let _ = player.action_bar(host, Text::literal(msg));
        Some(InteractionResult::Success)
    }
}

struct AutocannonBreech;

#[mod_api::horizon_part]
impl BlockPart for AutocannonBreech {
    fn state_for_placement(&self, level: &dyn LevelHost, e: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        place_facing(level, e, false)
    }

    fn use_item_on(&self, host: &mut dyn ServerHost, e: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let c = e.click;
        let held = c.stack?.clone();
        let held_id = held.item().id(&*host).to_string();
        let player = host.player(c.player)?;
        let level = player.entity().level(&*host)?;
        let dim = level.dimension().id(&*host)?.as_str().to_owned();
        let at = [c.pos[0] as f64 + 0.5, c.pos[1] as f64 + 0.5, c.pos[2] as f64 + 0.5];

        if let Some(round) = ShellKind::from_item(&held_id).filter(|s| s.is_autocannon()) {
            let count = cannon::with_load(&dim, c.pos, |l| {
                if l.ammo.len() < 32 {
                    l.ammo.push(round);
                }
                l.ammo.len()
            });
            consume_one(host, player, c.hand, &held);
            pb::play_sound(host, level, "minecraft:block.iron_trapdoor.close", at, SoundSource::Blocks, 0.6, 1.4);
            let _ = player.action_bar(host, Text::literal(format!("Autocannon ammo: {count}/32 ({})", round.label())));
            return Some(InteractionResult::Success);
        }
        None
    }

    fn use_without_item(&self, host: &mut dyn ServerHost, e: &mut UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        let player = host.player(e.click.player)?;
        let level = player.entity().level(&*host)?;
        let dim = level.dimension().id(&*host)?.as_str().to_owned();
        let state = host.block_state_string(e.state)?;
        let facing = pb::State::new(&state).get("facing").unwrap_or("north").to_owned();
        let next_round = cannon::with_load(&dim, e.click.pos, |l| l.ammo.pop());
        if let Some(round) = next_round {
            cannon::fire(host, &dim, level, e.click.pos, &facing, round, 1);
            Some(InteractionResult::Success)
        } else {
            let _ = player.action_bar(host, Text::literal("Autocannon empty — load AP or Flak rounds"));
            Some(InteractionResult::Success)
        }
    }
}

#[derive(Default)]
struct CreateBigCannons;

#[mod_api::horizon_mod]
impl Hooks for CreateBigCannons {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        let _ = FX.set(Fx {
            smoke: r.particle_key("minecraft:large_smoke"),
            explosion: r.particle_key("minecraft:explosion"),
            flame: r.particle_key("minecraft:flame"),
            cloud: r.particle_key("minecraft:campfire_cosy_smoke"),
            splash: r.particle_key("minecraft:splash"),
        });

        // 1. Kinetic machines & mounts via physblock::api::kinetics
        for (id, impact, cog) in [
            ("createbigcannons:cannon_mount", 8.0, Cog::None),
            ("createbigcannons:fixed_cannon_mount", 4.0, Cog::None),
            ("createbigcannons:yaw_controller", 8.0, Cog::Large),
            ("createbigcannons:cannon_loader", 4.0, Cog::None),
            ("createbigcannons:cannon_drill", 8.0, Cog::None),
            ("createbigcannons:cannon_builder", 4.0, Cog::None),
        ] {
            let mut kb = KineticBlock::new(id).stress_impact(impact);
            if cog != Cog::None {
                kb = kb.cog(cog);
            }
            kb.register(r);
            pb::wrench::allow(id);
        }

        // 2. Big Cannon Breeches (load shells/charges, ram, unload, fire!)
        for name in BIG_BREECHES {
            let id = format!("createbigcannons:{name}");
            let key = r.block_key(&id);
            r.block_part(key, BigBreech);
            pb::wrench::allow(&id);
        }

        // 3. Autocannon Breeches
        for name in AUTOCANNON_BREECHES {
            let id = format!("createbigcannons:{name}");
            let key = r.block_key(&id);
            r.block_part(key, AutocannonBreech);
            pb::wrench::allow(&id);
        }

        // 4. Barrels, chambers, shells, ammo containers
        for name in DIRECTIONAL_CANNON_PARTS {
            let id = format!("createbigcannons:{name}");
            let key = r.block_key(&id);
            r.block_part(key, CannonPart { horizontal_only: false });
            pb::wrench::allow(&id);
        }

        // 5. Horizontal blocks (carriage, traffic cone)
        for name in ["cannon_carriage", "traffic_cone"] {
            let id = format!("createbigcannons:{name}");
            let key = r.block_key(&id);
            r.block_part(key, CannonPart { horizontal_only: true });
            pb::wrench::allow(&id);
        }

        // 6. Unbored parts -> borable with cannon_crafting_wand / cannon_welder
        for &(unbored, bored) in UNBORED_TO_BORED {
            let id = format!("createbigcannons:{unbored}");
            let key = r.block_key(&id);
            r.block_part(key, UnboredPart(bored));
            pb::wrench::allow(&id);
        }
    }

    fn level_tick_pre(&self, host: HostSide, _event: &mut LevelTickPreEvent) {
        let HostSide::Server(host) = host else { return };
        let dim = host.dimension().to_owned();
        cannon::tick_level(host, &dim);
    }
}
