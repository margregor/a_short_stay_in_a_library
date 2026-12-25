import { describe, expect, it } from 'vitest';
import {
  ALPHABET,
  BookAddress,
  CHARS_PER_BOOK,
  CHARS_PER_LINE,
  CHARS_PER_PAGE,
  LINES_PER_PAGE,
  PAGES_PER_BOOK,
  splitPageLines,
} from '../src/library/constants';
import { BabelLibraryEngine } from '../src/library/babelEngine';
import { scanAccidentalWords } from '../src/library/wordScanner';
import {
  computeBedWakeSeconds,
  computeNextDayAfterDeath,
  getDaylightFactor,
  isLibraryDark,
  secondsUntilBrightMorning,
} from '../src/state/gameState';
import {
  exportLifeStoryAsText,
  generateLifeStory,
  verifyLifeStory,
} from '../src/story/lifeStoryGenerator';

describe('Pregenerated 410-Page Life Story', () => {
  it('generates exactly 410 pages, 40 lines per page, 80 chars per line, strictly in the 29-char alphabet', () => {
    const story = generateLifeStory('amber-corridor-1042', 'Soren Lindholm');
    const check = verifyLifeStory(story);

    expect(check.valid).toBe(true);
    expect(check.pageCount).toBe(PAGES_PER_BOOK);
    expect(check.pageCount).toBe(410);
    expect(check.totalChars).toBe(CHARS_PER_BOOK);
    expect(check.totalChars).toBe(1_312_000);
    expect(check.invalidCharCount).toBe(0);
    expect(check.badLengthPages).toBe(0);

    // Every page splits cleanly into 40 lines of 80 chars
    for (let p = 0; p < PAGES_PER_BOOK; p++) {
      const lines = splitPageLines(story.pages[p]);
      expect(lines.length).toBe(LINES_PER_PAGE);
      for (let l = 0; l < LINES_PER_PAGE; l++) {
        expect(lines[l].length).toBe(CHARS_PER_LINE);
      }
    }

    // High narrative uniqueness across pages (no copy-paste filler)
    expect(check.uniquePages).toBe(410);
    expect(story.wordCount).toBeGreaterThan(100_000);

    // Protagonist name genuinely appears on page 1 and page 410
    expect(story.pages[0]).toContain('soren lindholm');
    const lastTwoPages = story.pages[408] + story.pages[409];
    expect(lastTwoPages).toContain('soren lindholm');
    expect(lastTwoPages).toContain('end of the book of life');
  });

  it('is strictly deterministic for the same seed and name', () => {
    const a = generateLifeStory('cedar-glass-7777', 'Clara Mercer');
    const b = generateLifeStory('cedar-glass-7777', 'Clara Mercer');
    expect(a.profile.fullName).toBe(b.profile.fullName);
    expect(a.pages[0]).toBe(b.pages[0]);
    expect(a.pages[205]).toBe(b.pages[205]);
    expect(a.pages[409]).toBe(b.pages[409]);
  });

  it('exports raw text with exact 410*40 lines of 80 characters', () => {
    const story = generateLifeStory('ink-lantern-2026');
    const raw = exportLifeStoryAsText(story, false);
    const lines = raw.split('\n');
    expect(lines.length).toBe(410 * 40);
    for (const line of lines) {
      expect(line.length).toBe(80);
    }
  });
});

