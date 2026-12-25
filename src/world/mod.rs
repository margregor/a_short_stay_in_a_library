pub mod chunk_mesh;

use crate::audio::AudioBank;
use crate::babel::BabelLibraryEngine;
use crate::constants::{
    BookAddress, Wing, BOOKCASES_PER_GALLERY, BOOKS_PER_SHELF, CHASM_HALF_WIDTH, EYE_HEIGHT,
    FLOOR_HEIGHT, GALLERY_LENGTH, ROOM_OUTER, SHELVES_PER_BOOKCASE, STAIR_END_X, STAIR_LANDING_X,
    STAIR_START_X, VESTIBULE_OUTER, WALL_OFFSET,
};
use crate::coord::LibraryAxis;
use crate::save::{
    compute_bed_wake_time, format_clock, get_daylight_factor, next_morning_time,
    save_to_disk_async, SaveData, SECONDS_PER_DAY,
};
use crate::world::chunk_mesh::{
    build_chunk_data, BuiltChunkData, ChunkLod, LocalExaminedBook, CHUNK_FLOORS, CHUNK_GALLERIES,
    CHUNK_RADIUS_Y, CHUNK_RADIUS_Z,
};
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy::tasks::{block_on, futures_lite::future::poll_once, AsyncComputeTaskPool, Task};
use bevy::window::{CursorGrabMode, Monitor, PrimaryMonitor, PrimaryWindow, WindowFocused};
use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

/// 180 simulated seconds per real second (~8 real min per 24h cycle).
pub const SIM_SECONDS_PER_REAL_SECOND: f32 = 180.0;

/// Fixed static capacity for books marked as examined during the current day.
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

    pub fn contains_rel(
        &self,
        df: i64,
        dg: i64,
        wing: Wing,
        bookcase: u8,
        shelf: u8,
        volume: u8,
    ) -> bool {
        let probe = RelativeExaminedSlot {
            df,
            dg,
            wing,
            bookcase,
            shelf,
            volume,
        };
        self.slots.iter().any(|s| *s == Some(probe))
    }

    pub fn mark_addr(&mut self, addr: &BookAddress) -> bool {
        let Some(df) = addr.floor.signed_diff_from(&self.day_origin_floor) else {
            return false;
        };
        let Some(dg) = addr.gallery.signed_diff_from(&self.day_origin_gallery) else {
            return false;
        };
        let slot = RelativeExaminedSlot {
            df,
            dg,
            wing: addr.wing,
            bookcase: addr.bookcase,
            shelf: addr.shelf,
            volume: addr.volume,
        };
        if self.slots.iter().any(|s| *s == Some(slot)) {
            return false;
        }
        self.slots[self.cursor] = Some(slot);
        self.cursor = (self.cursor + 1) % DAILY_EXAMINED_CAP;
        true
    }

    pub fn snapshot_for_chunk(
        &self,
        chunk_floor_low64: u64,
        chunk_gallery_low64: u64,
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
                });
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
    FatalFallRespawn { wing: Wing },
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
    pub can_vault_railing: bool,
    pub hover: Option<HoverTarget>,

    pub is_falling: bool,
    pub fall_velocity: f32,
    pub air_vel_x: f32,
    pub air_vel_z: f32,
    pub fall_elapsed: f32,
    pub fall_distance_meters: f32,
    pub fall_floor_remainder: f32,
    pub attract_time: f32,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            floor: LibraryAxis::zero(),
            gallery: LibraryAxis::zero(),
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
            can_vault_railing: false,
            hover: None,
            is_falling: false,
            fall_velocity: 0.0,
            air_vel_x: 0.0,
            air_vel_z: 0.0,
            fall_elapsed: 0.0,
            fall_distance_meters: 0.0,
            fall_floor_remainder: 0.0,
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
        let min_abs = CHASM_HALF_WIDTH + 0.5;
        let max_abs = if self.gallery.is_kiosk() {
            ROOM_OUTER - 0.5
        } else {
            WALL_OFFSET - 0.95
        };
        let clamped_abs = save.position.local_x.abs().clamp(min_abs, max_abs);
        self.local_x = self.wing.sign() * clamped_abs;
        self.local_y = 0.0;
        self.local_z = save
            .position
            .local_z
            .clamp(-GALLERY_LENGTH * 0.49, GALLERY_LENGTH * 0.49);
        self.yaw = save.position.yaw;
        self.pitch = save.position.pitch;
        self.is_falling = false;
        self.fall_velocity = 0.0;
        self.air_vel_x = 0.0;
        self.air_vel_z = 0.0;
        self.fall_elapsed = 0.0;
        self.fall_distance_meters = 0.0;
        self.fall_floor_remainder = 0.0;
    }

    pub fn step_floor(&mut self, delta: i64) {
        self.floor.add_i64(delta);
        self.day_rel_floor = self.day_rel_floor.saturating_add(delta);
    }

    pub fn step_gallery(&mut self, delta: i64) {
        self.gallery.add_i64(delta);
        self.day_rel_gallery = self.day_rel_gallery.saturating_add(delta);
    }

    pub fn is_fall_fatal(&self) -> bool {
        self.fall_distance_meters >= 11.0 || self.fall_velocity >= 15.0
    }

    pub fn grabbable_edge(&self) -> Option<Wing> {
        if self.local_x <= -(CHASM_HALF_WIDTH - 2.1) {
            Some(Wing::West)
        } else if self.local_x >= (CHASM_HALF_WIDTH - 2.1) {
            Some(Wing::East)
        } else {
            None
        }
    }
}

