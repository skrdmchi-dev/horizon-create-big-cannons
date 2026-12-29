//! Create Big Cannons for Horizon (MIT code/data, CC BY-NC-SA art from Modrinth jar).
//! Standalone Horizon native mod connecting to `physblock::api`.

mod cannon;

use cannon::{FX, Fx, ShellKind};
use mod_api::{
    BlockEntityPart, BlockPart, BlockState, BlockUpdateFlags, ClientHost, Direction, Hand, Hooks,
    HostSide, Identifier, InteractionResult, ItemStack, LevelHost, LevelTickPreEvent, LivingRef,
    ParticleOptions, Registrar, RegistrationContext, ServerHost, SoundSource,
    StateForPlacementEvent, SubmitCustomGeometryEvent, Text, UseItemOnEvent, UseWithoutItemEvent,
};
use physblock::api as pb;
use physblock::api::kinetics::{Cog, KineticBlock};

const CAST_MOULDS: &[&str] = &[
    "very_small_cast_mould",
    "small_cast_mould",
    "medium_cast_mould",
    "large_cast_mould",
    "very_large_cast_mould",
    "cannon_end_cast_mould",
    "sliding_breech_cast_mould",
    "screw_breech_cast_mould",
    "autocannon_breech_cast_mould",
    "autocannon_recoil_spring_cast_mould",
    "autocannon_barrel_cast_mould",
    "casting_sand",
];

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

fn consume_one(host: &mut dyn ServerHost, player: mod_api::PlayerRef, hand: Hand, held: &ItemStack) {
    if player.is_creative(&*host).unwrap_or(false) {
        return;
    }
    let living = LivingRef::new(player.entity());
    let _ = living.set_hand_item(host, hand, held.clone().shrink(1));
}

