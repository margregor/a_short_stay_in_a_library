import {
  ALPHABET,
  ALPHABET_SIZE,
  BOOKCASES_PER_GALLERY,
  BOOKS_PER_SHELF,
  BookAddress,
  CHARS_PER_BOOK,
  CHARS_PER_LINE,
  CHARS_PER_PAGE,
  PAGES_PER_BOOK,
  SHELVES_PER_BOOKCASE,
  Wing,
  addressKey,
  addressesEqual,
} from './constants';
import { SeededRng } from './prng';
import { LifeStory } from '../story/lifeStoryGenerator';

export interface BookAppearance {
  colorHex: number;
  accentHex: number;
  heightScale: number; // 0.86 .. 1.04
  thicknessScale: number; // 0.85 .. 1.05
  leanAngle: number; // subtle tilt in radians
  spineText: string; // 16-char embossed gibberish
}

export interface SubmissionMismatch {
  page: number; // 1..410
  line: number; // 1..40
  col: number; // 1..80
  expectedChar: string;
  foundChar: string;
}

export interface SubmissionResult {
  isMatch: boolean;
  matchedChars: number;
  totalChars: number;
  matchPercent: number;
  longestRun: number;
  firstMismatch: SubmissionMismatch | null;
  demonVerdict: string;
}

const LEATHER_PALETTE = [
  0x4a1e1b, // oxblood
  0x243428, // deep forest
  0x1f2a3a, // midnight slate
  0x573620, // burnt sienna
  0x3b2733, // bruised plum
  0x2b2623, // charcoal leather
  0x62492d, // worn ochre
  0x332219, // dark walnut
  0x293332, // verdigris dark
  0x522a24, // rust calfskin
  0x3e3529, // olive umber
  0x2c2230, // faded indigo
];

const ACCENT_PALETTE = [0xc29b52, 0xa88240, 0x8f7141, 0xd4b472, 0x7a6345];

/**
 * Generates an astronomically distant deterministic BigInt coordinate inside the Library.
 * Each axis has 40 decimal digits (~10^80 galleries, ~6.4 * 10^82 books in the addressable
 * target band, representing a genuine point inside the 29^1,312,000 Babel universe).
 */
export function deriveTargetAddress(worldSeed: string, lifeStory: LifeStory): BookAddress {
  const digestAnchor = `${worldSeed}::${lifeStory.profile.fullName}::${lifeStory.pages[0].slice(0, 120)}::${lifeStory.pages[409].slice(0, 120)}`;
  const rng = new SeededRng(`target-coord::${digestAnchor}`);

  const buildHugeCoord = (digitCount: number): bigint => {
    let digits = String(rng.int(1, 9));
    for (let i = 1; i < digitCount; i++) {
      digits += String(rng.int(0, 9));
    }
    const sign = rng.chance(0.5) ? -1n : 1n;
    return sign * BigInt(digits);
  };

  const floor = buildHugeCoord(40);
  const gallery = buildHugeCoord(40);
  const wing: Wing = rng.int(0, 1) as Wing;
  const bookcase = rng.int(0, BOOKCASES_PER_GALLERY - 1);
  const shelf = rng.int(0, SHELVES_PER_BOOKCASE - 1);
  const volume = rng.int(0, BOOKS_PER_SHELF - 1);

  return { floor, gallery, wing, bookcase, shelf, volume };
}

export class BabelLibraryEngine {
  readonly worldSeed: string;
  readonly lifeStory: LifeStory;
  readonly targetAddress: BookAddress;

  private pageCache = new Map<string, string>();
  private readonly maxCacheEntries = 240;

  constructor(worldSeed: string, lifeStory: LifeStory, targetAddress?: BookAddress) {
    this.worldSeed = worldSeed;
    this.lifeStory = lifeStory;
    this.targetAddress = targetAddress ?? deriveTargetAddress(worldSeed, lifeStory);
  }

  isTargetBook(address: BookAddress): boolean {
    return addressesEqual(address, this.targetAddress);
  }

  /**
   * Deterministically generates or retrieves a single 3,200-character page
   * (40 lines × 80 chars, strictly from the 29-char Library alphabet).
   */
  getPage(address: BookAddress, pageIndex: number): string {
    if (pageIndex < 0 || pageIndex >= PAGES_PER_BOOK) {
      throw new RangeError(`pageIndex out of bounds: ${pageIndex}`);
    }

    if (this.isTargetBook(address)) {
      return this.lifeStory.pages[pageIndex];
    }

    const key = `${addressKey(address)}#${pageIndex}`;
    const cached = this.pageCache.get(key);
    if (cached !== undefined) {
      return cached;
    }

    const rng = new SeededRng(`${this.worldSeed}|${key}`);
    const chars = new Array<string>(CHARS_PER_PAGE);
    for (let i = 0; i < CHARS_PER_PAGE; i++) {
      chars[i] = ALPHABET[rng.uniform(ALPHABET_SIZE)];
    }
    const page = chars.join('');

    if (this.pageCache.size >= this.maxCacheEntries) {
      const firstKey = this.pageCache.keys().next().value;
      if (firstKey !== undefined) {
        this.pageCache.delete(firstKey);
      }
    }
    this.pageCache.set(key, page);
    return page;
  }