#[derive(Component)]
pub struct PlayerCamera;

#[derive(Component)]
pub struct SunLight;

#[derive(Component)]
pub struct PlayerFillLight;

#[derive(Component)]
pub struct ChunkEntity {
    pub chunk_floor_low64: u64,
    pub chunk_gallery_low64: u64,
}

#[derive(Resource)]
pub struct LibraryMaterials {
    pub matte: Handle<StandardMaterial>,
    pub metal: Handle<StandardMaterial>,
    pub books: Handle<StandardMaterial>,
    pub overhead_bulbs: Handle<StandardMaterial>,
    pub warm_glow: Handle<StandardMaterial>,
}

pub struct LoadedChunkRecord {
    pub entity: Entity,
    pub lod: ChunkLod,
}

#[derive(Resource, Default)]
pub struct ChunkManager {
    pub loaded: HashMap<(u64, u64), LoadedChunkRecord>,
    pub pending: HashMap<(u64, u64), (ChunkLod, Task<BuiltChunkData>)>,
    pub dirty: HashSet<(u64, u64)>,
}

impl ChunkManager {
    pub fn clear_all(&mut self, commands: &mut Commands) {
        for (_, rec) in self.loaded.drain() {
            commands.entity(rec.entity).despawn_recursive();
        }
        self.pending.clear();
        self.dirty.clear();
    }

    pub fn mark_book_chunk_dirty(&mut self, floor: &LibraryAxis, gallery: &LibraryAxis) {
        self.dirty.insert((floor.chunk_low64(), gallery.chunk_low64()));
    }

    pub fn mark_all_lod0_dirty(&mut self) {
        for (&key, rec) in &self.loaded {
            if rec.lod == ChunkLod::Lod0 {
                self.dirty.insert(key);
            }
        }
    }
}

pub fn setup_world_scene(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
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
        matte,
        metal,
        books,
        overhead_bulbs,
        warm_glow,
    });

    commands.insert_resource(AmbientLight {
        color: Color::srgb(1.0, 0.97, 0.91),
        brightness: 950.0,
    });

    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.97, 0.91),
            illuminance: 4200.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(8.0, 40.0, 14.0).looking_at(Vec3::ZERO, Vec3::Y),
        SunLight,
    ));

    commands
        .spawn((
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection {
                fov: 70.0_f32.to_radians(),
                near: 0.08,
                far: 620.0,
                ..default()
            }),
            DistanceFog {
                color: Color::srgb(0.85, 0.80, 0.72),
                falloff: FogFalloff::Exponential { density: 0.0038 },
                ..default()
            },
            Transform::from_xyz(-16.2, EYE_HEIGHT, 1.8),
            PlayerCamera,
        ))
        .with_children(|parent| {
            parent.spawn((
                PointLight {
                    color: Color::srgb(1.0, 0.92, 0.78),
                    intensity: 45_000.0,
                    range: 24.0,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_xyz(0.0, 0.25, 0.0),
                PlayerFillLight,
            ));
        });
}

