use crate::constants::{BookAddress, Wing};
use crate::coord::{LibraryAxis, AXIS_BYTE_LEN};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

pub const MAX_SATCHEL_SIZE: usize = 6;
pub const SECONDS_PER_DAY: f32 = 86_400.0;
pub const MORNING_SECONDS: f32 = 6.5 * 3600.0; // 06:30 fully bright
pub const START_MORNING_SECONDS: f32 = 8.0 * 3600.0; // 08:00
pub const SAVE_FILE_PATH: &str = "save.bin";

const SAVE_MAGIC: &[u8; 4] = b"SSIL";
const SAVE_VERSION: u32 = 3;

/// Fixed-size binary byte count on disk — strictly constant forever regardless of search duration!
pub const STATIC_SAVE_FILE_BYTES: usize = 4 // magic
    + 4 // version
    + 41 // world_seed (len + 40)
    + 41 // custom_name (len + 40)
    + 2 * AXIS_BYTE_LEN + 4 // target_address
    + 2 * AXIS_BYTE_LEN + 1 + 16 // player position (floor, gallery, wing, local_x/z/yaw/pitch)
    + 4 // time_of_day_seconds
    + 1 // has_won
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
    /// Fixed 6-slot satchel array.
    pub satchel: [Option<SatchelBook>; MAX_SATCHEL_SIZE],
    pub has_won: bool,
}

impl SaveData {
    pub fn new(world_seed: &str, custom_name: &str, target_address: BookAddress) -> Self {
        Self {
            world_seed: FixedStr::from_str_trunc(world_seed),
            custom_name: FixedStr::from_str_trunc(custom_name),
            target_address,
            position: SavedPosition {
                floor: LibraryAxis::zero(),
                gallery: LibraryAxis::zero(),
                wing: Wing::West,
                local_x: -16.2,
                local_z: 1.8,
                yaw: 0.0,
                pitch: 0.0,
            },
            time_of_day_seconds: START_MORNING_SECONDS,
            satchel: std::array::from_fn(|_| None),
            has_won: false,
        }
    }

    pub fn satchel_count(&self) -> usize {
        self.satchel.iter().filter(|s| s.is_some()).count()
    }

    pub fn is_in_satchel(&self, addr: &BookAddress) -> bool {
        self.satchel
            .iter()
            .any(|slot| slot.as_ref().is_some_and(|b| &b.address == addr))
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

    pub fn remove_from_satchel_by_addr(&mut self, addr: &BookAddress) -> bool {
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

    pub fn advance_time_of_day(&mut self, delta_seconds: f32) {
        self.time_of_day_seconds =
            (self.time_of_day_seconds + delta_seconds).rem_euclid(SECONDS_PER_DAY);
    }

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
        for slot in &self.satchel {
            if let Some(b) = slot {
                w.write_all(&[1u8])?;
                b.spine_text.write_bytes(w)?;
                write_book_address(&b.address, w)?;
            } else {
                w.write_all(&[0u8])?;
                empty_spine.write_bytes(w)?;
                write_book_address(&zero_addr, w)?;
            }
        }
        Ok(())
    }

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

        let mut satchel: [Option<SatchelBook>; MAX_SATCHEL_SIZE] = std::array::from_fn(|_| None);
        for slot in &mut satchel {
            let mut present = [0u8; 1];
            r.read_exact(&mut present)?;
            let spine_text = FixedStr::<16>::read_bytes(r)?;
            let address = read_book_address(r)?;
            if present[0] != 0 {
                *slot = Some(SatchelBook {
                    address,
                    spine_text,
                });
            }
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
            satchel,
            has_won: won_b[0] != 0,
        })
    }
}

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

pub fn compute_bed_wake_time(time_of_day_seconds: f32) -> (f32, bool) {
    if is_library_dark(time_of_day_seconds) {
        (MORNING_SECONDS, true)
    } else {
        (
            (time_of_day_seconds + 8.0 * 3600.0).rem_euclid(SECONDS_PER_DAY),
            false,
        )
    }
}

pub fn next_morning_time() -> f32 {
    MORNING_SECONDS
}

pub fn format_clock(time_of_day_seconds: f32) -> String {
    let s = time_of_day_seconds.rem_euclid(SECONDS_PER_DAY) as u32;
    let hours = s / 3600;
    let mins = (s % 3600) / 60;
    format!("{hours:02}:{mins:02}")
}

pub fn save_to_disk(save: &SaveData) {
    if let Ok(file) = File::create(SAVE_FILE_PATH) {
        let mut w = BufWriter::new(file);
        let _ = save.write_binary(&mut w);
        let _ = w.flush();
    }
}

pub fn save_to_disk_async(save: SaveData) {
    bevy::tasks::IoTaskPool::get()
        .spawn(async move {
            save_to_disk(&save);
        })
        .detach();
}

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

pub fn delete_save_file() {
    let _ = fs::remove_file(SAVE_FILE_PATH);
    let _ = fs::remove_file("save.json");
}
