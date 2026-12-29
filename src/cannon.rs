//! Create Big Cannons: 3D physics-mounted rotating cannons (`bodies::assemble` + `bodies::moor`),
//! visible 3D flying artillery shells & tracers, ballistic physics, craters, and loading state.

use mod_api::{
    BlockShapeKind, BlockUpdateFlags, LevelRef, ParticleKey, ParticleOptions, ServerHost,
    SoundSource, WorldDepth, WorldDrawContext, WorldQuad,
};
use physblock::api as pb;
use physblock::api::bodies::{self, Bodies};
use std::collections::{HashMap, HashSet, VecDeque};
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

    pub fn body_rgb(self) -> u32 {
        match self {
            Self::HeShell => 0xC83E2B,
            Self::ApShell | Self::ApShot => 0x4A5462,
            Self::Shrapnel => 0xD98A2B,
            Self::Smoke => 0xC5CCD4,
            Self::Fluid => 0x3A88D9,
            Self::ApAutocannon | Self::FlakAutocannon | Self::MachineGun => 0xE8B848,
            _ => 0x5A6068,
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

#[derive(Clone)]
struct Projectile {
    dim: String,
    pos: [f64; 3],
    prev_pos: [f64; 3],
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

#[derive(Clone, Debug)]
pub(crate) struct MountState {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub base_facing: String,
    pub assembled_body: Option<u64>,
    pub pivot_world: [f64; 3],
    pub pivot_plot: Option<[f64; 3]>,
    pub breech_pos: [i32; 3],
    pub barrel_len: u32,
    pub muzzle_reach: f64,
    pub is_autocannon: bool,
    pub last_asm_powered: bool,
    pub last_fire_powered: bool,
    pub last_any_powered: bool,
    pub fire_cooldown: u32,
}

impl Default for MountState {
    fn default() -> Self {
        Self {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            base_facing: "north".to_owned(),
            assembled_body: None,
            pivot_world: [0.0; 3],
            pivot_plot: None,
            breech_pos: [0; 3],
            barrel_len: 3,
            muzzle_reach: 3.0,
            is_autocannon: false,
            last_asm_powered: false,
            last_fire_powered: false,
            last_any_powered: false,
            fire_cooldown: 0,
        }
    }
}

#[derive(Clone)]
struct PendingAssemble {
    dim: String,
    level: LevelRef,
    mount_pos: [i32; 3],
}

static LOADS: LazyLock<Mutex<HashMap<(String, [i32; 3]), BreechLoad>>> = LazyLock::new(Default::default);
static MOUNTS: LazyLock<Mutex<HashMap<(String, [i32; 3]), MountState>>> = LazyLock::new(Default::default);
static PENDING_ASSEMBLES: LazyLock<Mutex<Vec<PendingAssemble>>> = LazyLock::new(Default::default);
static PROJECTILES: LazyLock<Mutex<Vec<Projectile>>> = LazyLock::new(Default::default);
static SMOKE_CLOUDS: LazyLock<Mutex<Vec<SmokeCloud>>> = LazyLock::new(Default::default);

pub(crate) fn with_mount<R>(dim: &str, pos: [i32; 3], f: impl FnOnce(&mut MountState) -> R) -> R {
    let mut map = MOUNTS.lock().unwrap_or_else(|e| e.into_inner());
    let entry = map.entry((dim.to_owned(), pos)).or_default();
    f(entry)
}

pub(crate) fn queue_assemble_mount(dim: &str, level: LevelRef, mount_pos: [i32; 3]) {
    PENDING_ASSEMBLES.lock().unwrap_or_else(|e| e.into_inner()).push(PendingAssemble {
        dim: dim.to_owned(),
        level,
        mount_pos,
    });
}

pub(crate) fn on_blocks_moved(dim: &str, moved: &HashMap<[i32; 3], [i32; 3]>) {
    {
        let mut loads = LOADS.lock().unwrap_or_else(|e| e.into_inner());
        let mut relocated = Vec::new();
        for (&old_p, &new_p) in moved {
            if let Some(load) = loads.remove(&(dim.to_owned(), old_p)) {
                relocated.push((new_p, load));
            }
        }
        for (new_p, load) in relocated {
            loads.insert((dim.to_owned(), new_p), load);
        }
    }
    {
        let mut mounts = MOUNTS.lock().unwrap_or_else(|e| e.into_inner());
        for ((d, _), ms) in mounts.iter_mut() {
            if d == dim && let Some(&new_p) = moved.get(&ms.breech_pos) {
                ms.breech_pos = new_p;
            }
        }
    }
}

pub(crate) fn find_mount_near(dim: &str, breech_pos: [i32; 3], facing: &str) -> Option<([i32; 3], MountState)> {
    let map = MOUNTS.lock().unwrap_or_else(|e| e.into_inner());
    // First check any assembled mount whose breech_pos matches!
    for ((d, mp), ms) in map.iter() {
        if d == dim && ms.breech_pos == breech_pos && ms.assembled_body.is_some() {
            return Some((*mp, ms.clone()));
        }
    }
    let d = dir_vec(facing);
    for step in -2..=6 {
        for dy in -3..=0 {
            let p = [breech_pos[0] + d[0] * step, breech_pos[1] + dy, breech_pos[2] + d[2] * step];
            if let Some(ms) = map.get(&(dim.to_owned(), p)) {
                return Some((p, ms.clone()));
            }
        }
    }
    None
}

pub(crate) fn find_mount_by_body(dim: &str, body_id: u64) -> Option<([i32; 3], MountState)> {
    let map = MOUNTS.lock().unwrap_or_else(|e| e.into_inner());
    map.iter()
        .find(|((d, _), ms)| d == dim && ms.assembled_body == Some(body_id))
        .map(|((_, p), ms)| (*p, ms.clone()))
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

/// Quaternion `[x, y, z, w]` rotating a cannon initially aligned with `base_facing`
/// by relative `yaw_deg` (around +Y) and `pitch_deg` (elevation around local right axis)!
fn cannon_quat(base_facing: &str, yaw_deg: f64, pitch_deg: f64) -> [f64; 4] {
    let yaw = yaw_deg.to_radians();
    let pitch = pitch_deg.clamp(-30.0, 60.0).to_radians();
    // Local pitch axis (right-hand vector for positive pitch = barrel muzzle goes UP!)
    // north(0,0,-1): right=(+1,0,0) -> +pitch around +X raises -Z? Wait: rot_x(+a)*(0,0,-1) = (0, +sin(a), -cos(a)) -> YES (+X)!
    // south(0,0,+1): rot_x(-a)*(0,0,+1) = (0, +sin(a), +cos(a)) -> axis (-1,0,0)!
    // east(+1,0,0): rot_z(+a)*(+1,0,0) = (cos(a), +sin(a), 0) -> axis (0,0,+1)!
    // west(-1,0,0): rot_z(-a)*(-1,0,0) = (-cos(a), +sin(a), 0) -> axis (0,0,-1)!
    let (ax, az) = match base_facing {
        "north" => (1.0, 0.0),
        "south" => (-1.0, 0.0),
        "east" => (0.0, 1.0),
        "west" => (0.0, -1.0),
        _ => (1.0, 0.0),
    };
    // q_pitch around (ax, 0, az)
    let hp = 0.5 * pitch;
    let sp = hp.sin();
    let qp = [ax * sp, 0.0, az * sp, hp.cos()];
    // q_yaw around (0, 1, 0) (negative matches Minecraft clockwise yaw)
    let hy = -0.5 * yaw;
    let qy = [0.0, hy.sin(), 0.0, hy.cos()];
    // q = q_yaw * q_pitch
    quat_mul(qy, qp)
}

fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

pub(crate) fn aimed_dir(facing: &str, yaw_deg: f64, pitch_deg: f64) -> [f64; 3] {
    let yaw = (facing_base_yaw_deg(facing) + yaw_deg).to_radians();
    let pitch = pitch_deg.clamp(-30.0, 60.0).to_radians();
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

pub(crate) fn dir_vec(facing: &str) -> [i32; 3] {
    match facing {
        "down" => [0, -1, 0],
        "up" => [0, 1, 0],
        "north" => [0, 0, -1],
        "south" => [0, 0, 1],
        "west" => [-1, 0, 0],
        _ => [1, 0, 0],
    }
}

/// Locate the cannon anchor block for a `cannon_mount` (prefers y+2 upright / y-2 upside-down per real CBC),
/// `fixed_cannon_mount` (pos + facing), or `cannon_carriage` (y+1 / y+2).
pub(crate) fn find_cannon_seed(host: &dyn ServerHost, level: LevelRef, mount_pos: [i32; 3]) -> Option<[i32; 3]> {
    let mut candidates: Vec<[i32; 3]> = Vec::new();
    if let Some(bs) = level.block_state(host, mount_pos).and_then(|b| host.block_state_string(b)) {
        let st = pb::State::new(&bs);
        let id = st.id();
        if id == "createbigcannons:fixed_cannon_mount" {
            let f = st.get("facing").unwrap_or("up");
            let d = dir_vec(f);
            candidates.push([mount_pos[0] + d[0], mount_pos[1] + d[1], mount_pos[2] + d[2]]);
        } else if id == "createbigcannons:cannon_mount" {
            if st.get("vertical_direction") == Some("up") {
                candidates.push([mount_pos[0], mount_pos[1] - 2, mount_pos[2]]);
                candidates.push([mount_pos[0], mount_pos[1] - 1, mount_pos[2]]);
            } else {
                candidates.push([mount_pos[0], mount_pos[1] + 2, mount_pos[2]]);
                candidates.push([mount_pos[0], mount_pos[1] + 1, mount_pos[2]]);
            }
        }
    }
    if candidates.is_empty() {
        candidates.push([mount_pos[0], mount_pos[1] + 2, mount_pos[2]]);
        candidates.push([mount_pos[0], mount_pos[1] + 1, mount_pos[2]]);
    }
    for p in candidates {
        if let Some(bs) = level.block_state(host, p).and_then(|b| host.block_state_string(b))
            && is_cannon_part(pb::State::new(&bs).id())
        {
            return Some(p);
        }
    }
    None
}

pub(crate) fn has_cannon_above(host: &dyn ServerHost, level: LevelRef, mount_pos: [i32; 3]) -> bool {
    find_cannon_seed(host, level, mount_pos).is_some()
}

pub(crate) fn is_power_source_at(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    let Some(bs) = level.block_state(host, pos).and_then(|b| host.block_state_string(b)) else {
        return false;
    };
    let st = pb::State::new(&bs);
    let id = st.id();
    if id == "minecraft:redstone_block" {
        return true;
    }
    if id == "minecraft:redstone_torch" || id == "minecraft:redstone_wall_torch" {
        return st.get("lit") != Some("false");
    }
    if st.get("powered") == Some("true") {
        return true;
    }
    if let Some(p) = st.get("power").and_then(|s| s.parse::<i32>().ok()) && p > 0 {
        return true;
    }
    false
}

pub(crate) fn is_cannon_part(id: &str) -> bool {
    id.starts_with("createbigcannons:")
        && (id.contains("barrel")
            || id.contains("chamber")
            || id.contains("breech")
            || id.contains("recoil_spring")
            || id.contains("cannon_end")
            || id.contains("drop_mortar_end")
            || id.contains("ammo_container"))
}

fn is_breech_id(id: &str) -> bool {
    id.starts_with("createbigcannons:") && (id.contains("breech") || id.contains("cannon_end") || id.contains("drop_mortar_end"))
}

/// Collect all connected cannon blocks above `mount_pos` and assemble them into a live rotating 3D physics body!
pub(crate) fn flush_assembles(host: &mut dyn ServerHost, dim: &str) {
    let jobs: Vec<PendingAssemble> = {
        let mut q = PENDING_ASSEMBLES.lock().unwrap_or_else(|e| e.into_inner());
        let mut take = Vec::new();
        q.retain(|j| {
            if j.dim == dim {
                take.push(j.clone());
                false
            } else {
                true
            }
        });
        take
    };
    for job in jobs {
        let Some(root) = find_cannon_seed(&*host, job.level, job.mount_pos) else { continue };

        // Flood-fill all connected cannon blocks (barrels, chambers, breech, recoil springs, ammo container)
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        let mut cells = Vec::new();
        let mut breech_pos = root;
        let mut has_breech = false;
        let mut base_facing = "north".to_owned();
        let mut is_auto = false;
        visited.insert(root);
        queue.push_back(root);
        while let Some(p) = queue.pop_front() {
            if let Some(bs) = job.level.block_state(&*host, p).and_then(|b| host.block_state_string(b)) {
                let st = pb::State::new(&bs);
                let id = st.id();
                if is_breech_id(id) {
                    breech_pos = p;
                    has_breech = true;
                    if let Some(f) = st.get("facing") {
                        base_facing = f.to_owned();
                    }
                    if id.contains("autocannon") {
                        is_auto = true;
                    }
                } else if !has_breech && let Some(f) = st.get("facing") {
                    base_facing = f.to_owned();
                }
            }
            cells.push(p);
            if cells.len() >= 32 {
                break;
            }
            for [dx, dy, dz] in [[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]] {
                let np = [p[0] + dx, p[1] + dy, p[2] + dz];
                if !visited.insert(np) || np == job.mount_pos {
                    continue;
                }
                if let Some(bs) = job.level.block_state(&*host, np).and_then(|b| host.block_state_string(b))
                    && is_cannon_part(pb::State::new(&bs).id())
                {
                    queue.push_back(np);
                }
            }
        }
        if cells.is_empty() {
            continue;
        }
        // Match real CBC MountedBigCannonContraption: cannon points from closed breech toward open muzzle!
        if has_breech && cells.len() > 1 {
            if let Some(&far) = cells.iter().max_by_key(|c| {
                (c[0] - breech_pos[0]).abs() + (c[1] - breech_pos[1]).abs() + (c[2] - breech_pos[2]).abs()
            }) {
                let dx = far[0] - breech_pos[0];
                let dy = far[1] - breech_pos[1];
                let dz = far[2] - breech_pos[2];
                if dx != 0 || dy != 0 || dz != 0 {
                    base_facing = if dx.abs() >= dz.abs() && dx.abs() >= dy.abs() {
                        if dx > 0 { "east" } else { "west" }
                    } else if dz.abs() >= dy.abs() {
                        if dz > 0 { "south" } else { "north" }
                    } else if dy > 0 {
                        "up"
                    } else {
                        "down"
                    }
                    .to_owned();
                }
            }
        }
        let fvec = dir_vec(&base_facing);
        let max_forward = cells
            .iter()
            .map(|c| {
                (c[0] - root[0]) * fvec[0] + (c[1] - root[1]) * fvec[1] + (c[2] - root[2]) * fvec[2]
            })
            .max()
            .unwrap_or(1)
            .max(1);
        let muzzle_reach = max_forward as f64 + 1.0;

        let barrel_len = cells.len() as u32;
        // Record breech_pos BEFORE assemble() so on_blocks_moved automatically relocates it to plot coords!
        with_mount(&job.dim, job.mount_pos, |m| {
            m.breech_pos = breech_pos;
            m.base_facing = base_facing.clone();
            m.barrel_len = barrel_len;
            m.muzzle_reach = muzzle_reach;
            m.is_autocannon = is_auto;
        });
        if let Some(body_id) = bodies::assemble(host, &job.dim, &cells) {
            let pivot_world = [
                root[0] as f64 + 0.5,
                root[1] as f64 + 0.5,
                root[2] as f64 + 0.5,
            ];

            with_mount(&job.dim, job.mount_pos, |m| {
                m.assembled_body = Some(body_id);
                m.pivot_world = pivot_world;
                m.pivot_plot = None; // Resolved on first physics tick via bodies.to_plot(bid, pivot_world)!
            });
            pb::play_sound(host, job.level, "minecraft:block.piston.extend", pivot_world, SoundSource::Blocks, 0.85, 0.9);
        }
    }
}

/// Keep every assembled 3D cannon smoothly moored at its Cannon Mount pivot & rotated to `(yaw_deg, pitch_deg)`!
pub(crate) fn physics_tick(_host: &mut dyn ServerHost, bodies: &mut Bodies<'_>) {
    let dim = bodies.dimension.to_owned();
    let active: Vec<([i32; 3], MountState)> = {
        let map = MOUNTS.lock().unwrap_or_else(|e| e.into_inner());
        map.iter()
            .filter(|((d, _), m)| d == &dim && m.assembled_body.is_some())
            .map(|((_, p), m)| (*p, m.clone()))
            .collect()
    };
    let mut cleared = Vec::new();
    let mut resolved_plots = Vec::new();
    for (mpos, m) in active {
        let Some(bid) = m.assembled_body else { continue };
        if bodies.center_of_mass(bid).is_none() {
            cleared.push(mpos);
            continue;
        }
        let plot_pt = match m.pivot_plot {
            Some(pp) => pp,
            None => match bodies.to_plot(bid, m.pivot_world) {
                Some(pp) => {
                    resolved_plots.push((mpos, pp));
                    pp
                }
                None => continue,
            },
        };
        let q = cannon_quat(&m.base_facing, m.yaw_deg, m.pitch_deg);
        let _ = bodies.moor(bid, plot_pt, m.pivot_world, q, 1.0);
    }
    if !cleared.is_empty() || !resolved_plots.is_empty() {
        let mut map = MOUNTS.lock().unwrap_or_else(|e| e.into_inner());
        for p in cleared {
            if let Some(m) = map.get_mut(&(dim.clone(), p)) {
                m.assembled_body = None;
                m.pivot_plot = None;
            }
        }
        for (p, pp) in resolved_plots {
            if let Some(m) = map.get_mut(&(dim.clone(), p)) {
                m.pivot_plot = Some(pp);
            }
        }
    }
}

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
    (muzzle, [d[0] as f64, d[1] as f64, d[2] as f64], len)
}

/// Launch a big cannon shell or autocannon round from `breech_pos` (or assembled mount!).
pub(crate) fn fire(
    host: &mut dyn ServerHost,
    dim: &str,
    level: LevelRef,
    breech_pos: [i32; 3],
    facing: &str,
    kind: ShellKind,
    charges: u32,
) -> Option<(f64, f64)> {
    let (mut muzzle, mut dir, mut barrel_len) = trace_barrel(&*host, level, breech_pos, facing);
    let mount = find_mount_near(dim, breech_pos, facing);
    let aim_out = if let Some((_, ms)) = mount {
        let f = if ms.assembled_body.is_some() { ms.base_facing.as_str() } else { facing };
        dir = aimed_dir(f, ms.yaw_deg, ms.pitch_deg);
        if ms.assembled_body.is_some() {
            barrel_len = ms.barrel_len.max(2);
            let reach = ms.muzzle_reach.max(1.8);
            muzzle = [
                ms.pivot_world[0] + dir[0] * reach,
                ms.pivot_world[1] + dir[1] * reach,
                ms.pivot_world[2] + dir[2] * reach,
            ];
        } else {
            let pivot = [breech_pos[0] as f64 + 0.5, breech_pos[1] as f64 + 0.5, breech_pos[2] as f64 + 0.5];
            let reach = (barrel_len as f64) + 1.1;
            muzzle = [pivot[0] + dir[0] * reach, pivot[1] + dir[1] * reach, pivot[2] + dir[2] * reach];
        }
        Some((ms.pitch_deg, ms.yaw_deg))
    } else {
        None
    };

    let speed = if kind.is_autocannon() {
        3.4 + (barrel_len.min(8) as f64) * 0.2
    } else {
        let ch = charges.max(1).min(8) as f64;
        (1.6 + ch * 0.55) * (1.0 + (barrel_len.min(10) as f64) * 0.05)
    };

    if kind == ShellKind::Grapeshot {
        let mut projs = PROJECTILES.lock().unwrap_or_else(|e| e.into_inner());
        for i in 0..9 {
            let spread = 0.08;
            let ox = ((i % 3) as f64 - 1.0) * spread;
            let oy = ((i / 3) as f64 - 1.0) * spread;
            projs.push(Projectile {
                dim: dim.to_owned(),
                pos: muzzle,
                prev_pos: muzzle,
                vel: [
                    (dir[0] + ox) * speed * 0.85,
                    (dir[1] + oy) * speed * 0.85 + 0.05,
                    (dir[2] - ox * 0.5) * speed * 0.85,
                ],
                kind: ShellKind::SolidShot,
                penetration: 1,
                age: 0,
            });
        }
    } else {
        let pen = match kind {
            ShellKind::ApShot => 5,
            ShellKind::ApShell => 3,
            ShellKind::SolidShot => 2,
            ShellKind::ApAutocannon => 2,
            _ => 0,
        };
        PROJECTILES.lock().unwrap_or_else(|e| e.into_inner()).push(Projectile {
            dim: dim.to_owned(),
            pos: muzzle,
            prev_pos: muzzle,
            vel: [dir[0] * speed, dir[1] * speed, dir[2] * speed],
            kind,
            penetration: pen,
            age: 0,
        });
    }

    // Muzzle blast sound + dramatic smoke & flash!
    let (sound, vol, pitch) = if kind.is_autocannon() {
        ("minecraft:entity.firework_rocket.blast", 1.5, 1.35)
    } else {
        ("minecraft:entity.generic.explode", 3.5, 0.55)
    };
    pb::play_sound(host, level, sound, muzzle, SoundSource::Blocks, vol, pitch);
    if let Some(fx) = FX.get() {
        let _ = level.send_particles(host, &ParticleOptions::simple(fx.smoke), None, muzzle, [0.35; 3], 0.08, 18);
        let _ = level.send_particles(host, &ParticleOptions::simple(fx.flame), None, muzzle, [0.25; 3], 0.14, 14);
        if !kind.is_autocannon() {
            let _ = level.send_particles(host, &ParticleOptions::simple(fx.explosion), None, muzzle, [0.3; 3], 0.05, 4);
        }
    }
    aim_out
}

fn is_solid(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    let Some(bs) = level.block_state(host, pos) else { return false };
    level
        .block_shape(host, bs, pos, BlockShapeKind::Collision)
        .is_some_and(|v| !v.is_empty())
}

fn is_unbreakable(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level
        .block_state(host, pos)
        .and_then(|b| host.block_state_string(b))
        .is_some_and(|s| {
            let id = pb::State::new(&s).id();
            matches!(id, "minecraft:bedrock" | "minecraft:obsidian" | "minecraft:crying_obsidian" | "minecraft:end_portal_frame" | "minecraft:barrier")
        })
}

fn carve_crater(host: &mut dyn ServerHost, level: LevelRef, center: [f64; 3], radius: i32, fire_chance: bool) {
    let cx = center[0].floor() as i32;
    let cy = center[1].floor() as i32;
    let cz = center[2].floor() as i32;
    let r2 = radius * radius;
    let Some(air) = host.block_state_id("minecraft:air") else { return };
    let fire_id = if fire_chance { host.block_state_id("minecraft:fire") } else { None };
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            for dz in -radius..=radius {
                let d2 = dx * dx + dy * dy + dz * dz;
                if d2 > r2 {
                    continue;
                }
                let p = [cx + dx, cy + dy, cz + dz];
                if !is_solid(&*host, level, p) || is_unbreakable(&*host, level, p) {
                    continue;
                }
                let _ = level.set_block(host, p, air, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
                if let Some(fid) = fire_id
                    && dy == -radius + 1
                    && (dx + dz) & 3 == 0
                    && is_solid(&*host, level, [p[0], p[1] - 1, p[2]])
                {
                    let _ = level.set_block(host, p, fid, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
                }
            }
        }
    }
}

fn detonate(host: &mut dyn ServerHost, dim: &str, level: LevelRef, p: &Projectile) {
    let at = p.pos;
    match p.kind {
        ShellKind::HeShell => {
            carve_crater(host, level, at, 4, true);
            pb::play_sound(host, level, "minecraft:entity.generic.explode", at, SoundSource::Blocks, 4.0, 0.7);
            if let Some(fx) = FX.get() {
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.explosion), None, at, [1.5; 3], 0.1, 14);
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.smoke), None, at, [1.2; 3], 0.12, 24);
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.flame), None, at, [1.0; 3], 0.15, 20);
            }
        }
        ShellKind::ApShell => {
            carve_crater(host, level, at, 2, false);
            pb::play_sound(host, level, "minecraft:entity.generic.explode", at, SoundSource::Blocks, 3.0, 0.9);
            if let Some(fx) = FX.get() {
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.explosion), None, at, [0.9; 3], 0.08, 8);
            }
        }
        ShellKind::Shrapnel => {
            carve_crater(host, level, at, 2, false);
            pb::play_sound(host, level, "minecraft:entity.generic.explode", at, SoundSource::Blocks, 3.5, 1.2);
            if let Some(fx) = FX.get() {
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.explosion), None, at, [1.8; 3], 0.15, 10);
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.smoke), None, at, [2.0; 3], 0.2, 26);
            }
        }
        ShellKind::Smoke => {
            SMOKE_CLOUDS.lock().unwrap_or_else(|e| e.into_inner()).push(SmokeCloud {
                dim: dim.to_owned(),
                pos: at,
                ticks: 220,
            });
            pb::play_sound(host, level, "minecraft:block.fire.extinguish", at, SoundSource::Blocks, 2.0, 0.6);
        }
        ShellKind::Fluid => {
            if let Some(water) = host.block_state_id("minecraft:water[level=0]") {
                let cell = [at[0].floor() as i32, at[1].floor() as i32 + 1, at[2].floor() as i32];
                let _ = level.set_block(host, cell, water, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
            }
            pb::play_sound(host, level, "minecraft:entity.generic.splash", at, SoundSource::Blocks, 2.0, 0.9);
            if let Some(fx) = FX.get() {
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.splash), None, at, [1.2; 3], 0.15, 25);
            }
        }
        ShellKind::FlakAutocannon => {
            carve_crater(host, level, at, 1, false);
            pb::play_sound(host, level, "minecraft:entity.firework_rocket.blast", at, SoundSource::Blocks, 2.0, 1.1);
            if let Some(fx) = FX.get() {
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.explosion), None, at, [0.6; 3], 0.05, 4);
            }
        }
        ShellKind::SolidShot | ShellKind::ApShot | ShellKind::MortarStone | ShellKind::Grapeshot | ShellKind::ApAutocannon | ShellKind::MachineGun => {
            carve_crater(host, level, at, 1, false);
            pb::play_sound(host, level, "minecraft:block.stone.break", at, SoundSource::Blocks, 1.5, 0.8);
            if let Some(fx) = FX.get() {
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.smoke), None, at, [0.4; 3], 0.05, 6);
            }
        }
    }
}