#[derive(Resource, Default)]
pub struct CursorReleaseState {
    pub released_by_os: bool,
    pub just_relocked: bool,
}

#[derive(Resource)]
pub struct FramePacer {
    pub target_fps: f64,
    pub next_frame_deadline: Instant,
}

impl Default for FramePacer {
    fn default() -> Self {
        Self {
            target_fps: 59.0,
            next_frame_deadline: Instant::now(),
        }
    }
}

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

pub fn stream_chunks_system(
    mut commands: Commands,
    player: Res<PlayerState>,
    daily_examined: Res<DailyExaminedBooks>,
    mut chunk_mgr: ResMut<ChunkManager>,
    mats: Res<LibraryMaterials>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut chunk_transforms: Query<(&ChunkEntity, &mut Transform)>,
) {
    let center_cf = player.floor.chunk_low64();
    let center_cg = player.gallery.chunk_low64();
    let in_chunk_f = player.floor.in_chunk_offset() as i64;
    let in_chunk_g = player.gallery.in_chunk_offset() as i64;
    let center_chunk_gal_mod5 =
        ((player.gallery.mod5() as i64 - in_chunk_g).rem_euclid(5)) as u8;

    // 1. Update floating-origin world translation of loaded chunks
    let mut to_despawn: Vec<(u64, u64)> = Vec::new();
    for (ce, mut tf) in chunk_transforms.iter_mut() {
        let df_chunk = ce.chunk_floor_low64.wrapping_sub(center_cf) as i64;
        let dg_chunk = ce.chunk_gallery_low64.wrapping_sub(center_cg) as i64;
        if df_chunk.abs() > CHUNK_RADIUS_Y + 1 || dg_chunk.abs() > CHUNK_RADIUS_Z + 1 {
            to_despawn.push((ce.chunk_floor_low64, ce.chunk_gallery_low64));
            continue;
        }
        let world_y = (df_chunk * CHUNK_FLOORS - in_chunk_f) as f32 * FLOOR_HEIGHT;
        let world_z = (dg_chunk * CHUNK_GALLERIES - in_chunk_g) as f32 * GALLERY_LENGTH;
        tf.translation = Vec3::new(0.0, world_y, world_z);
    }

    for key in to_despawn {
        if let Some(rec) = chunk_mgr.loaded.remove(&key) {
            commands.entity(rec.entity).despawn_recursive();
        }
        chunk_mgr.pending.remove(&key);
    }

    chunk_mgr.pending.retain(|&(cf, cg), _| {
        let df = (cf.wrapping_sub(center_cf) as i64).abs();
        let dg = (cg.wrapping_sub(center_cg) as i64).abs();
        df <= CHUNK_RADIUS_Y + 1 && dg <= CHUNK_RADIUS_Z + 1
    });

    // 2. Queue missing chunks or LOD transitions off-thread on AsyncComputeTaskPool
    let mut desired: Vec<(i64, u64, u64, u8, ChunkLod)> = Vec::new();
    for df in -CHUNK_RADIUS_Y..=CHUNK_RADIUS_Y {
        for dg in -CHUNK_RADIUS_Z..=CHUNK_RADIUS_Z {
            let cf = center_cf.wrapping_add(df as u64);
            let cg = center_cg.wrapping_add(dg as u64);
            let lod = if (df == 0 && dg.abs() <= 1) || (df.abs() == 1 && dg == 0) {
                ChunkLod::Lod0
            } else if df.abs() <= 2 && dg.abs() <= 2 {
                ChunkLod::Lod1
            } else {
                ChunkLod::Lod2
            };
            let key = (cf, cg);
            let is_dirty = chunk_mgr.dirty.contains(&key);
            let needs_spawn = match chunk_mgr.loaded.get(&key) {
                None => true,
                Some(rec) => rec.lod != lod || is_dirty,
            };
            if needs_spawn && !chunk_mgr.pending.contains_key(&key) {
                let dist_score = df * df * 2 + dg * dg;
                let gal_mod5 =
                    ((center_chunk_gal_mod5 as i64 + dg * CHUNK_GALLERIES).rem_euclid(5)) as u8;
                desired.push((dist_score, cf, cg, gal_mod5, lod));
            }
        }
    }

    desired.sort_by_key(|(dist, _, _, _, _)| *dist);
    let pool = AsyncComputeTaskPool::get();
    let max_in_flight = 24usize;

    for (_, cf, cg, gal_mod5, lod) in desired {
        if chunk_mgr.pending.len() >= max_in_flight {
            break;
        }
        let key = (cf, cg);
        chunk_mgr.dirty.remove(&key);

        let local_examined = if lod == ChunkLod::Lod0 {
            daily_examined.snapshot_for_chunk(cf, cg)
        } else {
            Vec::new()
        };

        let task =
            pool.spawn(async move { build_chunk_data(cf, cg, gal_mod5, lod, &local_examined) });
        chunk_mgr.pending.insert(key, (lod, task));
    }

    // 3. Poll finished background tasks and upload up to 10 chunks per frame
    let mut finished_keys: Vec<(u64, u64)> = Vec::new();
    let mut finished_data: Vec<BuiltChunkData> = Vec::new();
    let max_uploads_per_frame = 10usize;

    for (&key, (_, task)) in chunk_mgr.pending.iter_mut() {
        if finished_data.len() >= max_uploads_per_frame {
            break;
        }
        if let Some(built) = block_on(poll_once(task)) {
            finished_keys.push(key);
            finished_data.push(built);
        }
    }

    for key in finished_keys {
        chunk_mgr.pending.remove(&key);
    }

    for built in finished_data {
        let key = (built.chunk_floor_low64, built.chunk_gallery_low64);
        if let Some(old) = chunk_mgr.loaded.remove(&key) {
            commands.entity(old.entity).despawn_recursive();
        }

        let df_chunk = built.chunk_floor_low64.wrapping_sub(center_cf) as i64;
        let dg_chunk = built.chunk_gallery_low64.wrapping_sub(center_cg) as i64;
        let world_y = (df_chunk * CHUNK_FLOORS - in_chunk_f) as f32 * FLOOR_HEIGHT;
        let world_z = (dg_chunk * CHUNK_GALLERIES - in_chunk_g) as f32 * GALLERY_LENGTH;

        let has_warm = built.warm_glow_mesh.count_vertices() > 0;
        let matte_h = meshes.add(built.matte_mesh);
        let metal_h = meshes.add(built.metal_mesh);
        let books_h = meshes.add(built.books_mesh);
        let bulbs_h = meshes.add(built.overhead_bulbs_mesh);
        let warm_h = if has_warm {
            Some(meshes.add(built.warm_glow_mesh))
        } else {
            None
        };

        let root_entity = commands
            .spawn((
                Transform::from_xyz(0.0, world_y, world_z),
                Visibility::default(),
                ChunkEntity {
                    chunk_floor_low64: built.chunk_floor_low64,
                    chunk_gallery_low64: built.chunk_gallery_low64,
                },
            ))
            .with_children(|parent| {
                parent.spawn((Mesh3d(matte_h), MeshMaterial3d(mats.matte.clone())));
                parent.spawn((Mesh3d(metal_h), MeshMaterial3d(mats.metal.clone())));
                parent.spawn((Mesh3d(books_h), MeshMaterial3d(mats.books.clone())));
                parent.spawn((Mesh3d(bulbs_h), MeshMaterial3d(mats.overhead_bulbs.clone())));
                if let Some(wh) = warm_h {
                    parent.spawn((Mesh3d(wh), MeshMaterial3d(mats.warm_glow.clone())));
                }
            })
            .id();

        chunk_mgr.loaded.insert(
            key,
            LoadedChunkRecord {
                entity: root_entity,
                lod: built.lod,
            },
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn day_night_and_time_system(
    time: Res<Time>,
    mode: Res<State<GameMode>>,
    mut session: ResMut<GameSession>,
    mut player: ResMut<PlayerState>,
    mut daily_examined: ResMut<DailyExaminedBooks>,
    mut chunk_mgr: ResMut<ChunkManager>,
    mut fade_action: ResMut<PendingFadeAction>,
    mut clear_color: ResMut<ClearColor>,
    mut ambient: ResMut<AmbientLight>,
    mats: Res<LibraryMaterials>,
    mut std_mats: ResMut<Assets<StandardMaterial>>,
    mut sun_q: Query<&mut DirectionalLight, With<SunLight>>,
    mut fill_q: Query<&mut PointLight, With<PlayerFillLight>>,
    mut fog_q: Query<&mut DistanceFog, With<PlayerCamera>>,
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
        if next_raw >= SECONDS_PER_DAY {
            if daily_examined.reset_daily_at(&player.floor, &player.gallery) {
                chunk_mgr.mark_all_lod0_dirty();
            }
            player.day_rel_floor = 0;
            player.day_rel_gallery = 0;
        }
        session.save.time_of_day_seconds = next_raw.rem_euclid(SECONDS_PER_DAY);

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
                            let (new_t, woke_morning) = compute_bed_wake_time(prev);
                            let crossed_midnight = woke_morning || new_t < prev;
                            session.save.time_of_day_seconds = new_t;
                            if crossed_midnight {
                                if daily_examined.reset_daily_at(&player.floor, &player.gallery) {
                                    chunk_mgr.mark_all_lod0_dirty();
                                }
                                player.day_rel_floor = 0;
                                player.day_rel_gallery = 0;
                            }
                            sync_player_to_save(&player, &mut session.save);
                            save_to_disk_async(session.save.clone());
                            let msg = if woke_morning {
                                format!("The lights click back on · {}", format_clock(new_t))
                            } else {
                                format!("Woke · {}", format_clock(new_t))
                            };
                            session.toast_message = Some((msg, 3.4));
                            fade_action.hold_timer = 0.28;
                        }
                        FadeAction::FatalFallRespawn { wing } => {
                            session.save.time_of_day_seconds = next_morning_time();
                            if daily_examined.reset_daily_at(&player.floor, &player.gallery) {
                                chunk_mgr.mark_all_lod0_dirty();
                            }
                            player.day_rel_floor = 0;
                            player.day_rel_gallery = 0;
                            player.pitch = 0.0;
                            sync_player_to_save(&player, &mut session.save);
                            save_to_disk_async(session.save.clone());
                            session.toast_message = Some((
                                format!(
                                    "You fell to your death. Woke whole the next morning · {} Wing",
                                    wing.name()
                                ),
                                4.0,
                            ));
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

    if let Ok(mut fog) = fog_q.get_single_mut() {
        fog.color = bg_color;
        let density = if *mode.get() == GameMode::Ascension {
            0.0025
        } else {
            0.022 - d * 0.0182
        };
        fog.falloff = FogFalloff::Exponential { density };
    }

    ambient.color = Color::srgb(0.14 + d * 0.86, 0.17 + d * 0.80, 0.24 + d * 0.67);
    ambient.brightness = 55.0 + d * 940.0;

    if let Ok(mut sun) = sun_q.get_single_mut() {
        sun.illuminance = 80.0 + d * 4200.0;
    }
    if let Ok(mut fill) = fill_q.get_single_mut() {
        fill.intensity = 14_000.0 + d * 36_000.0;
    }
    if let Some(bulb_mat) = std_mats.get_mut(&mats.overhead_bulbs) {
        bulb_mat.base_color = Color::srgb(0.16 + d * 0.84, 0.14 + d * 0.84, 0.12 + d * 0.80);
        bulb_mat.emissive = LinearRgba::rgb(d * 2.6, d * 2.45, d * 2.15);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn player_movement_system(
    mut commands: Commands,
    time: Res<Time>,
    mode: Res<State<GameMode>>,
    keys: Res<ButtonInput<KeyCode>>,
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

    let window_focused = windows.get_single().map(|w| w.focused).unwrap_or(false);
    if *mode.get() != GameMode::Playing
        || session.fade_phase != FadePhase::None
        || !window_focused
        || cursor_state.released_by_os
    {
        mouse_motion.clear();
        return;
    }

    for ev in mouse_motion.read() {
        player.yaw = (player.yaw - ev.delta.x * player.sensitivity).rem_euclid(TAU);
        player.pitch -= ev.delta.y * player.sensitivity;
        let max_pitch = std::f32::consts::FRAC_PI_2 - 0.06;
        player.pitch = player.pitch.clamp(-max_pitch, max_pitch);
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
            &mut player,
            &mut session,
            &mut fade_action,
            &audio,
            &mut cam_tf,
        );
        return;
    }

    if player.can_vault_railing
        && (keys.just_pressed(KeyCode::KeyF) || keys.just_pressed(KeyCode::Space))
    {
        player.is_falling = true;
        player.fall_velocity = 2.0;
        player.fall_elapsed = 0.0;
        player.fall_distance_meters = 0.0;
        player.fall_floor_remainder = 0.0;
        let inward = if player.local_x < 0.0 { 1.0 } else { -1.0 };
        player.local_x = (if player.local_x < 0.0 { -1.0 } else { 1.0 }) * (CHASM_HALF_WIDTH - 0.8);
        player.air_vel_x = inward * 5.2;
        player.air_vel_z = -player.yaw.cos() * 2.0;
        return;
    }

    let mut forward = 0.0f32;
    let mut right = 0.0f32;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        forward += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        forward -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) {
        right += 1.0;
    }
    if keys.pressed(KeyCode::KeyA) {
        right -= 1.0;
    }

    let mut moved = false;
    let sprint = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);

    if forward != 0.0 || right != 0.0 {
        let len = (forward * forward + right * right).sqrt();
        forward /= len;
        right /= len;
        let speed = if sprint { 6.3 } else { 3.8 };
        let sin_y = player.yaw.sin();
        let cos_y = player.yaw.cos();
        let dx = (-sin_y * forward + cos_y * right) * speed * dt;
        let dz = (-cos_y * forward - sin_y * right) * speed * dt;

        let mut next_x = player.local_x;
        let mut next_z = player.local_z;
        let mut next_y = player.local_y;

        if let Some(h) =
            sample_walkable_height(&player, player.local_x + dx, player.local_z + dz, player.local_y)
        {
            next_x = player.local_x + dx;
            next_z = player.local_z + dz;
            next_y = h;
        } else if let Some(h) =
            sample_walkable_height(&player, player.local_x + dx, player.local_z, player.local_y)
        {
            next_x = player.local_x + dx;
            next_y = h;
        } else if let Some(h) =
            sample_walkable_height(&player, player.local_x, player.local_z + dz, player.local_y)
        {
            next_z = player.local_z + dz;
            next_y = h;
        }

        moved = (next_x - player.local_x).hypot(next_z - player.local_z) > 0.0004;
        player.local_x = next_x;
        player.local_z = next_z;
        player.local_y = next_y;

        while player.local_y >= FLOOR_HEIGHT {
            player.local_y -= FLOOR_HEIGHT;
            player.step_floor(1);
        }
        while player.local_y < 0.0 {
            player.local_y += FLOOR_HEIGHT;
            player.step_floor(-1);
        }

        while player.local_z > GALLERY_LENGTH * 0.5 {
            player.local_z -= GALLERY_LENGTH;
            player.step_gallery(1);
        }
        while player.local_z < -GALLERY_LENGTH * 0.5 {
            player.local_z += GALLERY_LENGTH;
            player.step_gallery(-1);
        }

        if moved {
            player.walk_bob_phase =
                (player.walk_bob_phase + dt * if sprint { 12.5 } else { 8.5 }).rem_euclid(TAU);
            let half = player.walk_bob_phase >= PI;
            if half != player.footstep_half {
                player.footstep_half = half;
                audio.play(&mut commands, &audio.footstep);
            }
        }
    }

    player.can_vault_railing = player.local_y.abs() < 0.3
        && (player.local_x.abs() - CHASM_HALF_WIDTH).abs() < 1.35;

    let bob = if moved {
        player.walk_bob_phase.sin() * 0.042
    } else {
        0.0
    };
    cam_tf.translation = Vec3::new(player.local_x, player.local_y + EYE_HEIGHT + bob, player.local_z);
    cam_tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
}

#[allow(clippy::too_many_arguments)]
fn update_falling(
    commands: &mut Commands,
    dt: f32,
    keys: &ButtonInput<KeyCode>,
    player: &mut PlayerState,
    session: &mut GameSession,
    fade_action: &mut PendingFadeAction,
    audio: &AudioBank,
    cam_tf: &mut Transform,
) {
    player.fall_elapsed = (player.fall_elapsed + dt).min(60.0);

    let mut forward = 0.0f32;
    let mut right = 0.0f32;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        forward += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        forward -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) {
        right += 1.0;
    }
    if keys.pressed(KeyCode::KeyA) {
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

    player.local_x += player.air_vel_x * dt;
    player.local_z += player.air_vel_z * dt;

    while player.local_z > GALLERY_LENGTH * 0.5 {
        player.local_z -= GALLERY_LENGTH;
        player.step_gallery(1);
    }
    while player.local_z < -GALLERY_LENGTH * 0.5 {
        player.local_z += GALLERY_LENGTH;
        player.step_gallery(-1);
    }

    let diving = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if diving {
        let accel = 28.0 + player.fall_elapsed * player.fall_elapsed * 24.0;
        player.fall_velocity = (player.fall_velocity + accel * dt).min(85_000.0);
    } else {
        let glide_terminal = 28.0;
        if player.fall_velocity < glide_terminal {
            player.fall_velocity = (player.fall_velocity + 11.5 * dt).min(glide_terminal);
        } else {
            player.fall_velocity = (player.fall_velocity * (-2.4 * dt).exp()).max(glide_terminal);
        }
    }

    let meters = player.fall_velocity * dt;
    player.fall_distance_meters = (player.fall_distance_meters + meters).min(100.0);
    player.fall_floor_remainder += meters / FLOOR_HEIGHT;

    let whole_floors = player.fall_floor_remainder.floor() as i64;
    if whole_floors > 0 {
        player.fall_floor_remainder -= whole_floors as f32;
        player.step_floor(-whole_floors);
    }

    let mut landed_wing: Option<Wing> = None;
    if (keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::KeyE))
        && player.fall_elapsed > 0.2
    {
        landed_wing = player.grabbable_edge();
    }
    if landed_wing.is_none() && player.fall_elapsed > 0.35 {
        if player.local_x <= -(CHASM_HALF_WIDTH + 0.05) {
            landed_wing = Some(Wing::West);
        } else if player.local_x >= CHASM_HALF_WIDTH + 0.05 {
            landed_wing = Some(Wing::East);
        }
    }

    if let Some(target_wing) = landed_wing {
        let fatal = player.is_fall_fatal();

        player.is_falling = false;
        player.fall_velocity = 0.0;
        player.air_vel_x = 0.0;
        player.air_vel_z = 0.0;
        player.fall_elapsed = 0.0;
        player.fall_distance_meters = 0.0;
        player.fall_floor_remainder = 0.0;
        player.local_y = 0.0;
        player.wing = target_wing;
        player.local_x = target_wing.sign() * (CHASM_HALF_WIDTH + 0.9);

        sync_player_to_save(player, &mut session.save);

        if fatal {
            audio.play(commands, &audio.impact);
            session.fade_is_death = true;
            session.fade_phase = FadePhase::FadingOut;
            fade_action.action = Some(FadeAction::FatalFallRespawn { wing: target_wing });
        } else {
            audio.play(commands, &audio.footstep);
            save_to_disk_async(session.save.clone());
        }

        cam_tf.translation = Vec3::new(player.local_x, EYE_HEIGHT, player.local_z);
        cam_tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
        return;
    }

    let visual_y = (1.0 - player.fall_floor_remainder) * FLOOR_HEIGHT;
    cam_tf.translation = Vec3::new(player.local_x, visual_y - FLOOR_HEIGHT * 0.5, player.local_z);
    cam_tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
}

fn sample_walkable_height(player: &PlayerState, x: f32, z: f32, current_y: f32) -> Option<f32> {
    if player.wing == Wing::West && x > -(CHASM_HALF_WIDTH + 0.45) {
        return None;
    }
    if player.wing == Wing::East && x < CHASM_HALF_WIDTH + 0.45 {
        return None;
    }

    let abs_x = x.abs();
    let gal_shift = (z / GALLERY_LENGTH).round() as i64;
    let z_rel = z - gal_shift as f32 * GALLERY_LENGTH;
    let kiosk = ((player.gallery.mod5() as i64 + gal_shift).rem_euclid(5)) == 0;

    let flat_level = || -> Option<f32> {
        if current_y.abs() <= 0.75 {
            Some(0.0)
        } else if (current_y - FLOOR_HEIGHT).abs() <= 0.75 {
            Some(FLOOR_HEIGHT)
        } else {
            None
        }
    };

    if abs_x >= CHASM_HALF_WIDTH + 0.45 && abs_x <= WALL_OFFSET - 0.85 {
        return flat_level();
    }
    if !kiosk {
        return None;
    }

    if abs_x > WALL_OFFSET - 0.85 && abs_x <= WALL_OFFSET + 0.35 {
        return if (-1.15..=1.15).contains(&z_rel) {
            flat_level()
        } else {
            None
        };
    }

    if abs_x > WALL_OFFSET + 0.35 && abs_x <= VESTIBULE_OUTER {
        if (-4.35..=4.35).contains(&z_rel) {
            if abs_x >= 20.55 && (-0.78..=0.08).contains(&z_rel) {
                return None;
            }
            return flat_level();
        }
        return None;
    }

    if abs_x > VESTIBULE_OUTER && abs_x <= VESTIBULE_OUTER + 0.45 {
        if (0.92..=2.08).contains(&z_rel) {
            return flat_level();
        }
    }

    if abs_x > VESTIBULE_OUTER + 0.45 && abs_x <= ROOM_OUTER - 0.4 {
        if (-0.32..=4.3).contains(&z_rel) {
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
        ReturnSlot,
        Bed,
    }
    let mut raw_hit: Option<RawHit> = None;

    let wing = player.wing;
    let ws = wing.sign();
    let face_sign = -ws;

    for dg in -1i64..=1i64 {
        let z_center = dg as f32 * GALLERY_LENGTH;
        let kiosk_here = ((player.gallery.mod5() as i64 + dg).rem_euclid(5)) == 0;

        if kiosk_here {
            let chute_center = Vec3::new(ws * 21.02, 0.675, z_center - 0.35);
            let chute_half = Vec3::new(0.28, 0.70, 0.34);
            if let Some(t) = ray_aabb(origin, dir, chute_center - chute_half, chute_center + chute_half) {
                if t < best_t {
                    best_t = t;
                    raw_hit = Some(RawHit::ReturnSlot);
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
                        raw_hit = Some(RawHit::Bed);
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
                            best_t = t;
                            let is_checked = daily_examined.contains_rel(
                                player.day_rel_floor,
                                player.day_rel_gallery.saturating_add(dg),
                                wing,
                                bc as u8,
                                sh as u8,
                                vol as u8,
                            );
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
        Some(RawHit::ReturnSlot) => player.hover = Some(HoverTarget::ReturnSlot),
        Some(RawHit::Bed) => player.hover = Some(HoverTarget::Bed),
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
