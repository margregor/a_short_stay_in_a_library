import {
  BookAddress,
  SerializedBookAddress,
  Wing,
  addressKey,
  deserializeAddress,
  serializeAddress,
} from '../library/constants';

export interface BookmarkEntry {
  address: SerializedBookAddress;
  page: number;
  label: string;
  note: string;
  savedAtEternitySeconds: number;
}

export interface SatchelBook {
  address: SerializedBookAddress;
  spineText: string;
  pickedAtEternitySeconds: number;
}

export interface EternityStats {
  booksInspected: number;
  pagesTurned: number;
  submissionsMade: number;
  chasmFalls: number;
  deaths: number;
  deepestFloorReached: string; // BigInt string
  highestFloorReached: string; // BigInt string
  longestAccidentalWord: string;
  accidentalWordsFound: number;
  eternitySeconds: number; // simulated elapsed seconds in the Library (Day 1 starts at 08:00)
}

export interface SaveData {
  version: number;
  worldSeed: string;
  customName: string;
  targetAddress: SerializedBookAddress;
  position: {
    floor: string;
    gallery: string;
    wing: Wing;
    localX: number;
    localZ: number;
    yaw: number;
    pitch: number;
  };
  satchel: SatchelBook[];
  bookmarks: BookmarkEntry[];
  checkedBookKeys: string[];
  hasWon: boolean;
  stats: EternityStats;
}

export const MAX_SATCHEL_SIZE = 6;
export const SECONDS_PER_DAY = 86400;
export const START_MORNING_SECONDS = 8 * 3600; // Start Day 1 at bright 08:00

export function createInitialSaveData(
  worldSeed: string,
  customName: string,
  targetAddress: BookAddress
): SaveData {
  return {
    version: 1,
    worldSeed,
    customName,
    targetAddress: serializeAddress(targetAddress),
    position: {
      floor: '0',
      gallery: '0',
      wing: 0,
      localX: -16.2,
      localZ: 1.8,
      yaw: 0,
      pitch: 0,
    },
    satchel: [],
    bookmarks: [],
    checkedBookKeys: [],
    hasWon: false,
    stats: {
      booksInspected: 0,
      pagesTurned: 0,
      submissionsMade: 0,
      chasmFalls: 0,
      deaths: 0,
      deepestFloorReached: '0',
      highestFloorReached: '0',
      longestAccidentalWord: '',
      accidentalWordsFound: 0,
      eternitySeconds: START_MORNING_SECONDS,
    },
  };
}

/**
 * Day/Night light cycle matching "A Short Stay in Hell":
 * - Bright overhead daylight from 06:15 to 21:15 (1.0)
 * - Smooth dusk transition from 21:15 to 22:00 (1.0 -> 0.0)
 * - Lights off / dark night from 22:00 to 05:30 (0.0)
 * - Smooth dawn transition from 05:30 to 06:15 (0.0 -> 1.0)
 */
export function getDaylightFactor(eternitySeconds: number): number {
  const secInDay = ((eternitySeconds % SECONDS_PER_DAY) + SECONDS_PER_DAY) % SECONDS_PER_DAY;
  const hour = secInDay / 3600;

  if (hour >= 6.25 && hour <= 21.25) return 1.0;
  if (hour < 5.5 || hour > 22.0) return 0.0;
  if (hour >= 5.5 && hour < 6.25) {
    const t = (hour - 5.5) / 0.75;
    return t * t * (3 - 2 * t);
  }
  const t = (22.0 - hour) / 0.75;
  return t * t * (3 - 2 * t);
}

export function isLibraryDark(eternitySeconds: number): boolean {
  return getDaylightFactor(eternitySeconds) < 0.45;
}

/**
 * Returns how many simulated seconds to advance to reach the next bright morning (06:30).
 */
export function secondsUntilBrightMorning(eternitySeconds: number): number {
  const secInDay = ((eternitySeconds % SECONDS_PER_DAY) + SECONDS_PER_DAY) % SECONDS_PER_DAY;
  const target = 6.5 * 3600; // 06:30 — fully bright
  if (secInDay < target) {
    return target - secInDay;
  }
  return SECONDS_PER_DAY - secInDay + target;
}