pub(crate) fn tick_level(host: &mut dyn ServerHost, dim: &str) {
    flush_assembles(host, dim);
    let Some(level) = pb::level_of(&*host, dim) else { return };

    // 1. Advance active ballistic projectiles
    let mut batch: Vec<Projectile> = {
        let mut all = PROJECTILES.lock().unwrap_or_else(|e| e.into_inner());
        let mut mine = Vec::new();
        all.retain(|p| {
            if p.dim == dim {
                mine.push(p.clone());
                false
            } else {
                true
            }
        });
        mine
    };

    let mut alive = Vec::with_capacity(batch.len());
    for mut p in batch.drain(..) {
        p.age += 1;
        if p.age > 320 || p.pos[1] < -80.0 {
            continue;
        }
        p.prev_pos = p.pos;
        let gravity = if p.kind.is_autocannon() { 0.025 } else { 0.05 };
        let drag = if p.kind.is_autocannon() { 0.996 } else { 0.992 };

        let speed = (p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1] + p.vel[2] * p.vel[2]).sqrt();
        let steps = (speed * 2.0).ceil().clamp(1.0, 12.0) as i32;
        let dt = 1.0 / steps as f64;
        let mut impacted = false;

        for _ in 0..steps {
            p.pos[0] += p.vel[0] * dt;
            p.pos[1] += p.vel[1] * dt;
            p.pos[2] += p.vel[2] * dt;
            let cell = [p.pos[0].floor() as i32, p.pos[1].floor() as i32, p.pos[2].floor() as i32];
            if is_solid(&*host, level, cell) {
                if p.penetration > 0 && !is_unbreakable(&*host, level, cell) {
                    if let Some(air) = host.block_state_id("minecraft:air") {
                        let _ = level.set_block(host, cell, air, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
                    }
                    p.penetration -= 1;
                    p.vel[0] *= 0.85;
                    p.vel[1] *= 0.85;
                    p.vel[2] *= 0.85;
                } else {
                    impacted = true;
                    break;
                }
            }
        }

        if p.kind == ShellKind::FlakAutocannon && p.age >= 24 {
            impacted = true;
        }

        if impacted {
            detonate(host, dim, level, &p);
        } else {
            p.vel[0] *= drag;
            p.vel[1] = p.vel[1] * drag - gravity;
            p.vel[2] *= drag;
            if let Some(fx) = FX.get() {
                let _ = level.send_particles(host, &ParticleOptions::simple(fx.smoke), None, p.pos, [0.06; 3], 0.01, 1);
            }
            alive.push(p);
        }
    }
    if !alive.is_empty() {
        PROJECTILES.lock().unwrap_or_else(|e| e.into_inner()).extend(alive);
    }

    // 2. Active smoke shell clouds
    let mut clouds = SMOKE_CLOUDS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(fx) = FX.get() {
        for c in clouds.iter_mut() {
            if c.dim == dim && c.ticks > 0 {
                c.ticks -= 1;
                if c.ticks % 4 == 0 {
                    let _ = level.send_particles(host, &ParticleOptions::simple(fx.cloud), None, c.pos, [2.2, 1.2, 2.2], 0.02, 10);
                }
            }
        }
    }
    clouds.retain(|c| c.ticks > 0);
}

