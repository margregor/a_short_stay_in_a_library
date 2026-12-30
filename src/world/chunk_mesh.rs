use crate::constants::{
    Wing, BOOKCASES_PER_GALLERY, BOOKS_PER_SHELF, CHASM_HALF_WIDTH, CLEAR_HEIGHT, FLOOR_HEIGHT,
    GALLERY_LENGTH, SHELVES_PER_BOOKCASE, SLAB_THICKNESS, STAIR_LANDING_X, STAIR_START_X,
    WALKWAY_WIDTH, WALL_OFFSET,
};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

pub const CHUNK_FLOORS: i64 = 4;
pub const CHUNK_GALLERIES: i64 = 4;

/// Coarse outer super-chunks (16 floors x 8 galleries = 67.2m x 80m each) aligned to the inner
/// fine grid, giving >= 400m render distance in every vertical and horizontal direction so
/// chunks dissolve completely into ExponentialSquared fog before the grid edge (zero pop-in!).
pub const MACRO_FLOORS: i64 = CHUNK_FLOORS * 4; // 16 floors = 67.2m
pub const MACRO_GALLERIES: i64 = CHUNK_GALLERIES * 2; // 8 galleries = 80.0m
pub const MACRO_RADIUS_Y: i64 = 6; // 13 macro chunks = 208 floors = 873.6m vertical span
pub const MACRO_RADIUS_Z: i64 = 5; // 11 macro chunks = 88 galleries = 880.0m corridor span

