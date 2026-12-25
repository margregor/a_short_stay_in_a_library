use crate::constants::{
    sanitize_to_alphabet, CHARS_PER_BOOK, CHARS_PER_LINE, CHARS_PER_PAGE, LINES_PER_PAGE,
    PAGES_PER_BOOK,
};
use crate::prng::SeededRng;

const TOTAL_LINES: usize = PAGES_PER_BOOK * LINES_PER_PAGE; // 16,400

const FIRST_NAMES: &[&str] = &[
    "soren", "clara", "arthur", "maren", "thomas", "elena", "jonah", "miriam",
    "david", "hannah", "peter", "ruth", "martin", "nora", "samuel", "helen",
    "caleb", "iris", "walter", "agnes", "felix", "audrey", "gideon", "esther",
    "daniel", "margaret", "owen", "claire", "isaac", "naomi", "henry", "lydia",
    "benjamin", "simone", "vincent", "june", "edward", "bea", "paul", "vera",
];

const SURNAMES: &[&str] = &[
    "lindholm", "mercer", "halvorsen", "keller", "ashford", "brennan", "calloway",
    "delgado", "ellison", "fairchild", "granger", "holloway", "ingersoll", "jensen",
    "kaufman", "langley", "morrison", "novak", "osborne", "prescott", "quinn",
    "radcliffe", "sorensen", "thorne", "upton", "vance", "whitaker", "zimmerman",
];

const TOWNS: &[(&str, &str, &str)] = &[
    ("alder creek", "a damp river valley where fog clung to the bridges until noon", "the old brick cannery above the weir"),
    ("cedar falls", "the northern timber hills where winter arrived before the apples were gathered", "the rusted trestle over the quarry"),
    ("port haven", "a windward salt marsh beside an iron gray bay", "the peeling lighthouse on the south spit"),
    ("redstone", "high desert country ringed by red mesas and dry juniper flats", "the water tower painted twice with faded blue"),
    ("millbrook", "rolling dairy pasture split by a slow brown creek", "the stone gristmill beside the covered bridge"),
    ("bellingham flats", "a quiet rail junction bordered by wheat fields and long freight sidings", "the grain elevator that cast a shadow over half the town"),
    ("ashland", "narrow foothills scented with pine resin and coal smoke", "the limestone courthouse on the steep square"),
    ("linden shore", "the flat windblown edge of an inland lake that froze into ridges each january", "the wooden pier where boys fished for perch"),
];

const STREETS: &[&str] = &[
    "sycamore lane", "orchard street", "maple terrace", "elmwood avenue",
    "birch hollow road", "chestnut street", "clover hill", "willow bend",
    "hawthorne drive", "quarry road", "millpond lane", "linden avenue",
];

const OCCUPATIONS: &[(&str, &str, &str)] = &[
    ("high school history teacher", "a chalk scented classroom overlooking the athletic field", "grading essays on forgotten treaties and listening to chairs scrape before the final bell"),
    ("municipal land surveyor", "a drafting room stacked with rolled linen maps and brass plumb bobs", "measuring boundary stakes along muddy ditches and reconciling old county deeds"),
    ("hospital pharmacy technician", "a brightly lit basement dispensary smelling of alcohol swabs and cardboard", "counting capsules into amber vials and double checking handwritten charts through the night shift"),
    ("cabinetmaker and finish carpenter", "a narrow workshop ankle deep in cedar shavings and walnut dust", "planing drawers until they slid without sound and rubbing linseed oil into beveled joints"),
    ("local newspaper copy editor", "a cramped second floor newsroom loud with ringing telephones and stale coffee", "trimming bloated obituaries and checking the spelling of council names before the press deadline"),
    ("botanical illustrator and archivist", "a quiet museum annex lined with pressed specimens and glass fronted cases", "ink stippling dried sedges under a green shaded lamp and indexing faded field notes"),
    ("hydrology clerk", "a concrete regional office overlooking the spillway gates", "recording reservoir gauges in ledger columns and plotting snowpack runoff tables"),
    ("watch and instrument repairman", "a storefront bench scattered with tiny brass gears and glass domes", "coaxing bent hairsprings back into rhythm under a jeweler loupe"),
];

const PARENT_JOBS: &[&str] = &[
    "postal clerk", "seamstress", "freight dispatcher", "dental hygienist",
    "hardware store bookkeeper", "lineman for the power company", "school cafeteria cook",
    "machinist", "piano teacher", "librarian at the branch desk", "auto body painter",
    "nursery grower", "telephone operator", "welder", "tailor", "night watchman",
];

const PET_NAMES: &[&str] = &[
    "barney", "clover", "milo", "pepper", "rusty", "wren", "biscuit", "finn", "sadie", "otis",
];

const PET_KINDS: &[&str] = &[
    "three legged terrier", "gray tabby with a torn ear", "slow hound with white eyebrows",
    "ginger cat who slept on the radiator", "black mutt found near the rail yard",
];

const MONTHS: &[&str] = &[
    "january", "february", "march", "april", "may", "june",
    "july", "august", "september", "october", "november", "december",
];

const ORDINALS: &[&str] = &[
    "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth",
    "ninth", "tenth", "eleventh", "twelfth", "thirteenth", "fourteenth", "fifteenth",
    "sixteenth", "seventeenth", "eighteenth", "nineteenth", "twentieth",
    "twenty first", "twenty second", "twenty third", "twenty fourth", "twenty fifth",
    "twenty sixth", "twenty seventh", "twenty eighth",
];

const WEATHER_WINTER: &[&str] = &[
    "dry snow drifted across the sill in thin pale ribbons",
    "freezing rain coated every telephone wire until the branches bowed",
    "a brittle clear frost turned the mud ruts hard as cast iron",
    "pale january sun hung low behind the bare elms without warming the glass",
    "gray sleet ticked steadily against the storm window all afternoon",
    "the wind came off the north ridge smelling of wood smoke and raw cold",
    "wet slush soaked the hems of coats along the salted curb",
    "the sky stayed the color of unwashed wool from breakfast until dusk",
];