/**
 * Sleeping in a bed works at any time:
 * - When dark: fast-forwards until the lights come back on bright (06:30).
 * - When bright: sleeps 8 hours forward.
 */
export function computeBedWakeSeconds(eternitySeconds: number): {
  newTime: number;
  wokeToMorning: boolean;
} {
  if (isLibraryDark(eternitySeconds)) {
    return {
      newTime: eternitySeconds + secondsUntilBrightMorning(eternitySeconds),
      wokeToMorning: true,
    };
  }
  return {
    newTime: eternitySeconds + 8 * 3600,
    wokeToMorning: false,
  };
}

/**
 * Fatal fall damage fast-forwards time to the next day (06:30 bright morning),
 * where you wake up whole again.
 */
export function computeNextDayAfterDeath(eternitySeconds: number): number {
  const currentDay = Math.floor(eternitySeconds / SECONDS_PER_DAY);
  return (currentDay + 1) * SECONDS_PER_DAY + 6.5 * 3600;
}

export function formatEternityTime(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(totalSeconds));
  const years = Math.floor(s / (365 * SECONDS_PER_DAY));
  const remAfterYears = s % (365 * SECONDS_PER_DAY);
  const days = Math.floor(remAfterYears / SECONDS_PER_DAY);
  const remAfterDays = remAfterYears % SECONDS_PER_DAY;
  const hours = Math.floor(remAfterDays / 3600);
  const mins = Math.floor((remAfterDays % 3600) / 60);

  const hh = String(hours).padStart(2, '0');
  const mm = String(mins).padStart(2, '0');

  if (years > 0) {
    return `Year ${years.toLocaleString()} · Day ${days + 1} · ${hh}:${mm}`;
  }
  return `Day ${days + 1} · ${hh}:${mm}`;
}

export function isBookInSatchel(save: SaveData, addr: BookAddress): boolean {
  const key = addressKey(addr);
  return save.satchel.some((b) => addressKey(deserializeAddress(b.address)) === key);
}

export function updateFloorExtremes(save: SaveData, floor: bigint): void {
  const deepest = BigInt(save.stats.deepestFloorReached);
  const highest = BigInt(save.stats.highestFloorReached);
  if (floor < deepest) save.stats.deepestFloorReached = floor.toString();
  if (floor > highest) save.stats.highestFloorReached = floor.toString();
}

// IndexedDB persistence (with localStorage fallback)
const DB_NAME = 'short-stay-library-db';
const STORE_NAME = 'saves';
const SAVE_KEY = 'current-save';

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, 1);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(STORE_NAME)) {
        db.createObjectStore(STORE_NAME);
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

export async function saveGameToStorage(save: SaveData): Promise<void> {
  try {
    const db = await openDb();
    await new Promise<void>((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, 'readwrite');
      tx.objectStore(STORE_NAME).put(save, SAVE_KEY);
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
    db.close();
  } catch {
    try {
      localStorage.setItem(SAVE_KEY, JSON.stringify(save));
    } catch {
      // Ignore quota errors
    }
  }
}

export async function loadGameFromStorage(): Promise<SaveData | null> {
  try {
    const db = await openDb();
    const data = await new Promise<SaveData | undefined>((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, 'readonly');
      const req = tx.objectStore(STORE_NAME).get(SAVE_KEY);
      req.onsuccess = () => resolve(req.result as SaveData | undefined);
      req.onerror = () => reject(req.error);
    });
    db.close();
    if (data && data.version === 1) {
      // Backfill new fields on older saves seamlessly
      if (typeof data.stats.deaths !== 'number') {
        data.stats.deaths = 0;
      }
      return data;
    }
  } catch {
    // Fallback below
  }
  try {
    const raw = localStorage.getItem(SAVE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as SaveData;
    if (parsed?.version === 1) {
      if (typeof parsed.stats.deaths !== 'number') {
        parsed.stats.deaths = 0;
      }
      return parsed;
    }
    return null;
  } catch {
    return null;
  }
}

export async function clearSavedGame(): Promise<void> {
  try {
    const db = await openDb();
    await new Promise<void>((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, 'readwrite');
      tx.objectStore(STORE_NAME).delete(SAVE_KEY);
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
    db.close();
  } catch {
    // ignore
  }
  try {
    localStorage.removeItem(SAVE_KEY);
  } catch {
    // ignore
  }
}