pub const UNIFORM_BOOK_COLOR: [f32; 3] = [0.30, 0.14, 0.11];
const UNIFORM_BOOK_LOD_COLOR: [f32; 3] = [0.27, 0.125, 0.098];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChunkLod {
    Lod0,
    Lod1,
    MacroLod2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ChunkBounds {
    /// True if local_floor == 0 is the solid bottom floor (floor 0).
    pub has_bottom: bool,
    /// True if local_floor == CHUNK_FLOORS - 1 is the solid top floor (floor MAX).
    pub has_top: bool,
    /// True if local_gallery == 0 is the solid North end wall (gallery 0).
    pub has_north_end: bool,
    /// True if local_gallery == CHUNK_GALLERIES - 1 is the solid South end wall (gallery MAX).
    pub has_south_end: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalExaminedBook {
    pub local_floor: u8,   // 0..3
    pub local_gallery: u8, // 0..3
    pub wing: Wing,
    pub bookcase: u8,
    pub shelf: u8,
    pub volume: u8,
    /// True when the book has been taken into the satchel or dropped into the Return Slot today.
    pub missing: bool,
}

pub struct BuiltChunkData {
    pub matte_mesh: Mesh,
    pub metal_mesh: Mesh,
    pub books_mesh: Mesh,
    pub overhead_bulbs_mesh: Mesh,
    pub warm_glow_mesh: Mesh,
}

struct MeshAccum {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl MeshAccum {
    fn with_capacity(boxes: usize) -> Self {
        Self {
            positions: Vec::with_capacity(boxes * 24),
            normals: Vec::with_capacity(boxes * 24),
            colors: Vec::with_capacity(boxes * 24),
            indices: Vec::with_capacity(boxes * 36),
        }
    }

    #[inline]
    fn push_quad(&mut self, verts: [[f32; 3]; 4], normal: [f32; 3], col: [f32; 4]) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&verts);
        self.normals.extend_from_slice(&[normal; 4]);
        self.colors.extend_from_slice(&[col; 4]);
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    #[inline]
    fn push_box(&mut self, center: Vec3, size: Vec3, color: [f32; 3]) {
        let hx = size.x * 0.5;
        let hy = size.y * 0.5;
        let hz = size.z * 0.5;
        let cx = center.x;
        let cy = center.y;
        let cz = center.z;
        let col = [color[0], color[1], color[2], 1.0];

        self.push_quad(
            [
                [cx + hx, cy - hy, cz + hz],
                [cx + hx, cy - hy, cz - hz],
                [cx + hx, cy + hy, cz - hz],
                [cx + hx, cy + hy, cz + hz],
            ],
            [1.0, 0.0, 0.0],
            col,
        );
        self.push_quad(
            [
                [cx - hx, cy - hy, cz - hz],
                [cx - hx, cy - hy, cz + hz],
                [cx - hx, cy + hy, cz + hz],
                [cx - hx, cy + hy, cz - hz],
            ],
            [-1.0, 0.0, 0.0],
            col,
        );
        self.push_quad(
            [
                [cx - hx, cy + hy, cz + hz],
                [cx + hx, cy + hy, cz + hz],
                [cx + hx, cy + hy, cz - hz],
                [cx - hx, cy + hy, cz - hz],
            ],
            [0.0, 1.0, 0.0],
            col,
        );
        self.push_quad(
            [
                [cx - hx, cy - hy, cz - hz],
                [cx + hx, cy - hy, cz - hz],
                [cx + hx, cy - hy, cz + hz],
                [cx - hx, cy - hy, cz + hz],
            ],
            [0.0, -1.0, 0.0],
            col,
        );
        self.push_quad(
            [
                [cx - hx, cy - hy, cz + hz],
                [cx + hx, cy - hy, cz + hz],
                [cx + hx, cy + hy, cz + hz],
                [cx - hx, cy + hy, cz + hz],
            ],
            [0.0, 0.0, 1.0],
            col,
        );
        self.push_quad(
            [
                [cx + hx, cy - hy, cz - hz],
                [cx - hx, cy - hy, cz - hz],
                [cx - hx, cy + hy, cz - hz],
                [cx + hx, cy + hy, cz - hz],
            ],
            [0.0, 0.0, -1.0],
            col,
        );
    }

    #[inline]
    fn push_book_visible(&mut self, center: Vec3, size: Vec3, face_sign: f32, color: [f32; 3]) {
        let hx = size.x * 0.5;
        let hy = size.y * 0.5;
        let hz = size.z * 0.5;
        let cx = center.x;
        let cy = center.y;
        let cz = center.z;
        let col = [color[0], color[1], color[2], 1.0];

        if face_sign > 0.0 {
            self.push_quad(
                [
                    [cx + hx, cy - hy, cz + hz],
                    [cx + hx, cy - hy, cz - hz],
                    [cx + hx, cy + hy, cz - hz],
                    [cx + hx, cy + hy, cz + hz],
                ],
                [1.0, 0.0, 0.0],
                col,
            );
        } else {
            self.push_quad(
                [
                    [cx - hx, cy - hy, cz - hz],
                    [cx - hx, cy - hy, cz + hz],
                    [cx - hx, cy + hy, cz + hz],
                    [cx - hx, cy + hy, cz - hz],
                ],
                [-1.0, 0.0, 0.0],
                col,
            );
        }
        let top_col = [0.76, 0.70, 0.58, 1.0];
        self.push_quad(
            [
                [cx - hx, cy + hy, cz + hz],
                [cx + hx, cy + hy, cz + hz],
                [cx + hx, cy + hy, cz - hz],
                [cx - hx, cy + hy, cz - hz],
            ],
            [0.0, 1.0, 0.0],
            top_col,
        );
        let side_col = [color[0] * 0.85, color[1] * 0.85, color[2] * 0.85, 1.0];
        self.push_quad(
            [
                [cx - hx, cy - hy, cz + hz],
                [cx + hx, cy - hy, cz + hz],
                [cx + hx, cy + hy, cz + hz],
                [cx - hx, cy + hy, cz + hz],
            ],
            [0.0, 0.0, 1.0],
            side_col,
        );
        self.push_quad(
            [
                [cx + hx, cy - hy, cz - hz],
                [cx - hx, cy - hy, cz - hz],
                [cx - hx, cy + hy, cz - hz],
                [cx + hx, cy + hy, cz - hz],
            ],
            [0.0, 0.0, -1.0],
            side_col,
        );
    }

    fn into_mesh(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        );
        let uvs = vec![[0.0, 0.0]; self.positions.len()];
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }
}

pub fn build_chunk_data(
    gallery_base_mod5: u8,
    lod: ChunkLod,
    bounds: ChunkBounds,
    local_examined: &[LocalExaminedBook],
) -> BuiltChunkData {
    match lod {
        ChunkLod::Lod0 => build_lod0_or_lod1(
            gallery_base_mod5,
            ChunkLod::Lod0,
            bounds,
            local_examined,
        ),
        ChunkLod::Lod1 => build_lod0_or_lod1(gallery_base_mod5, ChunkLod::Lod1, bounds, &[]),
        ChunkLod::MacroLod2 => build_lod2_sized(MACRO_FLOORS, MACRO_GALLERIES, bounds),
    }
}

const COL_STONE_A: [f32; 3] = [0.64, 0.56, 0.45];
const COL_STONE_B: [f32; 3] = [0.58, 0.50, 0.40];
const COL_BOTTOM_TILE_A: [f32; 3] = [0.57, 0.50, 0.41];
const COL_BOTTOM_TILE_B: [f32; 3] = [0.52, 0.45, 0.36];
const COL_END_WALL: [f32; 3] = [0.67, 0.60, 0.49];
const COL_STAIR: [f32; 3] = [0.56, 0.49, 0.39];
const COL_WALL: [f32; 3] = [0.71, 0.64, 0.53];
const COL_BEAM: [f32; 3] = [0.62, 0.54, 0.44];
const COL_OAK: [f32; 3] = [0.24, 0.13, 0.07];
const COL_IRON: [f32; 3] = [0.11, 0.11, 0.12];
const COL_BRASS: [f32; 3] = [0.68, 0.48, 0.18];
const COL_MATTRESS: [f32; 3] = [0.86, 0.82, 0.74];
const COL_BLANKET: [f32; 3] = [0.21, 0.27, 0.33];
const COL_BULB: [f32; 3] = [1.0, 0.98, 0.92];
const COL_WARM: [f32; 3] = [1.0, 0.72, 0.28];
const COL_CLOCK_FACE: [f32; 3] = [0.95, 0.91, 0.82];

fn push_end_wall(matte: &mut MeshAccum, y_base: f32, z_wall_center: f32, inward_dir: f32) {
    let full_w = (WALL_OFFSET + 0.24) * 2.0;
    matte.push_box(
        Vec3::new(0.0, y_base + CLEAR_HEIGHT * 0.5 - SLAB_THICKNESS * 0.5, z_wall_center),
        Vec3::new(full_w, FLOOR_HEIGHT, 0.32),
        COL_END_WALL,
    );
    // Architectural pilasters and chasm stringcourse on the interior face
    let face_z = z_wall_center + inward_dir * 0.28;
    for px in [-7.0_f32, 7.0_f32] {
        matte.push_box(
            Vec3::new(px, y_base + CLEAR_HEIGHT * 0.5, face_z),
            Vec3::new(0.68, CLEAR_HEIGHT, 0.24),
            COL_BEAM,
        );
    }
    matte.push_box(
        Vec3::new(0.0, y_base + CLEAR_HEIGHT - 0.14, z_wall_center + inward_dir * 0.26),
        Vec3::new(CHASM_HALF_WIDTH * 2.0, 0.28, 0.20),
        COL_BEAM,
    );
}

fn build_lod2_sized(floors: i64, galleries: i64, bounds: ChunkBounds) -> BuiltChunkData {
    let mut matte = MeshAccum::with_capacity((floors as usize) * 14 + 8);
    let mut metal = MeshAccum::with_capacity((floors as usize) * ((galleries as usize) * 2 + 4) + 4);
    let mut books = MeshAccum::with_capacity((floors as usize) * 2 + 4);
    let mut bulbs = MeshAccum::with_capacity((floors as usize) * (galleries as usize) * 2);
    let warm_glow = MeshAccum::with_capacity(0);

    let span_z = galleries as f32 * GALLERY_LENGTH;
    let z_mid = (galleries as f32 - 1.0) * 0.5 * GALLERY_LENGTH;
    let full_w = (WALL_OFFSET + 0.24) * 2.0;

    for lf in 0..floors {
        let y_base = lf as f32 * FLOOR_HEIGHT;
        let is_bottom_floor = bounds.has_bottom && lf == 0;
        let is_top_floor = bounds.has_top && lf == floors - 1;

        if is_bottom_floor {
            matte.push_box(
                Vec3::new(0.0, y_base - SLAB_THICKNESS * 0.5, z_mid),
                Vec3::new(CHASM_HALF_WIDTH * 2.0, SLAB_THICKNESS, span_z),
                COL_BOTTOM_TILE_A,
            );
        }
        if is_top_floor {
            matte.push_box(
                Vec3::new(0.0, y_base + FLOOR_HEIGHT - SLAB_THICKNESS * 0.5, z_mid),
                Vec3::new(full_w, SLAB_THICKNESS, span_z),
                COL_BEAM,
            );
        }
        if bounds.has_north_end {
            push_end_wall(&mut matte, y_base, -GALLERY_LENGTH * 0.5 - 0.18, 1.0);
        }
        if bounds.has_south_end {
            let south_z = (galleries as f32 - 1.0) * GALLERY_LENGTH + GALLERY_LENGTH * 0.5 + 0.18;
            push_end_wall(&mut matte, y_base, south_z, -1.0);
        }

        for wing in [Wing::West, Wing::East] {
            let ws = wing.sign();
            let face_sign = -ws;
            let deck_x = ws * (CHASM_HALF_WIDTH + WALKWAY_WIDTH * 0.5);

            matte.push_box(
                Vec3::new(deck_x, y_base - SLAB_THICKNESS * 0.5, z_mid),
                Vec3::new(WALKWAY_WIDTH, SLAB_THICKNESS, span_z),
                COL_STONE_A,
            );
            matte.push_box(
                Vec3::new(ws * (WALL_OFFSET + 0.12), y_base + CLEAR_HEIGHT * 0.5, z_mid),
                Vec3::new(0.24, CLEAR_HEIGHT, span_z),
                COL_WALL,
            );
            matte.push_box(
                Vec3::new(ws * WALL_OFFSET + face_sign * 0.22, y_base + 3.15, z_mid),
                Vec3::new(0.46, 0.1, span_z),
                COL_OAK,
            );
            matte.push_box(
                Vec3::new(ws * WALL_OFFSET + face_sign * 0.22, y_base + 0.40, z_mid),
                Vec3::new(0.46, 0.1, span_z),
                COL_OAK,
            );
            books.push_box(
                Vec3::new(ws * WALL_OFFSET + face_sign * 0.20, y_base + 1.78, z_mid),
                Vec3::new(0.32, 2.66, span_z),
                UNIFORM_BOOK_LOD_COLOR,
            );
            if !is_bottom_floor {
                let rail_x = ws * (CHASM_HALF_WIDTH + 0.08);
                metal.push_box(
                    Vec3::new(rail_x, y_base + 1.05, z_mid),
                    Vec3::new(0.08, 0.08, span_z),
                    COL_IRON,
                );
                metal.push_box(
                    Vec3::new(rail_x, y_base + 0.55, z_mid),
                    Vec3::new(0.05, 0.05, span_z),
                    COL_IRON,
                );
            }
            for lg in 0..galleries {
                let z_center = lg as f32 * GALLERY_LENGTH;
                let seam_z = z_center - GALLERY_LENGTH * 0.5;
                metal.push_box(
                    Vec3::new(ws * (CHASM_HALF_WIDTH + 0.1), y_base + CLEAR_HEIGHT * 0.5, seam_z),
                    Vec3::new(0.16, CLEAR_HEIGHT, 0.16),
                    COL_IRON,
                );
                bulbs.push_box(
                    Vec3::new(ws * (CHASM_HALF_WIDTH + 2.5), y_base + CLEAR_HEIGHT - 0.07, z_center),
                    Vec3::new(0.32, 0.1, 1.8),
                    COL_BULB,
                );
            }
        }
    }

    BuiltChunkData {
        matte_mesh: matte.into_mesh(),
        metal_mesh: metal.into_mesh(),
        books_mesh: books.into_mesh(),
        overhead_bulbs_mesh: bulbs.into_mesh(),
        warm_glow_mesh: warm_glow.into_mesh(),
    }
}

fn build_lod0_or_lod1(
    gallery_base_mod5: u8,
    lod: ChunkLod,
    bounds: ChunkBounds,
    local_examined: &[LocalExaminedBook],
) -> BuiltChunkData {
    let is_lod0 = lod == ChunkLod::Lod0;
    let mut matte = MeshAccum::with_capacity(if is_lod0 { 1650 } else { 750 });
    let mut metal = MeshAccum::with_capacity(500);
    let mut books = MeshAccum::with_capacity(if is_lod0 { 14000 } else { 700 });
    let mut bulbs = MeshAccum::with_capacity(64);
    let mut warm_glow = MeshAccum::with_capacity(16);
    let full_w = (WALL_OFFSET + 0.24) * 2.0;

    for lf in 0..CHUNK_FLOORS {
        let y_base = lf as f32 * FLOOR_HEIGHT;
        let is_bottom_floor = bounds.has_bottom && lf == 0;
        let is_top_floor = bounds.has_top && lf == CHUNK_FLOORS - 1;

        for lg in 0..CHUNK_GALLERIES {
            let z_center = lg as f32 * GALLERY_LENGTH;
            let seam_z = z_center - GALLERY_LENGTH * 0.5;
            let kiosk_here = ((gallery_base_mod5 as i64 + lg) % 5) == 0;

            if is_bottom_floor {
                // Solid tiled stone floor spanning the entire 28m chasm
                let strip_w = (CHASM_HALF_WIDTH * 2.0) / 4.0;
                for s in 0..4 {
                    let sx = -CHASM_HALF_WIDTH + (s as f32 + 0.5) * strip_w;
                    let col = if ((lg + s as i64) & 1) == 0 {
                        COL_BOTTOM_TILE_A
                    } else {
                        COL_BOTTOM_TILE_B
                    };
                    matte.push_box(
                        Vec3::new(sx, y_base - SLAB_THICKNESS * 0.5, z_center),
                        Vec3::new(strip_w, SLAB_THICKNESS, GALLERY_LENGTH),
                        col,
                    );
                }
            }

            if is_top_floor {
                // Continuous solid library ceiling across walkways and 28m chasm
                matte.push_box(
                    Vec3::new(0.0, y_base + FLOOR_HEIGHT - SLAB_THICKNESS * 0.5, z_center),
                    Vec3::new(full_w, SLAB_THICKNESS, GALLERY_LENGTH),
                    COL_WALL,
                );
                // Transverse stone ceiling beam spanning the chasm
                matte.push_box(
                    Vec3::new(0.0, y_base + CLEAR_HEIGHT - 0.18, seam_z),
                    Vec3::new(CHASM_HALF_WIDTH * 2.0, 0.36, 0.42),
                    COL_BEAM,
                );
                // Overhead ceiling light strips across the top of the chasm
                for lx in [-6.5_f32, 6.5_f32] {
                    bulbs.push_box(
                        Vec3::new(lx, y_base + CLEAR_HEIGHT - 0.07, z_center),
                        Vec3::new(0.36, 0.1, 2.2),
                        COL_BULB,
                    );
                }
            }

            if bounds.has_north_end && lg == 0 {
                push_end_wall(&mut matte, y_base, z_center - GALLERY_LENGTH * 0.5 - 0.18, 1.0);
            }
            if bounds.has_south_end && lg == CHUNK_GALLERIES - 1 {
                push_end_wall(&mut matte, y_base, z_center + GALLERY_LENGTH * 0.5 + 0.18, -1.0);
            }

            let case_offsets: [f32; 4] = if kiosk_here {
                [-4.0, -2.35, 2.35, 4.0]
            } else {
                [-3.6, -1.2, 1.2, 3.6]
            };
            let case_width: f32 = if kiosk_here { 1.52 } else { 2.12 };

            for wing in [Wing::West, Wing::East] {
                let ws = wing.sign();
                let face_sign = -ws;
                let deck_x = ws * (CHASM_HALF_WIDTH + WALKWAY_WIDTH * 0.5);

                let stone_col = if ((lf + lg) & 1) == 0 {
                    COL_STONE_A
                } else {
                    COL_STONE_B
                };
                matte.push_box(
                    Vec3::new(deck_x, y_base - SLAB_THICKNESS * 0.5, z_center),
                    Vec3::new(WALKWAY_WIDTH, SLAB_THICKNESS, GALLERY_LENGTH),
                    stone_col,
                );

                if !is_bottom_floor {
                    let rail_x = ws * (CHASM_HALF_WIDTH + 0.08);
                    metal.push_box(
                        Vec3::new(rail_x, y_base + 1.05, z_center),
                        Vec3::new(0.08, 0.08, GALLERY_LENGTH),
                        COL_IRON,
                    );
                    metal.push_box(
                        Vec3::new(rail_x, y_base + 0.55, z_center),
                        Vec3::new(0.05, 0.05, GALLERY_LENGTH),
                        COL_IRON,
                    );
                    // Include railing balusters in both Lod0 and Lod1 so barriers never pop in nearby while falling
                    for b in 0..10 {
                        let bz = z_center - 4.5 + b as f32;
                        metal.push_box(
                            Vec3::new(rail_x, y_base + 0.525, bz),
                            Vec3::new(0.05, 1.05, 0.05),
                            COL_IRON,
                        );
                    }
                }

                matte.push_box(
                    Vec3::new(ws * (WALL_OFFSET - 0.2), y_base + CLEAR_HEIGHT * 0.5, seam_z),
                    Vec3::new(0.38, CLEAR_HEIGHT, 0.34),
                    COL_WALL,
                );
                metal.push_box(
                    Vec3::new(ws * (CHASM_HALF_WIDTH + 0.1), y_base + CLEAR_HEIGHT * 0.5, seam_z),
                    Vec3::new(0.16, CLEAR_HEIGHT, 0.16),
                    COL_IRON,
                );
                matte.push_box(
                    Vec3::new(deck_x, y_base + CLEAR_HEIGHT - 0.12, seam_z),
                    Vec3::new(WALKWAY_WIDTH - 0.04, 0.24, 0.32),
                    COL_BEAM,
                );

                bulbs.push_box(
                    Vec3::new(
                        ws * (CHASM_HALF_WIDTH + 2.5),
                        y_base + CLEAR_HEIGHT - 0.07,
                        z_center,
                    ),
                    Vec3::new(0.32, 0.1, 1.8),
                    COL_BULB,
                );

                let wall_x = ws * (WALL_OFFSET + 0.12);
                if !kiosk_here {
                    matte.push_box(
                        Vec3::new(wall_x, y_base + CLEAR_HEIGHT * 0.5, z_center),
                        Vec3::new(0.24, CLEAR_HEIGHT, GALLERY_LENGTH),
                        COL_WALL,
                    );
                } else {
                    for seg_z in [-3.225_f32, 3.225_f32] {
                        matte.push_box(
                            Vec3::new(wall_x, y_base + CLEAR_HEIGHT * 0.5, z_center + seg_z),
                            Vec3::new(0.24, CLEAR_HEIGHT, 3.55),
                            COL_WALL,
                        );
                    }
                    let lintel_h = CLEAR_HEIGHT - 3.0;
                    matte.push_box(
                        Vec3::new(wall_x, y_base + 3.0 + lintel_h * 0.5, z_center),
                        Vec3::new(0.24, lintel_h, 2.9),
                        COL_WALL,
                    );

                    if is_lod0 {
                        build_kiosk_room_and_stairs_geometry(
                            &mut matte,
                            &mut metal,
                            &mut bulbs,
                            &mut warm_glow,
                            ws,
                            y_base,
                            z_center,
                            is_bottom_floor,
                            is_top_floor,
                        );
                    }
                }

                let frame_depth = 0.44;
                let case_x = ws * WALL_OFFSET + face_sign * (frame_depth * 0.5);
                let usable_width = case_width - 0.12;

                for bc in 0..BOOKCASES_PER_GALLERY {
                    let z_case = z_center + case_offsets[bc];

                    matte.push_box(
                        Vec3::new(ws * WALL_OFFSET + face_sign * 0.04, y_base + 1.6, z_case),
                        Vec3::new(0.05, 3.1, case_width),
                        COL_OAK,
                    );
                    matte.push_box(
                        Vec3::new(case_x, y_base + 1.6, z_case - case_width * 0.5),
                        Vec3::new(frame_depth, 3.1, 0.06),
                        COL_OAK,
                    );
                    matte.push_box(
                        Vec3::new(case_x, y_base + 1.6, z_case + case_width * 0.5),
                        Vec3::new(frame_depth, 3.1, 0.06),
                        COL_OAK,
                    );
                    matte.push_box(
                        Vec3::new(case_x, y_base + 3.15, z_case),
                        Vec3::new(frame_depth + 0.06, 0.08, case_width + 0.06),
                        COL_OAK,
                    );

                    for sh in 0..SHELVES_PER_BOOKCASE {
                        let shelf_y = y_base + 0.42 + sh as f32 * 0.52;
                        matte.push_box(
                            Vec3::new(case_x, shelf_y, z_case),
                            Vec3::new(frame_depth, 0.04, case_width),
                            COL_OAK,
                        );

                        if is_lod0 {
                            let slot_step = usable_width / BOOKS_PER_SHELF as f32;
                            let book_h = 0.33;
                            let book_t = (slot_step * 0.86).min(0.048);

                            for vol in 0..BOOKS_PER_SHELF {
                                let mut pull = 0.0_f32;
                                let mut is_missing = false;
                                if !local_examined.is_empty() {
                                    for entry in local_examined {
                                        if entry.local_floor == lf as u8
                                            && entry.local_gallery == lg as u8
                                            && entry.wing == wing
                                            && entry.bookcase == bc as u8
                                            && entry.shelf == sh as u8
                                            && entry.volume == vol as u8
                                        {
                                            if entry.missing {
                                                is_missing = true;
                                            } else {
                                                pull = 0.04;
                                            }
                                            break;
                                        }
                                    }
                                }
                                if is_missing {
                                    continue;
                                }
                                let book_x = ws * WALL_OFFSET + face_sign * (0.24 + pull);
                                let book_z =
                                    z_case - usable_width * 0.5 + (vol as f32 + 0.5) * slot_step;

                                books.push_book_visible(
                                    Vec3::new(book_x, shelf_y + 0.02 + book_h * 0.5, book_z),
                                    Vec3::new(0.24, book_h, book_t),
                                    face_sign,
                                    UNIFORM_BOOK_COLOR,
                                );
                            }
                        } else {
                            books.push_book_visible(
                                Vec3::new(
                                    ws * WALL_OFFSET + face_sign * 0.24,
                                    shelf_y + 0.02 + 0.165,
                                    z_case,
                                ),
                                Vec3::new(0.24, 0.33, usable_width),
                                face_sign,
                                UNIFORM_BOOK_LOD_COLOR,
                            );
                        }
                    }
                }
            }
        }
    }

    BuiltChunkData {
        matte_mesh: matte.into_mesh(),
        metal_mesh: metal.into_mesh(),
        books_mesh: books.into_mesh(),
        overhead_bulbs_mesh: bulbs.into_mesh(),
        warm_glow_mesh: warm_glow.into_mesh(),
    }
}

#[allow(clippy::too_many_arguments)]
fn build_kiosk_room_and_stairs_geometry(
    matte: &mut MeshAccum,
    metal: &mut MeshAccum,
    bulbs: &mut MeshAccum,
    warm_glow: &mut MeshAccum,
    ws: f32,
    y_base: f32,
    z_center: f32,
    is_bottom_floor: bool,
    is_top_floor: bool,
) {
    let add = |acc: &mut MeshAccum,
               w: f32,
               h: f32,
               d: f32,
               abs_x: f32,
               y: f32,
               z_rel: f32,
               col: [f32; 3]| {
        acc.push_box(
            Vec3::new(ws * abs_x, y_base + y, z_center + z_rel),
            Vec3::new(w, h, d),
            col,
        );
    };

    add(matte, 2.4, SLAB_THICKNESS, 9.2, 20.2, -SLAB_THICKNESS * 0.5, 0.0, COL_STONE_A);
    add(matte, 2.38, CLEAR_HEIGHT, 0.22, 20.2, CLEAR_HEIGHT * 0.5, -4.65, COL_WALL);
    add(matte, 2.38, CLEAR_HEIGHT, 0.22, 20.2, CLEAR_HEIGHT * 0.5, 4.65, COL_WALL);

    add(matte, 0.22, CLEAR_HEIGHT, 2.08, 21.4, CLEAR_HEIGHT * 0.5, -0.35, COL_WALL);
    add(matte, 0.22, CLEAR_HEIGHT, 2.28, 21.4, CLEAR_HEIGHT * 0.5, 3.45, COL_WALL);
    add(
        matte,
        0.22,
        CLEAR_HEIGHT - 2.6,
        1.6,
        21.4,
        2.6 + (CLEAR_HEIGHT - 2.6) * 0.5,
        1.5,
        COL_WALL,
    );

    add(metal, 0.5, 1.35, 0.62, 21.02, 0.675, -0.35, COL_IRON);
    add(metal, 0.04, 0.18, 0.44, 20.77, 1.08, -0.35, COL_BRASS);
    add(warm_glow, 0.06, 0.09, 0.36, 20.74, 1.08, -0.35, COL_WARM);

    // Analog wall clock mounted above every Return Slot (strictly non-overlapping depth layers)
    let clock_y = 2.42_f32;
    let clock_z = -0.35_f32;
    add(matte, 0.05, 0.80, 0.80, 21.265, clock_y, clock_z, COL_OAK);
    add(metal, 0.02, 0.72, 0.72, 21.230, clock_y, clock_z, COL_BRASS);
    add(matte, 0.02, 0.64, 0.64, 21.210, clock_y, clock_z, COL_CLOCK_FACE);
    for h in 0..12 {
        let ang = (h as f32) * std::f32::consts::TAU / 12.0;
        let dy = ang.cos() * 0.245;
        let dz = ws * ang.sin() * 0.245;
        let (th, td) = if h == 0 || h == 6 {
            (0.065, 0.026)
        } else if h == 3 || h == 9 {
            (0.026, 0.065)
        } else {
            (0.028, 0.028)
        };
        add(metal, 0.016, th, td, 21.192, clock_y + dy, clock_z + dz, COL_IRON);
    }
    // Vestibule ceiling bulb illuminating the Return Slot & analog clock
    add(bulbs, 0.30, 0.10, 1.4, 20.2, CLEAR_HEIGHT - 0.08, -0.35, COL_BULB);

    add(matte, 7.0, SLAB_THICKNESS, 5.3, 24.9, -SLAB_THICKNESS * 0.5, 1.95, COL_STONE_A);
    add(matte, 0.24, CLEAR_HEIGHT, 5.3, 28.45, CLEAR_HEIGHT * 0.5, 1.95, COL_WALL);
    add(matte, 6.88, CLEAR_HEIGHT, 0.24, 24.95, CLEAR_HEIGHT * 0.5, 4.65, COL_WALL);
    add(matte, 6.88, CLEAR_HEIGHT, 0.24, 24.95, CLEAR_HEIGHT * 0.5, -0.7, COL_WALL);
    add(bulbs, 1.8, 0.1, 0.32, 24.9, CLEAR_HEIGHT - 0.08, 2.0, COL_BULB);

    let beds: [(f32, f32, bool); 4] = [
        (23.0, 3.9, false),
        (25.8, 3.9, false),
        (27.35, 2.35, true),
        (27.35, 0.45, true),
    ];
    for (bx, bz, rot) in beds {
        let len_x = if rot { 1.75 } else { 0.92 };
        let len_z = if rot { 0.92 } else { 1.75 };
        add(matte, len_x, 0.26, len_z, bx, 0.13, bz, COL_OAK);
        add(matte, len_x * 0.94, 0.2, len_z * 0.94, bx, 0.36, bz, COL_MATTRESS);
        add(
            matte,
            if rot { len_x * 0.62 } else { len_x * 0.96 },
            0.06,
            if rot { len_z * 0.96 } else { len_z * 0.62 },
            if rot { bx - 0.22 } else { bx },
            0.49,
            if rot { bz } else { bz - 0.22 },
            COL_BLANKET,
        );
        add(
            matte,
            if rot { 0.34 } else { 0.56 },
            0.12,
            if rot { 0.56 } else { 0.34 },
            if rot { bx + 0.58 } else { bx },
            0.52,
            if rot { bz } else { bz + 0.58 },
            COL_MATTRESS,
        );
    }

    add(matte, 6.88, CLEAR_HEIGHT, 0.24, 24.95, CLEAR_HEIGHT * 0.5, -4.65, COL_WALL);
    add(matte, 6.88, CLEAR_HEIGHT, 0.24, 24.95, CLEAR_HEIGHT * 0.5, -1.35, COL_WALL);
    add(matte, 0.24, CLEAR_HEIGHT, 3.3, 28.45, CLEAR_HEIGHT * 0.5, -3.0, COL_WALL);

    if is_bottom_floor {
        // Solid stone foundation beneath the bottom-floor stairwell
        add(matte, 7.0, SLAB_THICKNESS, 3.4, 24.9, -SLAB_THICKNESS * 0.5, -3.0, COL_STONE_A);
    }

    if is_top_floor {
        // Solid ceiling slab capping the vestibule, sleeping room, and stairwell
        add(
            matte,
            9.6,
            SLAB_THICKNESS,
            9.6,
            23.9,
            FLOOR_HEIGHT - SLAB_THICKNESS * 0.5,
            0.0,
            COL_WALL,
        );
        // Guardrail across the unused ascending stair bay on the top floor
        add(metal, 0.08, 0.08, 1.5, 21.45, 1.05, -3.75, COL_IRON);
        add(metal, 0.05, 0.05, 1.5, 21.45, 0.55, -3.75, COL_IRON);
        for pz in [-4.35_f32, -3.75_f32, -3.15_f32] {
            add(metal, 0.05, 1.05, 0.05, 21.45, 0.525, pz, COL_IRON);
        }
        return;
    }

    const STEPS: usize = 12;
    let step_run = (STAIR_LANDING_X - STAIR_START_X) / STEPS as f32;
    let step_rise = (FLOOR_HEIGHT * 0.5) / STEPS as f32;

    for s in 0..STEPS {
        let sx = STAIR_START_X + (s as f32 + 0.5) * step_run;
        let sy = (s as f32 + 1.0) * step_rise;
        add(
            matte,
            step_run - 0.004,
            step_rise * 1.15,
            1.4,
            sx,
            sy - step_rise * 0.575,
            -3.75,
            COL_STAIR,
        );
    }
    add(matte, 1.92, 0.24, 3.0, 27.36, FLOOR_HEIGHT * 0.5 - 0.12, -3.0, COL_STAIR);
    for s in 0..STEPS {
        let sx = STAIR_LANDING_X - (s as f32 + 0.5) * step_run;
        let sy = FLOOR_HEIGHT * 0.5 + (s as f32 + 1.0) * step_rise;
        add(
            matte,
            step_run - 0.004,
            step_rise * 1.15,
            1.4,
            sx,
            sy - step_rise * 0.575,
            -2.25,
            COL_STAIR,
        );
    }

    add(metal, 4.95, 0.08, 0.08, 23.9, FLOOR_HEIGHT * 0.5 + 0.9, -3.0, COL_IRON);
    for i in 0..5 {
        let px = 21.6 + i as f32 * 1.15;
        add(metal, 0.06, CLEAR_HEIGHT, 0.06, px, CLEAR_HEIGHT * 0.5, -3.0, COL_IRON);
    }
}