const WEATHER_SPRING: &[&str] = &[
    "warm rain softened the thawing earth and brought earthworms onto the brick walk",
    "gusts shook white petals loose from the pear trees into the gutters",
    "a bright cool morning smelled of damp moss and fresh cut grass",
    "low clouds raced across the valley with brief silver shafts of light between them",
    "muddy creeks ran high under the culverts and frogs sang from the reeds",
    "pale green buds broke open along the fence row after three days of drizzle",
    "afternoon thunder rolled distantly behind the hills before fading to mist",
    "the air turned suddenly mild enough to prop the kitchen door open with a brick",
];

const WEATHER_SUMMER: &[&str] = &[
    "heavy july heat pressed down over the roofs until the tar softened in the street",
    "cicadas sawed steadily in the high oaks through the long bright afternoon",
    "a sudden late storm drummed on the porch roof and left steam rising from the gravel",
    "dust hung gold in the evening slant while sprinklers clicked across neighboring lawns",
    "the lake breeze died before noon and left the bedroom curtains motionless",
    "swallows dipped low over the meadow as the western sky bruised purple",
    "warm dry wind rattled the corn leaves and carried the scent of clover",
    "a clear hot morning promised no relief until well after nine in the evening",
];

const WEATHER_AUTUMN: &[&str] = &[
    "wet maple leaves stuck flat to the windshield and darkened the porch steps",
    "wood smoke lingered in the hollow as early twilight settled before five",
    "crisp october air smelled of bruised apples and damp chimney soot",
    "high thin geese crossed a brass colored sky heading south",
    "cold drizzle fell through thinning branches all tuesday without stopping",
    "morning mist sat thick in the low fields until the sun burned it ragged",
    "dry oak leaves scraped across the asphalt like paper slippers",
    "a sudden bright afternoon made every brick wall glow like banked coals",
];

const FOOD_DETAILS: &[&str] = &[
    "burnt toast scraped over the sink with salted butter",
    "thick lentil soup heated twice in a chipped enamel pot",
    "cold roast chicken eaten standing beside the open refrigerator",
    "weak black coffee in a stoneware mug with a hairline crack",
    "oatmeal with brown sugar and sliced tart apples",
    "fried eggs with crisp brown edges and pepper",
    "warm bread torn by hand over a bowl of stew",
    "steeped mint tea that smelled of the back fence garden",
    "baked potatoes split open with chives and sour milk",
    "salty broth and dry crackers when the stomach felt uneasy",
    "canned peaches spooned slowly at the kitchen table",
    "fried onions and potatoes cooked in an old cast iron skillet",
];

const SOUNDS: &[&str] = &[
    "the refrigerator humming through its loose copper coil",
    "a freight train horn echoing four miles down the valley",
    "the hallway radiator ticking as the boiler cooled",
    "distant lawnmowers rising and falling behind the hedges",
    "rainwater gurgling inside the zinc downspout beside the porch",
    "the kitchen clock ticking unevenly whenever the battery weakened",
    "sparrows quarreling in the eaves before sunrise",
    "tires hissing on wet pavement two blocks over",
    "a screen door slapping shut somewhere down the street",
    "the dry rustle of newspaper pages turned in the next room",
    "wind whistling faintly around the loose attic sash",
    "shoes tapping lightly down the stairwell and fading into the lobby",
];

const SMALL_OBJECTS: &[&str] = &[
    "a brass pocket compass with a cracked bezel",
    "a green fountain pen that leaked whenever the weather changed",
    "a tin box of mismatched buttons and foreign coins",
    "a folded county road map torn along the eastern crease",
    "a chipped blue teacup kept on the highest pantry shelf",
    "a dull jackknife with a bone handle",
    "a leather bound almanac full of pencil margins",
    "a wooden ruler worn smooth at the fourth inch mark",
    "an old silver wristwatch that gained two minutes each week",
    "a bundle of postcards tied with butcher twine",
];

const HOBBIES: &[&str] = &[
    "repairing old wooden chairs bought cheap at church rummage sales",
    "sketching birds in pencil from the back step with a pair of scratched binoculars",
    "keeping a neat ledger of rainfall and first frost dates across the seasons",
    "baking dense rye loaves on sunday mornings while the house was still asleep",
    "restoring water damaged second hand books with linen tape and wheat paste",
    "tending heirloom tomatoes and crooked rows of beans behind the garage",
    "solving chess endings from torn magazine clippings at the dining table",
    "walking long unpaved back roads at dawn to map abandoned stone walls",
];

const REGRETS: &[&str] = &[
    "failing to return a borrowed letter before an old argument hardened into ten years of silence",
    "leaving a sick room twenty minutes early out of impatience and never hearing the last sentence spoken there",
    "speaking too sharply at a dinner table over a trivial sum of money that meant nothing a month later",
    "turning down a winter journey north because the work week seemed too urgent to abandon",
    "never admitting aloud how much quiet gratitude sat behind years of stiff politeness",
];

const QUIET_JOYS: &[&str] = &[
    "waking before dawn on a saturday with nowhere required to be until noon",
    "hearing rain strike the bedroom roof while the wool blanket stayed warm to the chin",
    "catching the exact scent of cedar and damp earth after a long dry month",
    "laughing so hard in a parked car that the windshield fogged completely over",
    "finding a forgotten twenty dollar bill folded inside a winter coat pocket",
    "watching light move inch by inch across the floorboards while the kettle began to sing",
];

const BOOKS_READ: &[&str] = &[
    "a worn volume of northern sea voyages with salt stained margins",
    "an old translation of ancient fables bought from a cardboard box outside a thrift shop",
    "a thick biography of a forgotten canal builder",
    "a thin collection of winter poems kept beside the bedside lamp",
    "a field guide to moths and beetles with faded watercolor plates",
    "a library novel whose final two pages had been torn out by an earlier borrower",
];

const QUIRKS: &[&str] = &[
    "counting stairs quietly under the breath whenever climbing to an unfamiliar landing",
    "always checking the stove knobs twice before locking the front deadbolt",
    "folding grocery receipts into tiny neat squares before dropping them into a coat pocket",
    "keeping the salt cellar strictly to the left of the pepper mill without knowing why",
    "listening closely to the cadence of strangers voices in waiting rooms",
];

