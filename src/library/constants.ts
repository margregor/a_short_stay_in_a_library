export const PAGES_PER_BOOK = 410;
export const LINES_PER_PAGE = 40;
export const CHARS_PER_LINE = 80;
export const CHARS_PER_PAGE = LINES_PER_PAGE * CHARS_PER_LINE; // 3,200
export const CHARS_PER_BOOK = PAGES_PER_BOOK * CHARS_PER_PAGE; // 1,312,000

/**
 * The 29 orthographic symbols of the Library:
 * 26 lowercase English letters + space + comma + period.
 * Total unique books in the mathematical space: 29^1,312,000 (~10^1,918,655).
 */
export const ALPHABET = 'abcdefghijklmnopqrstuvwxyz ,.';
export const ALPHABET_SIZE = ALPHABET.length; // 29

export const BOOKCASES_PER_GALLERY = 4;
export const SHELVES_PER_BOOKCASE = 5;
export const BOOKS_PER_SHELF = 32;
export const BOOKS_PER_GALLERY =
  BOOKCASES_PER_GALLERY * SHELVES_PER_BOOKCASE * BOOKS_PER_SHELF; // 640

/** Every Nth gallery contains a Kiosk, Stairwell, Chasm Bridge, and Return Slot. */
export const KIOSK_INTERVAL = 5n;

export type Wing = 0 | 1; // 0 = West Wing, 1 = East Wing

export interface BookAddress {
  floor: bigint;
  gallery: bigint;
  wing: Wing;
  bookcase: number; // 0..3
  shelf: number; // 0..4
  volume: number; // 0..31
}

export interface SerializedBookAddress {
  floor: string;
  gallery: string;
  wing: Wing;
  bookcase: number;
  shelf: number;
  volume: number;
}

export function serializeAddress(addr: BookAddress): SerializedBookAddress {
  return {
    floor: addr.floor.toString(),
    gallery: addr.gallery.toString(),
    wing: addr.wing,
    bookcase: addr.bookcase,
    shelf: addr.shelf,
    volume: addr.volume,
  };
}

export function deserializeAddress(s: SerializedBookAddress): BookAddress {
  return {
    floor: BigInt(s.floor),
    gallery: BigInt(s.gallery),
    wing: s.wing,
    bookcase: s.bookcase,
    shelf: s.shelf,
    volume: s.volume,
  };
}

export function addressKey(addr: BookAddress): string {
  return `${addr.floor.toString()}:${addr.gallery.toString()}:${addr.wing}:${addr.bookcase}:${addr.shelf}:${addr.volume}`;
}

export function addressesEqual(a: BookAddress, b: BookAddress): boolean {
  return (
    a.floor === b.floor &&
    a.gallery === b.gallery &&
    a.wing === b.wing &&
    a.bookcase === b.bookcase &&
    a.shelf === b.shelf &&
    a.volume === b.volume
  );
}

export function isKioskGallery(gallery: bigint): boolean {
  const mod = gallery % KIOSK_INTERVAL;
  return mod === 0n;
}

export function wingName(wing: Wing): string {
  return wing === 0 ? 'West' : 'East';
}

export function formatBigIntShort(n: bigint): string {
  const s = n.toString();
  const neg = s.startsWith('-');
  const digits = neg ? s.slice(1) : s;
  if (digits.length <= 12) {
    const grouped = digits.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
    return neg ? `-${grouped}` : grouped;
  }
  const head = digits.slice(0, 5);
  const tail = digits.slice(-4);
  return `${neg ? '-' : ''}${head}...${tail} (${digits.length} digits)`;
}

export function formatAddressCompact(addr: BookAddress): string {
  return `Fl ${formatBigIntShort(addr.floor)} · Gal ${formatBigIntShort(addr.gallery)} · ${wingName(addr.wing)} · Case ${addr.bookcase + 1} · Sh ${addr.shelf + 1} · Vol ${addr.volume + 1}`;
}

export function formatAddressFull(addr: BookAddress): string {
  return `Floor ${addr.floor.toString()}, Gallery ${addr.gallery.toString()}, ${wingName(addr.wing)} Wing, Bookcase ${addr.bookcase + 1}, Shelf ${addr.shelf + 1}, Volume ${addr.volume + 1}`;
}

export function splitPageLines(page: string): string[] {
  const lines: string[] = new Array(LINES_PER_PAGE);
  for (let i = 0; i < LINES_PER_PAGE; i++) {
    lines[i] = page.slice(i * CHARS_PER_LINE, (i + 1) * CHARS_PER_LINE);
  }
  return lines;
}

/** Sanitize any text strictly into the 29-character Library alphabet. */
export function sanitizeToAlphabet(input: string): string {
  let out = '';
  const lower = input.toLowerCase();
  for (let i = 0; i < lower.length; i++) {
    const ch = lower[i];
    if ((ch >= 'a' && ch <= 'z') || ch === ' ' || ch === ',' || ch === '.') {
      out += ch;
    } else if (ch === ';' || ch === ':' || ch === '-' || ch === '\u2014') {
      out += ',';
    } else if (ch === '!' || ch === '?') {
      out += '.';
    } else if (ch === '\n' || ch === '\r' || ch === '\t') {
      out += ' ';
    }
    // apostrophes and other characters are omitted or avoided upstream
  }
  return out.replace(/  +/g, ' ').trim();
}
