use crate::constants::{BookAddress, Wing};
#[cfg(not(target_arch = "wasm32"))]
use crate::coord::AXIS_BYTE_LEN;
use crate::coord::LibraryAxis;
#[cfg(not(target_arch = "wasm32"))]
use std::fs::{self, File};
#[cfg(not(target_arch = "wasm32"))]
use std::io::{BufReader, BufWriter};
use std::io::{self, Read, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

pub const MAX_SATCHEL_SIZE: usize = 6;
pub const SECONDS_PER_DAY: f32 = 86_400.0;
pub const MORNING_SECONDS: f32 = 6.5 * 3600.0; // 06:30 fully bright
pub const START_MORNING_SECONDS: f32 = 8.0 * 3600.0; // 08:00
#[cfg(not(target_arch = "wasm32"))]
pub const SAVE_FILE_PATH: &str = "save.bin";

const SAVE_MAGIC: &[u8; 4] = b"SSIL";
const SAVE_VERSION: u32 = 5;

/// Fixed-size binary byte count on disk — strictly constant forever regardless of search duration!
#[cfg(not(target_arch = "wasm32"))]
pub const STATIC_SAVE_FILE_BYTES: usize = 4 // magic
    + 4 // version
    + 41 // world_seed (len + 40)
    + 41 // custom_name (len + 40)
    + 2 * AXIS_BYTE_LEN + 4 // target_address
    + 2 * AXIS_BYTE_LEN + 1 + 16 // player position (floor, gallery, wing, local_x/z/yaw/pitch)
    + 4 // time_of_day_seconds
    + 1 // has_won
    + (1 + 17 + 2 * AXIS_BYTE_LEN + 4) // 1 fixed in-hand slot
    + MAX_SATCHEL_SIZE * (1 + 17 + 2 * AXIS_BYTE_LEN + 4); // 6 fixed satchel slots

/// Stack-allocated fixed-capacity ASCII string (Copy, zero heap allocation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedStr<const N: usize> {
    bytes: [u8; N],
    len: u8,
}

impl<const N: usize> FixedStr<N> {
    pub fn from_str_trunc(s: &str) -> Self {
        let mut bytes = [0u8; N];
        let raw = s.as_bytes();
        let len = raw.len().min(N).min(u8::MAX as usize);
        bytes[..len].copy_from_slice(&raw[..len]);
        Self {
            bytes,
            len: len as u8,
        }
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or("")
    }

    pub fn write_bytes<W: Write>(&self, w: &mut W) -> io::Result<()> {
        w.write_all(&[self.len])?;
        w.write_all(&self.bytes)?;
        Ok(())
    }