fn number_to_words(n: usize) -> String {
    const ONES: &[&str] = &[
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
        "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen",
        "seventeen", "eighteen", "nineteen",
    ];
    const TENS: &[&str] = &[
        "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    if n < 20 {
        ONES[n].to_string()
    } else if n < 100 {
        let t = n / 10;
        let o = n % 10;
        if o == 0 {
            TENS[t].to_string()
        } else {
            format!("{} {}", TENS[t], ONES[o])
        }
    } else {
        "ninety nine".to_string()
    }
}

fn year_to_words(year: usize) -> String {
    let century = year / 100;
    let rem = year % 100;
    let c_word = if century == 19 { "nineteen" } else { "twenty" };
    if rem == 0 {
        format!("{c_word} hundred")
    } else if rem < 10 {
        format!("{c_word} oh {}", number_to_words(rem))
    } else {
        format!("{c_word} {}", number_to_words(rem))
    }
}

#[derive(Debug, Clone)]
pub struct LifeProfile {
    pub first_name: String,
    pub last_name: String,
    pub full_name: String,
    pub birth_year: usize,
    pub birth_month: String,
    pub birth_day_ordinal: String,
    pub death_age: usize,
    pub death_year: usize,
    pub town: String,
    pub region: String,
    pub landmark: String,
    pub street: String,
    pub mother_name: String,
    pub mother_job: String,
    pub father_name: String,
    pub father_job: String,
    pub sibling_name: String,
    pub best_friend_name: String,
    pub partner_name: String,
    pub child_name: String,
    pub coworker_name: String,
    pub neighbor_name: String,
    pub pet_name: String,
    pub pet_kind: String,
    pub occupation: String,
    pub workplace: String,
    pub daily_work: String,
    pub hobby: String,
    pub cherished_object: String,
    pub regret: String,
    pub quiet_joy: String,
    pub favorite_book: String,
    pub quirk: String,
}