describe('Procedural Library of Babel Engine', () => {
  const story = generateLifeStory('vesper-folio-9911', 'Arthur Keller');
  const engine = new BabelLibraryEngine('vesper-folio-9911', story);

  it('places the pregenerated life story at an astronomically distant deterministic BigInt address', () => {
    const t = engine.targetAddress;
    expect(t.floor.toString().replace('-', '').length).toBe(40);
    expect(t.gallery.toString().replace('-', '').length).toBe(40);

    // Target address yields the exact life story on every page
    expect(engine.getPage(t, 0)).toBe(story.pages[0]);
    expect(engine.getPage(t, 200)).toBe(story.pages[200]);
    expect(engine.getPage(t, 409)).toBe(story.pages[409]);

    // Neighboring book one volume over is pure procedural noise
    const neighbor: BookAddress = {
      ...t,
      volume: (t.volume + 1) % 32,
    };
    expect(engine.getPage(neighbor, 0)).not.toBe(story.pages[0]);
    expect(engine.getPage(neighbor, 0).length).toBe(CHARS_PER_PAGE);
  });

  it('generates deterministic 3,200-char pages strictly in the 29-char alphabet for arbitrary huge coordinates', () => {
    const allowed = new Set(ALPHABET.split(''));
    const addr: BookAddress = {
      floor: -9876543210987654321098765432109876543210n,
      gallery: 1234567890123456789012345678901234567890n,
      wing: 1,
      bookcase: 2,
      shelf: 4,
      volume: 17,
    };

    const p1 = engine.getPage(addr, 0);
    const p1Again = engine.getPage(addr, 0);
    const p2 = engine.getPage(addr, 1);

    expect(p1).toBe(p1Again);
    expect(p1).not.toBe(p2);
    expect(p1.length).toBe(3200);
    for (let i = 0; i < p1.length; i++) {
      expect(allowed.has(p1[i])).toBe(true);
    }
  });

  it('evaluates submissions accurately: rejects noise (~3.45% match) and accepts target (100% match)', () => {
    const randomBook: BookAddress = {
      floor: 0n,
      gallery: 0n,
      wing: 0,
      bookcase: 0,
      shelf: 0,
      volume: 0,
    };
    const reject = engine.evaluateSubmission(randomBook);
    expect(reject.isMatch).toBe(false);
    expect(reject.totalChars).toBe(CHARS_PER_BOOK);
    // Expected random match is 1/29 ≈ 3.448%
    expect(reject.matchPercent).toBeGreaterThan(3.2);
    expect(reject.matchPercent).toBeLessThan(3.7);
    expect(reject.firstMismatch).not.toBeNull();

    const accept = engine.evaluateSubmission(engine.targetAddress);
    expect(accept.isMatch).toBe(true);
    expect(accept.matchedChars).toBe(CHARS_PER_BOOK);
    expect(accept.matchPercent).toBe(100);
    expect(accept.firstMismatch).toBeNull();
  });

  it('detects accidental space/punctuation-bounded English words in pages', () => {
    const sample = 'xqzw light.zzq ,hell, abcd library  zz'.padEnd(3200, 'q');
    const hits = scanAccidentalWords(sample).map((h) => h.word);
    expect(hits).toContain('light');
    expect(hits).toContain('hell');
    expect(hits).toContain('library');
  });

  it('cycles bright daytime and dark night lights, and sleeping in bed advances straight to bright morning', () => {
    // 10:00 AM -> full daylight
    expect(getDaylightFactor(10 * 3600)).toBe(1);
    expect(isLibraryDark(10 * 3600)).toBe(false);

    // 23:30 PM -> dark night
    const lateNight = 23.5 * 3600;
    expect(getDaylightFactor(lateNight)).toBe(0);
    expect(isLibraryDark(lateNight)).toBe(true);

    // Sleeping at 23:30 fast-forwards directly to bright 06:30 next day
    const wakeTime = lateNight + secondsUntilBrightMorning(lateNight);
    expect(getDaylightFactor(wakeTime)).toBe(1);
    expect(isLibraryDark(wakeTime)).toBe(false);

    // Sleeping in a bed works BOTH when dark (jumps to bright 06:30) and when bright (+8 hours)
    const wakeFromDark = computeBedWakeSeconds(lateNight);
    expect(wakeFromDark.wokeToMorning).toBe(true);
    expect(getDaylightFactor(wakeFromDark.newTime)).toBe(1);

    const morningTen = 10 * 3600;
    const wakeFromBright = computeBedWakeSeconds(morningTen);
    expect(wakeFromBright.wokeToMorning).toBe(false);
    expect(wakeFromBright.newTime).toBe(18 * 3600);

    // Fatal fall damage fast-forwards straight to next day bright morning (06:30)
    const afterDeath = computeNextDayAfterDeath(morningTen);
    expect(Math.floor(afterDeath / 86400)).toBe(1);
    expect(getDaylightFactor(afterDeath)).toBe(1);
    expect(isLibraryDark(afterDeath)).toBe(false);
  });
});