    pub fn read_bytes<R: Read>(r: &mut R) -> io::Result<Self> {
        let mut len_b = [0u8; 1];
        r.read_exact(&mut len_b)?;
        let mut bytes = [0u8; N];
        r.read_exact(&mut bytes)?;
        let len = (len_b[0] as usize).min(N) as u8;
        Ok(Self { bytes, len })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SatchelBook {
    pub address: BookAddress,
    pub spine_text: FixedStr<16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpawnVertical {
    #[default]
    Center,
    Bottom,
    Top,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpawnCorridor {
    #[default]
    Center,
    North,
    South,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, bevy::prelude::Resource)]
pub struct SpawnPreset {
    pub vertical: SpawnVertical,
    pub corridor: SpawnCorridor,
    pub wing: Option<Wing>,
}

impl SpawnPreset {
    pub fn is_default(&self) -> bool {
        self.vertical == SpawnVertical::Center
            && self.corridor == SpawnCorridor::Center
            && self.wing.is_none()
    }

    pub fn describe(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        match self.vertical {
            SpawnVertical::Bottom => parts.push("Bottom Floor"),
            SpawnVertical::Top => parts.push("Top Floor"),
            SpawnVertical::Center => {}
        }
        match self.corridor {
            SpawnCorridor::North => parts.push("North End Wall"),
            SpawnCorridor::South => parts.push("South End Wall"),
            SpawnCorridor::Center => {}
        }
        if let Some(w) = self.wing {
            parts.push(match w {
                Wing::West => "West Wing",
                Wing::East => "East Wing",
            });
        }
        if parts.is_empty() {
            "Library Interior".to_string()
        } else {
            parts.join(" | ")
        }
    }

    pub fn parse(spec: &str) -> Result<Self, String> {
        let normalized = spec
            .trim()
            .to_ascii_lowercase()
            .replace("north-end", "north")
            .replace("south-end", "south")
            .replace("west-wing", "west")
            .replace("east-wing", "east");

        let mut preset = Self::default();
        let mut any = false;
        for token in normalized
            .split(|c| matches!(c, ',' | '+' | '-' | '/' | ' '))
            .filter(|s| !s.is_empty())
        {
            any = true;
            match token {
                "center" | "middle" | "default" => {}
                "bottom" | "floor0" => preset.vertical = SpawnVertical::Bottom,
                "top" | "ceiling" | "roof" => preset.vertical = SpawnVertical::Top,
                "north" | "n" => preset.corridor = SpawnCorridor::North,
                "south" | "s" => preset.corridor = SpawnCorridor::South,
                "west" | "w" => preset.wing = Some(Wing::West),
                "east" | "e" => preset.wing = Some(Wing::East),
                other => {
                    return Err(format!(
                        "Unknown --spawn token '{other}'. Valid values: bottom, top, north, south, west, east, center (combinable, e.g. --spawn bottom,north)"
                    ));
                }
            }
        }
        if !any {
            return Err("Empty --spawn value. Valid values: bottom, top, north, south, west, east, center".to_string());
        }
        Ok(preset)
    }
}

#[derive(Debug, Clone)]
pub struct SavedPosition {
    pub floor: LibraryAxis,
    pub gallery: LibraryAxis,
    pub wing: Wing,
    pub local_x: f32,
    pub local_z: f32,
    pub yaw: f32,
    pub pitch: f32,
}

impl SavedPosition {
    pub fn from_spawn_preset(preset: SpawnPreset) -> Self {
        let floor = match preset.vertical {
            SpawnVertical::Center => LibraryAxis::midpoint_kiosk(),
            SpawnVertical::Bottom => LibraryAxis::zero(),
            SpawnVertical::Top => LibraryAxis::max_value(),
        };
        let gallery = match preset.corridor {
            SpawnCorridor::Center => LibraryAxis::midpoint_kiosk(),
            SpawnCorridor::North => LibraryAxis::zero(),
            SpawnCorridor::South => LibraryAxis::max_value(),
        };
        let wing = preset.wing.unwrap_or(Wing::West);
        let local_x = wing.sign() * 16.2;

        // Face directly toward whichever boundary the player asked to inspect!
        let (local_z, yaw, pitch) = match preset.corridor {
            SpawnCorridor::North => (1.8, 0.0, 0.0),
            SpawnCorridor::South => (-1.8, std::f32::consts::PI, 0.0),
            SpawnCorridor::Center => match preset.vertical {
                SpawnVertical::Bottom => (1.8, -wing.sign() * 1.1, 0.22),
                SpawnVertical::Top => (1.8, -wing.sign() * 1.1, 0.16),
                SpawnVertical::Center => (1.8, 0.0, 0.0),
            },
        };

        Self {
            floor,
            gallery,
            wing,
            local_x,
            local_z,
            yaw,
            pitch,
        }
    }
}

/// Strictly static-size game state covering the entire 29^1,312,000 Library of Babel.
/// Contains ZERO monotonic counters and ZERO unbounded collections.
#[derive(Debug, Clone)]
pub struct SaveData {
    pub world_seed: FixedStr<40>,
    pub custom_name: FixedStr<40>,
    pub target_address: BookAddress,
    pub position: SavedPosition,
    /// Strictly wrapped time of day in [0.0, 86400.0) — never overflows.
    pub time_of_day_seconds: f32,
    /// Fixed single slot for the volume currently carried in the player's hands.
    pub in_hand: Option<SatchelBook>,
    /// Fixed 6-slot satchel array.
    pub satchel: [Option<SatchelBook>; MAX_SATCHEL_SIZE],
    pub has_won: bool,
}

impl SaveData {
    #[cfg(test)]
    pub fn new(world_seed: &str, custom_name: &str, target_address: BookAddress) -> Self {
        Self::new_with_spawn(world_seed, custom_name, target_address, SpawnPreset::default())
    }

    pub fn new_with_spawn(
        world_seed: &str,
        custom_name: &str,
        target_address: BookAddress,
        spawn: SpawnPreset,
    ) -> Self {
        Self {
            world_seed: FixedStr::from_str_trunc(world_seed),
            custom_name: FixedStr::from_str_trunc(custom_name),
            target_address,
            position: SavedPosition::from_spawn_preset(spawn),
            time_of_day_seconds: START_MORNING_SECONDS,
            in_hand: None,
            satchel: std::array::from_fn(|_| None),
            has_won: false,
        }
    }

    pub fn satchel_count(&self) -> usize {
        self.satchel.iter().filter(|s| s.is_some()).count()
    }

    pub fn add_to_satchel(&mut self, book: SatchelBook) -> bool {
        for slot in &mut self.satchel {
            if slot.is_none() {
                *slot = Some(book);
                return true;
            }
        }
        false
    }

    /// Moves the currently held book into the satchel if there is room.
    /// Returns `Ok(true)` if stowed, `Ok(false)` if hands were empty, or `Err(())` if satchel is full.
    pub fn stow_hand_to_satchel(&mut self) -> Result<bool, ()> {
        if self.in_hand.is_none() {
            return Ok(false);
        }
        if self.satchel_count() >= MAX_SATCHEL_SIZE {
            return Err(());
        }
        if let Some(book) = self.in_hand.take() {
            let _ = self.add_to_satchel(book);
            return Ok(true);
        }
        Ok(false)
    }

    /// Takes a book into the player's hands, moving any previously held book into the satchel first.
    pub fn take_into_hand(&mut self, book: SatchelBook) -> bool {
        if self.in_hand.is_some() && self.stow_hand_to_satchel().is_err() {
            return false;
        }
        self.in_hand = Some(book);
        true
    }

    /// Swaps a satchel slot into the player's hands (stowing any currently held book into that slot).
    pub fn equip_satchel_slot_to_hand(&mut self, idx: usize) -> bool {
        if idx >= MAX_SATCHEL_SIZE || self.satchel[idx].is_none() {
            return false;
        }
        std::mem::swap(&mut self.in_hand, &mut self.satchel[idx]);
        true
    }

    pub fn remove_held_or_satchel_by_addr(&mut self, addr: &BookAddress) -> bool {
        if self.in_hand.as_ref().is_some_and(|b| &b.address == addr) {
            self.in_hand = None;
            return true;
        }
        for slot in &mut self.satchel {
            if slot.as_ref().is_some_and(|b| &b.address == addr) {
                *slot = None;
                return true;
            }
        }
        false
    }

    pub fn remove_satchel_slot(&mut self, idx: usize) {
        if idx < MAX_SATCHEL_SIZE {
            self.satchel[idx] = None;
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn write_binary<W: Write>(&self, w: &mut W) -> io::Result<()> {
        w.write_all(SAVE_MAGIC)?;
        w.write_all(&SAVE_VERSION.to_le_bytes())?;
        self.world_seed.write_bytes(w)?;
        self.custom_name.write_bytes(w)?;

        write_book_address(&self.target_address, w)?;

        self.position.floor.write_bytes(w)?;
        self.position.gallery.write_bytes(w)?;
        w.write_all(&[self.position.wing.index() as u8])?;
        w.write_all(&self.position.local_x.to_le_bytes())?;
        w.write_all(&self.position.local_z.to_le_bytes())?;
        w.write_all(&self.position.yaw.to_le_bytes())?;
        w.write_all(&self.position.pitch.to_le_bytes())?;

        w.write_all(&self.time_of_day_seconds.to_le_bytes())?;
        w.write_all(&[u8::from(self.has_won)])?;

        let zero_addr = BookAddress::zero();
        let empty_spine = FixedStr::<16>::from_str_trunc("");
        write_opt_book(&self.in_hand, &zero_addr, &empty_spine, w)?;
        for slot in &self.satchel {
            write_opt_book(slot, &zero_addr, &empty_spine, w)?;
        }
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_binary<R: Read>(r: &mut R) -> io::Result<Self> {
        let mut magic = [0u8; 4];
        r.read_exact(&mut magic)?;
        if &magic != SAVE_MAGIC {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "bad magic"));
        }
        let mut ver_b = [0u8; 4];
        r.read_exact(&mut ver_b)?;
        if u32::from_le_bytes(ver_b) != SAVE_VERSION {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "bad version"));
        }
        let world_seed = FixedStr::<40>::read_bytes(r)?;
        let custom_name = FixedStr::<40>::read_bytes(r)?;
        let target_address = read_book_address(r)?;

        let floor = LibraryAxis::read_bytes(r)?;
        let gallery = LibraryAxis::read_bytes(r)?;
        let mut wing_b = [0u8; 1];
        r.read_exact(&mut wing_b)?;
        let local_x = read_f32(r)?;
        let local_z = read_f32(r)?;
        let yaw = read_f32(r)?;
        let pitch = read_f32(r)?;

        let time_of_day_seconds = read_f32(r)?.rem_euclid(SECONDS_PER_DAY);
        let mut won_b = [0u8; 1];
        r.read_exact(&mut won_b)?;

        let in_hand = read_opt_book(r)?;
        let mut satchel: [Option<SatchelBook>; MAX_SATCHEL_SIZE] = std::array::from_fn(|_| None);
        for slot in &mut satchel {
            *slot = read_opt_book(r)?;
        }

        Ok(Self {
            world_seed,
            custom_name,
            target_address,
            position: SavedPosition {
                floor,
                gallery,
                wing: Wing::from_index(wing_b[0] as usize),
                local_x,
                local_z,
                yaw,
                pitch,
            },
            time_of_day_seconds,
            in_hand,
            satchel,
            has_won: won_b[0] != 0,
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn write_opt_book<W: Write>(
    slot: &Option<SatchelBook>,
    zero_addr: &BookAddress,
    empty_spine: &FixedStr<16>,
    w: &mut W,
) -> io::Result<()> {
    if let Some(b) = slot {
        w.write_all(&[1u8])?;
        b.spine_text.write_bytes(w)?;
        write_book_address(&b.address, w)?;
    } else {
        w.write_all(&[0u8])?;
        empty_spine.write_bytes(w)?;
        write_book_address(zero_addr, w)?;
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn read_opt_book<R: Read>(r: &mut R) -> io::Result<Option<SatchelBook>> {
    let mut present = [0u8; 1];
    r.read_exact(&mut present)?;
    let spine_text = FixedStr::<16>::read_bytes(r)?;
    let address = read_book_address(r)?;
    if present[0] != 0 {
        Ok(Some(SatchelBook {
            address,
            spine_text,
        }))
    } else {
        Ok(None)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn write_book_address<W: Write>(addr: &BookAddress, w: &mut W) -> io::Result<()> {
    addr.floor.write_bytes(w)?;
    addr.gallery.write_bytes(w)?;
    w.write_all(&[
        addr.wing.index() as u8,
        addr.bookcase,
        addr.shelf,
        addr.volume,
    ])?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn read_book_address<R: Read>(r: &mut R) -> io::Result<BookAddress> {
    let floor = LibraryAxis::read_bytes(r)?;
    let gallery = LibraryAxis::read_bytes(r)?;
    let mut tail = [0u8; 4];
    r.read_exact(&mut tail)?;
    Ok(BookAddress {
        floor,
        gallery,
        wing: Wing::from_index(tail[0] as usize),
        bookcase: tail[1].min(3),
        shelf: tail[2].min(4),
        volume: tail[3].min(31),
    })
}

fn read_f32<R: Read>(r: &mut R) -> io::Result<f32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(f32::from_le_bytes(b))
}

pub fn get_daylight_factor(time_of_day_seconds: f32) -> f32 {
    let sec = time_of_day_seconds.rem_euclid(SECONDS_PER_DAY);
    let hour = sec / 3600.0;

    if (6.25..=21.25).contains(&hour) {
        return 1.0;
    }
    if !(5.5..=22.0).contains(&hour) {
        return 0.0;
    }
    if hour < 6.25 {
        let t = (hour - 5.5) / 0.75;
        return t * t * (3.0 - 2.0 * t);
    }
    let t = (22.0 - hour) / 0.75;
    t * t * (3.0 - 2.0 * t)
}

pub fn is_library_dark(time_of_day_seconds: f32) -> bool {
    get_daylight_factor(time_of_day_seconds) < 0.45
}

/// Sleeping in a dormitory bed always wakes you up at 06:30 the next morning,
/// regardless of what time of day you went to sleep.
pub fn compute_bed_wake_time(time_of_day_seconds: f32) -> (f32, bool) {
    (MORNING_SECONDS, is_library_dark(time_of_day_seconds))
}

pub fn next_morning_time() -> f32 {
    MORNING_SECONDS
}

/// Returns true on the frame the in-game clock crosses 06:30 while awake,
/// triggering the momentary dawn unconsciousness and daily Library reset.
pub fn crossed_dawn_reset(prev_seconds: f32, next_raw_seconds: f32) -> bool {
    prev_seconds < MORNING_SECONDS && next_raw_seconds >= MORNING_SECONDS
}

pub fn format_clock(time_of_day_seconds: f32) -> String {
    let s = time_of_day_seconds.rem_euclid(SECONDS_PER_DAY) as u32;
    let hours = s / 3600;
    let mins = (s % 3600) / 60;
    format!("{hours:02}:{mins:02}")
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_to_disk(save: &SaveData) {
    if let Ok(file) = File::create(SAVE_FILE_PATH) {
        let mut w = BufWriter::new(file);
        let _ = save.write_binary(&mut w);
        let _ = w.flush();
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_to_disk_async(save: SaveData) {
    bevy::tasks::IoTaskPool::get()
        .spawn(async move {
            save_to_disk(&save);
        })
        .detach();
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_from_disk() -> Option<SaveData> {
    if !Path::new(SAVE_FILE_PATH).exists() {
        return None;
    }
    let file = File::open(SAVE_FILE_PATH).ok()?;
    if file.metadata().ok()?.len() as usize != STATIC_SAVE_FILE_BYTES {
        return None;
    }
    let mut r = BufReader::new(file);
    SaveData::read_binary(&mut r).ok()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn delete_save_file() {
    let _ = fs::remove_file(SAVE_FILE_PATH);
    let _ = fs::remove_file("save.json");
}

#[cfg(target_arch = "wasm32")]
fn write_rle_book_addr<W: Write>(addr: &BookAddress, w: &mut W) -> io::Result<()> {
    addr.floor.write_rle_bytes(w)?;
    addr.gallery.write_rle_bytes(w)?;
    w.write_all(&[
        addr.wing.index() as u8,
        addr.bookcase,
        addr.shelf,
        addr.volume,
    ])
}

#[cfg(target_arch = "wasm32")]
fn read_rle_book_addr<R: Read>(r: &mut R) -> io::Result<BookAddress> {
    let floor = LibraryAxis::read_rle_bytes(r)?;
    let gallery = LibraryAxis::read_rle_bytes(r)?;
    let mut tail = [0u8; 4];
    r.read_exact(&mut tail)?;
    Ok(BookAddress {
        floor,
        gallery,
        wing: Wing::from_index(tail[0] as usize),
        bookcase: tail[1].min(3),
        shelf: tail[2].min(4),
        volume: tail[3].min(31),
    })
}

#[cfg(target_arch = "wasm32")]
fn write_rle_opt_book<W: Write>(slot: &Option<SatchelBook>, w: &mut W) -> io::Result<()> {
    if let Some(b) = slot {
        w.write_all(&[1u8])?;
        b.spine_text.write_bytes(w)?;
        write_rle_book_addr(&b.address, w)?;
    } else {
        w.write_all(&[0u8])?;
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn read_rle_opt_book<R: Read>(r: &mut R) -> io::Result<Option<SatchelBook>> {
    let mut present = [0u8; 1];
    r.read_exact(&mut present)?;
    if present[0] == 0 {
        return Ok(None);
    }
    let spine_text = FixedStr::<16>::read_bytes(r)?;
    let address = read_rle_book_addr(r)?;
    Ok(Some(SatchelBook {
        address,
        spine_text,
    }))
}

#[cfg(target_arch = "wasm32")]
mod idb {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __ssilSaveToIdb)]
        pub fn save_to_idb(bytes: &[u8]);

        #[wasm_bindgen(js_namespace = window, js_name = __ssilDeleteIdb)]
        pub fn delete_idb();
    }

    pub fn is_loaded() -> bool {
        web_sys::window()
            .and_then(|w| js_sys::Reflect::get(&w, &JsValue::from_str("__ssilIdbLoaded")).ok())
            .and_then(|v| v.as_bool())
            .unwrap_or(true)
    }

    pub fn get_cached_bytes() -> Option<Vec<u8>> {
        let win = web_sys::window()?;
        let val = js_sys::Reflect::get(&win, &JsValue::from_str("__ssilCachedSave")).ok()?;
        if val.is_null() || val.is_undefined() {
            return None;
        }
        let arr = js_sys::Uint8Array::new(&val);
        let mut out = vec![0u8; arr.length() as usize];
        arr.copy_to(&mut out);
        Some(out)
    }
}

#[cfg(target_arch = "wasm32")]
pub fn is_web_save_loaded() -> bool {
    idb::is_loaded()
}

#[cfg(target_arch = "wasm32")]
pub fn save_to_disk_async(save: SaveData) {
    let mut buf = Vec::with_capacity(2048);
    let ok = (|| -> io::Result<()> {
        buf.write_all(SAVE_MAGIC)?;
        buf.write_all(&SAVE_VERSION.to_le_bytes())?;
        save.world_seed.write_bytes(&mut buf)?;
        save.custom_name.write_bytes(&mut buf)?;
        save.position.floor.write_rle_bytes(&mut buf)?;
        save.position.gallery.write_rle_bytes(&mut buf)?;
        buf.write_all(&[save.position.wing.index() as u8])?;
        buf.write_all(&save.position.local_x.to_le_bytes())?;
        buf.write_all(&save.position.local_z.to_le_bytes())?;
        buf.write_all(&save.position.yaw.to_le_bytes())?;
        buf.write_all(&save.position.pitch.to_le_bytes())?;
        buf.write_all(&save.time_of_day_seconds.to_le_bytes())?;
        buf.write_all(&[u8::from(save.has_won)])?;
        write_rle_opt_book(&save.in_hand, &mut buf)?;
        for slot in &save.satchel {
            write_rle_opt_book(slot, &mut buf)?;
        }
        Ok(())
    })();
    if ok.is_ok() {
        idb::save_to_idb(&buf);
    }
}

#[cfg(target_arch = "wasm32")]
pub fn load_from_disk() -> Option<SaveData> {
    let bytes = idb::get_cached_bytes()?;
    let mut r = &bytes[..];

    let mut magic = [0u8; 4];
    r.read_exact(&mut magic).ok()?;
    if &magic != SAVE_MAGIC {
        return None;
    }
    let mut ver_b = [0u8; 4];
    r.read_exact(&mut ver_b).ok()?;
    if u32::from_le_bytes(ver_b) != SAVE_VERSION {
        return None;
    }
    let world_seed = FixedStr::<40>::read_bytes(&mut r).ok()?;
    let custom_name = FixedStr::<40>::read_bytes(&mut r).ok()?;
    let floor = LibraryAxis::read_rle_bytes(&mut r).ok()?;
    let gallery = LibraryAxis::read_rle_bytes(&mut r).ok()?;
    let mut wing_b = [0u8; 1];
    r.read_exact(&mut wing_b).ok()?;
    let local_x = read_f32(&mut r).ok()?;
    let local_z = read_f32(&mut r).ok()?;
    let yaw = read_f32(&mut r).ok()?;
    let pitch = read_f32(&mut r).ok()?;
    let time_of_day_seconds = read_f32(&mut r).ok()?.rem_euclid(SECONDS_PER_DAY);
    let mut won_b = [0u8; 1];
    r.read_exact(&mut won_b).ok()?;
    let in_hand = read_rle_opt_book(&mut r).ok()?;
    let mut satchel: [Option<SatchelBook>; MAX_SATCHEL_SIZE] = std::array::from_fn(|_| None);
    for slot in &mut satchel {
        *slot = read_rle_opt_book(&mut r).ok()?;
    }

    // Re-derive target_address deterministically from world_seed + custom_name
    let story = crate::story::generate_life_story(world_seed.as_str(), custom_name.as_str());
    let target_address = crate::babel::derive_target_address(world_seed.as_str(), &story);

    Some(SaveData {
        world_seed,
        custom_name,
        target_address,
        position: SavedPosition {
            floor,
            gallery,
            wing: Wing::from_index(wing_b[0] as usize),
            local_x,
            local_z,
            yaw,
            pitch,
        },
        time_of_day_seconds,
        in_hand,
        satchel,
        has_won: won_b[0] != 0,
    })
}

#[cfg(target_arch = "wasm32")]
pub fn delete_save_file() {
    idb::delete_idb();
}