#[derive(Debug, Clone)]
pub struct MemoryAnchor {
    pub era: String,
    pub page_number: usize, // 1..410
    pub title: String,
    pub excerpt: String,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct LifeStory {
    pub seed: String,
    pub profile: LifeProfile,
    /// Exactly 410 strings, each strictly 3,200 bytes (40 lines × 80 chars, pure 29-char ASCII).
    pub pages: Vec<String>,
    pub memories: Vec<MemoryAnchor>,
    pub word_count: usize,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct LifeStoryVerification {
    pub valid: bool,
    pub page_count: usize,
    pub total_chars: usize,
    pub invalid_char_count: usize,
    pub bad_length_pages: usize,
    pub unique_pages: usize,
}

struct ChapterSpec {
    number_word: &'static str,
    title: &'static str,
    age_start: usize,
    age_end: usize,
    target_lines: usize,
}

const CHAPTERS: &[ChapterSpec] = &[
    ChapterSpec { number_word: "one", title: "before memory and the first rooms", age_start: 0, age_end: 6, target_lines: 1450 },
    ChapterSpec { number_word: "two", title: "the long summers of chalk and bicycles", age_start: 7, age_end: 12, target_lines: 1650 },
    ChapterSpec { number_word: "three", title: "the awkward threshold", age_start: 13, age_end: 17, target_lines: 1650 },
    ChapterSpec { number_word: "four", title: "leaving the porch light behind", age_start: 18, age_end: 24, target_lines: 1700 },
    ChapterSpec { number_word: "five", title: "learning the weight of ordinary days", age_start: 25, age_end: 34, target_lines: 1800 },
    ChapterSpec { number_word: "six", title: "the middle years of noise and shelter", age_start: 35, age_end: 46, target_lines: 1800 },
    ChapterSpec { number_word: "seven", title: "cracks in the plaster", age_start: 47, age_end: 57, target_lines: 1700 },
    ChapterSpec { number_word: "eight", title: "the quieting of the house", age_start: 58, age_end: 67, target_lines: 1650 },
    ChapterSpec { number_word: "nine", title: "inventory of small mercies", age_start: 68, age_end: 76, target_lines: 1550 },
    ChapterSpec { number_word: "ten", title: "the last afternoon", age_start: 77, age_end: 82, target_lines: 1450 },
];

pub fn build_life_profile(seed: &str, custom_name: &str) -> LifeProfile {
    let mut rng = SeededRng::new(&format!("profile::{seed}"));
    let chosen = rng.pick_distinct(FIRST_NAMES, 10);
    let mut first_name = chosen[0].to_string();
    let mut last_name = (*rng.pick(SURNAMES)).to_string();

    if !custom_name.trim().is_empty() {
        let clean = sanitize_to_alphabet(custom_name).replace([',', '.'], "");
        let parts: Vec<&str> = clean.split_whitespace().collect();
        if parts.len() >= 2 {
            first_name = parts[0].chars().take(18).collect();
            last_name = parts[1..].join(" ").chars().take(22).collect();
        } else if parts.len() == 1 {
            first_name = parts[0].chars().take(18).collect();
        }
    }

    let (town, region, landmark) = *rng.pick(TOWNS);
    let (occ, workplace, daily_work) = *rng.pick(OCCUPATIONS);
    let birth_year = rng.int_range(1934, 1956);
    let death_age = rng.int_range(78, 84);

    LifeProfile {
        full_name: format!("{first_name} {last_name}"),
        first_name,
        last_name,
        birth_year,
        birth_month: (*rng.pick(MONTHS)).to_string(),
        birth_day_ordinal: (*rng.pick(ORDINALS)).to_string(),
        death_age,
        death_year: birth_year + death_age,
        town: town.to_string(),
        region: region.to_string(),
        landmark: landmark.to_string(),
        street: (*rng.pick(STREETS)).to_string(),
        mother_name: chosen[1].to_string(),
        mother_job: (*rng.pick(PARENT_JOBS)).to_string(),
        father_name: chosen[2].to_string(),
        father_job: (*rng.pick(PARENT_JOBS)).to_string(),
        sibling_name: chosen[3].to_string(),
        best_friend_name: chosen[4].to_string(),
        partner_name: chosen[5].to_string(),
        child_name: chosen[6].to_string(),
        coworker_name: chosen[7].to_string(),
        neighbor_name: chosen[8].to_string(),
        pet_name: (*rng.pick(PET_NAMES)).to_string(),
        pet_kind: (*rng.pick(PET_KINDS)).to_string(),
        occupation: occ.to_string(),
        workplace: workplace.to_string(),
        daily_work: daily_work.to_string(),
        hobby: (*rng.pick(HOBBIES)).to_string(),
        cherished_object: (*rng.pick(SMALL_OBJECTS)).to_string(),
        regret: (*rng.pick(REGRETS)).to_string(),
        quiet_joy: (*rng.pick(QUIET_JOYS)).to_string(),
        favorite_book: (*rng.pick(BOOKS_READ)).to_string(),
        quirk: (*rng.pick(QUIRKS)).to_string(),
    }
}

fn pad_to_80(s: &str) -> String {
    let mut out = String::with_capacity(CHARS_PER_LINE);
    if s.len() >= CHARS_PER_LINE {
        out.push_str(&s[..CHARS_PER_LINE]);
    } else {
        out.push_str(s);
        for _ in s.len()..CHARS_PER_LINE {
            out.push(' ');
        }
    }
    out
}

fn blank_line() -> String {
    " ".repeat(CHARS_PER_LINE)
}

fn center_line_80(raw: &str) -> String {
    let clean = sanitize_to_alphabet(raw);
    let sliced = if clean.len() > CHARS_PER_LINE {
        &clean[..CHARS_PER_LINE]
    } else {
        &clean
    };
    let pad_left = (CHARS_PER_LINE - sliced.len()) / 2;
    let mut out = String::with_capacity(CHARS_PER_LINE);
    for _ in 0..pad_left {
        out.push(' ');
    }
    out.push_str(sliced);
    while out.len() < CHARS_PER_LINE {
        out.push(' ');
    }
    out
}

fn wrap_paragraph_to_80(raw: &str) -> Vec<String> {
    let text = sanitize_to_alphabet(raw);
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let mut current = String::with_capacity(CHARS_PER_LINE);

    for mut word in text.split(' ') {
        if word.is_empty() {
            continue;
        }
        while word.len() > CHARS_PER_LINE {
            if !current.is_empty() {
                lines.push(pad_to_80(&current));
                current.clear();
            }
            lines.push(word[..CHARS_PER_LINE].to_string());
            word = &word[CHARS_PER_LINE..];
        }
        if current.is_empty() {
            current.push_str(word);
        } else if current.len() + 1 + word.len() <= CHARS_PER_LINE {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(pad_to_80(&current));
            current.clear();
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        lines.push(pad_to_80(&current));
    }
    lines
}

fn compose_episode(
    rng: &mut SeededRng,
    p: &LifeProfile,
    chapter_idx: usize,
    age: usize,
    episode_index: usize,
) -> String {
    let year = p.birth_year + age;
    let year_words = year_to_words(year);
    let age_words = number_to_words(age);
    let season_idx = (episode_index + rng.int_range(0, 3)) % 4;
    let (season, month_choices, weather_list): (&str, &[usize], &[&str]) = match season_idx {
        0 => ("winter", &[0, 1, 11], WEATHER_WINTER),
        1 => ("spring", &[2, 3, 4], WEATHER_SPRING),
        2 => ("summer", &[5, 6, 7], WEATHER_SUMMER),
        _ => ("autumn", &[8, 9, 10], WEATHER_AUTUMN),
    };
    let month = MONTHS[*rng.pick(month_choices)];
    let day_ord = *rng.pick(ORDINALS);
    let weather = *rng.pick(weather_list);
    let food = *rng.pick(FOOD_DETAILS);
    let sound = *rng.pick(SOUNDS);

    let opener = match rng.int_range(0, 7) {
        0 => format!("in {month} of {year_words}, when {} was {age_words}, {weather}.", p.first_name),
        1 => format!("on the {day_ord} of {month} in {year_words}, {weather}."),
        2 => format!("during that {season} in {}, {weather}.", p.town),
        3 => format!("by late {month} of the year {year_words}, {weather}."),
        4 => format!("one quiet morning in {month}, {weather}."),
        5 => format!("that {season}, while {} was turning {age_words}, {weather}.", p.first_name),
        6 => format!("toward the close of {month}, {weather}."),
        _ => format!("it was the {day_ord} of {month}, and {weather}."),
    };

    let sensory = match rng.int_range(0, 5) {
        0 => format!("inside the house on {}, the air carried the smell of {food}, and from the hall came {sound}.", p.street),
        1 => format!("sitting beside the window with {food}, {} listened for a long while to {sound}.", p.first_name),
        2 => format!("before dusk settled over {}, there was only {sound} and the small comfort of {food}.", p.landmark),
        3 => format!("after finishing {food}, {} paused near the stairwell, hearing {sound}.", p.first_name),
        4 => format!("the kitchen stayed dim save for a single bulb above {food}, while outside and indoors lingered {sound}."),
        _ => format!("hours passed with nothing louder than {sound}, broken only when someone set down {food}."),
    };

    let reflection = match rng.int_range(0, 7) {
        0 => "at the time it seemed too ordinary to preserve, yet decades later the exact angle of the light on the doorframe remained clear.".to_string(),
        1 => format!("nothing in that afternoon announced itself as a turning point, and perhaps that was why {} remembered it so vividly.", p.first_name),
        2 => format!("it occurred to {} only much later how quickly small habits calcify into the architecture of an entire life.", p.first_name),
        3 => format!("already there was the quiet habit of {}, a tiny ritual no one else ever commented upon.", p.quirk),
        4 => format!("in the stillness of that hour, {} felt a sudden flash of {}, brief as a match struck in a dark hall.", p.first_name, p.quiet_joy),
        5 => "between the ordinary errands, a faint unease lingered, the kind that softens only when you keep your hands occupied.".to_string(),
        6 => format!("even then, the memory of {} sat close at hand like proof that yesterday had really occurred.", p.cherished_object),
        _ => "later, when memory thinned around larger events, this modest evening stayed intact down to the dust motes in the hallway.".to_string(),
    };

    let era_mid = compose_era_body(rng, p, chapter_idx, &age_words, season, month, &year_words);
    let tail = compose_tail(rng, p, chapter_idx, age, episode_index);

    match rng.int_range(0, 3) {
        0 => format!("{opener} {era_mid} {sensory} {tail} {reflection}"),
        1 => format!("{opener} {sensory} {era_mid} {tail}"),
        2 => format!("{era_mid} {opener} {tail} {reflection}"),
        _ => format!("{opener} {era_mid} {tail} {sensory} {reflection}"),
    }
}

fn compose_era_body(
    rng: &mut SeededRng,
    p: &LifeProfile,
    chapter_idx: usize,
    age_words: &str,
    season: &str,
    month: &str,
    year_words: &str,
) -> String {
    let pick = rng.int_range(0, 7);
    match chapter_idx {
        0 => match pick {
            0 => format!("{} knelt on the linoleum to button the wool coat while {} checked the porch latch before heading out to his shift as a {}.", p.mother_name, p.father_name, p.father_job),
            1 => format!("{} built a crooked tower of wooden spools beside the stove while {}, the {}, thumped a slow tail against the baseboard.", p.sibling_name, p.pet_name, p.pet_kind),
            2 => format!("from the low step outside {}, the road toward {} looked as wide and unknowable as an ocean.", p.street, p.landmark),
            3 => format!("{} came home tired from working as a {}, smelling of soap and cold air, and lifted {} onto the counter to peel carrots.", p.mother_name, p.mother_job, p.first_name),
            4 => format!("{} hid beneath the dining cloth with {}, watching adult shoes cross back and forth across the worn oak planks.", p.first_name, p.cherished_object),
            5 => format!("in the back yard, {} repaired a sagging fence rail with bent nails straightened on the flat of a brick while {} handed him tools.", p.father_name, p.sibling_name),
            6 => format!("fever kept {} under two quilts for three days, and {} read softly from {} until the lamp glass fogged.", p.first_name, p.mother_name, p.favorite_book),
            _ => format!("neighbor {} leaned over the low hedge to trade jars of preserves and ask whether the child was finally sleeping through the night.", p.neighbor_name),
        },
        1 => match pick {
            0 => format!("{} and {} rode battered bicycles all the way past {}, racing their own long shadows before the streetlights flickered on.", p.first_name, p.best_friend_name, p.landmark),
            1 => "at school, the inkwell left blue smudges across every knuckle while the teacher chalked columns of fractions across the slate board.".to_string(),
            2 => format!("{} dared {} to cross the narrow timber beam over the drainage ditch, and both came home with wet socks and scraped shins.", p.sibling_name, p.first_name),
            3 => format!("every {season} brought a fresh obsession, and in {year_words} it was collecting smooth river stones and sorting them into cigar boxes beneath the bed."),
            4 => format!("{} showed {} how to sharpen a pencil with a pocket blade without snapping the lead, taking his time as though the afternoon had no end.", p.father_name, p.first_name),
            5 => format!("when {} wandered off near {}, {} and {} walked two miles calling down every alley until the pet trotted out from behind a shed.", p.pet_name, p.landmark, p.first_name, p.best_friend_name),
            6 => format!("on rainy saturdays the children spread maps across the rug in the front parlor and invented railways linking {} to harbors they had never seen.", p.town),
            _ => format!("{} insisted on thirty minutes of quiet reading after supper, which was how {} first stumbled into {}.", p.mother_name, p.first_name, p.favorite_book),
        },
        2 => match pick {
            0 => format!("at {age_words}, the rooms on {} began to feel oddly narrow, as if the ceiling had dropped six inches overnight.", p.street),
            1 => format!("{} and {} stayed out late beside {}, arguing fiercely about whether anyone who grew up in {} ever truly escaped its gravity.", p.first_name, p.best_friend_name, p.landmark, p.town),
            2 => format!("there was a brief painful week in {month} when {} felt certain every classmate had received instructions on how to stand and speak that had somehow missed one desk.", p.first_name),
            3 => format!("{} spoke less than before, sitting on the porch after work with his boots unlaced while {} tried to decide what sort of life lay beyond high school.", p.father_name, p.first_name),
            4 => format!("taking an after school sweeping job near the square brought the first folded bills earned by hand, and {} spent half on a used coat and hid the rest beside {}.", p.first_name, p.cherished_object),
            5 => format!("{} left early one morning with a battered suitcase for a summer job out of county, leaving the upstairs hallway startlingly quiet.", p.sibling_name),
            6 => format!("long evenings went to {}, a solitary patience that calmed the restless buzz behind the ribs.", p.hobby),
            _ => format!("an argument with {} over coming home past midnight ended in stiff silence at breakfast, both pretending to read separate sections of the paper.", p.mother_name),
        },
        3 => match pick {
            0 => format!("renting a drafty third floor room with a single hot plate taught {} the exact price of milk, wool socks, and bus tokens.", p.first_name),
            1 => format!("letters from {} arrived every fortnight on thin blue stationery, reporting on {}, the leaking eaves, and the health of old {}.", p.mother_name, p.neighbor_name, p.pet_name),
            2 => format!("it was during that {season} that {} first met {} near the steps of a crowded hall, both shaking wet umbrellas under the same narrow awning.", p.first_name, p.partner_name),
            3 => format!("early training toward becoming a {} felt clumsy at first, full of small humiliating errors corrected quietly after hours.", p.occupation),
            4 => format!("long bus rides back to {} for holidays revealed how strangely small {} looked once you had lived somewhere with louder sirens.", p.town, p.street),
            5 => format!("{} and {} walked four miles in cheap shoes talking until their voices grew hoarse, discovering an ease neither had expected.", p.first_name, p.partner_name),
            6 => format!("{} visited for a weekend and slept on the folded couch, and the two stayed awake past two recounting childhood mishaps until the radiator clanked.", p.best_friend_name),
            _ => format!("standing alone at a wet corner waiting for the late coach in {year_words}, {} realized with a jolt of exhilaration and dread that no one was keeping watch anymore.", p.first_name),
        },
        4 => match pick {
            0 => format!("work as a {} settled into a steady cadence inside {}, {}.", p.occupation, p.workplace, p.daily_work),
            1 => format!("sharing a narrow apartment with {} meant learning the geography of another person, how coffee cups migrated to window sills and how laughter could defuse a miserable week.", p.partner_name),
            2 => format!("{} leaned across the bench to complain about the new supervisor while sharing half a dry sandwich wrapped in waxed paper.", p.coworker_name),
            3 => format!("one evening in {month}, {} and {} painted the kitchen walls pale cream by lamplight, getting specks of white on their wrists and eyebrows.", p.first_name, p.partner_name),
            4 => format!("the arrival of {} rearranged every clock in the house, turning three in the morning into an ordinary hour for walking the hallway floor.", p.child_name),
            5 => "money stayed tight enough that every pair of worn soles had to be resoled once before replacement, yet the evening table felt rich with talk.".to_string(),
            6 => format!("when news came that {} had taken a bad fall on the back steps, {} drove through driving sleet to {} with both hands locked white on the wheel.", p.father_name, p.first_name, p.town),
            _ => format!("on rare quiet sundays, {} still returned to {}, finding relief in tasks that had a clear beginning and a clean finish.", p.first_name, p.hobby),
        },
        5 => match pick {
            0 => format!("the middle years moved faster than any calendar predicted, measured in school shoes outgrown by {} and leaky gutters patched before {season} storms.", p.child_name),
            1 => format!("at {}, {} had become the person younger hires asked when an old file went missing, still {}.", p.workplace, p.first_name, p.daily_work),
            2 => format!("{} and {} spent an entire saturday clearing the damp cellar, unearthing {} wrapped in yellowed newsprint from {year_words}.", p.partner_name, p.first_name, p.cherished_object),
            3 => format!("a bitter misunderstanding lingered in the back of the mind, the slow weight of {}, surfacing whenever the house fell completely silent.", p.regret),
            4 => format!("{} asked a question at the dinner table about what happens after people die, and {} paused with a fork in midair, offering a gentler answer than the uncertainty felt inside.", p.child_name, p.first_name),
            5 => format!("{} retired with a cheap plaque and a sheet cake in the break room, leaving an odd empty peg beside the door.", p.coworker_name),
            6 => format!("a short trip back to {} showed that {} had been fenced off with rusted chain link, though the wind off the ridge still smelled identical.", p.town, p.landmark),
            _ => format!("{} called out of the blue on a tuesday night, voice slightly rougher with the years, and for forty minutes time folded neatly in half.", p.best_friend_name),
        },
        6 => match pick {
            0 => format!("the phone call about {} came in {month} while rain streaked the office glass, and the drive back to {} felt like moving underwater.", p.mother_name, p.street),
            1 => format!("sorting through drawers in the old house meant holding forty years of string, receipts, and handwritten recipes, deciding with {} what could fit into two cardboard cartons.", p.sibling_name),
            2 => format!("a doctor with cold hands tapped a chart and spoke mildly about blood pressure and slowing down, words {} nodded to and promptly half ignored.", p.first_name),
            3 => format!("{} packed boxes into the back of a borrowed station wagon and moved two states away, leaving the upstairs bedroom eerily neat.", p.child_name),
            4 => format!("there were months when {} and {} spoke mostly in logistics about groceries and roof shingles, until a long quiet drive along the coast thawed the distance between them.", p.partner_name, p.first_name),
            5 => format!("at {}, newer machines replaced the old ledgers, and {} learned them stubbornly even while missing the honest scratch of graphite.", p.workplace, p.first_name),
            6 => format!("the old sorrow of {} returned unexpectedly while standing in line at the post office, sharp enough to require stepping outside for air.", p.regret),
            _ => format!("evenings lengthened into slow stretches of {} and rereading passages from {} with reading glasses slipped down the nose.", p.hobby, p.favorite_book),
        },
        7 => match pick {
            0 => format!("on the final friday at {}, {} cleared the desk drawer into a canvas sack, surprised by how little forty years of daily labor weighed in the hand.", p.workplace, p.first_name),
            1 => "mornings without an alarm felt disorienting at first, until walking three slow blocks past the bakery became a dependable anchor.".to_string(),
            2 => format!("{} planted bulbs along the sunny edge of the porch while {} tightened loose hinges and oiled the cellar door.", p.partner_name, p.first_name),
            3 => format!("visits from {} filled the kitchen with brisk noise for three days at a time, followed by a deep resonant quiet once the taillights cleared the drive.", p.child_name),
            4 => format!("knees protested on damp stairs in {month}, reminding {} to keep one palm lightly on the banister.", p.first_name),
            5 => format!("news arrived in a folded local clipping that {} had passed quietly in sleep, and {} sat on the back step until the stars came out, remembering bicycles beside {}.", p.best_friend_name, p.first_name, p.landmark),
            6 => format!("old letters from {} were reread beside the lamp, their ink pale brown along the folds.", p.sibling_name),
            _ => format!("for hours at a stretch, {} practiced {}, content that nothing needed to impress anybody anymore.", p.first_name, p.hobby),
        },
        8 => match pick {
            0 => format!("after {} grew frail, the world shrank to the size of a warm bedroom, a thermos of tea, and the exact hours when pain ebbed into easy conversation.", p.partner_name),
            1 => "living alone in the house meant leaving the radio low in the kitchen so the rooms did not feel quite so attentive to every footstep.".to_string(),
            2 => format!("{} stopped by on wednesdays with fresh plums or a paper bag of tomatoes, lingering on the porch to talk about the weather and old municipal politics.", p.neighbor_name),
            3 => format!("{} placed {} on the nightstand beside {}, where both could be touched without turning on the lamp.", p.first_name, p.cherished_object, p.favorite_book),
            4 => format!("memories of {} grew sharper than what had happened the previous tuesday, down to the exact creak of the third stair on {}.", p.town, p.street),
            5 => format!("a phone call from {} brought news of small ordinary triumphs, and {} listened with eyes closed, smiling at the familiar cadence.", p.child_name, p.first_name),
            6 => "walking down to the corner mailbox took twice as long as it used to, giving plenty of excuse to inspect every cracked stone and dandelion along the curb.".to_string(),
            _ => format!("in the long quiet afternoons, {} forgave a handful of old slights and even began, slowly, to loosen the knot of {}.", p.first_name, p.regret),
        },
        _ => match pick {
            0 => format!("by {year_words}, breathing on cold mornings felt like drawing air through folded linen, and every afternoon nap stretched a little longer into dusk."),
            1 => format!("the narrow room smelled of clean sheets, citrus peel, and the faint cedar of {} resting on the bedside tray.", p.cherished_object),
            2 => format!("{} sat beside the chair holding {} hand, neither feeling any need to fill the pauses between sentences.", p.child_name, p.first_name),
            3 => format!("faces from {} drifted behind closed eyelids without warning, {} at the sink, {} with his cap, {} laughing under a wet awning.", p.town, p.mother_name, p.father_name, p.partner_name),
            4 => format!("the nurse adjusted the blind so a warm bar of {season} light fell across the blanket without troubling the eyes."),
            5 => format!("watching the dust turn slowly in the sunbeam, {} wondered idly how many pages a whole life would take if every ordinary afternoon were written down without skipping.", p.first_name),
            6 => "there was no panic left, only an immense tiredness and a strange tenderness for every flawed chair, kettle, and street corner ever inhabited.".to_string(),
            _ => "the clock on the dresser ticked steadily, counting down the last small coins of time with polite impartiality.".to_string(),
        },
    }
}

fn compose_tail(
    rng: &mut SeededRng,
    p: &LifeProfile,
    chapter_idx: usize,
    age: usize,
    episode_index: usize,
) -> String {
    let idx = (episode_index * 7 + chapter_idx * 3 + age + rng.int_range(0, 11)) % 12;
    match idx {
        0 => format!("before turning in, {} checked the latch twice and looked once out at the dark trees.", p.first_name),
        1 => "a passing cloud dimmed the table for a minute, then the pale glow returned to the woodwork.".to_string(),
        2 => "somewhere in the next block a dog barked twice and went still again.".to_string(),
        3 => "the kettle whistled softly until lifted from the burner, leaving a faint curl of steam against the glass.".to_string(),
        4 => "nothing dramatic resolved that evening, yet the breath came a fraction easier afterward.".to_string(),
        5 => "the ledger of the day closed with a modest entry, a few chores done and a few left for tomorrow.".to_string(),
        6 => format!("years later, if asked what life in {} or after it had actually felt like, this exact hour would have been as honest an answer as any.", p.town),
        7 => "a faint draft slipped under the door, smelling of wet stone and distant chimneys.".to_string(),
        8 => "in the quiet interval before sleep, names of old streets surfaced like stones in a low river.".to_string(),
        9 => "even the small annoyance of a sticking drawer became, in hindsight, part of the texture of being alive.".to_string(),
        10 => "outside, the light drained slowly from the rooftops until only the kitchen window remained bright.".to_string(),
        _ => "that night the dream was indistinct, full of long bright corridors, pale wooden shelves, and an immense silent chasm.".to_string(),
    }
}

fn build_final_lines(p: &LifeProfile) -> Vec<String> {
    let mut lines = Vec::new();
    let mut push_para = |text: &str| {
        lines.extend(wrap_paragraph_to_80(text));
        lines.push(blank_line());
    };

    push_para(&format!(
        "on the final afternoon of {}, at the age of {}, the light across the bedroom wall turned the color of old amber. {} sat close enough to hear the shallow rhythm of each breath. outside the glass, wind moved once through the dry leaves along the gutter and dropped away.",
        p.full_name,
        number_to_words(p.death_age),
        p.child_name
    ));
    push_para(&format!(
        "in the last lucid minute, there was no grand accounting, no courtroom of thunder or trumpet. there came instead a sudden bright flash of {} in {}, the smell of rain on warm bricks near {}, the weight of {} in a coat pocket, the voice of {} calling from another room, and the stubborn warmth of {}.",
        p.street, p.town, p.landmark, p.cherished_object, p.partner_name, p.quiet_joy
    ));
    push_para(
        "then the breath went out and did not return. the room dissolved without sound. the white ceiling lifted away into bright endless stone balconies, iron railings, and oak shelves receding above and below across a vast silent chasm with no visible roof or floor."
    );
    push_para(&format!(
        "here ends the true and complete life of {}, born in {} in {}, died in {}, remembered in full down to the final breath. whoever holds these four hundred and ten pages has reached the end of a very long stay.",
        p.full_name,
        p.town,
        year_to_words(p.birth_year),
        year_to_words(p.death_year)
    ));

    lines.push(blank_line());
    lines.push(center_line_80("end of the book of life"));
    lines.push(center_line_80(&p.full_name));
    lines.push(center_line_80(&format!(
        "{} to {}",
        year_to_words(p.birth_year),
        year_to_words(p.death_year)
    )));
    lines
}

/// Pregenerates a complete, unique 410-page life story:
/// - Strictly 410 pages × 40 lines × 80 chars = 1,312,000 characters
/// - Strictly using the 29-character alphabet (a-z, space, comma, period)
pub fn generate_life_story(seed: &str, custom_name: &str) -> LifeStory {
    let profile = build_life_profile(seed, custom_name);
    let mut rng = SeededRng::new(&format!("lifestory::{seed}"));

    let mut all_lines: Vec<String> = Vec::with_capacity(TOTAL_LINES);
    let mut memories: Vec<MemoryAnchor> = Vec::new();

    all_lines.push(blank_line());
    all_lines.push(center_line_80("the true and complete life of"));
    all_lines.push(center_line_80(&profile.full_name));
    all_lines.push(blank_line());
    all_lines.push(center_line_80(&format!(
        "born {} of {}, {}, in {}",
        profile.birth_day_ordinal,
        profile.birth_month,
        year_to_words(profile.birth_year),
        profile.town
    )));
    all_lines.push(center_line_80(&format!(
        "passed at age {}, in the year {}",
        number_to_words(profile.death_age),
        year_to_words(profile.death_year)
    )));
    all_lines.push(blank_line());

    let opening_para = format!(
        "this is the true account of {}, born to {} and {} in {}, {}. every ordinary morning, every small error, every quiet mercy, and every winter afternoon between the first cry on {} and the final silence is recorded within these four hundred and ten pages.",
        profile.full_name,
        profile.mother_name,
        profile.father_name,
        profile.town,
        profile.region,
        profile.street
    );
    all_lines.extend(wrap_paragraph_to_80(&opening_para));
    all_lines.push(blank_line());

    memories.push(MemoryAnchor {
        era: "Page 1 - Title & Birth".to_string(),
        page_number: 1,
        title: format!("Birth in {}", profile.town),
        excerpt: opening_para.chars().take(210).collect(),
    });

    let final_lines = build_final_lines(&profile);
    let body_line_budget = TOTAL_LINES - final_lines.len();
    let raw_chapter_sum: usize = CHAPTERS.iter().map(|c| c.target_lines).sum();
    let remaining_for_chapters = body_line_budget - all_lines.len();

    let mut lines_assigned = 0usize;
    let mut global_episode = 0usize;

    for (c_idx, ch) in CHAPTERS.iter().enumerate() {
        let is_last = c_idx == CHAPTERS.len() - 1;
        let chapter_target = if is_last {
            remaining_for_chapters - lines_assigned
        } else {
            (ch.target_lines * remaining_for_chapters) / raw_chapter_sum
        };
        lines_assigned += chapter_target;

        let chapter_start = all_lines.len();
        let chapter_end = chapter_start + chapter_target;

        if all_lines.len() + 6 < chapter_end {
            all_lines.push(blank_line());
            all_lines.push(center_line_80(&format!("chapter {}", ch.number_word)));
            all_lines.push(center_line_80(ch.title));
            all_lines.push(blank_line());
        }

        let mem_line_target = chapter_start + (chapter_target * 35) / 100;
        let mut captured_mem = false;
        let age_span = (ch.age_end.saturating_sub(ch.age_start) + 1).max(1);
        let mut local_ep = 0usize;

        while all_lines.len() < chapter_end {
            let progress = (all_lines.len() - chapter_start) as f64 / chapter_target.max(1) as f64;
            let age = (ch.age_start + (progress * age_span as f64) as usize).min(profile.death_age);
            let para = compose_episode(&mut rng, &profile, c_idx, age, global_episode);
            let wrapped = wrap_paragraph_to_80(&para);
            let rem = chapter_end - all_lines.len();

            if wrapped.len() + 1 <= rem {
                if !captured_mem && all_lines.len() >= mem_line_target {
                    captured_mem = true;
                    let page_num = ((all_lines.len() / LINES_PER_PAGE) + 1).min(PAGES_PER_BOOK);
                    memories.push(MemoryAnchor {
                        era: format!("Chapter {} - {}", c_idx + 1, ch.title),
                        page_number: page_num,
                        title: format!("Age {age} ({})", profile.birth_year + age),
                        excerpt: sanitize_to_alphabet(&para).chars().take(210).collect(),
                    });
                }
                all_lines.extend(wrapped);
                all_lines.push(blank_line());
            } else if wrapped.len() <= rem {
                all_lines.extend(wrapped);
            } else {
                let close = wrap_paragraph_to_80(&format!(
                    "so that season in {} closed quietly, leaving only small marks upon the wood and the slow turning of the year.",
                    profile.town
                ));
                if close.len() <= rem {
                    all_lines.extend(close);
                }
                while all_lines.len() < chapter_end {
                    all_lines.push(blank_line());
                }
            }

            local_ep += 1;
            global_episode += 1;
            if local_ep > 2500 {
                break;
            }
        }
    }

    let final_page_start = ((all_lines.len() / LINES_PER_PAGE) + 1).min(PAGES_PER_BOOK);
    memories.push(MemoryAnchor {
        era: format!("Page {final_page_start} - The Last Afternoon"),
        page_number: final_page_start,
        title: format!("The Final Breath ({})", profile.death_year),
        excerpt: sanitize_to_alphabet(&final_lines[..final_lines.len().min(4)].join(" "))
            .chars()
            .take(210)
            .collect(),
    });

    for line in final_lines {
        if all_lines.len() < TOTAL_LINES {
            all_lines.push(line);
        }
    }
    while all_lines.len() < TOTAL_LINES {
        all_lines.push(blank_line());
    }
    all_lines.truncate(TOTAL_LINES);

    let mut pages = Vec::with_capacity(PAGES_PER_BOOK);
    let mut word_count = 0usize;

    for p_idx in 0..PAGES_PER_BOOK {
        let start = p_idx * LINES_PER_PAGE;
        let mut page_str = String::with_capacity(CHARS_PER_PAGE);
        for l in 0..LINES_PER_PAGE {
            let line = &all_lines[start + l];
            if line.len() == CHARS_PER_LINE {
                page_str.push_str(line);
            } else {
                page_str.push_str(&pad_to_80(line));
            }
        }
        word_count += page_str.split_whitespace().count();
        pages.push(page_str);
    }

    LifeStory {
        seed: seed.to_string(),
        profile,
        pages,
        memories,
        word_count,
    }
}

#[cfg(test)]
pub fn verify_life_story(story: &LifeStory) -> LifeStoryVerification {
    use crate::constants::ALPHABET;
    use std::collections::HashSet;
    let mut allowed = [false; 256];
    for &b in ALPHABET {
        allowed[b as usize] = true;
    }

    let mut total_chars = 0usize;
    let mut invalid_char_count = 0usize;
    let mut bad_length_pages = 0usize;
    let mut unique = HashSet::with_capacity(story.pages.len());

    for pg in &story.pages {
        total_chars += pg.len();
        if pg.len() != CHARS_PER_PAGE {
            bad_length_pages += 1;
        }
        unique.insert(pg.as_str());
        for &b in pg.as_bytes() {
            if !allowed[b as usize] {
                invalid_char_count += 1;
            }
        }
    }

    let valid = story.pages.len() == PAGES_PER_BOOK
        && total_chars == CHARS_PER_BOOK
        && invalid_char_count == 0
        && bad_length_pages == 0;

    LifeStoryVerification {
        valid,
        page_count: story.pages.len(),
        total_chars,
        invalid_char_count,
        bad_length_pages,
        unique_pages: unique.len(),
    }
}

pub fn export_life_story_text(story: &LifeStory, include_headers: bool) -> String {
    let mut out = String::with_capacity(CHARS_PER_BOOK + TOTAL_LINES + 12_000);
    for (p, pg) in story.pages.iter().enumerate() {
        if include_headers {
            if p > 0 {
                out.push('\n');
            }
            out.push_str(&format!("=== PAGE {:03} / {} ===\n", p + 1, PAGES_PER_BOOK));
        }
        for l in 0..LINES_PER_PAGE {
            let start = l * CHARS_PER_LINE;
            out.push_str(&pg[start..start + CHARS_PER_LINE]);
            if !(p == PAGES_PER_BOOK - 1 && l == LINES_PER_PAGE - 1) {
                out.push('\n');
            }
        }
    }
    out
}
