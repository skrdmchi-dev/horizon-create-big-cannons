//! Create Big Cannons ballistic simulation, loading state, and firing mechanics.

use mod_api::{
    BlockShapeKind, BlockUpdateFlags, LevelRef, ParticleKey, ParticleOptions, ServerHost,
    SoundSource,
};
use physblock::api as pb;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, OnceLock};

pub(crate) struct Fx {
    pub smoke: ParticleKey,
    pub explosion: ParticleKey,
    pub flame: ParticleKey,
    pub cloud: ParticleKey,
    pub splash: ParticleKey,
}

pub(crate) static FX: OnceLock<Fx> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShellKind {
    SolidShot,
    ApShot,
    HeShell,
    ApShell,
    Shrapnel,
    Smoke,
    Fluid,
    MortarStone,
    Grapeshot,
    ApAutocannon,
    FlakAutocannon,
    MachineGun,
}

impl ShellKind {
    pub fn from_item(id: &str) -> Option<Self> {
        match id {
            "createbigcannons:solid_shot" => Some(Self::SolidShot),
            "createbigcannons:ap_shot" => Some(Self::ApShot),
            "createbigcannons:he_shell" => Some(Self::HeShell),
            "createbigcannons:ap_shell" => Some(Self::ApShell),
            "createbigcannons:shrapnel_shell" => Some(Self::Shrapnel),
            "createbigcannons:smoke_shell" => Some(Self::Smoke),
            "createbigcannons:fluid_shell" => Some(Self::Fluid),
            "createbigcannons:mortar_stone" | "createbigcannons:drop_mortar_shell" => Some(Self::MortarStone),
            "createbigcannons:bag_of_grapeshot" => Some(Self::Grapeshot),
            "createbigcannons:ap_autocannon_round" | "createbigcannons:filled_autocannon_cartridge" => Some(Self::ApAutocannon),
            "createbigcannons:flak_autocannon_round" => Some(Self::FlakAutocannon),
            "createbigcannons:machine_gun_round" => Some(Self::MachineGun),
            _ => None,
        }
    }

    pub fn is_autocannon(self) -> bool {
        matches!(self, Self::ApAutocannon | Self::FlakAutocannon | Self::MachineGun)
    }

