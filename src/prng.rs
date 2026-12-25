use rand::Rng;

/// Deterministic 128-bit string hash seeding xoshiro128**.
pub fn hash_string_128(input: &str) -> [u32; 4] {
    let len = input.len() as u32;
    let mut h1 = 0xdeadbeef_u32 ^ len;
    let mut h2 = 0x41c6ce57_u32 ^ len;
    let mut h3 = 0x9e3779b9_u32 ^ len;
    let mut h4 = 0x85ebca6b_u32 ^ len;

    for &b in input.as_bytes() {
        let ch = b as u32;
        h1 = (h1 ^ ch).wrapping_mul(2654435761);
        h2 = (h2 ^ ch).wrapping_mul(1597334677);
        h3 = (h3 ^ ch).wrapping_mul(2246822519);
        h4 = (h4 ^ ch).wrapping_mul(3266489917);
        h1 = h1.rotate_left(13);
        h2 = h2.rotate_left(17);
        h3 = h3.rotate_left(7);
        h4 = h4.rotate_left(11);
    }

    h1 = (h1 ^ (h1 >> 16))
        .wrapping_mul(2246822507)
        ^ (h2 ^ (h2 >> 13)).wrapping_mul(3266489909);
    h2 = (h2 ^ (h2 >> 16))
        .wrapping_mul(2246822507)
        ^ (h3 ^ (h3 >> 13)).wrapping_mul(3266489909);
    h3 = (h3 ^ (h3 >> 16))
        .wrapping_mul(2246822507)
        ^ (h4 ^ (h4 >> 13)).wrapping_mul(3266489909);
    h4 = (h4 ^ (h4 >> 16))
        .wrapping_mul(2246822507)
        ^ (h1 ^ (h1 >> 13)).wrapping_mul(3266489909);

    if (h1 | h2 | h3 | h4) == 0 {
        h1 = 0x9e3779b9;
    }
    [h1, h2, h3, h4]
}

#[derive(Debug, Clone)]
pub struct SeededRng {
    s: [u32; 4],
}

impl SeededRng {
    pub fn new(seed: &str) -> Self {
        Self {
            s: hash_string_128(seed),
        }
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 9;

        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(11);

        result
    }

    /// Inclusive integer in [min, max].
    #[inline]
    pub fn int_range(&mut self, min: usize, max: usize) -> usize {
        if max <= min {
            return min;
        }
        let span = max - min + 1;
        min + (self.next_u32() as usize % span)
    }

    /// Unbiased uniform integer in [0, bound).
    #[inline]
    pub fn uniform(&mut self, bound: usize) -> usize {
        let b = bound as u32;
        let threshold = b.wrapping_neg() % b;
        loop {
            let r = self.next_u32();
            if r >= threshold {
                return (r % b) as usize;
            }
        }
    }

    #[inline]
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.next_u32() as usize % items.len()]
    }

    pub fn pick_distinct<T: Copy>(&mut self, items: &[T], count: usize) -> Vec<T> {
        let mut copy = items.to_vec();
        let n = count.min(copy.len());
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let idx = i + (self.next_u32() as usize % (copy.len() - i));
            copy.swap(i, idx);
            out.push(copy[i]);
        }
        out
    }
}

pub fn generate_random_seed() -> String {
    const WORDS: &[&str] = &[
        "amber", "ash", "belfry", "cedar", "cinder", "corridor", "dusk", "ember",
        "folio", "gallery", "glass", "hearth", "ink", "lantern", "linen", "marrow",
        "moss", "ochre", "parchment", "pewter", "quill", "railing", "salt", "slate",
        "spine", "tallow", "thistle", "velvet", "vesper", "wicker",
    ];
    let mut rng = rand::thread_rng();
    let a = WORDS[rng.gen_range(0..WORDS.len())];
    let b = WORDS[rng.gen_range(0..WORDS.len())];
    let n = rng.gen_range(1000..10000);
    format!("{a}-{b}-{n}")
}