/// Render all live 3D flying cannon shells + glowing fiery tracer tails in world space!
pub(crate) fn draw_projectiles(dim: &str, draw: &mut dyn WorldDrawContext, camera: [f64; 3], partial: f32) {
    let projs: Vec<Projectile> = PROJECTILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .filter(|p| p.dim == dim)
        .cloned()
        .collect();
    if projs.is_empty() || !camera[0].is_finite() {
        return;
    }
    let usage = draw.usage();
    let room = usage.quad_capacity.saturating_sub(usage.quads) as usize;
    if room < 12 {
        return;
    }
    let pt = f64::from(partial.clamp(0.0, 1.0));
    let mut out = Vec::with_capacity(room.min(512));

    for p in &projs {
        let pos = [
            p.prev_pos[0] + (p.pos[0] - p.prev_pos[0]) * pt,
            p.prev_pos[1] + (p.pos[1] - p.prev_pos[1]) * pt,
            p.prev_pos[2] + (p.pos[2] - p.prev_pos[2]) * pt,
        ];
        let vlen = (p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1] + p.vel[2] * p.vel[2]).sqrt().max(1e-4);
        let fwd = [p.vel[0] / vlen, p.vel[1] / vlen, p.vel[2] / vlen];
        let ref_up = if fwd[1].abs() > 0.92 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let u = {
            let c = [
                fwd[1] * ref_up[2] - fwd[2] * ref_up[1],
                fwd[2] * ref_up[0] - fwd[0] * ref_up[2],
                fwd[0] * ref_up[1] - fwd[1] * ref_up[0],
            ];
            let l = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt().max(1e-6);
            [c[0] / l, c[1] / l, c[2] / l]
        };
        let v = [
            u[1] * fwd[2] - u[2] * fwd[1],
            u[2] * fwd[0] - u[0] * fwd[2],
            u[0] * fwd[1] - u[1] * fwd[0],
        ];
        let (shell_r, shell_len, tail_len) = if p.kind.is_autocannon() {
            (0.08, 0.32, 1.4)
        } else {
            (0.22, 0.72, 2.2)
        };
        let nose = [pos[0] + fwd[0] * shell_len, pos[1] + fwd[1] * shell_len, pos[2] + fwd[2] * shell_len];
        let tail = [pos[0] - fwd[0] * tail_len, pos[1] - fwd[1] * tail_len, pos[2] - fwd[2] * tail_len];

        push_shell_prism(&mut out, room, pos, nose, u, v, shell_r, 0xFF00_0000 | p.kind.body_rgb());
        push_shell_prism(&mut out, room, tail, pos, u, v, shell_r * 0.45, 0xD8FFA832);
    }

    if !out.is_empty() {
        let _ = draw.quads(&out);
    }
}

