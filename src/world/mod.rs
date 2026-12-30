pub mod chunk_mesh;

use crate::audio::AudioBank;
use crate::babel::BabelLibraryEngine;
use crate::constants::{
    BookAddress, Wing, BOOKCASES_PER_GALLERY, BOOKS_PER_SHELF, CHASM_HALF_WIDTH, CLEAR_HEIGHT,
    EYE_HEIGHT, FLOOR_HEIGHT, GALLERY_LENGTH, ROOM_OUTER, SHELVES_PER_BOOKCASE, STAIR_END_X,
    STAIR_LANDING_X, STAIR_START_X, VESTIBULE_OUTER, WALL_OFFSET,
};
use crate::coord::LibraryAxis;
use crate::save::{
    compute_bed_wake_time, crossed_dawn_reset, get_daylight_factor, next_morning_time,
    save_to_disk_async, SatchelBook, SaveData, MAX_SATCHEL_SIZE, MORNING_SECONDS, SECONDS_PER_DAY,
};
use crate::settings::UserSettings;
use crate::world::chunk_mesh::{
    build_chunk_data, BuiltChunkData, ChunkBounds, ChunkLod, LocalExaminedBook, CHUNK_FLOORS,
    CHUNK_GALLERIES, MACRO_FLOORS, MACRO_GALLERIES, MACRO_RADIUS_Y, MACRO_RADIUS_Z,
    UNIFORM_BOOK_COLOR,
};
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use bevy::tasks::{block_on, futures_lite::future::poll_once, AsyncComputeTaskPool, Task};
#[cfg(not(target_arch = "wasm32"))]
use bevy::window::{Monitor, PrimaryMonitor};
use bevy::window::{CursorGrabMode, PrimaryWindow, WindowFocused};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
#[cfg(not(target_arch = "wasm32"))]
use std::time::{Duration, Instant};

/// Real-time 1:1 clock (1 simulated second per 1 real second).
pub const SIM_SECONDS_PER_REAL_SECOND: f32 = 1.0;

const JUMP_VELOCITY: f32 = 6.7;
const WALK_GRAVITY: f32 = 16.5;
const RAILING_TOP_Y: f32 = 1.09;
const RAILING_INNER_X: f32 = CHASM_HALF_WIDTH - 0.06; // 13.94m (chasm-side edge of standable rail)
const RAILING_OUTER_X: f32 = CHASM_HALF_WIDTH + 0.28; // 14.28m (walkway-side edge of standable rail)

/// Fixed static capacity for books examined or removed from shelves during the current day.
/// Stored relative to the day's starting 3.18M-bit origin so memory stays strictly static (~808 KB)
/// and resets cleanly every morning.
pub const DAILY_EXAMINED_CAP: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelativeExaminedSlot {
    pub df: i64,
    pub dg: i64,
    pub wing: Wing,
    pub bookcase: u8,
    pub shelf: u8,
    pub volume: u8,
    pub missing: bool,
}

#[derive(Resource, Clone)]
pub struct DailyExaminedBooks {
    day_origin_floor: LibraryAxis,
    day_origin_gallery: LibraryAxis,
    slots: [Option<RelativeExaminedSlot>; DAILY_EXAMINED_CAP],
    cursor: usize,
}

impl Default for DailyExaminedBooks {
    fn default() -> Self {
        Self {
            day_origin_floor: LibraryAxis::zero(),
            day_origin_gallery: LibraryAxis::zero(),
            slots: [None; DAILY_EXAMINED_CAP],
            cursor: 0,
        }
    }
}

impl DailyExaminedBooks {
    pub fn reset_daily_at(&mut self, floor: &LibraryAxis, gallery: &LibraryAxis) -> bool {
        let had_any = self.slots.iter().any(|s| s.is_some());
        self.day_origin_floor = floor.clone();
        self.day_origin_gallery = gallery.clone();
        self.slots = [None; DAILY_EXAMINED_CAP];
        self.cursor = 0;
        had_any
    }

    /// Returns `None` if untouched, `Some(false)` if examined (pulled out), `Some(true)` if missing from shelf.
    pub fn state_rel(
        &self,
        df: i64,
        dg: i64,
        wing: Wing,
        bookcase: u8,
        shelf: u8,
        volume: u8,
    ) -> Option<bool> {
        for s in self.slots.iter().flatten() {
            if s.df == df
                && s.dg == dg
                && s.wing == wing
                && s.bookcase == bookcase
                && s.shelf == shelf
                && s.volume == volume
            {
                return Some(s.missing);
            }
        }
        None
    }

    #[cfg(test)]
    pub fn contains_rel(
        &self,
        df: i64,
        dg: i64,
        wing: Wing,
        bookcase: u8,
        shelf: u8,
        volume: u8,
    ) -> bool {
        self.state_rel(df, dg, wing, bookcase, shelf, volume)
            .is_some()
    }

    pub fn mark_addr(&mut self, addr: &BookAddress) -> bool {
        let Some(df) = addr.floor.signed_diff_from(&self.day_origin_floor) else {
            return false;
        };
        let Some(dg) = addr.gallery.signed_diff_from(&self.day_origin_gallery) else {
            return false;
        };
        for s in self.slots.iter().flatten() {
            if s.df == df
                && s.dg == dg
                && s.wing == addr.wing
                && s.bookcase == addr.bookcase
                && s.shelf == addr.shelf
                && s.volume == addr.volume
            {
                return false;
            }
        }
        self.slots[self.cursor] = Some(RelativeExaminedSlot {
            df,
            dg,
            wing: addr.wing,
            bookcase: addr.bookcase,
            shelf: addr.shelf,
            volume: addr.volume,
            missing: false,
        });
        self.cursor = (self.cursor + 1) % DAILY_EXAMINED_CAP;
        true
    }

    pub fn set_missing_addr(&mut self, addr: &BookAddress, missing: bool) -> bool {
        let Some(df) = addr.floor.signed_diff_from(&self.day_origin_floor) else {
            return false;
        };
        let Some(dg) = addr.gallery.signed_diff_from(&self.day_origin_gallery) else {
            return false;
        };
        for slot in self.slots.iter_mut() {
            if let Some(s) = slot {
                if s.df == df
                    && s.dg == dg
                    && s.wing == addr.wing
                    && s.bookcase == addr.bookcase
                    && s.shelf == addr.shelf
                    && s.volume == addr.volume
                {
                    let changed = s.missing != missing;
                    s.missing = missing;
                    return changed;
                }
            }
        }
        self.slots[self.cursor] = Some(RelativeExaminedSlot {
            df,
            dg,
            wing: addr.wing,
            bookcase: addr.bookcase,
            shelf: addr.shelf,
            volume: addr.volume,
            missing,
        });
        self.cursor = (self.cursor + 1) % DAILY_EXAMINED_CAP;
        true
    }

    pub fn snapshot_for_chunk(
        &self,
        chunk_floor_low64: u64,
        chunk_gallery_low64: u64,
        player_floor: &LibraryAxis,
        player_gallery: &LibraryAxis,
        in_hand: &Option<SatchelBook>,
        satchel: &[Option<SatchelBook>; MAX_SATCHEL_SIZE],
    ) -> Vec<LocalExaminedBook> {
        let origin_f_low = self.day_origin_floor.low64();
        let origin_g_low = self.day_origin_gallery.low64();
        let chunk_f_start = chunk_floor_low64.wrapping_mul(CHUNK_FLOORS as u64);
        let chunk_g_start = chunk_gallery_low64.wrapping_mul(CHUNK_GALLERIES as u64);

        let mut out = Vec::new();
        for s in self.slots.iter().flatten() {
            let abs_f_low = origin_f_low.wrapping_add(s.df as u64);
            let abs_g_low = origin_g_low.wrapping_add(s.dg as u64);
            let lf = abs_f_low.wrapping_sub(chunk_f_start) as i64;
            let lg = abs_g_low.wrapping_sub(chunk_g_start) as i64;
            if (0..CHUNK_FLOORS).contains(&lf) && (0..CHUNK_GALLERIES).contains(&lg) {
                out.push(LocalExaminedBook {
                    local_floor: lf as u8,
                    local_gallery: lg as u8,
                    wing: s.wing,
                    bookcase: s.bookcase,
                    shelf: s.shelf,
                    volume: s.volume,
                    missing: s.missing,
                });
            }
        }

        // Any book currently held in hand or carried in the satchel is always missing from its shelf
        let pf_low = player_floor.low64();
        let pg_low = player_gallery.low64();
        for b in in_hand.iter().chain(satchel.iter().flatten()) {
            let Some(df) = b.address.floor.signed_diff_from(player_floor) else {
                continue;
            };
            let Some(dg) = b.address.gallery.signed_diff_from(player_gallery) else {
                continue;
            };
            let abs_f_low = pf_low.wrapping_add(df as u64);
            let abs_g_low = pg_low.wrapping_add(dg as u64);
            let lf = abs_f_low.wrapping_sub(chunk_f_start) as i64;
            let lg = abs_g_low.wrapping_sub(chunk_g_start) as i64;
            if (0..CHUNK_FLOORS).contains(&lf) && (0..CHUNK_GALLERIES).contains(&lg) {
                let mut updated = false;
                for existing in out.iter_mut() {
                    if existing.local_floor == lf as u8
                        && existing.local_gallery == lg as u8
                        && existing.wing == b.address.wing
                        && existing.bookcase == b.address.bookcase
                        && existing.shelf == b.address.shelf
                        && existing.volume == b.address.volume
                    {
                        existing.missing = true;
                        updated = true;
                        break;
                    }
                }
                if !updated {
                    out.push(LocalExaminedBook {
                        local_floor: lf as u8,
                        local_gallery: lg as u8,
                        wing: b.address.wing,
                        bookcase: b.address.bookcase,
                        shelf: b.address.shelf,
                        volume: b.address.volume,
                        missing: true,
                    });
                }
            }
        }

        out
    }
}

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameMode {
    #[default]
    Title,
    Playing,
    BookReader,
    ReturnSlot,
    Journal,
    Pause,
    Ascension,
}

#[derive(Debug, Clone)]
pub enum HoverTarget {
    Book {
        address: BookAddress,
        spine_text: [u8; 16],
        is_checked: bool,
    },
    ReturnSlot,
    Bed,
}

#[derive(Resource)]
pub struct GameSession {
    pub engine: BabelLibraryEngine,
    pub save: SaveData,
    pub autosave_timer: f32,
    pub toast_message: Option<(String, f32)>,
    pub fade_alpha: f32,
    pub fade_is_death: bool,
    pub fade_phase: FadePhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadePhase {
    None,
    FadingOut,
    Holding,
    FadingIn,
}

#[derive(Resource)]
pub struct PendingFadeAction {
    pub action: Option<FadeAction>,
    pub hold_timer: f32,
}

pub enum FadeAction {
    BedSleep,
    FatalFallRespawn,
    DawnReset,
}

/// Strictly static-size player state covering the full 29^1,312,000 Library (3,186,880 bits/axis).
#[derive(Resource)]
pub struct PlayerState {
    pub floor: LibraryAxis,
    pub gallery: LibraryAxis,
    /// Player offset relative to today's DailyExaminedBooks origin (O(1) hover checks!).
    pub day_rel_floor: i64,
    pub day_rel_gallery: i64,
    pub wing: Wing,
    pub local_x: f32,
    pub local_y: f32,
    pub local_z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub sensitivity: f32,
    pub walk_bob_phase: f32,
    pub footstep_half: bool,
    pub vel_y: f32,
    pub is_grounded: bool,
    pub hover: Option<HoverTarget>,

    pub is_falling: bool,
    pub fall_velocity: f32,
    pub air_vel_x: f32,
    pub air_vel_z: f32,
    pub fall_elapsed: f32,
    pub fall_distance_meters: f32,
    pub attract_time: f32,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            floor: LibraryAxis::midpoint_kiosk(),
            gallery: LibraryAxis::midpoint_kiosk(),
            day_rel_floor: 0,
            day_rel_gallery: 0,
            wing: Wing::West,
            local_x: -16.2,
            local_y: 0.0,
            local_z: 1.8,
            yaw: 0.0,
            pitch: 0.0,
            sensitivity: 0.0022,
            walk_bob_phase: 0.0,
            footstep_half: false,
            vel_y: 0.0,
            is_grounded: true,
            hover: None,
            is_falling: false,
            fall_velocity: 0.0,
            air_vel_x: 0.0,
            air_vel_z: 0.0,
            fall_elapsed: 0.0,
            fall_distance_meters: 0.0,
            attract_time: 0.0,
        }
    }
}

