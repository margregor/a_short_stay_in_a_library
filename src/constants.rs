use crate::coord::LibraryAxis;

pub const PAGES_PER_BOOK: usize = 410;
pub const LINES_PER_PAGE: usize = 40;
pub const CHARS_PER_LINE: usize = 80;
pub const CHARS_PER_PAGE: usize = LINES_PER_PAGE * CHARS_PER_LINE; // 3,200
pub const CHARS_PER_BOOK: usize = PAGES_PER_BOOK * CHARS_PER_PAGE; // 1,312,000

/// Complete 95-character printable ASCII keyboard alphabet (0x20 space through 0x7E '~'):
/// space, digits, uppercase & lowercase English letters, and all standard keyboard punctuation.
pub const ALPHABET: &[u8; 95] =
    b" !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";
pub const ALPHABET_SIZE: usize = 95;

pub const BOOKCASES_PER_GALLERY: usize = 4;
pub const SHELVES_PER_BOOKCASE: usize = 5;
pub const BOOKS_PER_SHELF: usize = 32;

// 3D Architectural dimensions (meters)
pub const GALLERY_LENGTH: f32 = 10.0;
pub const FLOOR_HEIGHT: f32 = 4.2;
pub const SLAB_THICKNESS: f32 = 0.24;
pub const CLEAR_HEIGHT: f32 = FLOOR_HEIGHT - SLAB_THICKNESS; // 3.96m
pub const CHASM_HALF_WIDTH: f32 = 14.0; // 28-meter wide abyss, NO bridges
pub const WALKWAY_WIDTH: f32 = 5.0;
pub const WALL_OFFSET: f32 = CHASM_HALF_WIDTH + WALKWAY_WIDTH; // 19.0
pub const VESTIBULE_OUTER: f32 = WALL_OFFSET + 2.4; // 21.4
pub const ROOM_OUTER: f32 = WALL_OFFSET + 9.4; // 28.4
pub const STAIR_START_X: f32 = VESTIBULE_OUTER; // 21.4
pub const STAIR_LANDING_X: f32 = VESTIBULE_OUTER + 5.0; // 26.4
pub const STAIR_END_X: f32 = ROOM_OUTER; // 28.4
pub const EYE_HEIGHT: f32 = 1.68;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wing {
    West = 0,
    East = 1,
}

impl Wing {
    pub fn name(self) -> &'static str {
        match self {
            Wing::West => "West",
            Wing::East => "East",
        }
    }

    pub fn sign(self) -> f32 {
        match self {
            Wing::West => -1.0,
            Wing::East => 1.0,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Wing::West => 0,
            Wing::East => 1,
        }
    }

    pub fn from_index(i: usize) -> Self {
        if i == 0 {
            Wing::West
        } else {
            Wing::East
        }
    }
}

/// Strictly static-size book coordinate covering the entire 29^1,312,000 Library of Babel.
/// Each axis is a fixed 3,186,880-bit integer (49,795 u64 limbs = 398,360 bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookAddress {
    pub floor: LibraryAxis,
    pub gallery: LibraryAxis,
    pub wing: Wing,
    pub bookcase: u8, // 0..3
    pub shelf: u8,    // 0..4
    pub volume: u8,   // 0..31
}

impl BookAddress {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn zero() -> Self {
        Self {
            floor: LibraryAxis::zero(),
            gallery: LibraryAxis::zero(),
            wing: Wing::West,
            bookcase: 0,
            shelf: 0,
            volume: 0,
        }
    }

    /// Compact 128-bit digest hex tag for deterministic page seeding.
    pub fn digest_hex(&self) -> String {
        let [f1, f2] = self.floor.digest_128();
        let [g1, g2] = self.gallery.digest_128();
        format!(
            "{:016x}{:016x}:{:016x}{:016x}:{}:{}:{}:{}",
            f1,
            f2,
            g1,
            g2,
            self.wing.index(),
            self.bookcase,
            self.shelf,
            self.volume
        )
    }

    /// Shelf-local label (never shows overflowing floor/gallery counters).
    pub fn format_local(&self) -> String {
        format!(
            "{} Wing | Case {} | Shelf {} | Volume {}",
            self.wing.name(),
            self.bookcase + 1,
            self.shelf + 1,
            self.volume + 1
        )
    }

    /// Spoiler/debug coordinate preview showing the true ~4.31M-bit address scale.
    #[cfg(debug_assertions)]
    pub fn format_oracle_preview(&self) -> String {
        format!(
            "Floor:   {}\nGallery: {}\nSlot:    {} Wing, Bookcase {}, Shelf {}, Volume {}",
            self.floor.format_preview(),
            self.gallery.format_preview(),
            self.wing.name(),
            self.bookcase + 1,
            self.shelf + 1,
            self.volume + 1
        )
    }
}

pub fn sanitize_to_alphabet(input: &str) -> String {
    let mut raw = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            ' '..='~' => raw.push(ch),
            '\u{2018}' | '\u{2019}' => raw.push('\''),
            '\u{201C}' | '\u{201D}' => raw.push('"'),
            '\u{2013}' | '\u{2014}' => raw.push('-'),
            '\n' | '\r' | '\t' => raw.push(' '),
            _ => {}
        }
    }
    let mut collapsed = String::with_capacity(raw.len());
    let mut prev_space = false;
    for ch in raw.trim().chars() {
        if ch == ' ' {
            if !prev_space {
                collapsed.push(' ');
                prev_space = true;
            }
        } else {
            collapsed.push(ch);
            prev_space = false;
        }
    }
    collapsed
}

pub fn split_page_lines(page: &str) -> Vec<&str> {
    let mut lines = Vec::with_capacity(LINES_PER_PAGE);
    for i in 0..LINES_PER_PAGE {
        let start = i * CHARS_PER_LINE;
        let end = (start + CHARS_PER_LINE).min(page.len());
        lines.push(&page[start..end]);
    }
    lines
}