fn fire_breech_for_player(
    host: &mut dyn ServerHost,
    player: mod_api::PlayerRef,
    level: mod_api::LevelRef,
    dim: &str,
    breech_pos: [i32; 3],
    facing: &str,
) -> bool {
    let Some(load) = cannon::clear_load(dim, breech_pos).filter(|l| l.shell.is_some()) else {
        return false;
    };
    let shell = load.shell.unwrap();
    let charges = load.charges.max(1);
    let aim = cannon::fire(host, dim, level, breech_pos, facing, shell, charges);
    let msg = match aim {
        Some((pitch_deg, yaw_deg)) => format!(
            "Fired {} ({charges} charge(s), pitch {:+.0}°, yaw {:+.0}°)!",
            shell.label(),
            pitch_deg,
            yaw_deg
        ),
        None => format!("Fired {} ({charges} charge(s))!", shell.label()),
    };
    let _ = player.action_bar(host, Text::literal(msg));
    true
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
        if e.click.hand != Hand::Main {
            return None;
        }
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
        if c.hand != Hand::Main {
            return None;
        }
        let held = c.stack?.clone();
        let held_id = held.item().id(&*host).to_string();
        let player = host.player(c.player)?;
        let level = player.entity().level(&*host)?;
        let dim = level.dimension().id(&*host)?.as_str().to_owned();
        let state = host.block_state_string(e.state)?;
        let facing = pb::State::new(&state).get("facing").unwrap_or("north").to_owned();
        let at = pb::bodies::seen_center(c.pos);

        // 0. Quickfiring Mechanism upgrades a Sliding Breech -> Quickfiring Breech (matches real CBC!)
        if held_id == "createbigcannons:quickfiring_mechanism" {
            let st = pb::State::new(&state);
            let qf_id = match st.id() {
                "createbigcannons:cast_iron_sliding_breech" => Some("createbigcannons:cast_iron_quickfiring_breech"),
                "createbigcannons:bronze_sliding_breech" => Some("createbigcannons:bronze_quickfiring_breech"),
                "createbigcannons:steel_sliding_breech" => Some("createbigcannons:steel_quickfiring_breech"),
                _ => None,
            };
            if let Some(target_id) = qf_id {
                let target_state = format!("{target_id}[facing={facing}]");
                if let Some(bs_id) = host.block_state_id(&target_state).or_else(|| host.block_state_id(target_id)) {
                    let _ = level.set_block(host, c.pos, bs_id, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
                    consume_one(host, player, c.hand, &held);
                    pb::play_sound(host, level, "minecraft:block.anvil.use", at, SoundSource::Blocks, 0.7, 1.3);
                    let _ = player.action_bar(host, Text::literal("Installed Quickfiring Breech mechanism!"));
                    return Some(InteractionResult::Success);
                }
            }
        }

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

        // 3. Ram rod scans up to 4 blocks behind the breech for placed shells/charges, slurps them in, and rams!
        if held_id == "createbigcannons:ram_rod" {
            let d = cannon::dir_vec(&facing);
            let air = host.block_state_id("minecraft:air");
            let mut slurped_shell: Option<ShellKind> = None;
            let mut slurped_charges = 0u32;
            for step in 1..=4 {
                let bp = [c.pos[0] - d[0] * step, c.pos[1] - d[1] * step, c.pos[2] - d[2] * step];
                let Some(bs) = level.block_state(&*host, bp).and_then(|b| host.block_state_string(b)) else {
                    break;
                };
                let bid = pb::State::new(&bs).id();
                if matches!(bid, "createbigcannons:powder_charge" | "createbigcannons:big_cartridge") {
                    let add = if bid.ends_with("big_cartridge") { 2 } else { 1 };
                    let took = cannon::with_load(&dim, c.pos, |load| {
                        if load.charges >= 8 {
                            false
                        } else {
                            load.charges = (load.charges + add).min(8);
                            true
                        }
                    });
                    if took {
                        slurped_charges += add;
                        if let Some(a) = air {
                            let _ = level.set_block(host, bp, a, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
                        }
                    }
                } else if let Some(sh) = ShellKind::from_item(bid).filter(|s| !s.is_autocannon()) {
                    let took = cannon::with_load(&dim, c.pos, |load| {
                        if load.shell.is_some() {
                            false
                        } else {
                            load.shell = Some(sh);
                            true
                        }
                    });
                    if took {
                        slurped_shell = Some(sh);
                        if let Some(a) = air {
                            let _ = level.set_block(host, bp, a, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
                        }
                    }
                } else {
                    break;
                }
            }
            let (sh_lbl, ch) = cannon::with_load(&dim, c.pos, |load| {
                load.rammed = true;
                (load.shell.map(|s| s.label()), load.charges)
            });
            pb::play_sound(host, level, "minecraft:block.piston.extend", at, SoundSource::Blocks, 0.7, 1.1);
            let msg = if slurped_shell.is_some() || slurped_charges > 0 {
                format!(
                    "Rammed {} + {ch} charge(s) into breech — ready to fire!",
                    sh_lbl.unwrap_or("charges")
                )
            } else {
                format!(
                    "Rammed cannon breech ({} + {ch} charge(s)) — ready to fire!",
                    sh_lbl.unwrap_or("empty")
                )
            };
            let _ = player.action_bar(host, Text::literal(msg));
            return Some(InteractionResult::Success);
        }

        // 4. Worm unloads breech
        if held_id == "createbigcannons:worm" {
            if let Some(old) = cannon::clear_load(&dim, c.pos) {
                let drop_at = [at[0].floor() as i32, at[1].floor() as i32 + 1, at[2].floor() as i32];
                if let Some(sh) = old.shell
                    && let Ok(ident) = Identifier::parse(sh.item_id())
                    && let Some(key) = host.item_key(&ident)
                    && let Some(st) = ItemStack::new(key, 1)
                {
                    let _ = level.pop_resource(host, drop_at, st);
                }
                if old.charges > 0
                    && let Ok(ident) = Identifier::parse("createbigcannons:powder_charge")
                    && let Some(key) = host.item_key(&ident)
                    && let Some(st) = ItemStack::new(key, old.charges)
                {
                    let _ = level.pop_resource(host, drop_at, st);
                }
                pb::play_sound(host, level, "minecraft:block.iron_trapdoor.open", at, SoundSource::Blocks, 0.8, 0.9);
                let _ = player.action_bar(host, Text::literal("Unloaded cannon breech"));
            }
            return Some(InteractionResult::Success);
        }

        // 5. Flint & steel / torch fires the cannon!
        if matches!(held_id.as_str(), "minecraft:flint_and_steel" | "minecraft:torch" | "minecraft:redstone_torch") {
            if !fire_breech_for_player(host, player, level, &dim, c.pos, &facing) {
                let _ = player.action_bar(host, Text::literal("Load a shell and powder charge first!"));
            }
            return Some(InteractionResult::Success);
        }

        None
    }

    fn use_without_item(&self, host: &mut dyn ServerHost, e: &mut UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        if e.click.hand != Hand::Main {
            return None;
        }
        let player = host.player(e.click.player)?;
        let level = player.entity().level(&*host)?;
        let dim = level.dimension().id(&*host)?.as_str().to_owned();
        let state = host.block_state_string(e.state)?;
        let facing = pb::State::new(&state).get("facing").unwrap_or("north").to_owned();

        // Sneak + empty hand fires if loaded; otherwise displays status
        if player.entity().is_shift_key_down(&*host) == Some(true)
            && fire_breech_for_player(host, player, level, &dim, e.click.pos, &facing)
        {
            return Some(InteractionResult::Success);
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
        if c.hand != Hand::Main {
            return None;
        }
        let held = c.stack?.clone();
        let held_id = held.item().id(&*host).to_string();
        let player = host.player(c.player)?;
        let level = player.entity().level(&*host)?;
        let dim = level.dimension().id(&*host)?.as_str().to_owned();
        let at = pb::bodies::seen_center(c.pos);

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
        if e.click.hand != Hand::Main {
            return None;
        }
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

struct CannonMountBe;

#[mod_api::horizon_part]
impl BlockPart for CannonMountBe {
    fn state_for_placement(&self, level: &dyn LevelHost, e: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        place_facing(level, e, true)
    }

    fn use_item_on(&self, host: &mut dyn ServerHost, e: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let c = e.click;
        if c.hand != Hand::Main {
            return None;
        }
        let held = c.stack?.clone();
        let held_id = held.item().id(&*host).to_string();
        let player = host.player(c.player)?;
        let level = player.entity().level(&*host)?;
        let dim = level.dimension().id(&*host)?.as_str().to_owned();
        let at = [c.pos[0] as f64 + 0.5, c.pos[1] as f64 + 0.5, c.pos[2] as f64 + 0.5];

        // 1. Wrench / Crafting Wand aims pitch (auto-assembling any cannon above so it visibly rotates!)
        if matches!(held_id.as_str(), "create:wrench" | "createbigcannons:cannon_crafting_wand") {
            let needs_asm = cannon::with_mount(&dim, c.pos, |m| m.assembled_body.is_none());
            if needs_asm && cannon::has_cannon_above(&*host, level, c.pos) {
                cannon::queue_assemble_mount(&dim, level, c.pos);
            }
            let step = if player.entity().is_shift_key_down(&*host) == Some(true) { -10.0 } else { 10.0 };
            let (pitch_deg, yaw_deg) = cannon::with_mount(&dim, c.pos, |a| {
                a.pitch_deg = (a.pitch_deg + step).clamp(-30.0, 60.0);
                (a.pitch_deg, a.yaw_deg)
            });
            pb::play_sound(host, level, "minecraft:block.iron_trapdoor.close", at, SoundSource::Blocks, 0.6, 1.3);
            let _ = player.action_bar(host, Text::literal(format!("Cannon Mount: pitch {:+.0}°, yaw {:+.0}°", pitch_deg, yaw_deg)));
            return Some(InteractionResult::Success);
        }

        // 2. Flint & steel / torch fires the mounted cannon directly from the mount!
        if matches!(held_id.as_str(), "minecraft:flint_and_steel" | "minecraft:torch" | "minecraft:redstone_torch") {
            let ms = cannon::with_mount(&dim, c.pos, |m| m.clone());
            if ms.assembled_body.is_some() {
                if ms.is_autocannon {
                    if let Some(round) = cannon::with_load(&dim, ms.breech_pos, |l| l.ammo.pop()) {
                        cannon::fire(host, &dim, level, ms.breech_pos, &ms.base_facing, round, 1);
                        let _ = player.action_bar(host, Text::literal(format!("Fired {}!", round.label())));
                        return Some(InteractionResult::Success);
                    }
                } else if fire_breech_for_player(host, player, level, &dim, ms.breech_pos, &ms.base_facing) {
                    return Some(InteractionResult::Success);
                }
            }
            let _ = player.action_bar(host, Text::literal("Cannon mount not loaded — load shell & powder charge first!"));
            return Some(InteractionResult::Success);
        }

        // 3. Conveniently forward shell/powder/ammo loading onto an assembled mount's breech!
        let ms = cannon::with_mount(&dim, c.pos, |m| m.clone());
        if ms.assembled_body.is_some() {
            if let Some(shell) = ShellKind::from_item(&held_id) {
                if shell.is_autocannon() {
                    let count = cannon::with_load(&dim, ms.breech_pos, |l| {
                        if l.ammo.len() < 32 {
                            l.ammo.push(shell);
                        }
                        l.ammo.len()
                    });
                    consume_one(host, player, c.hand, &held);
                    pb::play_sound(host, level, "minecraft:block.iron_trapdoor.close", at, SoundSource::Blocks, 0.6, 1.4);
                    let _ = player.action_bar(host, Text::literal(format!("Loaded {} into mounted autocannon ({count}/32)", shell.label())));
                    return Some(InteractionResult::Success);
                } else {
                    let ok = cannon::with_load(&dim, ms.breech_pos, |load| {
                        if load.shell.is_some() {
                            false
                        } else {
                            load.shell = Some(shell);
                            load.rammed = true;
                            true
                        }
                    });
                    if ok {
                        consume_one(host, player, c.hand, &held);
                        pb::play_sound(host, level, "minecraft:block.iron_trapdoor.close", at, SoundSource::Blocks, 0.8, 0.8);
                        let _ = player.action_bar(host, Text::literal(format!("Loaded {} into mounted cannon", shell.label())));
                        return Some(InteractionResult::Success);
                    }
                    let _ = player.action_bar(host, Text::literal("Mounted cannon already holds a shell"));
                    return Some(InteractionResult::Success);
                }
            }
            if matches!(held_id.as_str(), "createbigcannons:powder_charge" | "createbigcannons:big_cartridge") {
                let add = if held_id.ends_with("big_cartridge") { 2 } else { 1 };
                let next_count = cannon::with_load(&dim, ms.breech_pos, |load| {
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
                    let _ = player.action_bar(host, Text::literal(format!("Loaded powder charge into mounted cannon ({n}/8)")));
                } else {
                    let _ = player.action_bar(host, Text::literal("Max powder charges (8) loaded"));
                }
                return Some(InteractionResult::Success);
            }
        }

        None
    }

    fn use_without_item(&self, host: &mut dyn ServerHost, e: &mut UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        if e.click.hand != Hand::Main {
            return None;
        }
        let player = host.player(e.click.player)?;
        let level = player.entity().level(&*host)?;
        let dim = level.dimension().id(&*host)?.as_str().to_owned();
        let ms = cannon::with_mount(&dim, e.click.pos, |m| m.clone());

        // 1. If not assembled yet and a cannon sits above, assemble it into a live rotating 3D body!
        if ms.assembled_body.is_none() && cannon::has_cannon_above(&*host, level, e.click.pos) {
            cannon::queue_assemble_mount(&dim, level, e.click.pos);
            let _ = player.action_bar(host, Text::literal("Assembled 3D Cannon! Wrench to aim, load shell + powder, then click or power to fire."));
            return Some(InteractionResult::Success);
        }

        // 2. If already assembled and loaded, right-clicking the mount fires!
        if ms.assembled_body.is_some() {
            if ms.is_autocannon {
                if let Some(round) = cannon::with_load(&dim, ms.breech_pos, |l| l.ammo.pop()) {
                    cannon::fire(host, &dim, level, ms.breech_pos, &ms.base_facing, round, 1);
                    let _ = player.action_bar(host, Text::literal(format!("Fired {} (pitch {:+.0}°, yaw {:+.0}°)!", round.label(), ms.pitch_deg, ms.yaw_deg)));
                    return Some(InteractionResult::Success);
                }
            } else if fire_breech_for_player(host, player, level, &dim, ms.breech_pos, &ms.base_facing) {
                return Some(InteractionResult::Success);
            }
        }

        let status = if ms.assembled_body.is_some() { "assembled" } else { "idle" };
        let _ = player.action_bar(
            host,
            Text::literal(format!(
                "Cannon Mount ({status}): pitch {:+.0}°, yaw {:+.0}° — load shell & powder or wrench to aim",
                ms.pitch_deg, ms.yaw_deg
            )),
        );
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for CannonMountBe {
    fn block_entity_tick(&self, host: &mut dyn ServerHost, e: &mut mod_api::BlockEntityTickEvent<'_>) {
        *e.reply = mod_api::BlockEntityTickReply::Unchanged;
        let dim = host.dimension().to_owned();
        let Some(level) = pb::level_of(&*host, &dim) else { return };

        let pitch_rpm = pb::kinetics::speed_in(&dim, e.pos) as f64;
        let below = [e.pos[0], e.pos[1] - 1, e.pos[2]];
        let yaw_rpm = if level
            .block_state(&*host, below)
            .and_then(|b| host.block_state_string(b))
            .is_some_and(|s| pb::State::new(&s).id() == "createbigcannons:yaw_controller")
        {
            pb::kinetics::speed_in(&dim, below) as f64
        } else {
            0.0
        };

        let mount_bs = level.block_state(&*host, e.pos).and_then(|b| host.block_state_string(b));
        let mount_facing = mount_bs
            .as_deref()
            .and_then(|s| pb::State::new(s).get("facing").map(str::to_owned))
            .unwrap_or_else(|| "north".to_owned());
        let fvec = cannon::dir_vec(&mount_facing);
        let front_pos = [e.pos[0] + fvec[0], e.pos[1] + fvec[1], e.pos[2] + fvec[2]];
        let back_pos = [e.pos[0] - fvec[0], e.pos[1] - fvec[1], e.pos[2] - fvec[2]];

        // Real CBC CannonMountBlock redstone ports:
        //   BACK (`facing.opposite()`) = ASSEMBLY_POWERED
        //   FRONT (`facing`)           = FIRE_POWERED
        // Plus convenient fallback if powered from another side (lever/block anywhere next to mount).
        let asm_powered = cannon::is_power_source_at(&*host, level, back_pos);
        let fire_powered = cannon::is_power_source_at(&*host, level, front_pos);
        let any_powered = level.best_neighbor_signal(&*host, e.pos).unwrap_or(0) > 0;

        let mut should_assemble = false;
        let mut fire_job: Option<([i32; 3], String, bool)> = None;
        let mut sync_props: Option<(bool, bool)> = None;

        cannon::with_mount(&dim, e.pos, |a| {
            if pitch_rpm.abs() > 0.01 || yaw_rpm.abs() > 0.01 {
                a.pitch_deg = (a.pitch_deg + pitch_rpm * 0.06).clamp(-30.0, 60.0);
                a.yaw_deg = (a.yaw_deg + yaw_rpm * 0.1).rem_euclid(360.0);
            }
            if a.fire_cooldown > 0 {
                a.fire_cooldown -= 1;
            }
            let asm_rising = asm_powered && !a.last_asm_powered;
            let fire_rising = fire_powered && !a.last_fire_powered;
            let any_rising = any_powered && !a.last_any_powered;
            if asm_powered != a.last_asm_powered || fire_powered != a.last_fire_powered {
                sync_props = Some((asm_powered, fire_powered));
            }
            a.last_asm_powered = asm_powered;
            a.last_fire_powered = fire_powered;
            a.last_any_powered = any_powered;

            if (asm_rising || (any_rising && !fire_powered)) && a.assembled_body.is_none() {
                should_assemble = true;
            } else if a.assembled_body.is_some() {
                let fire_trigger = fire_rising || (any_rising && !asm_powered);
                let fire_held = fire_powered || (any_powered && !asm_powered);
                if a.is_autocannon && fire_held && a.fire_cooldown == 0 {
                    a.fire_cooldown = 4;
                    fire_job = Some((a.breech_pos, a.base_facing.clone(), true));
                } else if !a.is_autocannon && fire_trigger {
                    fire_job = Some((a.breech_pos, a.base_facing.clone(), false));
                }
            }
        });

        // Update visual assembly_powered / fire_powered blockstate lamps on cannon_mount!
        if let Some((ap, fp)) = sync_props
            && let Some(ref cur_s) = mount_bs
        {
            let st = pb::State::new(cur_s);
            if st.get("assembly_powered").is_some() && st.get("fire_powered").is_some() {
                let next = pb::State::new(&st.with("assembly_powered", if ap { "true" } else { "false" }))
                    .with("fire_powered", if fp { "true" } else { "false" });
                if let Some(bs_id) = host.block_state_id(&next) {
                    let _ = level.set_block(host, e.pos, bs_id, BlockUpdateFlags::CLIENTS);
                }
            }
        }

        if should_assemble && cannon::has_cannon_above(&*host, level, e.pos) {
            cannon::queue_assemble_mount(&dim, level, e.pos);
        }

        if let Some((breech_pos, facing, is_auto)) = fire_job {
            if is_auto {
                if let Some(round) = cannon::with_load(&dim, breech_pos, |l| l.ammo.pop()) {
                    cannon::fire(host, &dim, level, breech_pos, &facing, round, 1);
                }
            } else if let Some(load) = cannon::clear_load(&dim, breech_pos).filter(|l| l.shell.is_some()) {
                cannon::fire(host, &dim, level, breech_pos, &facing, load.shell.unwrap(), load.charges.max(1));
            }
        }
    }
}

struct YawControllerPart;

#[mod_api::horizon_part]
impl BlockPart for YawControllerPart {
    fn use_item_on(&self, host: &mut dyn ServerHost, e: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        if e.click.hand != Hand::Main {
            return None;
        }
        let held = e.click.stack?.item().id(&*host).to_string();
        if !matches!(held.as_str(), "create:wrench" | "createbigcannons:cannon_crafting_wand") {
            return None;
        }
        let player = host.player(e.click.player)?;
        let level = player.entity().level(&*host)?;
        let dim = level.dimension().id(&*host)?.as_str().to_owned();
        let mount_pos = [e.click.pos[0], e.click.pos[1] + 1, e.click.pos[2]];

        let needs_asm = cannon::with_mount(&dim, mount_pos, |m| m.assembled_body.is_none());
        if needs_asm && cannon::has_cannon_above(&*host, level, mount_pos) {
            cannon::queue_assemble_mount(&dim, level, mount_pos);
        }

        let step = if player.entity().is_shift_key_down(&*host) == Some(true) { -15.0 } else { 15.0 };
        let (yaw_deg, pitch_deg) = cannon::with_mount(&dim, mount_pos, |a| {
            a.yaw_deg = (a.yaw_deg + step).rem_euclid(360.0);
            (a.yaw_deg, a.pitch_deg)
        });
        let at = [e.click.pos[0] as f64 + 0.5, e.click.pos[1] as f64 + 0.5, e.click.pos[2] as f64 + 0.5];
        pb::play_sound(host, level, "minecraft:block.iron_trapdoor.close", at, SoundSource::Blocks, 0.6, 1.1);
        let _ = player.action_bar(host, Text::literal(format!("Yaw Controller: yaw {:+.0}°, pitch {:+.0}°", yaw_deg, pitch_deg)));
        Some(InteractionResult::Success)
    }
}

struct CastMouldPart(&'static str);

fn cast_output(mould: &str, metal: &str) -> &'static str {
    match (mould, metal) {
        ("autocannon_barrel_cast_mould", "cast_iron") => "unbored_cast_iron_autocannon_barrel",
        ("autocannon_barrel_cast_mould", "bronze") => "unbored_bronze_autocannon_barrel",
        ("autocannon_barrel_cast_mould", _) => "unbored_steel_autocannon_barrel",
        ("autocannon_breech_cast_mould", "cast_iron") => "unbored_cast_iron_autocannon_breech",
        ("autocannon_breech_cast_mould", "bronze") => "unbored_bronze_autocannon_breech",
        ("autocannon_breech_cast_mould", _) => "unbored_steel_autocannon_breech",
        ("autocannon_recoil_spring_cast_mould", "cast_iron") => "unbored_cast_iron_autocannon_recoil_spring",
        ("autocannon_recoil_spring_cast_mould", "bronze") => "unbored_bronze_autocannon_recoil_spring",
        ("autocannon_recoil_spring_cast_mould", _) => "unbored_steel_autocannon_recoil_spring",
        ("sliding_breech_cast_mould", "cast_iron") => "unbored_cast_iron_sliding_breech",
        ("sliding_breech_cast_mould", "bronze") => "unbored_bronze_sliding_breech",
        ("sliding_breech_cast_mould", _) => "unbored_steel_sliding_breech",
        ("screw_breech_cast_mould", "nethersteel") => "unbored_nethersteel_screw_breech",
        ("screw_breech_cast_mould", _) => "unbored_steel_screw_breech",
        ("cannon_end_cast_mould", "bronze") => "bronze_cannon_end",
        ("cannon_end_cast_mould", _) => "cast_iron_cannon_end",
        ("large_cast_mould" | "very_large_cast_mould", "bronze") => "unbored_bronze_cannon_chamber",
        ("large_cast_mould" | "very_large_cast_mould", "steel") => "steel_cannon_chamber",
        ("large_cast_mould" | "very_large_cast_mould", "nethersteel") => "nethersteel_cannon_chamber",
        ("large_cast_mould" | "very_large_cast_mould", _) => "unbored_cast_iron_cannon_chamber",
        (_, "bronze") => "unbored_bronze_cannon_barrel",
        (_, "steel") => "steel_cannon_barrel",
        (_, "nethersteel") => "nethersteel_cannon_barrel",
        (_, _) => "unbored_cast_iron_cannon_barrel",
    }
}

#[mod_api::horizon_part]
impl BlockPart for CastMouldPart {
    fn use_item_on(&self, host: &mut dyn ServerHost, e: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        if e.click.hand != Hand::Main {
            return None;
        }
        let held = e.click.stack?.clone();
        let held_id = held.item().id(&*host).to_string();
        let metal = match held_id.as_str() {
            "createbigcannons:molten_cast_iron_bucket" => "cast_iron",
            "createbigcannons:molten_bronze_bucket" => "bronze",
            "createbigcannons:molten_steel_bucket" => "steel",
            "createbigcannons:molten_nethersteel_bucket" => "nethersteel",
            _ => return None,
        };
        let player = host.player(e.click.player)?;
        if player.may_build(&*host) != Some(true) {
            return Some(InteractionResult::Fail);
        }
        let level = player.entity().level(&*host)?;
        let out_name = cast_output(self.0, metal);
        let target = format!("createbigcannons:{out_name}[facing=up]");
        let id = host
            .block_state_id(&target)
            .or_else(|| host.block_state_id(&format!("createbigcannons:{out_name}")))?;
        let _ = level.set_block(host, e.click.pos, id, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
        if !player.is_creative(&*host).unwrap_or(false)
            && let Ok(bident) = Identifier::parse("minecraft:bucket")
            && let Some(bkey) = host.item_key(&bident)
            && let Some(empty) = ItemStack::new(bkey, 1)
        {
            let _ = LivingRef::new(player.entity()).set_hand_item(host, e.click.hand, Some(empty));
        }
        let at = [e.click.pos[0] as f64 + 0.5, e.click.pos[1] as f64 + 0.7, e.click.pos[2] as f64 + 0.5];
        pb::play_sound(host, level, "minecraft:item.bucket.empty_lava", at, SoundSource::Blocks, 0.9, 0.9);
        if let Some(fx) = FX.get() {
            let _ = level.send_particles(host, &ParticleOptions::simple(fx.flame), None, at, [0.25; 3], 0.03, 10);
            let _ = level.send_particles(host, &ParticleOptions::simple(fx.smoke), None, at, [0.25; 3], 0.04, 8);
        }
        let _ = player.action_bar(host, Text::literal(format!("Cast {} from molten {}!", out_name.replace('_', " "), metal.replace('_', " "))));
        Some(InteractionResult::Success)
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

        // 1. Kinetic machines & motorized mounts via physblock::api::kinetics
        let mount_be = KineticBlock::new("createbigcannons:cannon_mount")
            .stress_impact(8.0)
            .register(r);
        let _ = r.block_entity_part(&mount_be, CannonMountBe);
        pb::wrench::allow("createbigcannons:cannon_mount");

        KineticBlock::new("createbigcannons:yaw_controller")
            .stress_impact(8.0)
            .cog(Cog::Large)
            .register(r);
        let yc_key = r.block_key("createbigcannons:yaw_controller");
        r.block_part(yc_key, YawControllerPart);
        pb::wrench::allow("createbigcannons:yaw_controller");

        let fixed_be = KineticBlock::new("createbigcannons:fixed_cannon_mount")
            .stress_impact(4.0)
            .register(r);
        let _ = r.block_entity_part(&fixed_be, CannonMountBe);
        pb::wrench::allow("createbigcannons:fixed_cannon_mount");

        for (id, impact) in [
            ("createbigcannons:cannon_loader", 4.0),
            ("createbigcannons:cannon_drill", 8.0),
            ("createbigcannons:cannon_builder", 4.0),
        ] {
            KineticBlock::new(id).stress_impact(impact).register(r);
            pb::wrench::allow(id);
        }

        // 1b. Cast moulds & casting sand (pour molten metal buckets -> cast unbored cannon parts!)
        for mould in CAST_MOULDS {
            let id = format!("createbigcannons:{mould}");
            let key = r.block_key(&id);
            r.block_part(key, CastMouldPart(mould));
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

        // 7. Wire 3D rotating physics body mooring & plot coordinate tracking!
        pb::bodies::on_moved(|dim, moved| cannon::on_blocks_moved(dim, moved));
        pb::bodies::on_tick(|host, bodies| cannon::physics_tick(host, bodies));
    }

    fn level_tick_pre(&self, host: HostSide, _event: &mut LevelTickPreEvent) {
        let HostSide::Server(host) = host else { return };
        let dim = host.dimension().to_owned();
        cannon::tick_level(host, &dim);
    }

    fn submit_custom_geometry(&self, host: &dyn ClientHost, e: &mut SubmitCustomGeometryEvent<'_>) {
        let dim = host
            .local_player()
            .and_then(|p| p.entity().level(host))
            .and_then(|l| l.dimension().id(host))
            .map(|id| id.as_str().to_owned())
            .unwrap_or_else(|| "minecraft:overworld".to_owned());
        cannon::draw_projectiles(&dim, &mut *e.draw, e.view.camera, e.view.partial_tick);
    }
}