impl PlayerState {
    pub fn load_from_save(&mut self, save: &SaveData) {
        self.floor = save.position.floor.clone();
        self.gallery = save.position.gallery.clone();
        self.day_rel_floor = 0;
        self.day_rel_gallery = 0;
        self.wing = save.position.wing;
        let max_abs = if self.gallery.is_kiosk() {
            ROOM_OUTER - 0.5
        } else {
            WALL_OFFSET - 0.95
        };
        if self.floor.is_min() {
            self.local_x = save.position.local_x.clamp(-max_abs, max_abs);
            self.wing = if self.local_x < 0.0 {
                Wing::West
            } else {
                Wing::East
            };
        } else {
            let min_abs = CHASM_HALF_WIDTH + 0.5;
            let clamped_abs = save.position.local_x.abs().clamp(min_abs, max_abs);
            self.local_x = self.wing.sign() * clamped_abs;
        }
        self.local_y = 0.0;
        let min_z = if self.gallery.is_min() {
            -GALLERY_LENGTH * 0.5 + 0.58
        } else {
            -GALLERY_LENGTH * 0.49
        };
        let max_z = if self.gallery.is_max() {
            GALLERY_LENGTH * 0.5 - 0.58
        } else {
            GALLERY_LENGTH * 0.49
        };
        self.local_z = save.position.local_z.clamp(min_z, max_z);
        self.yaw = save.position.yaw;
        self.pitch = save.position.pitch;
        self.vel_y = 0.0;
        self.is_grounded = true;
        self.is_falling = false;
        self.fall_velocity = 0.0;
        self.air_vel_x = 0.0;
        self.air_vel_z = 0.0;
        self.fall_elapsed = 0.0;
        self.fall_distance_meters = 0.0;
    }

    pub fn step_floor(&mut self, delta: i64) {
        let actual = self.floor.saturating_add_i64(delta);
        self.day_rel_floor = self.day_rel_floor.saturating_add(actual);
    }

    pub fn step_gallery(&mut self, delta: i64) {
        let actual = self.gallery.saturating_add_i64(delta);
        self.day_rel_gallery = self.day_rel_gallery.saturating_add(actual);
    }

    pub fn is_fall_fatal(&self) -> bool {
        self.fall_distance_meters >= 11.0 || self.fall_velocity >= 15.0
    }

    pub fn is_at_chasm_edge(&self) -> bool {
        !self.floor.is_min() && (self.is_falling || self.local_x.abs() <= CHASM_HALF_WIDTH + 1.65)
    }
}

pub const MAX_FALLING_BOOKS: usize = 8;

#[derive(Clone, Copy)]
pub struct FallingBookState {
    pub active: bool,
    pub pos: Vec3,
    pub vel: Vec3,
    pub rot: Quat,
    pub ang_vel: Vec3,
    pub age: f32,
}

impl Default for FallingBookState {
    fn default() -> Self {
        Self {
            active: false,
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            rot: Quat::IDENTITY,
            ang_vel: Vec3::ZERO,
            age: 0.0,
        }
    }
}

/// Strictly static-size 8-slot pool of physically tumbling books dropped into the chasm.
#[derive(Resource)]
pub struct FallingBookPool {
    pub slots: [FallingBookState; MAX_FALLING_BOOKS],
    pub cursor: usize,
    pub last_floor_low64: u64,
    pub last_gallery_low64: u64,
    pub initialized_origin: bool,
}

impl Default for FallingBookPool {
    fn default() -> Self {
        Self {
            slots: [FallingBookState::default(); MAX_FALLING_BOOKS],
            cursor: 0,
            last_floor_low64: 0,
            last_gallery_low64: 0,
            initialized_origin: false,
        }
    }
}

impl FallingBookPool {
    pub fn clear(&mut self) {
        self.slots = [FallingBookState::default(); MAX_FALLING_BOOKS];
        self.initialized_origin = false;
    }

    pub fn toss_book(&mut self, origin: Vec3, velocity: Vec3, rot: Quat) {
        let spin_sign = if (self.cursor & 1) == 0 { 1.0 } else { -1.0 };
        self.slots[self.cursor] = FallingBookState {
            active: true,
            pos: origin,
            vel: velocity,
            rot,
            ang_vel: Vec3::new(3.2 * spin_sign, 1.8 * -spin_sign, 2.4 * spin_sign),
            age: 0.0,
        };
        self.cursor = (self.cursor + 1) % MAX_FALLING_BOOKS;
    }
}

#[derive(Component)]
pub struct HeldBookModel;

#[derive(Component)]
pub struct FallingBookEntity {
    pub slot: usize,
}

#[derive(Component)]
pub struct PlayerCamera;

#[derive(Component)]
pub struct SunLight;

#[derive(Component)]
pub struct FillSunLight;

#[derive(Component)]
pub struct PlayerFillLight;

#[derive(Component)]
pub struct ChunkGridRoot;

#[derive(Component)]
pub struct ChunkSubMesh;

#[derive(Resource)]
pub struct LibraryMaterials {
    pub overhead_bulbs: Handle<StandardMaterial>,
}

