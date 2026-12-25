/**
 * Deterministic, fast, high-quality PRNG (xoshiro128**) seeded by arbitrary strings.
 */

export function hashString128(input: string): [number, number, number, number] {
  let h1 = 0xdeadbeef ^ input.length;
  let h2 = 0x41c6ce57 ^ input.length;
  let h3 = 0x9e3779b9 ^ input.length;
  let h4 = 0x85ebca6b ^ input.length;

  for (let i = 0; i < input.length; i++) {
    const ch = input.charCodeAt(i);
    h1 = Math.imul(h1 ^ ch, 2654435761);
    h2 = Math.imul(h2 ^ ch, 1597334677);
    h3 = Math.imul(h3 ^ ch, 2246822519);
    h4 = Math.imul(h4 ^ ch, 3266489917);
    h1 = (h1 << 13) | (h1 >>> 19);
    h2 = (h2 << 17) | (h2 >>> 15);
    h3 = (h3 << 7) | (h3 >>> 25);
    h4 = (h4 << 11) | (h4 >>> 21);
  }

  h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
  h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h3 ^ (h3 >>> 13), 3266489909);
  h3 = Math.imul(h3 ^ (h3 >>> 16), 2246822507) ^ Math.imul(h4 ^ (h4 >>> 13), 3266489909);
  h4 = Math.imul(h4 ^ (h4 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);

  // Ensure non-zero state for xoshiro128**
  if ((h1 | h2 | h3 | h4) === 0) {
    h1 = 0x9e3779b9;
  }
  return [h1 >>> 0, h2 >>> 0, h3 >>> 0, h4 >>> 0];
}

export class SeededRng {
  private s0: number;
  private s1: number;
  private s2: number;
  private s3: number;

  constructor(seed: string) {
    const [a, b, c, d] = hashString128(seed);
    this.s0 = a;
    this.s1 = b;
    this.s2 = c;
    this.s3 = d;
  }

  /** Returns an unsigned 32-bit integer in [0, 2^32 - 1]. */
  nextUint32(): number {
    const result = Math.imul(rotl(Math.imul(this.s1, 5), 7), 9) >>> 0;
    const t = (this.s1 << 9) >>> 0;

    this.s2 ^= this.s0;
    this.s3 ^= this.s1;
    this.s1 ^= this.s2;
    this.s0 ^= this.s3;
    this.s2 ^= t;
    this.s3 = rotl(this.s3, 11);

    return result;
  }

  /** Float in [0, 1). */
  nextFloat(): number {
    return this.nextUint32() / 4294967296;
  }

  /** Integer in [min, max] inclusive. */
  int(min: number, max: number): number {
    const span = max - min + 1;
    if (span <= 1) return min;
    return min + (this.nextUint32() % span);
  }

  /** Uniform integer in [0, bound) using rejection sampling to eliminate modulo bias. */
  uniform(bound: number): number {
    const threshold = (0x100000000 - (0x100000000 % bound)) >>> 0;
    let r = this.nextUint32();
    while (r >= threshold) {
      r = this.nextUint32();
    }
    return r % bound;
  }

  pick<T>(items: readonly T[]): T {
    return items[this.nextUint32() % items.length];
  }

  pickDistinct<T>(items: readonly T[], count: number): T[] {
    const copy = items.slice();
    const out: T[] = [];
    const n = Math.min(count, copy.length);
    for (let i = 0; i < n; i++) {
      const idx = i + (this.nextUint32() % (copy.length - i));
      const tmp = copy[i];
      copy[i] = copy[idx];
      copy[idx] = tmp;
      out.push(copy[i]);
    }
    return out;
  }

  chance(p: number): boolean {
    return this.nextFloat() < p;
  }
}

function rotl(x: number, k: number): number {
  return ((x << k) | (x >>> (32 - k))) >>> 0;
}

export function generateRandomSeed(): string {
  const words = [
    'amber', 'ash', 'belfry', 'cedar', 'cinder', 'corridor', 'dusk', 'ember',
    'folio', 'gallery', 'glass', 'hearth', 'ink', 'lantern', 'linen', 'marrow',
    'moss', 'ochre', 'parchment', 'pewter', 'quill', 'railing', 'salt', 'slate',
    'spine', 'tallow', 'thistle', 'velvet', 'vesper', 'wicker',
  ];
  const a = words[Math.floor(Math.random() * words.length)];
  const b = words[Math.floor(Math.random() * words.length)];
  const n = Math.floor(1000 + Math.random() * 9000);
  return `${a}-${b}-${n}`;
}