    pub fn item_id(self) -> &'static str {
        match self {
            Self::SolidShot => "createbigcannons:solid_shot",
            Self::ApShot => "createbigcannons:ap_shot",
            Self::HeShell => "createbigcannons:he_shell",
            Self::ApShell => "createbigcannons:ap_shell",
            Self::Shrapnel => "createbigcannons:shrapnel_shell",
            Self::Smoke => "createbigcannons:smoke_shell",
            Self::Fluid => "createbigcannons:fluid_shell",
            Self::MortarStone => "createbigcannons:mortar_stone",
            Self::Grapeshot => "createbigcannons:bag_of_grapeshot",
            Self::ApAutocannon => "createbigcannons:ap_autocannon_round",
            Self::FlakAutocannon => "createbigcannons:flak_autocannon_round",
            Self::MachineGun => "createbigcannons:machine_gun_round",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SolidShot => "Solid Shot",
            Self::ApShot => "AP Shot",
            Self::HeShell => "HE Shell",
            Self::ApShell => "AP Shell",
            Self::Shrapnel => "Shrapnel Shell",
            Self::Smoke => "Smoke Shell",
            Self::Fluid => "Fluid Shell",
            Self::MortarStone => "Mortar Stone",
            Self::Grapeshot => "Bag of Grapeshot",
            Self::ApAutocannon => "AP Autocannon Round",
            Self::FlakAutocannon => "Flak Autocannon Round",
            Self::MachineGun => "Machine Gun Round",
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct BreechLoad {
    pub shell: Option<ShellKind>,
    pub charges: u32,
    pub rammed: bool,
    pub ammo: Vec<ShellKind>,
}

struct Projectile {
    dim: String,
    pos: [f64; 3],
    vel: [f64; 3],
    kind: ShellKind,
    penetration: i32,
    age: u32,
}

struct SmokeCloud {
    dim: String,
    pos: [f64; 3],
    ticks: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct MountAim {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
}

static LOADS: LazyLock<Mutex<HashMap<(String, [i32; 3]), BreechLoad>>> = LazyLock::new(Default::default);
static MOUNTS: LazyLock<Mutex<HashMap<(String, [i32; 3]), MountAim>>> = LazyLock::new(Default::default);
static PROJECTILES: LazyLock<Mutex<Vec<Projectile>>> = LazyLock::new(Default::default);
static SMOKE_CLOUDS: LazyLock<Mutex<Vec<SmokeCloud>>> = LazyLock::new(Default::default);

pub(crate) fn with_mount<R>(dim: &str, pos: [i32; 3], f: impl FnOnce(&mut MountAim) -> R) -> R {
    let mut map = MOUNTS.lock().unwrap_or_else(|e| e.into_inner());
    let entry = map.entry((dim.to_owned(), pos)).or_default();
    f(entry)
}

pub(crate) fn find_mount_near(dim: &str, breech_pos: [i32; 3], facing: &str) -> Option<MountAim> {
    let map = MOUNTS.lock().unwrap_or_else(|e| e.into_inner());
    let d = dir_vec(facing);
    // Check under breech and along up to 6 blocks of barrel (typical cannon mount is 1-2 blocks below barrel)
    for step in -2..=6 {
        for dy in -3..=0 {
            let p = [breech_pos[0] + d[0] * step, breech_pos[1] + dy, breech_pos[2] + d[2] * step];
            if let Some(&aim) = map.get(&(dim.to_owned(), p)) {
                return Some(aim);
            }
        }
    }
    None
}

fn facing_base_yaw_deg(facing: &str) -> f64 {
    match facing {
        "south" => 0.0,
        "west" => 90.0,
        "north" => 180.0,
        "east" => 270.0,
        _ => 180.0,
    }
}

fn aimed_dir(facing: &str, aim: MountAim) -> [f64; 3] {
    let yaw = (facing_base_yaw_deg(facing) + aim.yaw_deg).to_radians();
    let pitch = aim.pitch_deg.clamp(-30.0, 60.0).to_radians();
    let cp = pitch.cos();
    [-yaw.sin() * cp, pitch.sin(), yaw.cos() * cp]
}

pub(crate) fn with_load<R>(dim: &str, pos: [i32; 3], f: impl FnOnce(&mut BreechLoad) -> R) -> R {
    let mut map = LOADS.lock().unwrap_or_else(|e| e.into_inner());
    let entry = map.entry((dim.to_owned(), pos)).or_default();
    f(entry)
}

pub(crate) fn clear_load(dim: &str, pos: [i32; 3]) -> Option<BreechLoad> {
    LOADS.lock().unwrap_or_else(|e| e.into_inner()).remove(&(dim.to_owned(), pos))
}

fn dir_vec(facing: &str) -> [i32; 3] {
    match facing {
        "down" => [0, -1, 0],
        "up" => [0, 1, 0],
        "north" => [0, 0, -1],
        "south" => [0, 0, 1],
        "west" => [-1, 0, 0],
        _ => [1, 0, 0],
    }
}

fn is_cannon_part(id: &str) -> bool {
    id.starts_with("createbigcannons:")
        && (id.contains("barrel")
            || id.contains("chamber")
            || id.contains("breech")
            || id.contains("recoil_spring")
            || id.contains("cannon_end")
            || id.contains("drop_mortar_end"))
}

/// Trace along the barrel starting from `breech_pos` in `facing` direction.
/// Returns `(muzzle_world_pos, direction_unit, barrel_length)`.
pub(crate) fn trace_barrel(host: &dyn ServerHost, level: LevelRef, breech_pos: [i32; 3], facing: &str) -> ([f64; 3], [f64; 3], u32) {
    let d = dir_vec(facing);
    let mut cur = breech_pos;
    let mut len = 1u32;
    for _ in 0..24 {
        let next = [cur[0] + d[0], cur[1] + d[1], cur[2] + d[2]];
        let Some(bs) = level.block_state(host, next).and_then(|b| host.block_state_string(b)) else {
            break;
        };
        if !is_cannon_part(pb::State::new(&bs).id()) {
            break;
        }
        cur = next;
        len += 1;
    }
    let muzzle = [
        cur[0] as f64 + 0.5 + d[0] as f64 * 0.9,
        cur[1] as f64 + 0.5 + d[1] as f64 * 0.9,
        cur[2] as f64 + 0.5 + d[2] as f64 * 0.9,
    ];
    ([muzzle[0], muzzle[1], muzzle[2]], [d[0] as f64, d[1] as f64, d[2] as f64], len)
}

/// Launch a big cannon shell or autocannon round from `breech_pos`.
/// Returns the active `MountAim` if fired from a motorized `cannon_mount`.
pub(crate) fn fire(
    host: &mut dyn ServerHost,
    dim: &str,
    level: LevelRef,
    breech_pos: [i32; 3],
    facing: &str,
    kind: ShellKind,
    charges: u32,
) -> Option<MountAim> {
    let (mut muzzle, mut dir, barrel_len) = trace_barrel(&*host, level, breech_pos, facing);
    let mount_aim = find_mount_near(dim, breech_pos, facing);
    if let Some(aim) = mount_aim {
        dir = aimed_dir(facing, aim);
        // Offset muzzle safely along aimed direction past the barrel
        let pivot = [breech_pos[0] as f64 + 0.5, breech_pos[1] as f64 + 0.5, breech_pos[2] as f64 + 0.5];
        let reach = (barrel_len as f64) + 1.1;
        muzzle = [
            pivot[0] + dir[0] * reach,
            pivot[1] + dir[1] * reach,
            pivot[2] + dir[2] * reach,
        ];
    }
    let speed = if kind.is_autocannon() {
        3.2 + (barrel_len.min(8) as f64) * 0.2
    } else {
        let ch = charges.max(1).min(8) as f64;
        (1.4 + ch * 0.65) * (0.75 + (barrel_len.min(12) as f64) * 0.08)
    };
    let pen = match kind {
        ShellKind::ApShot => 4,
        ShellKind::ApShell => 3,
        ShellKind::SolidShot => 2,
        ShellKind::ApAutocannon => 1,
        _ => 0,
    };

    if kind == ShellKind::Grapeshot {
        // Grapeshot fires a spread of 10 high-speed pellets
        let mut projs = PROJECTILES.lock().unwrap_or_else(|e| e.into_inner());
        for _ in 0..10 {
            let sx = (pb::rand() - 0.5) * 0.22;
            let sy = (pb::rand() - 0.5) * 0.22;
            let sz = (pb::rand() - 0.5) * 0.22;
            projs.push(Projectile {
                dim: dim.to_owned(),
                pos: muzzle,
                vel: [(dir[0] + sx) * speed, (dir[1] + sy) * speed, (dir[2] + sz) * speed],
                kind: ShellKind::MachineGun,
                penetration: 0,
                age: 0,
            });
        }
    } else {
        PROJECTILES.lock().unwrap_or_else(|e| e.into_inner()).push(Projectile {
            dim: dim.to_owned(),
            pos: muzzle,
            vel: [dir[0] * speed, dir[1] * speed, dir[2] * speed],
            kind,
            penetration: pen,
            age: 0,
        });
    }

    // Muzzle blast sound + particles
    if kind.is_autocannon() {
        pb::play_sound(host, level, "minecraft:entity.firework_rocket.blast", muzzle, SoundSource::Blocks, 2.0, 0.7);
    } else {
        pb::play_sound(host, level, "minecraft:entity.generic.explode", muzzle, SoundSource::Blocks, 3.5, 0.65);
    }
    if let Some(fx) = FX.get() {
        let _ = level.send_particles(host, &ParticleOptions::simple(fx.explosion), None, muzzle, [0.3; 3], 0.05, if kind.is_autocannon() { 2 } else { 8 });
        let _ = level.send_particles(host, &ParticleOptions::simple(fx.smoke), None, muzzle, [0.4; 3], 0.1, if kind.is_autocannon() { 6 } else { 24 });
        let _ = level.send_particles(host, &ParticleOptions::simple(fx.flame), None, muzzle, [0.25; 3], 0.08, if kind.is_autocannon() { 4 } else { 14 });
    }
    mount_aim
}

fn crater(host: &mut dyn ServerHost, level: LevelRef, center: [f64; 3], radius: f64, dmg: f32) {
    let cx = center[0].floor() as i32;
    let cy = center[1].floor() as i32;
    let cz = center[2].floor() as i32;
    let r = radius.ceil() as i32;
    let r2 = radius * radius;
    let air = host.block_state_id("minecraft:air");
    for dx in -r..=r {
        for dy in -r..=r {
            for dz in -r..=r {
                let d2 = (dx * dx + dy * dy + dz * dz) as f64;
                if d2 > r2 {
                    continue;
                }
                let p = [cx + dx, cy + dy, cz + dz];
                let Some(state) = level.block_state(&*host, p) else { continue };
                let Some(s) = host.block_state_string(state) else { continue };
                let bid = pb::State::new(&s).id();
                if matches!(bid, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" | "minecraft:bedrock" | "minecraft:obsidian" | "minecraft:water" | "minecraft:lava") {
                    continue;
                }
                if d2 <= r2 * 0.65 || pb::rand() < 0.7 {
                    if let Some(air_id) = air {
                        let _ = level.set_block(host, p, air_id, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
                    }
                }
            }
        }
    }
    let lo = [center[0] - radius * 1.5, center[1] - radius * 1.5, center[2] - radius * 1.5];
    let hi = [center[0] + radius * 1.5, center[1] + radius * 1.5, center[2] + radius * 1.5];
    for ent in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        let _ = ent.hurt(host, "minecraft:explosion", dmg, None, None);
    }
    pb::play_sound(host, level, "minecraft:entity.generic.explode", center, SoundSource::Blocks, 4.0, 0.85);
    if let Some(fx) = FX.get() {
        let _ = level.send_particles(host, &ParticleOptions::simple(fx.explosion), None, center, [radius * 0.4; 3], 0.1, 12);
        let _ = level.send_particles(host, &ParticleOptions::simple(fx.smoke), None, center, [radius * 0.5; 3], 0.12, 24);
    }
}

fn on_impact(host: &mut dyn ServerHost, dim: &str, level: LevelRef, pos: [f64; 3], hit_block: Option<[i32; 3]>, kind: ShellKind) {
    match kind {
        ShellKind::HeShell => crater(host, level, pos, 3.6, 28.0),
        ShellKind::ApShell => crater(host, level, pos, 2.4, 24.0),
        ShellKind::SolidShot | ShellKind::ApShot => {
            if let Some(b) = hit_block {
                let _ = level.destroy_block(host, b, true, None, false);
            }
            crater(host, level, pos, 1.5, 22.0);
        }
        ShellKind::Shrapnel => {
            let lo = [pos[0] - 5.5, pos[1] - 5.5, pos[2] - 5.5];
            let hi = [pos[0] + 5.5, pos[1] + 5.5, pos[2] + 5.5];
            for ent in level.entities_in(&*host, lo, hi).unwrap_or_default() {
                let _ = ent.hurt(host, "minecraft:explosion", 16.0, None, None);
            }
            pb::play_sound(host, level, "minecraft:entity.generic.explode", pos, SoundSource::Blocks, 3.0, 1.2);
            if let Some(fx) = FX.get() {
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.smoke), None, pos, [2.0; 3], 0.2, 32);
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.flame), None, pos, [1.5; 3], 0.2, 16);
            }
        }
        ShellKind::Smoke => {
            SMOKE_CLOUDS.lock().unwrap_or_else(|e| e.into_inner()).push(SmokeCloud {
                dim: dim.to_owned(),
                pos,
                ticks: 100,
            });
            pb::play_sound(host, level, "minecraft:entity.firework_rocket.blast", pos, SoundSource::Blocks, 2.0, 0.7);
        }
        ShellKind::Fluid => {
            let b = [pos[0].floor() as i32, pos[1].floor() as i32, pos[2].floor() as i32];
            if let Some(w) = host.block_state_id("minecraft:water") {
                let _ = level.set_block(host, b, w, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
            }
            pb::play_sound(host, level, "minecraft:entity.generic.splash", pos, SoundSource::Blocks, 2.0, 0.9);
            if let Some(fx) = FX.get() {
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.splash), None, pos, [1.5; 3], 0.2, 30);
            }
        }
        ShellKind::MortarStone => crater(host, level, pos, 2.0, 18.0),
        ShellKind::FlakAutocannon => {
            let lo = [pos[0] - 4.0, pos[1] - 4.0, pos[2] - 4.0];
            let hi = [pos[0] + 4.0, pos[1] + 4.0, pos[2] + 4.0];
            for ent in level.entities_in(&*host, lo, hi).unwrap_or_default() {
                let _ = ent.hurt(host, "minecraft:explosion", 10.0, None, None);
            }
            pb::play_sound(host, level, "minecraft:entity.firework_rocket.blast", pos, SoundSource::Blocks, 2.0, 1.3);
            if let Some(fx) = FX.get() {
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.explosion), None, pos, [1.0; 3], 0.08, 6);
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.smoke), None, pos, [1.2; 3], 0.1, 14);
            }
        }
        ShellKind::ApAutocannon => {
            if let Some(b) = hit_block {
                let _ = level.destroy_block(host, b, true, None, false);
            }
            let lo = [pos[0] - 1.5, pos[1] - 1.5, pos[2] - 1.5];
            let hi = [pos[0] + 1.5, pos[1] + 1.5, pos[2] + 1.5];
            for ent in level.entities_in(&*host, lo, hi).unwrap_or_default() {
                let _ = ent.hurt(host, "minecraft:generic", 12.0, None, None);
            }
            pb::play_sound(host, level, "minecraft:block.anvil.land", pos, SoundSource::Blocks, 1.2, 1.6);
        }
        ShellKind::Grapeshot | ShellKind::MachineGun => {
            let lo = [pos[0] - 1.0, pos[1] - 1.0, pos[2] - 1.0];
            let hi = [pos[0] + 1.0, pos[1] + 1.0, pos[2] + 1.0];
            for ent in level.entities_in(&*host, lo, hi).unwrap_or_default() {
                let _ = ent.hurt(host, "minecraft:generic", 6.0, None, None);
            }
        }
    }
}