#[derive(Clone)]
pub struct ChunkMeshHandles {
    pub matte: Handle<Mesh>,
    pub metal: Handle<Mesh>,
    pub books: Handle<Mesh>,
    pub bulbs: Handle<Mesh>,
    pub warm_glow: Handle<Mesh>,
    pub has_warm: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TemplateKey {
    pub gallery_base_mod5: u8,
    pub lod: ChunkLod,
    pub bounds: ChunkBounds,
}

impl TemplateKey {
    fn canonical(gallery_base_mod5: u8, lod: ChunkLod, bounds: ChunkBounds) -> Self {
        Self {
            // MacroLod2 does not depend on gallery mod 5, so all share 1 single GPU mesh!
            gallery_base_mod5: if lod == ChunkLod::MacroLod2 {
                0
            } else {
                gallery_base_mod5
            },
            lod,
            bounds,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotVisual {
    Hidden,
    Template(TemplateKey),
    Custom {
        chunk_floor_low64: u64,
        chunk_gallery_low64: u64,
        revision: u64,
    },
}

pub struct ChunkGridSlot {
    pub is_macro: bool,
    pub df: i64,
    pub dg: i64,
    pub root: Entity,
    pub matte_ent: Entity,
    pub metal_ent: Entity,
    pub books_ent: Entity,
    pub bulbs_ent: Entity,
    pub warm_ent: Entity,
    pub visual: SlotVisual,
}

/// Zero-churn fixed-grid chunk renderer backed by shared GPU mesh templates.
/// Diving at 85,000 m/s requires ZERO mesh generation, ZERO GPU uploads, and ZERO entity spawns!
#[derive(Resource, Default)]
pub struct ChunkManager {
    pub slots: Vec<ChunkGridSlot>,
    pub empty_mesh: Option<Handle<Mesh>>,
    pub templates: HashMap<TemplateKey, ChunkMeshHandles>,
    #[cfg(not(target_arch = "wasm32"))]
    pub pending_templates: HashMap<TemplateKey, Task<BuiltChunkData>>,
    #[cfg(target_arch = "wasm32")]
    pub queued_templates: Vec<TemplateKey>,
    /// Only Lod0 chunks containing examined or missing books need custom meshes (bounded to nearby Lod0!).
    pub custom_cache: HashMap<(u64, u64), (u64, ChunkMeshHandles)>,
    #[cfg(not(target_arch = "wasm32"))]
    pub pending_custom: HashMap<(u64, u64), (u64, Task<BuiltChunkData>)>,
    pub custom_revision: u64,
}

impl ChunkManager {
    pub fn clear_all(&mut self, _commands: &mut Commands) {
        self.custom_cache.clear();
        #[cfg(not(target_arch = "wasm32"))]
        self.pending_custom.clear();
        self.custom_revision = self.custom_revision.wrapping_add(1);
    }

    pub fn mark_book_chunk_dirty(&mut self, floor: &LibraryAxis, gallery: &LibraryAxis) {
        let key = (floor.chunk_low64(), gallery.chunk_low64());
        self.custom_cache.remove(&key);
        #[cfg(not(target_arch = "wasm32"))]
        self.pending_custom.remove(&key);
        self.custom_revision = self.custom_revision.wrapping_add(1);
    }

    pub fn mark_all_lod0_dirty(&mut self) {
        self.custom_cache.clear();
        #[cfg(not(target_arch = "wasm32"))]
        self.pending_custom.clear();
        self.custom_revision = self.custom_revision.wrapping_add(1);
    }
}

#[derive(Component)]
pub struct AnalogClockRig {
    pub wing: Wing,
}

#[derive(Component)]
pub struct ClockHourHand {
    pub wing: Wing,
}

#[derive(Component)]
pub struct ClockMinuteHand {
    pub wing: Wing,
}

#[derive(Component)]
pub struct ClockSecondHand {
    pub wing: Wing,
}

pub fn setup_world_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut chunk_mgr: ResMut<ChunkManager>,
) {
    let matte = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.84,
        metallic: 0.04,
        ..default()
    });
    let metal = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.42,
        metallic: 0.72,
        ..default()
    });
    let books = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.72,
        metallic: 0.06,
        ..default()
    });
    let overhead_bulbs = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.98, 0.92),
        emissive: LinearRgba::rgb(2.6, 2.45, 2.15),
        unlit: false,
        ..default()
    });
    let warm_glow = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.76, 0.35),
        emissive: LinearRgba::rgb(2.4, 1.45, 0.45),
        ..default()
    });

    commands.insert_resource(LibraryMaterials {
        overhead_bulbs: overhead_bulbs.clone(),
    });

    // Spawn the strictly fixed 13x13 chunk grid slots once on startup (zero runtime entity churn!)
    // Placeholder mesh MUST have valid vertex attributes & non-zero vertex size for Bevy 0.15's mesh allocator.
    let mut placeholder = Mesh::new(
        bevy::render::mesh::PrimitiveTopology::TriangleList,
        bevy::render::render_asset::RenderAssetUsages::RENDER_WORLD,
    );
    placeholder.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0_f32; 3]; 3]);
    placeholder.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0_f32, 1.0, 0.0]; 3]);
    placeholder.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0_f32; 2]; 3]);
    placeholder.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0_f32; 4]; 3]);
    placeholder.insert_indices(bevy::render::mesh::Indices::U32(vec![0, 0, 0]));
    let empty_mesh = meshes.add(placeholder);
    // Explicit full-chunk bounding boxes so Bevy frustum culling never uses empty_mesh's (0,0,0) Aabb
    // after swapping shared GPU template Mesh3d handles!
    let fine_aabb = bevy::render::primitives::Aabb::from_min_max(
        Vec3::new(-30.0, -0.5, -6.0),
        Vec3::new(30.0, 17.5, 36.0),
    );
    let macro_aabb = bevy::render::primitives::Aabb::from_min_max(
        Vec3::new(-30.0, -0.5, -6.0),
        Vec3::new(30.0, 68.0, 76.0),
    );
    chunk_mgr.empty_mesh = Some(empty_mesh.clone());
    chunk_mgr.slots.clear();

    let mut spawn_grid_slot =
        |is_macro: bool, df: i64, dg: i64, aabb: bevy::render::primitives::Aabb| {
            let mut matte_ent = Entity::PLACEHOLDER;
            let mut metal_ent = Entity::PLACEHOLDER;
            let mut books_ent = Entity::PLACEHOLDER;
            let mut bulbs_ent = Entity::PLACEHOLDER;
            let mut warm_ent = Entity::PLACEHOLDER;
            let root = commands
                .spawn((Transform::default(), Visibility::Hidden, ChunkGridRoot))
                .with_children(|parent| {
                    matte_ent = parent
                        .spawn((
                            Mesh3d(empty_mesh.clone()),
                            MeshMaterial3d(matte.clone()),
                            aabb,
                            ChunkSubMesh,
                        ))
                        .id();
                    metal_ent = parent
                        .spawn((
                            Mesh3d(empty_mesh.clone()),
                            MeshMaterial3d(metal.clone()),
                            aabb,
                            ChunkSubMesh,
                        ))
                        .id();
                    books_ent = parent
                        .spawn((
                            Mesh3d(empty_mesh.clone()),
                            MeshMaterial3d(books.clone()),
                            aabb,
                            ChunkSubMesh,
                        ))
                        .id();
                    bulbs_ent = parent
                        .spawn((
                            Mesh3d(empty_mesh.clone()),
                            MeshMaterial3d(overhead_bulbs.clone()),
                            aabb,
                            ChunkSubMesh,
                        ))
                        .id();
                    warm_ent = parent
                        .spawn((
                            Mesh3d(empty_mesh.clone()),
                            MeshMaterial3d(warm_glow.clone()),
                            Visibility::Hidden,
                            aabb,
                            ChunkSubMesh,
                        ))
                        .id();
                })
                .id();
            chunk_mgr.slots.push(ChunkGridSlot {
                is_macro,
                df,
                dg,
                root,
                matte_ent,
                metal_ent,
                books_ent,
                bulbs_ent,
                warm_ent,
                visual: SlotVisual::Hidden,
            });
        };

    // 1. Inner fine grid: 12x6 = 72 fine (4x4) chunks aligned exactly to the central 3x3 macro cells
    for fine_f in -4..8_i64 {
        for fine_g in -2..4_i64 {
            spawn_grid_slot(false, fine_f, fine_g, fine_aabb);
        }
    }

    // 2. Outer macro grid: 16x8 super-chunks extending >= 400m in every direction (up, down, N, S)
    //    Skip only invisible far-diagonal corners (> 405m from cell 0) to keep draw calls tiny!
    for dmf in -MACRO_RADIUS_Y..=MACRO_RADIUS_Y {
        for dmg in -MACRO_RADIUS_Z..=MACRO_RADIUS_Z {
            if dmf.abs() <= 1 && dmg.abs() <= 1 {
                continue;
            }
            let min_dy = (dmf.abs() - 1).max(0) as f32 * (MACRO_FLOORS as f32 * FLOOR_HEIGHT);
            let min_dz = (dmg.abs() - 1).max(0) as f32 * (MACRO_GALLERIES as f32 * GALLERY_LENGTH);
            if min_dy * min_dy + min_dz * min_dz > 405.0 * 405.0 {
                continue;
            }
            spawn_grid_slot(true, dmf, dmg, macro_aabb);
        }
    }

    // Pre-warm all 10 core interior Lod0/Lod1 GPU templates + MacroLod2 immediately at startup.
    // On wasm32 (popped from back), put MacroLod2 last so the full 400m abyss renders first!
    let interior = ChunkBounds::default();
    let bottom = ChunkBounds {
        has_bottom: true,
        ..default()
    };
    let mut prewarm_keys = Vec::with_capacity(12);
    for m in 0..5u8 {
        prewarm_keys.push(TemplateKey::canonical(m, ChunkLod::Lod0, interior));
    }
    for m in 0..5u8 {
        prewarm_keys.push(TemplateKey::canonical(m, ChunkLod::Lod1, interior));
    }
    prewarm_keys.push(TemplateKey::canonical(0, ChunkLod::MacroLod2, bottom));
    prewarm_keys.push(TemplateKey::canonical(0, ChunkLod::MacroLod2, interior));
    #[cfg(not(target_arch = "wasm32"))]
    {
        let pool = AsyncComputeTaskPool::get();
        for tk in prewarm_keys {
            let task = pool.spawn(async move {
                build_chunk_data(tk.gallery_base_mod5, tk.lod, tk.bounds, &[])
            });
            chunk_mgr.pending_templates.insert(tk, task);
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        chunk_mgr.queued_templates.extend(prewarm_keys);
    }

    // Reusable live 3D analog clock hand assemblies (one for West Wing, one for East Wing)
    let hand_dark_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.07, 0.07),
        perceptual_roughness: 0.4,
        metallic: 0.5,
        ..default()
    });
    let hand_brass_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.76, 0.22, 0.16),
        perceptual_roughness: 0.35,
        metallic: 0.4,
        ..default()
    });
    let hub_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.72, 0.52, 0.20),
        perceptual_roughness: 0.3,
        metallic: 0.8,
        ..default()
    });
    let hour_mesh = meshes.add(Cuboid::new(0.010, 0.165, 0.028));
    let min_mesh = meshes.add(Cuboid::new(0.010, 0.245, 0.019));
    let sec_mesh = meshes.add(Cuboid::new(0.008, 0.265, 0.009));
    let hub_mesh = meshes.add(Cuboid::new(0.048, 0.036, 0.036));

    for wing in [Wing::West, Wing::East] {
        let inward = -wing.sign(); // points away from wall toward viewer
        commands
            .spawn((
                Transform::default(),
                Visibility::Hidden,
                AnalogClockRig { wing },
            ))
            .with_children(|rig| {
                rig.spawn((
                    Mesh3d(hub_mesh.clone()),
                    MeshMaterial3d(hub_mat.clone()),
                    Transform::from_xyz(inward * 0.022, 0.0, 0.0),
                ));
                rig.spawn((
                    Transform::from_xyz(inward * 0.006, 0.0, 0.0),
                    Visibility::default(),
                    ClockHourHand { wing },
                ))
                .with_children(|p| {
                    p.spawn((
                        Mesh3d(hour_mesh.clone()),
                        MeshMaterial3d(hand_dark_mat.clone()),
                        Transform::from_xyz(0.0, 0.068, 0.0),
                    ));
                });
                rig.spawn((
                    Transform::from_xyz(inward * 0.020, 0.0, 0.0),
                    Visibility::default(),
                    ClockMinuteHand { wing },
                ))
                .with_children(|p| {
                    p.spawn((
                        Mesh3d(min_mesh.clone()),
                        MeshMaterial3d(hand_dark_mat.clone()),
                        Transform::from_xyz(0.0, 0.102, 0.0),
                    ));
                });
                rig.spawn((
                    Transform::from_xyz(inward * 0.032, 0.0, 0.0),
                    Visibility::default(),
                    ClockSecondHand { wing },
                ))
                .with_children(|p| {
                    p.spawn((
                        Mesh3d(sec_mesh.clone()),
                        MeshMaterial3d(hand_brass_mat.clone()),
                        Transform::from_xyz(0.0, 0.095, 0.0),
                    ));
                });
            });
    }

    commands.insert_resource(AmbientLight {
        color: Color::srgb(1.0, 0.97, 0.91),
        brightness: 1120.0,
    });

    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.97, 0.91),
            illuminance: 3260.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(10.0, 40.0, 14.0).looking_at(Vec3::ZERO, Vec3::Y),
        SunLight,
    ));

    // Opposing global fill light so West/East wings and walls stay evenly lit with zero point-light hotspots
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.98, 0.94, 0.86),
            illuminance: 2140.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(-10.0, 34.0, -14.0).looking_at(Vec3::ZERO, Vec3::Y),
        FillSunLight,
    ));

    let book_cover_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(
            UNIFORM_BOOK_COLOR[0],
            UNIFORM_BOOK_COLOR[1],
            UNIFORM_BOOK_COLOR[2],
        ),
        perceptual_roughness: 0.72,
        metallic: 0.06,
        ..default()
    });
    let book_pages_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.92, 0.87, 0.76),
        perceptual_roughness: 0.88,
        metallic: 0.0,
        ..default()
    });
    let cover_mesh = meshes.add(Cuboid::new(0.22, 0.31, 0.044));
    let pages_mesh = meshes.add(Cuboid::new(0.205, 0.295, 0.036));

    // Pre-spawn strictly static pool of 8 tumbling falling-book entities
    for slot in 0..MAX_FALLING_BOOKS {
        commands
            .spawn((
                Transform::default(),
                Visibility::Hidden,
                FallingBookEntity { slot },
            ))
            .with_children(|b| {
                b.spawn((
                    Mesh3d(cover_mesh.clone()),
                    MeshMaterial3d(book_cover_mat.clone()),
                ));
                b.spawn((
                    Mesh3d(pages_mesh.clone()),
                    MeshMaterial3d(book_pages_mat.clone()),
                    Transform::from_xyz(0.012, 0.0, 0.0),
                ));
            });
    }

    let fog_backdrop_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        unlit: true,
        fog_enabled: true,
        cull_mode: Some(bevy::render::render_resource::Face::Front),
        ..default()
    });
    let fog_backdrop_mesh = meshes.add(Cuboid::new(1400.0, 1400.0, 1400.0));

    commands
        .spawn((
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection {
                fov: 70.0_f32.to_radians(),
                near: 0.08,
                far: 1500.0,
                ..default()
            }),
            DistanceFog {
                color: Color::srgb(0.85, 0.80, 0.72),
                falloff: FogFalloff::Linear {
                    start: 70.0,
                    end: 345.0,
                },
                ..default()
            },
            Transform::from_xyz(-16.2, EYE_HEIGHT, 1.8),
            PlayerCamera,
        ))
        .with_children(|parent| {
            // Unlit fog-backdrop cube parented to camera (inner faces at 700m > fog end) so the
            // empty abyss passes through the exact same PBR fog + TonyMcMapface tonemapping pass
            // as distant chunks — eliminating the untonemapped ClearColor vs tonemapped fog seam!
            parent.spawn((
                Mesh3d(fog_backdrop_mesh),
                MeshMaterial3d(fog_backdrop_mat),
                bevy::render::view::NoFrustumCulling,
            ));

            // Soft night-only proximity light with large radius to prevent close-wall blowout
            parent.spawn((
                PointLight {
                    color: Color::srgb(0.92, 0.88, 0.80),
                    intensity: 0.0,
                    range: 12.0,
                    radius: 1.5,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_xyz(0.0, 0.25, 0.0),
                PlayerFillLight,
            ));

            // First-person held volume rendered in the player's right hand when in_hand is Some
            parent
                .spawn((
                    Transform::from_xyz(0.30, -0.25, -0.52)
                        .with_rotation(Quat::from_euler(EulerRot::YXZ, -0.35, -0.22, 0.14)),
                    Visibility::Hidden,
                    HeldBookModel,
                ))
                .with_children(|b| {
                    b.spawn((
                        Mesh3d(cover_mesh.clone()),
                        MeshMaterial3d(book_cover_mat.clone()),
                    ));
                    b.spawn((
                        Mesh3d(pages_mesh.clone()),
                        MeshMaterial3d(book_pages_mat.clone()),
                        Transform::from_xyz(0.012, 0.0, 0.0),
                    ));
                });
        });
}

#[derive(Resource, Default)]
pub struct CursorReleaseState {
    pub released_by_os: bool,
    pub just_relocked: bool,
    #[cfg(target_arch = "wasm32")]
    pub pointer_locked: bool,
    #[cfg(target_arch = "wasm32")]
    pub was_pointer_locked: bool,
}

