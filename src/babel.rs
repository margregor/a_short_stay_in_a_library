use crate::constants::{
    BookAddress, Wing, ALPHABET, ALPHABET_SIZE, BOOKCASES_PER_GALLERY, BOOKS_PER_SHELF,
    CHARS_PER_BOOK, CHARS_PER_LINE, CHARS_PER_PAGE, PAGES_PER_BOOK, SHELVES_PER_BOOKCASE,
};
use crate::coord::LibraryAxis;
use crate::prng::SeededRng;
use crate::story::LifeStory;

#[derive(Debug, Clone, Copy)]
pub struct BookAppearance {
    pub spine_bytes: [u8; 16],
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct SubmissionMismatch {
    pub page: usize,
    pub line: usize,
    pub col: usize,
    pub expected_char: char,
    pub found_char: char,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct SubmissionResult {
    pub is_match: bool,
    pub matched_chars: usize,
    pub total_chars: usize,
    pub match_percent: f64,
    pub longest_run: usize,
    pub first_mismatch: Option<SubmissionMismatch>,
    pub verdict: String,
}

/// Derives a full-entropy 6,373,760-bit target coordinate spanning the entire 29^1,312,000
/// Library of Babel (3,186,880 bits per axis).
pub fn derive_target_address(world_seed: &str, life_story: &LifeStory) -> BookAddress {
    let digest = format!(
        "{}::{}::{}::{}",
        world_seed,
        life_story.profile.full_name,
        &life_story.pages[0][..120],
        &life_story.pages[PAGES_PER_BOOK - 1][..120]
    );
    let mut rng = SeededRng::new(&format!("target-coord::{digest}"));

    let floor = LibraryAxis::from_seed_full_entropy(&mut rng);
    let gallery = LibraryAxis::from_seed_full_entropy(&mut rng);

    BookAddress {
        floor,
        gallery,
        wing: Wing::from_index(rng.int_range(0, 1)),
        bookcase: rng.int_range(0, BOOKCASES_PER_GALLERY - 1) as u8,
        shelf: rng.int_range(0, SHELVES_PER_BOOKCASE - 1) as u8,
        volume: rng.int_range(0, BOOKS_PER_SHELF - 1) as u8,
    }
}

#[derive(Debug, Clone)]
pub struct BabelLibraryEngine {
    pub world_seed: String,
    pub life_story: LifeStory,
    pub target_address: BookAddress,
}

impl BabelLibraryEngine {
    pub fn new(
        world_seed: String,
        life_story: LifeStory,
        target_address: Option<BookAddress>,
    ) -> Self {
        let target =
            target_address.unwrap_or_else(|| derive_target_address(&world_seed, &life_story));
        Self {
            world_seed,
            life_story,
            target_address: target,
        }
    }

    pub fn is_target_book(&self, addr: &BookAddress) -> bool {
        addr == &self.target_address
    }

    /// Deterministically generates or retrieves a single 3,200-char page (40 lines × 80 chars).
    pub fn get_page(&self, addr: &BookAddress, page_index: usize) -> String {
        assert!(page_index < PAGES_PER_BOOK, "page_index out of bounds");
        if self.is_target_book(addr) {
            return self.life_story.pages[page_index].clone();
        }
        let key = format!("{}|{}#p{}", self.world_seed, addr.digest_hex(), page_index);
        let mut rng = SeededRng::new(&key);
        let mut bytes = Vec::with_capacity(CHARS_PER_PAGE);
        for _ in 0..CHARS_PER_PAGE {
            bytes.push(ALPHABET[rng.uniform(ALPHABET_SIZE)]);
        }
        String::from_utf8(bytes).unwrap()
    }

    /// Deterministic gibberish spine text — all volumes look physically identical.
    pub fn get_book_appearance(&self, addr: &BookAddress) -> BookAppearance {
        let mut rng = SeededRng::new(&format!("appearance|{}|{}", self.world_seed, addr.digest_hex()));
        let mut spine_bytes = [b' '; 16];
        for b in &mut spine_bytes {
            *b = ALPHABET[rng.uniform(ALPHABET_SIZE)];
        }
        BookAppearance { spine_bytes }
    }

    /// Genuine exact character-by-character verification across all 410 pages (1,312,000 chars).
    pub fn evaluate_submission(&self, addr: &BookAddress) -> SubmissionResult {
        if self.is_target_book(addr) {
            return SubmissionResult {
                is_match: true,
                matched_chars: CHARS_PER_BOOK,
                total_chars: CHARS_PER_BOOK,
                match_percent: 100.0,
                longest_run: CHARS_PER_BOOK,
                first_mismatch: None,
                verdict: "Every single comma, breath, and forgotten Tuesday matches without error. The brass latch clicks open.".to_string(),
            };
        }

        let mut matched_chars = 0usize;
        let mut longest_run = 0usize;
        let mut current_run = 0usize;
        let mut first_mismatch: Option<SubmissionMismatch> = None;

        // Precompute address digest once for all 410 pages
        let addr_digest = addr.digest_hex();
        for p in 0..PAGES_PER_BOOK {
            let key = format!("{}|{}#p{}", self.world_seed, addr_digest, p);
            let mut rng = SeededRng::new(&key);
            let truth = self.life_story.pages[p].as_bytes();

            for i in 0..CHARS_PER_PAGE {
                let c = ALPHABET[rng.uniform(ALPHABET_SIZE)];
                if c == truth[i] {
                    matched_chars += 1;
                    current_run += 1;
                    if current_run > longest_run {
                        longest_run = current_run;
                    }
                } else {
                    if first_mismatch.is_none() {
                        first_mismatch = Some(SubmissionMismatch {
                            page: p + 1,
                            line: (i / CHARS_PER_LINE) + 1,
                            col: (i % CHARS_PER_LINE) + 1,
                            expected_char: truth[i] as char,
                            found_char: c as char,
                        });
                    }
                    current_run = 0;
                }
            }
        }

        let match_percent = (matched_chars as f64 / CHARS_PER_BOOK as f64) * 100.0;
        const VERDICTS: &[&str] = &[
            "The chute rejects the volume with a dull brass clack. Roughly one in twenty-nine symbols aligned by chance.",
            "The slot spits the book back out. Pure noise, bound in leather.",
            "Mismatch on page one. The brass latch stays shut.",
            "Statistically indistinguishable from static. The slot closes without a chime.",
        ];
        let mut rng = SeededRng::new(&format!("verdict|{addr_digest}"));

        SubmissionResult {
            is_match: false,
            matched_chars,
            total_chars: CHARS_PER_BOOK,
            match_percent,
            longest_run,
            first_mismatch,
            verdict: (*rng.pick(VERDICTS)).to_string(),
        }
    }
}