/// Step all in-flight projectiles and active smoke clouds for `dim`.
pub(crate) fn tick_level(host: &mut dyn ServerHost, dim: &str) {
    let Some(level) = pb::level_of(&*host, dim) else {
        return;
    };

    // 1. Active smoke clouds
    let mut active_smoke = Vec::new();
    {
        let mut clouds = SMOKE_CLOUDS.lock().unwrap_or_else(|e| e.into_inner());
        clouds.retain_mut(|c| {
            if c.dim != dim {
                return true;
            }
            active_smoke.push(c.pos);
            c.ticks = c.ticks.saturating_sub(1);
            c.ticks > 0
        });
    }
    if let Some(fx) = FX.get() {
        for pos in active_smoke {
            let _ = level.send_particles(host, &ParticleOptions::simple(fx.cloud), None, pos, [2.8, 1.6, 2.8], 0.02, 10);
        }
    }

    // 2. In-flight projectiles
    let mine: Vec<Projectile> = {
        let mut all = PROJECTILES.lock().unwrap_or_else(|e| e.into_inner());
        let (m, rest): (Vec<_>, Vec<_>) = all.drain(..).partition(|p| p.dim == dim);
        *all = rest;
        m
    };
    if mine.is_empty() {
        return;
    }

    let mut survivors = Vec::new();
    for mut p in mine {
        p.age += 1;
        if p.age > 240 || p.pos[1] < -80.0 || p.pos[1] > 420.0 {
            continue;
        }
        // Flak proximity airburst after 18 ticks if near any entity
        if p.kind == ShellKind::FlakAutocannon && p.age >= 12 {
            let lo = [p.pos[0] - 3.5, p.pos[1] - 3.5, p.pos[2] - 3.5];
            let hi = [p.pos[0] + 3.5, p.pos[1] + 3.5, p.pos[2] + 3.5];
            if !level.entities_in(&*host, lo, hi).unwrap_or_default().is_empty() {
                on_impact(host, dim, level, p.pos, None, p.kind);
                continue;
            }
        }

        // Sub-step motion to avoid tunneling through 1-block walls
        let speed = (p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1] + p.vel[2] * p.vel[2]).sqrt();
        let steps = (speed.ceil() as usize).clamp(1, 8);
        let dt = 1.0 / steps as f64;
        let mut impacted = false;

        for _ in 0..steps {
            p.pos[0] += p.vel[0] * dt;
            p.pos[1] += p.vel[1] * dt;
            p.pos[2] += p.vel[2] * dt;

            let bp = [p.pos[0].floor() as i32, p.pos[1].floor() as i32, p.pos[2].floor() as i32];
            if let Some(bs) = level.block_state(&*host, bp) {
                let solid = level
                    .block_shape(&*host, bs, bp, BlockShapeKind::Collision)
                    .is_some_and(|boxes| !boxes.is_empty());
                if solid {
                    if p.penetration > 0 {
                        p.penetration -= 1;
                        let _ = level.destroy_block(host, bp, true, None, false);
                        p.vel[0] *= 0.72;
                        p.vel[1] *= 0.72;
                        p.vel[2] *= 0.72;
                        continue;
                    }
                    on_impact(host, dim, level, p.pos, Some(bp), p.kind);
                    impacted = true;
                    break;
                }
            }

            // Direct entity hit check
            let lo = [p.pos[0] - 0.5, p.pos[1] - 0.5, p.pos[2] - 0.5];
            let hi = [p.pos[0] + 0.5, p.pos[1] + 0.5, p.pos[2] + 0.5];
            if !level.entities_in(&*host, lo, hi).unwrap_or_default().is_empty() {
                on_impact(host, dim, level, p.pos, None, p.kind);
                impacted = true;
                break;
            }
        }

        if impacted {
            continue;
        }

        // Trail particle + gravity & air drag
        if let Some(fx) = FX.get() {
            let _ = level.send_particles(host, &ParticleOptions::simple(fx.smoke), None, p.pos, [0.05; 3], 0.0, 2);
        }
        let drag = if p.kind.is_autocannon() { 0.995 } else { 0.99 };
        let grav = if p.kind.is_autocannon() { 0.025 } else { 0.05 };
        p.vel[0] *= drag;
        p.vel[1] = p.vel[1] * drag - grav;
        p.vel[2] *= drag;
        survivors.push(p);
    }

    if !survivors.is_empty() {
        PROJECTILES.lock().unwrap_or_else(|e| e.into_inner()).extend(survivors);
    }
}