  /**
   * Deterministic visual binding and embossed spine gibberish for any shelf slot.
   * Faithfully, even the true Life Story has an indistinguishable spine so you must open it.
   */
  getBookAppearance(address: BookAddress): BookAppearance {
    const rng = new SeededRng(`appearance|${this.worldSeed}|${addressKey(address)}`);
    const colorHex = rng.pick(LEATHER_PALETTE);
    const accentHex = rng.pick(ACCENT_PALETTE);
    const heightScale = 0.87 + rng.nextFloat() * 0.16;
    const thicknessScale = 0.86 + rng.nextFloat() * 0.18;
    const leanAngle = (rng.nextFloat() - 0.5) * 0.05;

    let spineText = '';
    for (let i = 0; i < 16; i++) {
      spineText += ALPHABET[rng.uniform(ALPHABET_SIZE)];
    }

    return { colorHex, accentHex, heightScale, thicknessScale, leanAngle, spineText };
  }

  /**
   * Performs a genuine, exact character-by-character verification across all
   * 410 pages (1,312,000 characters) against the pregenerated Life Story.
   */
  evaluateSubmission(address: BookAddress): SubmissionResult {
    if (this.isTargetBook(address)) {
      return {
        isMatch: true,
        matchedChars: CHARS_PER_BOOK,
        totalChars: CHARS_PER_BOOK,
        matchPercent: 100,
        longestRun: CHARS_PER_BOOK,
        firstMismatch: null,
        demonVerdict:
          'Every single comma, breath, and forgotten Tuesday matches without error. The brass latch clicks open. Your stay is finished.',
      };
    }

    let matchedChars = 0;
    let longestRun = 0;
    let currentRun = 0;
    let firstMismatch: SubmissionMismatch | null = null;

    for (let p = 0; p < PAGES_PER_BOOK; p++) {
      const candidate = this.getPageUncached(address, p);
      const truth = this.lifeStory.pages[p];

      for (let i = 0; i < CHARS_PER_PAGE; i++) {
        if (candidate.charCodeAt(i) === truth.charCodeAt(i)) {
          matchedChars++;
          currentRun++;
          if (currentRun > longestRun) longestRun = currentRun;
        } else {
          if (firstMismatch === null) {
            firstMismatch = {
              page: p + 1,
              line: Math.floor(i / CHARS_PER_LINE) + 1,
              col: (i % CHARS_PER_LINE) + 1,
              expectedChar: truth[i],
              foundChar: candidate[i],
            };
          }
          currentRun = 0;
        }
      }
    }

    const matchPercent = (matchedChars / CHARS_PER_BOOK) * 100;
    const verdicts = [
      'The chute rejects the volume with a dull brass clack. Roughly one in twenty-nine symbols aligned by chance.',
      'The slot spits the book back out. Pure noise, bound in leather.',
      'Mismatch on page one. The brass latch stays shut.',
      'Statistically indistinguishable from static. The slot closes without a chime.',
    ];
    const rng = new SeededRng(`verdict|${addressKey(address)}`);

    return {
      isMatch: false,
      matchedChars,
      totalChars: CHARS_PER_BOOK,
      matchPercent,
      longestRun,
      firstMismatch,
      demonVerdict: rng.pick(verdicts),
    };
  }

  private getPageUncached(address: BookAddress, pageIndex: number): string {
    const key = `${addressKey(address)}#${pageIndex}`;
    const rng = new SeededRng(`${this.worldSeed}|${key}`);
    const chars = new Array<string>(CHARS_PER_PAGE);
    for (let i = 0; i < CHARS_PER_PAGE; i++) {
      chars[i] = ALPHABET[rng.uniform(ALPHABET_SIZE)];
    }
    return chars.join('');
  }
}

/**
 * Computes human-readable Manhattan-like cosmic distance from current position to target.
 */
export function describeCosmicScale(booksInspected: number): string {
  if (booksInspected <= 0) {
    return '0 / 10^1,918,655 (0.000...%)';
  }
  return `${booksInspected.toLocaleString()} / 29^1,312,000 (~0.${'0'.repeat(18)}...%)`;
}