#[cfg(target_arch = "wasm32")]
pub fn request_web_pointer_lock() {
    use wasm_bindgen::JsCast;
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        if let Some(canvas) = doc.get_element_by_id("bevy-canvas") {
            if let Ok(html) = canvas.clone().dyn_into::<web_sys::HtmlElement>() {
                let _ = html.focus();
            }
            if doc.pointer_lock_element().is_none() {
                canvas.request_pointer_lock();
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn request_web_pointer_lock() {}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Resource)]
pub struct FramePacer {
    pub target_fps: f64,
    pub next_frame_deadline: Instant,
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for FramePacer {
    fn default() -> Self {
        Self {
            target_fps: 59.0,
            next_frame_deadline: Instant::now(),
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Resource, Default)]
pub struct FramePacer;

#[cfg(not(target_arch = "wasm32"))]
pub fn update_refresh_rate_cap_system(
    mut pacer: ResMut<FramePacer>,
    primary_monitors: Query<&Monitor, With<PrimaryMonitor>>,
    all_monitors: Query<&Monitor>,
) {
    let monitor = primary_monitors
        .get_single()
        .ok()
        .or_else(|| all_monitors.iter().next());

    if let Some(m) = monitor {
        if let Some(mhz) = m.refresh_rate_millihertz {
            let hz = (mhz as f64 / 1000.0).round();
            let cap = (hz - 1.0).max(24.0);
            if (pacer.target_fps - cap).abs() > 0.1 {
                pacer.target_fps = cap;
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn update_refresh_rate_cap_system() {}

#[cfg(not(target_arch = "wasm32"))]
pub fn frame_pacer_system(mut pacer: ResMut<FramePacer>) {
    let frame_duration = Duration::from_secs_f64(1.0 / pacer.target_fps.max(24.0));
    let now = Instant::now();

    if pacer.next_frame_deadline > now {
        let remaining = pacer.next_frame_deadline - now;
        let spin_margin = Duration::from_micros(1500);
        if remaining > spin_margin {
            std::thread::sleep(remaining - spin_margin);
        }
        while Instant::now() < pacer.next_frame_deadline {
            std::hint::spin_loop();
        }
        pacer.next_frame_deadline += frame_duration;
    } else {
        pacer.next_frame_deadline = now + frame_duration;
    }
}

#[cfg(target_arch = "wasm32")]
pub fn frame_pacer_system() {}

#[cfg(not(target_arch = "wasm32"))]
pub fn sync_cursor_grab_system(
    mode: Res<State<GameMode>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut focus_events: EventReader<WindowFocused>,
    mut cursor_state: ResMut<CursorReleaseState>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let Ok(mut window) = windows.get_single_mut() else {
        return;
    };

    cursor_state.just_relocked = false;

    for ev in focus_events.read() {
        if !ev.focused {
            cursor_state.released_by_os = true;
        }
    }

    if keys.just_pressed(KeyCode::SuperLeft) || keys.just_pressed(KeyCode::SuperRight) {
        cursor_state.released_by_os = true;
    }

    if *mode.get() != GameMode::Playing {
        cursor_state.released_by_os = false;
    } else if cursor_state.released_by_os
        && window.focused
        && (mouse.just_pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Right))
    {
        cursor_state.released_by_os = false;
        cursor_state.just_relocked = true;
    }

    let should_lock =
        *mode.get() == GameMode::Playing && window.focused && !cursor_state.released_by_os;

    if should_lock {
        if window.cursor_options.grab_mode != CursorGrabMode::Locked {
            window.cursor_options.grab_mode = CursorGrabMode::Locked;
            window.cursor_options.visible = false;
        }
    } else if window.cursor_options.grab_mode != CursorGrabMode::None
        || !window.cursor_options.visible
    {
        window.cursor_options.grab_mode = CursorGrabMode::None;
        window.cursor_options.visible = true;
    }
}

#[cfg(target_arch = "wasm32")]
pub fn sync_cursor_grab_system(
    mode: Res<State<GameMode>>,
    mut focus_events: EventReader<WindowFocused>,
    mut cursor_state: ResMut<CursorReleaseState>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    use std::cell::Cell;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;

    thread_local! {
        static WANTS_POINTER_LOCK: Cell<bool> = const { Cell::new(false) };
        static LOCK_LISTENER_ATTACHED: Cell<bool> = const { Cell::new(false) };
    }

    for _ in focus_events.read() {}

    let Ok(mut window) = windows.get_single_mut() else {
        return;
    };

    cursor_state.just_relocked = false;

    let doc = web_sys::window().and_then(|w| w.document());
    if !LOCK_LISTENER_ATTACHED.with(|c| c.get()) {
        if let Some(canvas) = doc.as_ref().and_then(|d| d.get_element_by_id("bevy-canvas")) {
            // Must listen to "pointerdown" (not "mousedown"): winit calls preventDefault() on
            // pointerdown when prevent_default_event_handling is true, which suppresses mousedown!
            let cb = Closure::<dyn FnMut()>::new(|| {
                if WANTS_POINTER_LOCK.with(|c| c.get()) {
                    request_web_pointer_lock();
                }
            });
            let _ =
                canvas.add_event_listener_with_callback("pointerdown", cb.as_ref().unchecked_ref());
            cb.forget();
            LOCK_LISTENER_ATTACHED.with(|c| c.set(true));
        }
    }

    let pointer_locked = doc
        .as_ref()
        .and_then(|d| d.pointer_lock_element())
        .is_some();

    // Keep winit's grab_mode at None on wasm32 so winit never fights our direct pointer-lock
    // calls with duplicate requestPointerLock()/exitPointerLock() calls inside rAF.
    if window.cursor_options.grab_mode != CursorGrabMode::None {
        window.cursor_options.grab_mode = CursorGrabMode::None;
    }

    let cur_mode = *mode.get();
    cursor_state.pointer_locked = pointer_locked;

    match cur_mode {
        GameMode::Title => {
            WANTS_POINTER_LOCK.with(|c| c.set(false));
            cursor_state.released_by_os = false;
            cursor_state.was_pointer_locked = false;
            if pointer_locked {
                if let Some(d) = doc {
                    d.exit_pointer_lock();
                }
                cursor_state.pointer_locked = false;
            }
            if !window.cursor_options.visible {
                window.cursor_options.visible = true;
            }
        }
        GameMode::Playing => {
            WANTS_POINTER_LOCK.with(|c| c.set(true));
            if pointer_locked {
                if !cursor_state.was_pointer_locked {
                    cursor_state.just_relocked = true;
                }
                cursor_state.released_by_os = false;
                if window.cursor_options.visible {
                    window.cursor_options.visible = false;
                }
            } else {
                cursor_state.released_by_os = true;
                if !window.cursor_options.visible {
                    window.cursor_options.visible = true;
                }
            }
            cursor_state.was_pointer_locked = pointer_locked;
        }
        // In-game modals (BookReader, ReturnSlot, Journal, Pause, Ascension):
        // Keep browser pointer lock active and drive our software cursor instead of
        // calling exit_pointer_lock() (avoids Chrome/Firefox 1.25s relock cooldown!).
        // If the user explicitly pressed Esc, pointer_locked is false and the real
        // browser cursor works natively on modal buttons.
        _ => {
            WANTS_POINTER_LOCK.with(|c| c.set(false));
            cursor_state.released_by_os = !pointer_locked;
            cursor_state.was_pointer_locked = pointer_locked;
            let want_visible = !pointer_locked;
            if window.cursor_options.visible != want_visible {
                window.cursor_options.visible = want_visible;
            }
        }
    }
}

fn upload_built_chunk(
    built: BuiltChunkData,
    meshes: &mut Assets<Mesh>,
    empty_mesh: &Handle<Mesh>,
) -> ChunkMeshHandles {
    let add_or_empty = |m: Mesh, meshes: &mut Assets<Mesh>| {
        if m.count_vertices() > 0 {
            meshes.add(m)
        } else {
            empty_mesh.clone()
        }
    };
    let has_warm = built.warm_glow_mesh.count_vertices() > 0;
    ChunkMeshHandles {
        matte: add_or_empty(built.matte_mesh, meshes),
        metal: add_or_empty(built.metal_mesh, meshes),
        books: add_or_empty(built.books_mesh, meshes),
        bulbs: add_or_empty(built.overhead_bulbs_mesh, meshes),
        warm_glow: add_or_empty(built.warm_glow_mesh, meshes),
        has_warm,
    }
}

fn apply_handles_to_slot(
    slot: &ChunkGridSlot,
    handles: &ChunkMeshHandles,
    mesh_q: &mut Query<(&mut Mesh3d, &mut Visibility), (With<ChunkSubMesh>, Without<ChunkGridRoot>)>,
) {
    if let Ok((mut m, _)) = mesh_q.get_mut(slot.matte_ent) {
        m.0 = handles.matte.clone();
    }
    if let Ok((mut m, _)) = mesh_q.get_mut(slot.metal_ent) {
        m.0 = handles.metal.clone();
    }
    if let Ok((mut m, _)) = mesh_q.get_mut(slot.books_ent) {
        m.0 = handles.books.clone();
    }
    if let Ok((mut m, _)) = mesh_q.get_mut(slot.bulbs_ent) {
        m.0 = handles.bulbs.clone();
    }
    if let Ok((mut m, mut vis)) = mesh_q.get_mut(slot.warm_ent) {
        m.0 = handles.warm_glow.clone();
        *vis = if handles.has_warm {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn stream_chunks_system(
    player: Res<PlayerState>,
    session: Res<GameSession>,
    daily_examined: Res<DailyExaminedBooks>,
    mut chunk_mgr: ResMut<ChunkManager>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut root_q: Query<(&mut Transform, &mut Visibility), (With<ChunkGridRoot>, Without<ChunkSubMesh>)>,
    mut mesh_q: Query<(&mut Mesh3d, &mut Visibility), (With<ChunkSubMesh>, Without<ChunkGridRoot>)>,
) {
    let Some(empty_mesh) = chunk_mgr.empty_mesh.clone() else {
        return;
    };

    let center_cf = player.floor.chunk_low64();
    let center_cg = player.gallery.chunk_low64();
    let in_chunk_g = player.gallery.in_chunk_offset() as i64;
    let in_macro_f = (player.floor.low64() & 15) as i64; // 0..15 (aligned to MACRO_FLOORS = 16)
    let in_macro_g = (player.gallery.low64() & 7) as i64; // 0..7  (aligned to MACRO_GALLERIES = 8)
    let in_macro_cf = in_macro_f / CHUNK_FLOORS; // 0..3
    let in_macro_cg = in_macro_g / CHUNK_GALLERIES; // 0..1
    let center_chunk_gal_mod5 =
        ((player.gallery.mod5() as i64 - in_chunk_g).rem_euclid(5)) as u8;

    // 1. Poll finished background template builds (native) or build up to 2/frame (single-threaded wasm)
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut done_templates: Vec<(TemplateKey, BuiltChunkData)> = Vec::new();
        for (&tk, task) in chunk_mgr.pending_templates.iter_mut() {
            if let Some(built) = block_on(poll_once(task)) {
                done_templates.push((tk, built));
            }
        }
        for (tk, built) in done_templates {
            chunk_mgr.pending_templates.remove(&tk);
            let handles = upload_built_chunk(built, &mut meshes, &empty_mesh);
            chunk_mgr.templates.insert(tk, handles);
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        for _ in 0..2 {
            let Some(tk) = chunk_mgr.queued_templates.pop() else {
                break;
            };
            if chunk_mgr.templates.contains_key(&tk) {
                continue;
            }
            let built = build_chunk_data(tk.gallery_base_mod5, tk.lod, tk.bounds, &[]);
            let handles = upload_built_chunk(built, &mut meshes, &empty_mesh);
            chunk_mgr.templates.insert(tk, handles);
        }
    }

    // 2. Poll any finished custom Lod0 chunk builds (native)
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut done_custom: Vec<((u64, u64), u64, BuiltChunkData)> = Vec::new();
        for (&key, (rev, task)) in chunk_mgr.pending_custom.iter_mut() {
            if let Some(built) = block_on(poll_once(task)) {
                done_custom.push((key, *rev, built));
            }
        }
        for (key, rev, built) in done_custom {
            chunk_mgr.pending_custom.remove(&key);
            if rev == chunk_mgr.custom_revision {
                let handles = upload_built_chunk(built, &mut meshes, &empty_mesh);
                chunk_mgr.custom_cache.insert(key, (rev, handles));
            }
        }
    }

    // Prune distant custom Lod0 chunks so GPU memory remains strictly bounded
    chunk_mgr.custom_cache.retain(|&(cf, cg), _| {
        let df = (cf.wrapping_sub(center_cf) as i64).abs();
        let dg = (cg.wrapping_sub(center_cg) as i64).abs();
        df <= 2 && dg <= 2
    });
    #[cfg(not(target_arch = "wasm32"))]
    chunk_mgr.pending_custom.retain(|&(cf, cg), _| {
        let df = (cf.wrapping_sub(center_cf) as i64).abs();
        let dg = (cg.wrapping_sub(center_cg) as i64).abs();
        df <= 2 && dg <= 2
    });

    let floor_dist_min = player.floor.dist_from_min();
    let floor_dist_max = player.floor.dist_from_max();
    let gal_dist_min = player.gallery.dist_from_min();
    let gal_dist_max = player.gallery.dist_from_max();
    let cur_rev = chunk_mgr.custom_revision;

    // 3. Update all fixed fine + macro grid slots in-place (zero spawns/despawns, zero builds during dives!)
    let mut new_template_tasks: Vec<TemplateKey> = Vec::new();
    let mut new_custom_tasks: Vec<((u64, u64), u8, ChunkBounds, Vec<LocalExaminedBook>)> =
        Vec::new();

    for i in 0..chunk_mgr.slots.len() {
        let is_macro = chunk_mgr.slots[i].is_macro;
        let df = chunk_mgr.slots[i].df;
        let dg = chunk_mgr.slots[i].dg;
        let root_ent = chunk_mgr.slots[i].root;

        let (rel_f_start, rel_f_end, rel_g_start, rel_g_end) = if is_macro {
            let fs = df * MACRO_FLOORS - in_macro_f;
            let gs = dg * MACRO_GALLERIES - in_macro_g;
            (fs, fs + MACRO_FLOORS - 1, gs, gs + MACRO_GALLERIES - 1)
        } else {
            let fs = df * CHUNK_FLOORS - in_macro_f;
            let gs = dg * CHUNK_GALLERIES - in_macro_g;
            (fs, fs + CHUNK_FLOORS - 1, gs, gs + CHUNK_GALLERIES - 1)
        };

        let out_y = (rel_f_start < 0
            && floor_dist_min.is_some_and(|d| rel_f_start.unsigned_abs() > d))
            || (rel_f_end > 0 && floor_dist_max.is_some_and(|d| (rel_f_end as u64) > d));

        let out_z = (rel_g_start < 0
            && gal_dist_min.is_some_and(|d| rel_g_start.unsigned_abs() > d))
            || (rel_g_end > 0 && gal_dist_max.is_some_and(|d| (rel_g_end as u64) > d));

        let Ok((mut root_tf, mut root_vis)) = root_q.get_mut(root_ent) else {
            continue;
        };

        if out_y || out_z {
            *root_vis = Visibility::Hidden;
            chunk_mgr.slots[i].visual = SlotVisual::Hidden;
            continue;
        }

        let world_y = rel_f_start as f32 * FLOOR_HEIGHT;
        let world_z = rel_g_start as f32 * GALLERY_LENGTH;
        root_tf.translation = Vec3::new(0.0, world_y, world_z);

        let has_bottom =
            floor_dist_min.is_some_and(|d| rel_f_start <= 0 && rel_f_start.unsigned_abs() == d);
        let has_top = floor_dist_max.is_some_and(|d| rel_f_end >= 0 && (rel_f_end as u64) == d);
        let has_north_end =
            gal_dist_min.is_some_and(|d| rel_g_start <= 0 && rel_g_start.unsigned_abs() == d);
        let has_south_end =
            gal_dist_max.is_some_and(|d| rel_g_end >= 0 && (rel_g_end as u64) == d);

        let rel_cf = df - in_macro_cf;
        let rel_cg = dg - in_macro_cg;

        let lod = if is_macro {
            ChunkLod::MacroLod2
        } else if (rel_cf == 0 && rel_cg.abs() <= 1) || (rel_cf.abs() == 1 && rel_cg == 0) {
            ChunkLod::Lod0
        } else {
            // Render all remaining inner 72 fine slots at Lod1 (full balusters + bookcase frames
            // >= 67m vertically and >= 80m horizontally, where 5cm balusters are sub-pixel!)
            ChunkLod::Lod1
        };

        let gal_mod5 = if is_macro {
            0
        } else {
            ((center_chunk_gal_mod5 as i64 + rel_cg * CHUNK_GALLERIES).rem_euclid(5)) as u8
        };
        let bounds = ChunkBounds {
            has_bottom,
            has_top,
            has_north_end,
            has_south_end,
        };
        let tk = TemplateKey::canonical(gal_mod5, lod, bounds);

        // Check if this nearby Lod0 chunk has examined or missing books needing a custom mesh
        let mut handled_custom = false;
        if lod == ChunkLod::Lod0 {
            let cf = center_cf.wrapping_add(rel_cf as u64);
            let cg = center_cg.wrapping_add(rel_cg as u64);
            let local_examined = daily_examined.snapshot_for_chunk(
                cf,
                cg,
                &player.floor,
                &player.gallery,
                &session.save.in_hand,
                &session.save.satchel,
            );
            if !local_examined.is_empty() {
                let target_vis = SlotVisual::Custom {
                    chunk_floor_low64: cf,
                    chunk_gallery_low64: cg,
                    revision: cur_rev,
                };
                if chunk_mgr.slots[i].visual == target_vis {
                    *root_vis = Visibility::Visible;
                    handled_custom = true;
                } else if let Some((rev, handles)) = chunk_mgr.custom_cache.get(&(cf, cg)) {
                    if *rev == cur_rev {
                        apply_handles_to_slot(&chunk_mgr.slots[i], handles, &mut mesh_q);
                        chunk_mgr.slots[i].visual = target_vis;
                        *root_vis = Visibility::Visible;
                        handled_custom = true;
                    }
                }
                if !handled_custom {
                    #[cfg(not(target_arch = "wasm32"))]
                    let already_pending = chunk_mgr.pending_custom.contains_key(&(cf, cg));
                    #[cfg(target_arch = "wasm32")]
                    let already_pending = false;
                    if !already_pending {
                        new_custom_tasks.push(((cf, cg), gal_mod5, bounds, local_examined));
                    }
                }
            }
        }

        if handled_custom {
            continue;
        }

        // Standard template path (100% cache hit during diving!)
        if chunk_mgr.slots[i].visual == SlotVisual::Template(tk) {
            *root_vis = Visibility::Visible;
            continue;
        }

        if let Some(handles) = chunk_mgr.templates.get(&tk) {
            apply_handles_to_slot(&chunk_mgr.slots[i], handles, &mut mesh_q);
            chunk_mgr.slots[i].visual = SlotVisual::Template(tk);
            *root_vis = Visibility::Visible;
        } else {
            #[cfg(not(target_arch = "wasm32"))]
            let already_pending = chunk_mgr.pending_templates.contains_key(&tk);
            #[cfg(target_arch = "wasm32")]
            let already_pending = chunk_mgr.queued_templates.contains(&tk);
            if !already_pending && !new_template_tasks.contains(&tk) {
                new_template_tasks.push(tk);
            }
            // Fall back to cached interior template of same LOD until boundary template finishes (~1ms)
            let fallback_tk = TemplateKey::canonical(gal_mod5, lod, ChunkBounds::default());
            if let Some(handles) = chunk_mgr.templates.get(&fallback_tk) {
                if chunk_mgr.slots[i].visual != SlotVisual::Template(fallback_tk) {
                    apply_handles_to_slot(&chunk_mgr.slots[i], handles, &mut mesh_q);
                    chunk_mgr.slots[i].visual = SlotVisual::Template(fallback_tk);
                }
                *root_vis = Visibility::Visible;
            } else {
                *root_vis = Visibility::Hidden;
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let pool = AsyncComputeTaskPool::get();
        for tk in new_template_tasks {
            let task = pool.spawn(async move {
                build_chunk_data(tk.gallery_base_mod5, tk.lod, tk.bounds, &[])
            });
            chunk_mgr.pending_templates.insert(tk, task);
        }

        for (key, gal_mod5, bounds, local_examined) in new_custom_tasks {
            let task = pool.spawn(async move {
                build_chunk_data(gal_mod5, ChunkLod::Lod0, bounds, &local_examined)
            });
            chunk_mgr.pending_custom.insert(key, (cur_rev, task));
        }
    }

    #[cfg(target_arch = "wasm32")]
    {
        for tk in new_template_tasks {
            if !chunk_mgr.queued_templates.contains(&tk) {
                chunk_mgr.queued_templates.push(tk);
            }
        }
        for (key, gal_mod5, bounds, local_examined) in new_custom_tasks {
            let built = build_chunk_data(gal_mod5, ChunkLod::Lod0, bounds, &local_examined);
            let handles = upload_built_chunk(built, &mut meshes, &empty_mesh);
            chunk_mgr.custom_cache.insert(key, (cur_rev, handles));
        }
    }
}

fn perform_daily_reset(
    player: &mut PlayerState,
    daily_examined: &mut DailyExaminedBooks,
    chunk_mgr: &mut ChunkManager,
    falling_books: &mut FallingBookPool,
) {
    if daily_examined.reset_daily_at(&player.floor, &player.gallery) {
        chunk_mgr.mark_all_lod0_dirty();
    }
    player.day_rel_floor = 0;
    player.day_rel_gallery = 0;
    falling_books.clear();
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn day_night_and_time_system(
    time: Res<Time>,
    mode: Res<State<GameMode>>,
    mut session: ResMut<GameSession>,
    mut player: ResMut<PlayerState>,
    mut daily_examined: ResMut<DailyExaminedBooks>,
    mut chunk_mgr: ResMut<ChunkManager>,
    mut falling_books: ResMut<FallingBookPool>,
    mut fade_action: ResMut<PendingFadeAction>,
    mut clear_color: ResMut<ClearColor>,
    mut ambient: ResMut<AmbientLight>,
    mats: Res<LibraryMaterials>,
    mut std_mats: ResMut<Assets<StandardMaterial>>,
    mut sun_q: Query<&mut DirectionalLight, (With<SunLight>, Without<FillSunLight>)>,
    mut fill_sun_q: Query<&mut DirectionalLight, (With<FillSunLight>, Without<SunLight>)>,
    mut fill_q: Query<&mut PointLight, With<PlayerFillLight>>,
    mut cam_q: Query<(&mut DistanceFog, &mut Transform), With<PlayerCamera>>,
) {
    let dt = time.delta_secs().min(0.1);

    if let Some((_, ref mut ttl)) = session.toast_message {
        *ttl -= dt;
        if *ttl <= 0.0 {
            session.toast_message = None;
        }
    }

    if *mode.get() == GameMode::Playing && session.fade_phase == FadePhase::None {
        let prev = session.save.time_of_day_seconds;
        let next_raw = prev + dt * SIM_SECONDS_PER_REAL_SECOND;
        session.save.time_of_day_seconds = next_raw.rem_euclid(SECONDS_PER_DAY);
        if crossed_dawn_reset(prev, next_raw) {
            session.fade_is_death = false;
            session.fade_phase = FadePhase::FadingOut;
            fade_action.action = Some(FadeAction::DawnReset);
        }

        session.autosave_timer += dt;
        if session.autosave_timer >= 20.0 {
            session.autosave_timer = 0.0;
            sync_player_to_save(&player, &mut session.save);
            save_to_disk_async(session.save.clone());
        }
    }

    match session.fade_phase {
        FadePhase::None => {}
        FadePhase::FadingOut => {
            session.fade_alpha = (session.fade_alpha + dt * 2.4).min(1.0);
            if session.fade_alpha >= 1.0 {
                if let Some(act) = fade_action.action.take() {
                    match act {
                        FadeAction::BedSleep => {
                            let prev = session.save.time_of_day_seconds;
                            let (new_t, _) = compute_bed_wake_time(prev);
                            session.save.time_of_day_seconds = new_t;
                            perform_daily_reset(
                                &mut player,
                                &mut daily_examined,
                                &mut chunk_mgr,
                                &mut falling_books,
                            );
                            sync_player_to_save(&player, &mut session.save);
                            save_to_disk_async(session.save.clone());
                            fade_action.hold_timer = 0.28;
                        }
                        FadeAction::DawnReset => {
                            session.save.time_of_day_seconds = MORNING_SECONDS;
                            perform_daily_reset(
                                &mut player,
                                &mut daily_examined,
                                &mut chunk_mgr,
                                &mut falling_books,
                            );
                            sync_player_to_save(&player, &mut session.save);
                            save_to_disk_async(session.save.clone());
                            fade_action.hold_timer = 0.28;
                        }
                        FadeAction::FatalFallRespawn => {
                            session.save.time_of_day_seconds = next_morning_time();
                            perform_daily_reset(
                                &mut player,
                                &mut daily_examined,
                                &mut chunk_mgr,
                                &mut falling_books,
                            );
                            player.pitch = 0.0;
                            if let Ok((_, mut cam_tf)) = cam_q.get_single_mut() {
                                cam_tf.translation = Vec3::new(
                                    player.local_x,
                                    player.local_y + EYE_HEIGHT,
                                    player.local_z,
                                );
                                cam_tf.rotation = Quat::from_euler(
                                    EulerRot::YXZ,
                                    player.yaw,
                                    player.pitch,
                                    0.0,
                                );
                            }
                            sync_player_to_save(&player, &mut session.save);
                            save_to_disk_async(session.save.clone());
                            fade_action.hold_timer = 0.55;
                        }
                    }
                }
                session.fade_phase = FadePhase::Holding;
            }
        }
        FadePhase::Holding => {
            fade_action.hold_timer -= dt;
            if fade_action.hold_timer <= 0.0 {
                session.fade_phase = FadePhase::FadingIn;
            }
        }
        FadePhase::FadingIn => {
            session.fade_alpha = (session.fade_alpha - dt * 2.2).max(0.0);
            if session.fade_alpha <= 0.0 {
                session.fade_phase = FadePhase::None;
                session.fade_is_death = false;
            }
        }
    }

    let d = if *mode.get() == GameMode::Title || *mode.get() == GameMode::Ascension {
        1.0
    } else {
        get_daylight_factor(session.save.time_of_day_seconds)
    };

    let (bg_r, bg_g, bg_b) = if *mode.get() == GameMode::Ascension {
        (0.99, 0.96, 0.87)
    } else {
        (0.035 + d * 0.815, 0.042 + d * 0.758, 0.062 + d * 0.658)
    };
    let bg_color = Color::srgb(bg_r, bg_g, bg_b);
    clear_color.0 = bg_color;

    if let Ok((mut fog, _)) = cam_q.get_single_mut() {
        fog.color = bg_color;
        let (start, end) = if *mode.get() == GameMode::Ascension {
            (100.0, 365.0)
        } else {
            // Hard-clamped Linear fog reaches exact 1.000 opacity at 345m (>55m inside the 400m+
            // chunk edge), matching the tonemapped fog-backdrop cube bit-for-bit with zero pop-in!
            (10.0 + d * 60.0, 95.0 + d * 250.0)
        };
        fog.falloff = FogFalloff::Linear { start, end };
    }

    ambient.color = Color::srgb(0.14 + d * 0.86, 0.17 + d * 0.80, 0.24 + d * 0.67);
    ambient.brightness = 70.0 + d * 1050.0;

    if let Ok(mut sun) = sun_q.get_single_mut() {
        sun.illuminance = 60.0 + d * 3200.0;
    }
    if let Ok(mut fill_sun) = fill_sun_q.get_single_mut() {
        fill_sun.illuminance = 40.0 + d * 2100.0;
    }
    if let Ok(mut fill) = fill_q.get_single_mut() {
        // Strictly off during daytime so walking up to walls never blows out brightness
        fill.intensity = (1.0 - d) * 2_200.0;
    }
    if let Some(bulb_mat) = std_mats.get_mut(&mats.overhead_bulbs) {
        bulb_mat.base_color = Color::srgb(0.16 + d * 0.84, 0.14 + d * 0.84, 0.12 + d * 0.80);
        bulb_mat.emissive = LinearRgba::rgb(d * 2.6, d * 2.45, d * 2.15);
    }
}

#[allow(clippy::type_complexity)]
pub fn update_analog_clocks_system(
    player: Res<PlayerState>,
    session: Res<GameSession>,
    mut rig_q: Query<(&AnalogClockRig, &mut Transform, &mut Visibility)>,
    mut hour_q: Query<
        (&ClockHourHand, &mut Transform),
        (Without<AnalogClockRig>, Without<ClockMinuteHand>, Without<ClockSecondHand>),
    >,
    mut min_q: Query<
        (&ClockMinuteHand, &mut Transform),
        (Without<AnalogClockRig>, Without<ClockHourHand>, Without<ClockSecondHand>),
    >,
    mut sec_q: Query<
        (&ClockSecondHand, &mut Transform),
        (Without<AnalogClockRig>, Without<ClockHourHand>, Without<ClockMinuteHand>),
    >,
) {
    // Find nearest valid Kiosk gallery within +/-4 galleries on the player's current floor
    let mut nearest_dg: Option<i64> = None;
    let mut best_abs = i64::MAX;
    for dg in -4i64..=4i64 {
        if !player.gallery.is_valid_offset(dg) {
            continue;
        }
        if ((player.gallery.mod5() as i64 + dg).rem_euclid(5)) == 0 && dg.abs() < best_abs {
            best_abs = dg.abs();
            nearest_dg = Some(dg);
        }
    }

    for (rig, mut tf, mut vis) in rig_q.iter_mut() {
        if let Some(dg) = nearest_dg {
            let ws = rig.wing.sign();
            tf.translation = Vec3::new(ws * 21.178, 2.42, dg as f32 * GALLERY_LENGTH - 0.35);
            *vis = Visibility::Visible;
        } else {
            *vis = Visibility::Hidden;
        }
    }

    let sec = session.save.time_of_day_seconds.rem_euclid(SECONDS_PER_DAY);
    let hour_rad = ((sec / 3600.0) % 12.0) / 12.0 * TAU;
    let min_rad = ((sec % 3600.0) / 60.0) / 60.0 * TAU;
    let sec_rad = (sec % 60.0) / 60.0 * TAU;

    for (h, mut tf) in hour_q.iter_mut() {
        tf.rotation = Quat::from_rotation_x(h.wing.sign() * hour_rad);
    }
    for (m, mut tf) in min_q.iter_mut() {
        tf.rotation = Quat::from_rotation_x(m.wing.sign() * min_rad);
    }
    for (s, mut tf) in sec_q.iter_mut() {
        tf.rotation = Quat::from_rotation_x(s.wing.sign() * sec_rad);
    }
}

#[allow(clippy::type_complexity)]
pub fn update_held_and_falling_books_system(
    time: Res<Time>,
    mode: Res<State<GameMode>>,
    player: Res<PlayerState>,
    session: Res<GameSession>,
    mut pool: ResMut<FallingBookPool>,
    mut held_q: Query<&mut Visibility, (With<HeldBookModel>, Without<FallingBookEntity>)>,
    mut falling_q: Query<(&FallingBookEntity, &mut Transform, &mut Visibility), Without<HeldBookModel>>,
) {
    let playing = *mode.get() == GameMode::Playing;

    if let Ok(mut vis) = held_q.get_single_mut() {
        *vis = if playing && session.save.in_hand.is_some() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    let cur_f = player.floor.low64();
    let cur_g = player.gallery.low64();
    if pool.initialized_origin {
        let df = cur_f.wrapping_sub(pool.last_floor_low64) as i64;
        let dg = cur_g.wrapping_sub(pool.last_gallery_low64) as i64;
        if df != 0 || dg != 0 {
            let shift = Vec3::new(
                0.0,
                -(df as f32) * FLOOR_HEIGHT,
                -(dg as f32) * GALLERY_LENGTH,
            );
            for slot in &mut pool.slots {
                if slot.active {
                    slot.pos += shift;
                }
            }
        }
    }
    pool.last_floor_low64 = cur_f;
    pool.last_gallery_low64 = cur_g;
    pool.initialized_origin = true;

    let dt = if playing {
        time.delta_secs().min(0.05)
    } else {
        0.0
    };
    let bottom_y = player
        .floor
        .dist_from_min()
        .map(|d| -(d as f32) * FLOOR_HEIGHT + 0.03);

    for slot in &mut pool.slots {
        if !slot.active {
            continue;
        }
        if dt > 0.0 {
            slot.age += dt;
            slot.vel.y = (slot.vel.y - WALK_GRAVITY * dt).max(-36.0);
            slot.vel.x *= (-0.35 * dt).exp();
            slot.vel.z *= (-0.35 * dt).exp();
            slot.pos += slot.vel * dt;
            let dq = Quat::from_scaled_axis(slot.ang_vel * dt);
            slot.rot = (dq * slot.rot).normalize();

            if let Some(floor_y) = bottom_y {
                if slot.pos.y <= floor_y {
                    slot.pos.y = floor_y;
                    slot.vel = Vec3::ZERO;
                    slot.ang_vel = Vec3::ZERO;
                }
            }

            if slot.age > 24.0 || slot.pos.y < -220.0 || slot.pos.y > 220.0 {
                slot.active = false;
            }
        }
    }

    for (fb, mut tf, mut vis) in falling_q.iter_mut() {
        let state = pool.slots[fb.slot];
        if state.active && playing {
            tf.translation = state.pos;
            tf.rotation = state.rot;
            *vis = Visibility::Visible;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn player_movement_system(
    mut commands: Commands,
    time: Res<Time>,
    mode: Res<State<GameMode>>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<UserSettings>,
    mut mouse_motion: EventReader<MouseMotion>,
    mut player: ResMut<PlayerState>,
    mut session: ResMut<GameSession>,
    mut fade_action: ResMut<PendingFadeAction>,
    cursor_state: Res<CursorReleaseState>,
    windows: Query<&Window, With<PrimaryWindow>>,
    audio: Res<AudioBank>,
    mut cam_q: Query<&mut Transform, With<PlayerCamera>>,
) {
    let dt = time.delta_secs().min(0.05);
    let Ok(mut cam_tf) = cam_q.get_single_mut() else {
        return;
    };

    if *mode.get() == GameMode::Title {
        player.attract_time = (player.attract_time + dt).rem_euclid(TAU * 100.0);
        let t = player.attract_time;
        let pos = Vec3::new(
            -15.6 + (t * 0.22).sin() * 0.7,
            EYE_HEIGHT + 0.55 + (t * 0.35).sin() * 0.14,
            (t * 0.14).cos() * 5.0,
        );
        *cam_tf = Transform::from_translation(pos)
            .looking_at(Vec3::new(6.0, EYE_HEIGHT - 1.5, -24.0), Vec3::Y);
        return;
    }

    let window_focused = {
        let bevy_focused = windows.get_single().map(|w| w.focused).unwrap_or(false);
        #[cfg(not(target_arch = "wasm32"))]
        {
            bevy_focused
        }
        #[cfg(target_arch = "wasm32")]
        {
            let doc_focused = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.has_focus().ok())
                .unwrap_or(bevy_focused);
            doc_focused || !cursor_state.released_by_os
        }
    };
    #[cfg(not(target_arch = "wasm32"))]
    if *mode.get() != GameMode::Playing
        || session.fade_phase != FadePhase::None
        || !window_focused
        || cursor_state.released_by_os
    {
        mouse_motion.clear();
        return;
    }
    #[cfg(target_arch = "wasm32")]
    if *mode.get() != GameMode::Playing || session.fade_phase != FadePhase::None || !window_focused
    {
        mouse_motion.clear();
        return;
    }

    if cursor_state.released_by_os {
        mouse_motion.clear();
    } else {
        for ev in mouse_motion.read() {
            player.yaw = (player.yaw - ev.delta.x * player.sensitivity).rem_euclid(TAU);
            player.pitch -= ev.delta.y * player.sensitivity;
            let max_pitch = std::f32::consts::FRAC_PI_2 - 0.06;
            player.pitch = player.pitch.clamp(-max_pitch, max_pitch);
        }
    }
    if keys.pressed(KeyCode::ArrowLeft) {
        player.yaw = (player.yaw + 1.9 * dt).rem_euclid(TAU);
    }
    if keys.pressed(KeyCode::ArrowRight) {
        player.yaw = (player.yaw - 1.9 * dt).rem_euclid(TAU);
    }

    if player.is_falling {
        update_falling(
            &mut commands,
            dt,
            &keys,
            &settings,
            &mut player,
            &mut session,
            &mut fade_action,
            &audio,
            &mut cam_tf,
        );
        return;
    }

    // Normal first-person jump anywhere in the Library (clears the 1.05m chasm railing naturally!)
    if player.is_grounded && keys.just_pressed(settings.keys.jump) {
        player.vel_y = JUMP_VELOCITY;
        player.is_grounded = false;
    }

    if !player.is_grounded {
        player.vel_y -= WALK_GRAVITY * dt;
        player.local_y += player.vel_y * dt;
    }

    let mut forward = 0.0f32;
    let mut right = 0.0f32;
    if keys.pressed(settings.keys.move_forward) || keys.pressed(KeyCode::ArrowUp) {
        forward += 1.0;
    }
    if keys.pressed(settings.keys.move_backward) || keys.pressed(KeyCode::ArrowDown) {
        forward -= 1.0;
    }
    if keys.pressed(settings.keys.move_right) {
        right += 1.0;
    }
    if keys.pressed(settings.keys.move_left) {
        right -= 1.0;
    }

    let sprint = keys.pressed(settings.keys.sprint_dive)
        || (settings.keys.sprint_dive == KeyCode::ShiftLeft && keys.pressed(KeyCode::ShiftRight));
    let mut vx = 0.0f32;
    let mut vz = 0.0f32;

    if forward != 0.0 || right != 0.0 {
        let len = (forward * forward + right * right).sqrt();
        forward /= len;
        right /= len;
        let speed = if sprint { 6.3 } else { 3.8 };
        let sin_y = player.yaw.sin();
        let cos_y = player.yaw.cos();
        vx = (-sin_y * forward + cos_y * right) * speed;
        vz = (-cos_y * forward - sin_y * right) * speed;
    }

    let dx = vx * dt;
    let dz = vz * dt;
    let airborne = !player.is_grounded;
    let above_railing = !player.floor.is_min() && player.local_y >= RAILING_TOP_Y - 0.14;

    let try_pos = |tx: f32, tz: f32| -> Option<Option<f32>> {
        if let Some(h) = sample_walkable_height(&player, tx, tz, player.local_y, airborne) {
            return Some(Some(h));
        }
        // When standing on or jumping above the railing, allow stepping smoothly out into the chasm
        if above_railing
            && tx.abs() < RAILING_OUTER_X
            && is_z_inside_end_walls(&player, tz)
        {
            return Some(None);
        }
        None
    };

    let mut next_x = player.local_x;
    let mut next_z = player.local_z;
    let ground_opt = if dx != 0.0 || dz != 0.0 {
        if let Some(g) = try_pos(player.local_x + dx, player.local_z + dz) {
            next_x = player.local_x + dx;
            next_z = player.local_z + dz;
            g
        } else if let Some(g) = try_pos(player.local_x + dx, player.local_z) {
            next_x = player.local_x + dx;
            g
        } else if let Some(g) = try_pos(player.local_x, player.local_z + dz) {
            next_z = player.local_z + dz;
            g
        } else {
            sample_walkable_height(
                &player,
                player.local_x,
                player.local_z,
                player.local_y,
                airborne,
            )
        }
    } else {
        sample_walkable_height(
            &player,
            player.local_x,
            player.local_z,
            player.local_y,
            airborne,
        )
    };

    let moved = (next_x - player.local_x).hypot(next_z - player.local_z) > 0.0004;
    player.local_x = next_x;
    player.local_z = next_z;

    // Seamless transition into chasm freefall when stepping or jumping past the railing
    if !player.floor.is_min() && player.local_x.abs() < RAILING_INNER_X {
        player.is_falling = true;
        player.is_grounded = false;
        player.fall_elapsed = 0.0;
        player.fall_distance_meters = 0.0;
        player.fall_velocity = (-player.vel_y).max(0.0);
        player.air_vel_x = vx;
        player.air_vel_z = vz;
        cam_tf.translation = Vec3::new(player.local_x, player.local_y + EYE_HEIGHT, player.local_z);
        cam_tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
        return;
    }

    if let Some(ground_y) = ground_opt {
        if player.is_grounded {
            if ground_y < player.local_y - 0.45 {
                // Stepped off a raised surface (e.g. off the 1.09m railing onto the balcony floor)
                player.is_grounded = false;
            } else {
                player.local_y = ground_y;
                player.vel_y = 0.0;
            }
        } else if player.local_y <= ground_y && player.vel_y <= 0.0 {
            player.local_y = ground_y;
            player.vel_y = 0.0;
            player.is_grounded = true;
            audio.play(&mut commands, &audio.footstep);
        }
    } else if !player.floor.is_min() {
        // No ground directly underneath - fall naturally without snapping position
        player.is_falling = true;
        player.is_grounded = false;
        player.fall_elapsed = 0.0;
        player.fall_distance_meters = 0.0;
        player.fall_velocity = (-player.vel_y).max(0.0);
        player.air_vel_x = vx;
        player.air_vel_z = vz;
        cam_tf.translation = Vec3::new(player.local_x, player.local_y + EYE_HEIGHT, player.local_z);
        cam_tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
        return;
    }

    if player.floor.is_min() {
        player.wing = if player.local_x < 0.0 {
            Wing::West
        } else {
            Wing::East
        };
    }

    while player.local_y >= FLOOR_HEIGHT {
        if player.floor.is_max() {
            player.local_y = (FLOOR_HEIGHT - 0.5).min(player.local_y);
            player.vel_y = player.vel_y.min(0.0);
            break;
        }
        player.local_y -= FLOOR_HEIGHT;
        player.step_floor(1);
    }
    while player.local_y < 0.0 {
        if player.floor.is_min() {
            player.local_y = 0.0;
            player.vel_y = 0.0;
            player.is_grounded = true;
            break;
        }
        player.local_y += FLOOR_HEIGHT;
        player.step_floor(-1);
    }

    while player.local_z > GALLERY_LENGTH * 0.5 {
        if player.gallery.is_max() {
            player.local_z = GALLERY_LENGTH * 0.5 - 0.58;
            break;
        }
        player.local_z -= GALLERY_LENGTH;
        player.step_gallery(1);
    }
    while player.local_z < -GALLERY_LENGTH * 0.5 {
        if player.gallery.is_min() {
            player.local_z = -GALLERY_LENGTH * 0.5 + 0.58;
            break;
        }
        player.local_z += GALLERY_LENGTH;
        player.step_gallery(-1);
    }

    if moved && player.is_grounded {
        player.walk_bob_phase =
            (player.walk_bob_phase + dt * if sprint { 12.5 } else { 8.5 }).rem_euclid(TAU);
        let half = player.walk_bob_phase >= PI;
        if half != player.footstep_half {
            player.footstep_half = half;
            audio.play(&mut commands, &audio.footstep);
        }
    }

    cam_tf.translation = Vec3::new(player.local_x, player.local_y + EYE_HEIGHT, player.local_z);
    cam_tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
}

#[allow(clippy::too_many_arguments)]
fn update_falling(
    commands: &mut Commands,
    dt: f32,
    keys: &ButtonInput<KeyCode>,
    settings: &UserSettings,
    player: &mut PlayerState,
    session: &mut GameSession,
    fade_action: &mut PendingFadeAction,
    audio: &AudioBank,
    cam_tf: &mut Transform,
) {
    player.fall_elapsed = (player.fall_elapsed + dt).min(60.0);

    let mut forward = 0.0f32;
    let mut right = 0.0f32;
    if keys.pressed(settings.keys.move_forward) || keys.pressed(KeyCode::ArrowUp) {
        forward += 1.0;
    }
    if keys.pressed(settings.keys.move_backward) || keys.pressed(KeyCode::ArrowDown) {
        forward -= 1.0;
    }
    if keys.pressed(settings.keys.move_right) {
        right += 1.0;
    }
    if keys.pressed(settings.keys.move_left) {
        right -= 1.0;
    }

    if forward != 0.0 || right != 0.0 {
        let len = (forward * forward + right * right).sqrt();
        forward /= len;
        right /= len;
        let sin_y = player.yaw.sin();
        let cos_y = player.yaw.cos();
        player.air_vel_x += (-sin_y * forward + cos_y * right) * 20.0 * dt;
        player.air_vel_z += (-cos_y * forward - sin_y * right) * 20.0 * dt;
    }

    let drag = (-1.15 * dt).exp();
    player.air_vel_x *= drag;
    player.air_vel_z *= drag;
    let h_speed = player.air_vel_x.hypot(player.air_vel_z);
    if h_speed > 12.5 {
        let s = 12.5 / h_speed;
        player.air_vel_x *= s;
        player.air_vel_z *= s;
    }

    let prev_x = player.local_x;
    let mut next_x = prev_x + player.air_vel_x * dt;
    let max_x = WALL_OFFSET - 0.85;
    if next_x.abs() > max_x {
        next_x = next_x.signum() * max_x;
        player.air_vel_x = 0.0;
    }

    // Physical horizontal collisions with the iron railing bars (y < 1.0) and slab ceiling edge
    if !player.floor.is_min()
        && prev_x.abs() < RAILING_INNER_X
        && next_x.abs() >= RAILING_INNER_X
    {
        let blocked_by_rail = player.local_y < RAILING_TOP_Y - 0.12;
        let blocked_by_slab_edge =
            !player.floor.is_max() && (player.local_y + EYE_HEIGHT) > CLEAR_HEIGHT - 0.06;
        if blocked_by_rail || blocked_by_slab_edge {
            next_x = next_x.signum() * (RAILING_INNER_X - 0.01);
            player.air_vel_x = 0.0;
        }
    }

    player.local_x = next_x;
    player.local_z += player.air_vel_z * dt;

    while player.local_z > GALLERY_LENGTH * 0.5 {
        if player.gallery.is_max() {
            player.local_z = GALLERY_LENGTH * 0.5 - 0.58;
            player.air_vel_z = player.air_vel_z.min(0.0);
            break;
        }
        player.local_z -= GALLERY_LENGTH;
        player.step_gallery(1);
    }
    while player.local_z < -GALLERY_LENGTH * 0.5 {
        if player.gallery.is_min() {
            player.local_z = -GALLERY_LENGTH * 0.5 + 0.58;
            player.air_vel_z = player.air_vel_z.max(0.0);
            break;
        }
        player.local_z += GALLERY_LENGTH;
        player.step_gallery(-1);
    }
    if player.gallery.is_min() && player.local_z < -GALLERY_LENGTH * 0.5 + 0.58 {
        player.local_z = -GALLERY_LENGTH * 0.5 + 0.58;
        player.air_vel_z = player.air_vel_z.max(0.0);
    }
    if player.gallery.is_max() && player.local_z > GALLERY_LENGTH * 0.5 - 0.58 {
        player.local_z = GALLERY_LENGTH * 0.5 - 0.58;
        player.air_vel_z = player.air_vel_z.min(0.0);
    }

    let diving = keys.pressed(settings.keys.sprint_dive)
        || (settings.keys.sprint_dive == KeyCode::ShiftLeft && keys.pressed(KeyCode::ShiftRight));
    if diving {
        let accel = 28.0 + player.fall_elapsed * player.fall_elapsed * 24.0;
        player.vel_y = (player.vel_y - accel * dt).max(-85_000.0);
    } else {
        let glide_terminal = -28.0;
        if player.vel_y > glide_terminal {
            player.vel_y = (player.vel_y - WALK_GRAVITY * dt).max(glide_terminal);
        } else {
            player.vel_y = (player.vel_y * (-2.4 * dt).exp()).min(glide_terminal);
        }
    }

    player.fall_velocity = (-player.vel_y).max(0.0);
    let dy = player.vel_y * dt;
    if dy < 0.0 {
        player.fall_distance_meters = (player.fall_distance_meters + (-dy)).min(100.0);
    }

    let prev_y = player.local_y;
    let next_y = prev_y + dy;
    let abs_x = player.local_x.abs();

    // Prevent head clipping through balcony ceiling when gliding inside a balcony
    if abs_x >= CHASM_HALF_WIDTH && player.vel_y > 0.0 && next_y + EYE_HEIGHT > CLEAR_HEIGHT - 0.06
    {
        player.vel_y = 0.0;
    }

    let mut landed_y: Option<f32> = None;

    // 1. Land directly on top of the iron railing at exact (local_x, RAILING_TOP_Y)
    if dy < 0.0
        && !player.floor.is_min()
        && (RAILING_INNER_X..=RAILING_OUTER_X).contains(&abs_x)
        && prev_y >= RAILING_TOP_Y - 0.06
        && next_y <= RAILING_TOP_Y
    {
        landed_y = Some(RAILING_TOP_Y);
    }

    // 2. Land naturally on the balcony floor at exact (local_x, 0.0) with ZERO position snapping
    if landed_y.is_none() && dy < 0.0 && abs_x > RAILING_OUTER_X && next_y <= 0.0 {
        landed_y = Some(0.0);
    }

    // 3. Still falling in the open chasm: advance floors or impact the solid bottom floor (floor 0)
    if landed_y.is_none() {
        player.local_y = next_y;
        if player.local_y < 0.0 {
            let floors_dropped = ((-player.local_y) / FLOOR_HEIGHT).floor() as i64 + 1;
            if let Some(dist_bottom) = player.floor.dist_from_min() {
                if (floors_dropped as u64) > dist_bottom {
                    player.step_floor(-(dist_bottom as i64));
                    landed_y = Some(0.0);
                } else {
                    player.local_y += floors_dropped as f32 * FLOOR_HEIGHT;
                    player.step_floor(-floors_dropped);
                }
            } else {
                player.local_y += floors_dropped as f32 * FLOOR_HEIGHT;
                player.step_floor(-floors_dropped);
            }
        } else if player.floor.is_min() && player.local_y <= 0.0 && player.vel_y <= 0.0 {
            landed_y = Some(0.0);
        }
    }

    if let Some(exact_y) = landed_y {
        let fatal = player.is_fall_fatal();
        let target_wing = if player.local_x < 0.0 {
            Wing::West
        } else {
            Wing::East
        };

        player.is_falling = false;
        player.is_grounded = true;
        player.vel_y = 0.0;
        player.fall_velocity = 0.0;
        player.air_vel_x = 0.0;
        player.air_vel_z = 0.0;
        player.fall_elapsed = 0.0;
        player.fall_distance_meters = 0.0;
        player.local_y = exact_y;
        player.wing = target_wing;

        sync_player_to_save(player, &mut session.save);

        if fatal {
            audio.play(commands, &audio.impact);
            session.fade_is_death = true;
            session.fade_phase = FadePhase::FadingOut;
            fade_action.action = Some(FadeAction::FatalFallRespawn);
        } else {
            audio.play(commands, &audio.footstep);
            save_to_disk_async(session.save.clone());
        }

        cam_tf.translation = Vec3::new(player.local_x, player.local_y + EYE_HEIGHT, player.local_z);
        cam_tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
        return;
    }

    cam_tf.translation = Vec3::new(player.local_x, player.local_y + EYE_HEIGHT, player.local_z);
    cam_tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
}

fn is_z_inside_end_walls(player: &PlayerState, z: f32) -> bool {
    if player.gallery.is_min() && z < -GALLERY_LENGTH * 0.5 + 0.58 {
        return false;
    }
    if player.gallery.is_max() && z > GALLERY_LENGTH * 0.5 - 0.58 {
        return false;
    }
    let gal_shift = (z / GALLERY_LENGTH).round() as i64;
    player.gallery.is_valid_offset(gal_shift)
}

fn sample_walkable_height(
    player: &PlayerState,
    x: f32,
    z: f32,
    current_y: f32,
    airborne: bool,
) -> Option<f32> {
    let at_bottom = player.floor.is_min();
    let at_top = player.floor.is_max();

    if !is_z_inside_end_walls(player, z) {
        return None;
    }

    let abs_x = x.abs();

    // Allow standing and walking directly on top of the iron chasm railing on floors > 0!
    if !at_bottom {
        let on_my_side = match player.wing {
            Wing::West => x <= -RAILING_INNER_X,
            Wing::East => x >= RAILING_INNER_X,
        };
        if !on_my_side {
            return None;
        }
        if abs_x <= RAILING_OUTER_X {
            return if current_y >= RAILING_TOP_Y - 0.14 {
                Some(RAILING_TOP_Y)
            } else {
                None
            };
        }
    }

    let gal_shift = (z / GALLERY_LENGTH).round() as i64;
    let z_rel = z - gal_shift as f32 * GALLERY_LENGTH;
    let kiosk = ((player.gallery.mod5() as i64 + gal_shift).rem_euclid(5)) == 0;

    let flat_level = || -> Option<f32> {
        if airborne {
            if !at_top && current_y >= FLOOR_HEIGHT - 0.75 {
                Some(FLOOR_HEIGHT)
            } else {
                Some(0.0)
            }
        } else if current_y >= -0.35 && current_y <= RAILING_TOP_Y + 0.45 {
            Some(0.0)
        } else if !at_top && (current_y - FLOOR_HEIGHT).abs() <= 0.75 {
            Some(FLOOR_HEIGHT)
        } else {
            None
        }
    };

    if at_bottom {
        // Entire 28m chasm is a solid stone floor on floor 0!
        if abs_x <= WALL_OFFSET - 0.85 {
            return flat_level();
        }
    } else if abs_x > RAILING_OUTER_X && abs_x <= WALL_OFFSET - 0.85 {
        return flat_level();
    }
    if !kiosk {
        return None;
    }

    // Corridor-to-vestibule doorway (wall at 19.00..19.24; clearance 0.24m on vestibule side)
    if abs_x > WALL_OFFSET - 0.85 && abs_x <= WALL_OFFSET + 0.48 {
        return if (-1.15..=1.15).contains(&z_rel) {
            flat_level()
        } else {
            None
        };
    }

    // Main vestibule floor (bedroom wall starts at 21.29; keep 0.27m clearance at 21.02)
    if abs_x > WALL_OFFSET + 0.48 && abs_x <= VESTIBULE_OUTER - 0.38 {
        if (-4.35..=4.35).contains(&z_rel) {
            if abs_x >= 20.55 && (-0.82..=0.12).contains(&z_rel) {
                return None;
            }
            return flat_level();
        }
        return None;
    }

    // Stairwell entry apron (leads smoothly into the stairs at STAIR_START_X = 21.4)
    if abs_x > VESTIBULE_OUTER - 0.38 && abs_x <= STAIR_START_X {
        if (-4.25..=-1.75).contains(&z_rel) {
            return flat_level();
        }
    }

    // Bedroom doorway (opening is z_rel 0.69..2.31; keep 0.29m clearance from jambs)
    if abs_x > VESTIBULE_OUTER - 0.38 && abs_x <= VESTIBULE_OUTER + 0.38 {
        if (0.98..=2.02).contains(&z_rel) {
            return flat_level();
        }
    }

    // Bedroom interior (wall inner face is 21.51; start walkable interior at 21.78)
    if abs_x > VESTIBULE_OUTER + 0.38 && abs_x <= ROOM_OUTER - 0.45 {
        if (-0.30..=4.25).contains(&z_rel) {
            return flat_level();
        }
    }

    if abs_x > STAIR_START_X && abs_x <= STAIR_END_X - 0.35 && (-4.35..=-1.65).contains(&z_rel) {
        let base_ramp_y = if abs_x >= STAIR_LANDING_X {
            FLOOR_HEIGHT * 0.5
        } else if z_rel <= -3.22 {
            let t = ((abs_x - STAIR_START_X) / (STAIR_LANDING_X - STAIR_START_X)).clamp(0.0, 1.0);
            t * (FLOOR_HEIGHT * 0.5)
        } else if z_rel >= -2.78 {
            let t = ((STAIR_LANDING_X - abs_x) / (STAIR_LANDING_X - STAIR_START_X)).clamp(0.0, 1.0);
            FLOOR_HEIGHT * 0.5 + t * (FLOOR_HEIGHT * 0.5)
        } else {
            return None;
        };

        let mut best_h: Option<f32> = None;
        let mut best_diff = 0.85;
        for k in [-1, 0, 1] {
            // Cannot descend below floor 0, and cannot ascend above floor MAX!
            if at_bottom && k < 0 {
                continue;
            }
            if at_top && k >= 0 {
                continue;
            }
            let cand = k as f32 * FLOOR_HEIGHT + base_ramp_y;
            let diff = (cand - current_y).abs();
            if diff < best_diff {
                best_diff = diff;
                best_h = Some(cand);
            }
        }
        return best_h;
    }

    None
}

pub fn sync_player_to_save(player: &PlayerState, save: &mut SaveData) {
    save.position.floor = player.floor.clone();
    save.position.gallery = player.gallery.clone();
    save.position.wing = player.wing;
    save.position.local_x = player.local_x;
    save.position.local_z = player.local_z;
    save.position.yaw = player.yaw;
    save.position.pitch = player.pitch;
}

pub fn raycast_hover_system(
    mode: Res<State<GameMode>>,
    mut player: ResMut<PlayerState>,
    session: Res<GameSession>,
    daily_examined: Res<DailyExaminedBooks>,
    cam_q: Query<&Transform, With<PlayerCamera>>,
    mut gizmos: Gizmos,
) {
    if *mode.get() != GameMode::Playing
        || player.is_falling
        || session.fade_phase != FadePhase::None
    {
        player.hover = None;
        return;
    }
    let Ok(cam_tf) = cam_q.get_single() else {
        return;
    };

    let origin = cam_tf.translation;
    let dir = cam_tf.forward().as_vec3();
    let max_dist = 3.7_f32;
    let mut best_t = max_dist;

    enum RawHit {
        Book {
            dg: i64,
            bookcase: u8,
            shelf: u8,
            volume: u8,
            is_checked: bool,
            center: Vec3,
            size: Vec3,
        },
        ReturnSlot {
            center: Vec3,
            size: Vec3,
        },
        Bed {
            center: Vec3,
            size: Vec3,
        },
    }
    let mut raw_hit: Option<RawHit> = None;

    let wing = player.wing;
    let ws = wing.sign();
    let face_sign = -ws;

    for dg in -1i64..=1i64 {
        if !player.gallery.is_valid_offset(dg) {
            continue;
        }
        let z_center = dg as f32 * GALLERY_LENGTH;
        let kiosk_here = ((player.gallery.mod5() as i64 + dg).rem_euclid(5)) == 0;

        if kiosk_here {
            let chute_center = Vec3::new(ws * 21.02, 0.675, z_center - 0.35);
            let chute_half = Vec3::new(0.28, 0.70, 0.34);
            if let Some(t) = ray_aabb(origin, dir, chute_center - chute_half, chute_center + chute_half) {
                if t < best_t {
                    best_t = t;
                    raw_hit = Some(RawHit::ReturnSlot {
                        center: chute_center,
                        size: Vec3::new(0.56, 1.38, 0.68),
                    });
                }
            }

            let beds: [(f32, f32, bool); 4] = [
                (23.0, 3.9, false),
                (25.8, 3.9, false),
                (27.35, 2.35, true),
                (27.35, 0.45, true),
            ];
            for (bx, bz, rot) in beds {
                let half = if rot {
                    Vec3::new(0.92, 0.35, 0.48)
                } else {
                    Vec3::new(0.48, 0.35, 0.92)
                };
                let center = Vec3::new(ws * bx, 0.35, z_center + bz);
                if let Some(t) = ray_aabb(origin, dir, center - half, center + half) {
                    if t < best_t {
                        best_t = t;
                        raw_hit = Some(RawHit::Bed {
                            center: Vec3::new(ws * bx, 0.30, z_center + bz),
                            size: if rot {
                                Vec3::new(1.80, 0.58, 0.96)
                            } else {
                                Vec3::new(0.96, 0.58, 1.80)
                            },
                        });
                    }
                }
            }
        }

        let case_offsets: [f32; 4] = if kiosk_here {
            [-4.0, -2.35, 2.35, 4.0]
        } else {
            [-3.6, -1.2, 1.2, 3.6]
        };
        let case_width: f32 = if kiosk_here { 1.52 } else { 2.12 };
        let usable_width = case_width - 0.12;
        let slot_step = usable_width / BOOKS_PER_SHELF as f32;

        for bc in 0..BOOKCASES_PER_GALLERY {
            let z_case = z_center + case_offsets[bc];
            let bc_center = Vec3::new(ws * WALL_OFFSET + face_sign * 0.25, 1.65, z_case);
            let bc_half = Vec3::new(0.32, 1.5, case_width * 0.52);
            if ray_aabb(origin, dir, bc_center - bc_half, bc_center + bc_half).is_none() {
                continue;
            }

            for sh in 0..SHELVES_PER_BOOKCASE {
                let shelf_y = 0.42 + sh as f32 * 0.52;
                let sh_min = Vec3::new(bc_center.x - 0.3, shelf_y, z_case - usable_width * 0.5);
                let sh_max =
                    Vec3::new(bc_center.x + 0.3, shelf_y + 0.42, z_case + usable_width * 0.5);
                if ray_aabb(origin, dir, sh_min, sh_max).is_none() {
                    continue;
                }

                for vol in 0..BOOKS_PER_SHELF {
                    let book_z = z_case - usable_width * 0.5 + (vol as f32 + 0.5) * slot_step;
                    let book_x = ws * WALL_OFFSET + face_sign * 0.25;
                    let center = Vec3::new(book_x, shelf_y + 0.185, book_z);
                    let half = Vec3::new(0.15, 0.175, slot_step * 0.49);
                    if let Some(t) = ray_aabb(origin, dir, center - half, center + half) {
                        if t < best_t {
                            let shelf_state = daily_examined.state_rel(
                                player.day_rel_floor,
                                player.day_rel_gallery.saturating_add(dg),
                                wing,
                                bc as u8,
                                sh as u8,
                                vol as u8,
                            );
                            if shelf_state == Some(true) {
                                continue;
                            }
                            let carried = session
                                .save
                                .in_hand
                                .iter()
                                .chain(session.save.satchel.iter().flatten())
                                .any(|b| {
                                    b.address.wing == wing
                                        && b.address.bookcase == bc as u8
                                        && b.address.shelf == sh as u8
                                        && b.address.volume == vol as u8
                                        && b.address.floor == player.floor
                                        && b.address.gallery.signed_diff_from(&player.gallery)
                                            == Some(dg)
                                });
                            if carried {
                                continue;
                            }
                            best_t = t;
                            let is_checked = shelf_state == Some(false);
                            let pull = if is_checked { 0.04 } else { 0.0 };
                            let exact_h = 0.33;
                            let exact_center = Vec3::new(
                                ws * WALL_OFFSET + face_sign * (0.24 + pull),
                                shelf_y + 0.02 + exact_h * 0.5,
                                book_z,
                            );
                            raw_hit = Some(RawHit::Book {
                                dg,
                                bookcase: bc as u8,
                                shelf: sh as u8,
                                volume: vol as u8,
                                is_checked,
                                center: exact_center,
                                size: Vec3::new(0.26, exact_h + 0.02, slot_step.min(0.055)),
                            });
                        }
                    }
                }
            }
        }
    }

    // Only allocate/clone the winning 3.18M-bit BookAddress if it changed from last frame!
    match raw_hit {
        None => player.hover = None,
        Some(RawHit::ReturnSlot { center, size }) => {
            gizmos.cuboid(
                Transform::from_translation(center).with_scale(size),
                Color::srgb(1.0, 0.78, 0.34),
            );
            player.hover = Some(HoverTarget::ReturnSlot);
        }
        Some(RawHit::Bed { center, size }) => {
            gizmos.cuboid(
                Transform::from_translation(center).with_scale(size),
                Color::srgb(1.0, 0.78, 0.34),
            );
            player.hover = Some(HoverTarget::Bed);
        }
        Some(RawHit::Book {
            dg,
            bookcase,
            shelf,
            volume,
            is_checked,
            center,
            size,
        }) => {
            gizmos.cuboid(
                Transform::from_translation(center).with_scale(size),
                Color::srgb(1.0, 0.78, 0.34),
            );
            // Reuse existing HoverTarget if still aiming at the exact same slot (zero clone/hash per frame!)
            let same_slot = matches!(
                &player.hover,
                Some(HoverTarget::Book {
                    address,
                    is_checked: prev_chk,
                    ..
                }) if address.wing == wing
                    && address.bookcase == bookcase
                    && address.shelf == shelf
                    && address.volume == volume
                    && *prev_chk == is_checked
                    && address.floor.chunk_low64() == player.floor.chunk_low64()
                    && address.floor.in_chunk_offset() == player.floor.in_chunk_offset()
                    && address.gallery.signed_diff_from(&player.gallery) == Some(dg)
            );
            if !same_slot {
                let addr = BookAddress {
                    floor: player.floor.clone(),
                    gallery: player.gallery.with_offset(dg),
                    wing,
                    bookcase,
                    shelf,
                    volume,
                };
                let spine_text = session.engine.get_book_appearance(&addr).spine_bytes;
                player.hover = Some(HoverTarget::Book {
                    address: addr,
                    spine_text,
                    is_checked,
                });
            }
        }
    }
}

#[inline]
fn ray_aabb(origin: Vec3, dir: Vec3, bmin: Vec3, bmax: Vec3) -> Option<f32> {
    let mut tmin = 0.0f32;
    let mut tmax = f32::INFINITY;

    for i in 0..3 {
        let d = dir[i];
        let o = origin[i];
        if d.abs() < 1e-6 {
            if o < bmin[i] || o > bmax[i] {
                return None;
            }
        } else {
            let inv = 1.0 / d;
            let mut t1 = (bmin[i] - o) * inv;
            let mut t2 = (bmax[i] - o) * inv;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }
    }
    if tmax >= 0.0 {
        Some(tmin)
    } else {
        None
    }
}