fn push_shell_prism(
    out: &mut Vec<WorldQuad>,
    room: usize,
    a: [f64; 3],
    b: [f64; 3],
    u: [f64; 3],
    v: [f64; 3],
    r: f64,
    argb: u32,
) {
    if out.len() + 6 > room {
        return;
    }
    let pt = |base: [f64; 3], su: f64, sv: f64| {
        [
            base[0] + u[0] * (su * r) + v[0] * (sv * r),
            base[1] + u[1] * (su * r) + v[1] * (sv * r),
            base[2] + u[2] * (su * r) + v[2] * (sv * r),
        ]
    };
    let a0 = pt(a, -1.0, -1.0);
    let a1 = pt(a, 1.0, -1.0);
    let a2 = pt(a, 1.0, 1.0);
    let a3 = pt(a, -1.0, 1.0);
    let b0 = pt(b, -1.0, -1.0);
    let b1 = pt(b, 1.0, -1.0);
    let b2 = pt(b, 1.0, 1.0);
    let b3 = pt(b, -1.0, 1.0);
    for quad in [
        [a0, b0, b1, a1],
        [a2, b2, b3, a3],
        [a3, b3, b0, a0],
        [a1, b1, b2, a2],
        [a0, a1, a2, a3],
        [b3, b2, b1, b0],
    ] {
        if out.len() < room {
            out.push(WorldQuad::new(quad, argb, WorldDepth::Tested));
        }
    }
}
