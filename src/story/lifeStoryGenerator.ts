import {
  ALPHABET,
  CHARS_PER_BOOK,
  CHARS_PER_LINE,
  CHARS_PER_PAGE,
  LINES_PER_PAGE,
  PAGES_PER_BOOK,
  sanitizeToAlphabet,
} from '../library/constants';
import { SeededRng } from '../library/prng';
import {
  BOOKS_READ,
  FIRST_NAMES,
  FOOD_DETAILS,
  HOBBIES,
  MONTHS,
  NUMBER_WORDS,
  OCCUPATIONS,
  ORDINALS,
  PARENT_JOBS,
  PET_KINDS,
  PET_NAMES,
  QUIET_JOYS,
  QUIRKS,
  REGRETS,
  SEASONS,
  SMALL_OBJECTS,
  SOUNDS,
  STREETS,
  SURNAMES,
  TOWNS,
  WEATHER_BY_SEASON,
  yearToWords,
} from './lifeStoryData';

export interface LifeProfile {
  firstName: string;
  lastName: string;
  fullName: string;
  birthYear: number;
  birthMonth: string;
  birthDayOrdinal: string;
  deathAge: number;
  deathYear: number;
  town: string;
  region: string;
  landmark: string;
  street: string;
  motherName: string;
  motherJob: string;
  fatherName: string;
  fatherJob: string;
  siblingName: string;
  bestFriendName: string;
  partnerName: string;
  childName: string;
  coworkerName: string;
  neighborName: string;
  petName: string;
  petKind: string;
  occupation: string;
  workplace: string;
  dailyWork: string;
  hobby: string;
  cherishedObject: string;
  regret: string;
  quietJoy: string;
  favoriteBook: string;
  quirk: string;
}

export interface MemoryAnchor {
  id: string;
  era: string;
  pageNumber: number; // 1..410
  title: string;
  excerpt: string;
}

export interface LifeStory {
  seed: string;
  profile: LifeProfile;
  /** Exactly 410 strings, each strictly 3,200 chars (40 lines × 80 chars). */
  pages: string[];
  memories: MemoryAnchor[];
  wordCount: number;
}

export interface LifeStoryVerification {
  valid: boolean;
  pageCount: number;
  expectedPages: number;
  totalChars: number;
  expectedChars: number;
  invalidCharCount: number;
  badLengthPages: number;
  uniquePages: number;
}

const TOTAL_LINES = PAGES_PER_BOOK * LINES_PER_PAGE; // 16,400 lines

interface ChapterSpec {
  numberWord: string;
  title: string;
  ageStart: number;
  ageEnd: number;
  targetLines: number;
}

const CHAPTERS: readonly ChapterSpec[] = [
  { numberWord: 'one', title: 'before memory and the first rooms', ageStart: 0, ageEnd: 6, targetLines: 1450 },
  { numberWord: 'two', title: 'the long summers of chalk and bicycles', ageStart: 7, ageEnd: 12, targetLines: 1650 },
  { numberWord: 'three', title: 'the awkward threshold', ageStart: 13, ageEnd: 17, targetLines: 1650 },
  { numberWord: 'four', title: 'leaving the porch light behind', ageStart: 18, ageEnd: 24, targetLines: 1700 },
  { numberWord: 'five', title: 'learning the weight of ordinary days', ageStart: 25, ageEnd: 34, targetLines: 1800 },
  { numberWord: 'six', title: 'the middle years of noise and shelter', ageStart: 35, ageEnd: 46, targetLines: 1800 },
  { numberWord: 'seven', title: 'cracks in the plaster', ageStart: 47, ageEnd: 57, targetLines: 1700 },
  { numberWord: 'eight', title: 'the quieting of the house', ageStart: 58, ageEnd: 67, targetLines: 1650 },
  { numberWord: 'nine', title: 'inventory of small mercies', ageStart: 68, ageEnd: 76, targetLines: 1550 },
  { numberWord: 'ten', title: 'the last afternoon', ageStart: 77, ageEnd: 82, targetLines: 1450 },
];

export function buildLifeProfile(seed: string, customName?: string): LifeProfile {
  const rng = new SeededRng(`profile::${seed}`);

  const chosenNames = rng.pickDistinct(FIRST_NAMES, 10);
  let firstName: string = chosenNames[0];
  let lastName: string = rng.pick(SURNAMES);

  if (customName && customName.trim().length > 0) {
    const clean = sanitizeToAlphabet(customName).replace(/[,.]/g, '').trim();
    const parts = clean.split(' ').filter(Boolean);
    if (parts.length >= 2) {
      firstName = parts[0].slice(0, 18);
      lastName = parts.slice(1).join(' ').slice(0, 22);
    } else if (parts.length === 1) {
      firstName = parts[0].slice(0, 18);
    }
  }

  const townObj = rng.pick(TOWNS);
  const occObj = rng.pick(OCCUPATIONS);
  const birthYear = rng.int(1934, 1956);
  const deathAge = rng.int(78, 84);

  return {
    firstName,
    lastName,
    fullName: `${firstName} ${lastName}`,
    birthYear,
    birthMonth: rng.pick(MONTHS),
    birthDayOrdinal: rng.pick(ORDINALS),
    deathAge,
    deathYear: birthYear + deathAge,
    town: townObj.name,
    region: townObj.region,
    landmark: townObj.landmark,
    street: rng.pick(STREETS),
    motherName: chosenNames[1],
    motherJob: rng.pick(PARENT_JOBS),
    fatherName: chosenNames[2],
    fatherJob: rng.pick(PARENT_JOBS),
    siblingName: chosenNames[3],
    bestFriendName: chosenNames[4],
    partnerName: chosenNames[5],
    childName: chosenNames[6],
    coworkerName: chosenNames[7],
    neighborName: chosenNames[8],
    petName: rng.pick(PET_NAMES),
    petKind: rng.pick(PET_KINDS),
    occupation: occObj.title,
    workplace: occObj.workplace,
    dailyWork: occObj.dailyWork,
    hobby: rng.pick(HOBBIES),
    cherishedObject: rng.pick(SMALL_OBJECTS),
    regret: rng.pick(REGRETS),
    quietJoy: rng.pick(QUIET_JOYS),
    favoriteBook: rng.pick(BOOKS_READ),
    quirk: rng.pick(QUIRKS),
  };
}

/** Word-wrap sanitized text into lines of strictly CHARS_PER_LINE (80) characters. */
function wrapParagraphTo80(rawText: string): string[] {
  const text = sanitizeToAlphabet(rawText);
  if (!text) return [];
  const words = text.split(' ');
  const lines: string[] = [];
  let current = '';

  for (let i = 0; i < words.length; i++) {
    let w = words[i];
    if (!w) continue;
    // Safety: split any hypothetically over-long token
    while (w.length > CHARS_PER_LINE) {
      if (current.length > 0) {
        lines.push(current.padEnd(CHARS_PER_LINE, ' '));
        current = '';
      }
      lines.push(w.slice(0, CHARS_PER_LINE));
      w = w.slice(CHARS_PER_LINE);
    }

    if (current.length === 0) {
      current = w;
    } else if (current.length + 1 + w.length <= CHARS_PER_LINE) {
      current += ' ' + w;
    } else {
      lines.push(current.padEnd(CHARS_PER_LINE, ' '));
      current = w;
    }
  }
  if (current.length > 0) {
    lines.push(current.padEnd(CHARS_PER_LINE, ' '));
  }
  return lines;
}

const BLANK_LINE = ' '.repeat(CHARS_PER_LINE);

function centerLine80(rawText: string): string {
  const clean = sanitizeToAlphabet(rawText).slice(0, CHARS_PER_LINE);
  const padLeft = Math.floor((CHARS_PER_LINE - clean.length) / 2);
  return (' '.repeat(padLeft) + clean).padEnd(CHARS_PER_LINE, ' ');
}

/**
 * Generates a deeply varied, coherent paragraph grounded in a specific year, season,
 * chapter era, and the protagonist's real biography.
 */
function composeEpisodeParagraph(
  rng: SeededRng,
  p: LifeProfile,
  chapterIdx: number,
  age: number,
  episodeIndex: number
): string {
  const year = p.birthYear + age;
  const yearWords = yearToWords(year);
  const ageWords = NUMBER_WORDS[age] ?? String(age);
  const season = SEASONS[(episodeIndex + rng.int(0, 3)) % 4];
  const month = MONTHS[
    season === 'winter'
      ? rng.pick([0, 1, 11])
      : season === 'spring'
        ? rng.pick([2, 3, 4])
        : season === 'summer'
          ? rng.pick([5, 6, 7])
          : rng.pick([8, 9, 10])
  ];
  const dayOrd = rng.pick(ORDINALS);
  const weather = rng.pick(WEATHER_BY_SEASON[season]);
  const food = rng.pick(FOOD_DETAILS);
  const sound = rng.pick(SOUNDS);

  const timeOpeners = [
    `in ${month} of ${yearWords}, when ${p.firstName} was ${ageWords}, ${weather}.`,
    `on the ${dayOrd} of ${month} in ${yearWords}, ${weather}.`,
    `during that ${season} in ${p.town}, ${weather}.`,
    `by late ${month} of the year ${yearWords}, ${weather}.`,
    `one quiet morning in ${month}, ${weather}.`,
    `that ${season}, while ${p.firstName} was turning ${ageWords}, ${weather}.`,
    `toward the close of ${month}, ${weather}.`,
    `it was the ${dayOrd} of ${month}, and ${weather}.`,
  ];

  const sensoryBridges = [
    `inside the house on ${p.street}, the air carried the smell of ${food}, and from the hall came ${sound}.`,
    `sitting beside the window with ${food}, ${p.firstName} listened for a long while to ${sound}.`,
    `before dusk settled over ${p.landmark}, there was only ${sound} and the small comfort of ${food}.`,
    `after finishing ${food}, ${p.firstName} paused near the stairwell, hearing ${sound}.`,
    `the kitchen stayed dim save for a single bulb above ${food}, while outside and indoors lingered ${sound}.`,
    `hours passed with nothing louder than ${sound}, broken only when someone set down ${food}.`,
  ];

  const reflections = [
    `at the time it seemed too ordinary to preserve, yet decades later the exact angle of the light on the doorframe remained clear.`,
    `nothing in that afternoon announced itself as a turning point, and perhaps that was why ${p.firstName} remembered it so vividly.`,
    `it occurred to ${p.firstName} only much later how quickly small habits calcify into the architecture of an entire life.`,
    `already there was the quiet habit of ${p.quirk}, a tiny ritual no one else ever commented upon.`,
    `in the stillness of that hour, ${p.firstName} felt a sudden flash of ${p.quietJoy}, brief as a match struck in a dark hall.`,
    `between the ordinary errands, a faint unease lingered, the kind that softens only when you keep your hands occupied.`,
    `even then, the memory of ${p.cherishedObject} sat close at hand like proof that yesterday had really occurred.`,
    `later, when memory thinned around larger events, this modest evening stayed intact down to the dust motes in the hallway.`,
  ];

  const eraMid = composeEraSpecificBody(rng, p, chapterIdx, age, season, month, yearWords);
  const detailTail = composeEraTail(rng, p, chapterIdx, age, episodeIndex);

  const pattern = rng.int(0, 3);
  if (pattern === 0) {
    return `${rng.pick(timeOpeners)} ${eraMid} ${rng.pick(sensoryBridges)} ${detailTail} ${rng.pick(reflections)}`;
  }
  if (pattern === 1) {
    return `${rng.pick(timeOpeners)} ${rng.pick(sensoryBridges)} ${eraMid} ${detailTail}`;
  }
  if (pattern === 2) {
    return `${eraMid} ${rng.pick(timeOpeners)} ${detailTail} ${rng.pick(reflections)}`;
  }
  return `${rng.pick(timeOpeners)} ${eraMid} ${detailTail} ${rng.pick(sensoryBridges)} ${rng.pick(reflections)}`;
}

function composeEraSpecificBody(
  rng: SeededRng,
  p: LifeProfile,
  chapterIdx: number,
  age: number,
  season: string,
  month: string,
  yearWords: string
): string {
  switch (chapterIdx) {
    case 0: {
      const scenes = [
        `${p.motherName} knelt on the linoleum to button the wool coat while ${p.fatherName} checked the porch latch before heading out to his shift as a ${p.fatherJob}.`,
        `${p.siblingName} built a crooked tower of wooden spools beside the stove while ${p.petName}, the ${p.petKind}, thumped a slow tail against the baseboard.`,
        `from the low step outside ${p.street}, the road toward ${p.landmark} looked as wide and unknowable as an ocean.`,
        `${p.motherName} came home tired from working as a ${p.motherJob}, smelling of soap and cold air, and lifted ${p.firstName} onto the counter to peel carrots.`,
        `${p.firstName} hid beneath the dining cloth with ${p.cherishedObject}, watching adult shoes cross back and forth across the worn oak planks.`,
        `in the back yard, ${p.fatherName} repaired a sagging fence rail with bent nails straightened on the flat of a brick while ${p.siblingName} handed him tools.`,
        `fever kept ${p.firstName} under two quilts for three days, and ${p.motherName} read softly from ${p.favoriteBook} until the lamp glass fogged.`,
        `neighbor ${p.neighborName} leaned over the low hedge to trade jars of preserves and ask whether the child was finally sleeping through the night.`,
      ];
      return rng.pick(scenes);
    }
    case 1: {
      const scenes = [
        `${p.firstName} and ${p.bestFriendName} rode battered bicycles all the way past ${p.landmark}, racing their own long shadows before the streetlights flickered on.`,
        `at school, the inkwell left blue smudges across every knuckle while the teacher chalked columns of fractions across the slate board.`,
        `${p.siblingName} dared ${p.firstName} to cross the narrow timber beam over the drainage ditch, and both came home with wet socks and scraped shins.`,
        `every ${season} brought a fresh obsession, and in ${yearWords} it was collecting smooth river stones and sorting them into cigar boxes beneath the bed.`,
        `${p.fatherName} showed ${p.firstName} how to sharpen a pencil with a pocket blade without snapping the lead, taking his time as though the afternoon had no end.`,
        `when ${p.petName} wandered off near ${p.landmark}, ${p.firstName} and ${p.bestFriendName} walked two miles calling down every alley until the dog trotted out from behind a shed.`,
        `on rainy saturdays the children spread maps across the rug in the front parlor and invented railways linking ${p.town} to harbors they had never seen.`,
        `${p.motherName} insisted on thirty minutes of quiet reading after supper, which was how ${p.firstName} first stumbled into ${p.favoriteBook}.`,
      ];
      return rng.pick(scenes);
    }
    case 2: {
      const scenes = [
        `at ${NUMBER_WORDS[age] ?? age}, the rooms on ${p.street} began to feel oddly narrow, as if the ceiling had dropped six inches overnight.`,
        `${p.firstName} and ${p.bestFriendName} stayed out late beside ${p.landmark}, arguing fiercely about whether anyone who grew up in ${p.town} ever truly escaped its gravity.`,
        `there was a brief painful week in ${month} when ${p.firstName} felt certain every classmate had received instructions on how to stand and speak that had somehow missed one desk.`,
        `${p.fatherName} spoke less than before, sitting on the porch after work with his boots unlaced while ${p.firstName} tried to decide what sort of life lay beyond high school.`,
        `taking an after school sweeping job near the square brought the first folded bills earned by hand, and ${p.firstName} spent half on a used coat and hid the rest inside ${p.cherishedObject}.`,
        `${p.siblingName} left early one morning with a battered suitcase for a summer job out of county, leaving the upstairs hallway startlingly quiet.`,
        `long evenings went to ${p.hobby}, a solitary patience that calmed the restless buzz behind the ribs.`,
        `an argument with ${p.motherName} over coming home past midnight ended in stiff silence at breakfast, both pretending to read separate sections of the paper.`,
      ];
      return rng.pick(scenes);
    }
    case 3: {
      const scenes = [
        `renting a drafty third floor room with a single hot plate taught ${p.firstName} the exact price of milk, wool socks, and bus tokens.`,
        `letters from ${p.motherName} arrived every fortnight on thin blue stationery, reporting on ${p.neighborName}, the leaking eaves, and the health of old ${p.petName}.`,
        `it was during that ${season} that ${p.firstName} first met ${p.partnerName} near the steps of a crowded hall, both shaking wet umbrellas under the same narrow awning.`,
        `early training toward becoming a ${p.occupation} felt clumsy at first, full of small humiliating errors corrected quietly after hours.`,
        `long bus rides back to ${p.town} for holidays revealed how strangely small ${p.street} looked once you had lived somewhere with louder sirens.`,
        `${p.firstName} and ${p.partnerName} walked four miles in cheap shoes talking until their voices grew hoarse, discovering an ease neither had expected.`,
        `${p.bestFriendName} visited for a weekend and slept on the folded couch, and the two stayed awake past two recounting childhood mishaps until the radiator clanked.`,
        `standing alone at a wet corner waiting for the late coach in ${yearWords}, ${p.firstName} realized with a jolt of exhilaration and dread that no one was keeping watch anymore.`,
      ];
      return rng.pick(scenes);
    }
    case 4: {
      const scenes = [
        `work as a ${p.occupation} settled into a steady cadence inside ${p.workplace}, ${p.dailyWork}.`,
        `sharing a narrow apartment with ${p.partnerName} meant learning the geography of another person, how coffee cups migrated to window sills and how laughter could defuse a miserable week.`,
        `${p.coworkerName} leaned across the bench to complain about the new supervisor while sharing half a dry sandwich wrapped in waxed paper.`,
        `one evening in ${month}, ${p.firstName} and ${p.partnerName} painted the kitchen walls pale cream by lamplight, getting specks of white on their wrists and eyebrows.`,
        `the arrival of ${p.childName} rearranged every clock in the house, turning three in the morning into an ordinary hour for walking the hallway floor.`,
        `money stayed tight enough that every pair of worn soles had to be resoled once before replacement, yet the evening table felt rich with talk.`,
        `when news came that ${p.fatherName} had taken a bad fall on the back steps, ${p.firstName} drove through driving sleet to ${p.town} with both hands locked white on the wheel.`,
        `on rare quiet sundays, ${p.firstName} still returned to ${p.hobby}, finding relief in tasks that had a clear beginning and a clean finish.`,
      ];
      return rng.pick(scenes);
    }
    case 5: {
      const scenes = [
        `the middle years moved faster than any calendar predicted, measured in school shoes outgrown by ${p.childName} and leaky gutters patched before ${season} storms.`,
        `at ${p.workplace}, ${p.firstName} had become the person younger hires asked when an old file went missing, still ${p.dailyWork}.`,
        `${p.partnerName} and ${p.firstName} spent an entire saturday clearing the damp cellar, unearthing ${p.cherishedObject} wrapped in yellowed newsprint from ${yearWords}.`,
        `a bitter misunderstanding lingered in the back of the mind, the slow weight of ${p.regret}, surfacing whenever the house fell completely silent.`,
        `${p.childName} asked a question at the dinner table about what happens after people die, and ${p.firstName} paused with a fork in midair, offering a gentler answer than the uncertainty felt inside.`,
        `${p.coworkerName} retired with a cheap plaque and a sheet cake in the break room, leaving an odd empty peg beside the door.`,
        `a short trip back to ${p.town} showed that ${p.landmark} had been fenced off with rusted chain link, though the wind off the ridge still smelled identical.`,
        `${p.bestFriendName} called out of the blue on a tuesday night, voice slightly rougher with the years, and for forty minutes time folded neatly in half.`,
      ];
      return rng.pick(scenes);
    }
    case 6: {
      const scenes = [
        `the phone call about ${p.motherName} came in ${month} while rain streaked the office glass, and the drive back to ${p.street} felt like moving underwater.`,
        `sorting through drawers in the old house meant holding forty years of string, receipts, and handwritten recipes, deciding with ${p.siblingName} what could fit into two cardboard cartons.`,
        `a doctor with cold hands tapped a chart and spoke mildly about blood pressure and slowing down, words ${p.firstName} nodded to and promptly half ignored.`,
        `${p.childName} packed boxes into the back of a borrowed station wagon and moved two states away, leaving the upstairs bedroom eerily neat.`,
        `there were months when ${p.partnerName} and ${p.firstName} spoke mostly in logistics about groceries and roof shingles, until a long quiet drive along the coast thawed the distance between them.`,
        `at ${p.workplace}, newer machines replaced the old ledgers, and ${p.firstName} learned them stubbornly even while missing the honest scratch of graphite.`,
        `the old sorrow of ${p.regret} returned unexpectedly while standing in line at the post office, sharp enough to require stepping outside for air.`,
        `evenings lengthened into slow stretches of ${p.hobby} and rereading passages from ${p.favoriteBook} with reading glasses slipped down the nose.`,
      ];
      return rng.pick(scenes);
    }
    case 7: {
      const scenes = [
        `on the final friday at ${p.workplace}, ${p.firstName} cleared the desk drawer into a canvas sack, surprised by how little forty years of daily labor weighed in the hand.`,
        `mornings without an alarm felt disorienting at first, until walking three slow blocks past the bakery became a dependable anchor.`,
        `${p.partnerName} planted bulbs along the sunny edge of the porch while ${p.firstName} tightened loose hinges and oiled the cellar door.`,
        `visits from ${p.childName} filled the kitchen with brisk noise for three days at a time, followed by a deep resonant quiet once the taillights cleared the drive.`,
        `knees protested on damp stairs in ${month}, reminding ${p.firstName} to keep one palm lightly on the banister.`,
        `news arrived in a folded local clipping that ${p.bestFriendName} had passed quietly in sleep, and ${p.firstName} sat on the back step until the stars came out, remembering bicycles beside ${p.landmark}.`,
        `old letters from ${p.siblingName} were reread beside the lamp, their ink pale brown along the folds.`,
        `for hours at a stretch, ${p.firstName} practiced ${p.hobby}, content that nothing needed to impress anybody anymore.`,
      ];
      return rng.pick(scenes);
    }
    case 8: {
      const scenes = [
        `after ${p.partnerName} grew frail, the world shrank to the size of a warm bedroom, a thermos of tea, and the exact hours when pain ebbed into easy conversation.`,
        `living alone in the house meant leaving the radio low in the kitchen so the rooms did not feel quite so attentive to every footstep.`,
        `${p.neighborName} stopped by on wednesdays with fresh plums or a paper bag of tomatoes, lingering on the porch to talk about the weather and old municipal politics.`,
        `${p.firstName} placed ${p.cherishedObject} on the nightstand beside ${p.favoriteBook}, where both could be touched without turning on the lamp.`,
        `memories of ${p.town} grew sharper than what had happened the previous tuesday, down to the exact creak of the third stair on ${p.street}.`,
        `a phone call from ${p.childName} brought news of small ordinary triumphs, and ${p.firstName} listened with eyes closed, smiling at the familiar cadence.`,
        `walking down to the corner mailbox took twice as long as it used to, giving plenty of excuse to inspect every cracked stone and dandelion along the curb.`,
        `in the long quiet afternoons, ${p.firstName} forgave a handful of old slights and even began, slowly, to loosen the knot of ${p.regret}.`,
      ];
      return rng.pick(scenes);
    }
    default: {
      const scenes = [
        `by ${yearWords}, breathing on cold mornings felt like drawing air through folded linen, and every afternoon nap stretched a little longer into dusk.`,
        `the narrow room smelled of clean sheets, citrus peel, and the faint cedar of ${p.cherishedObject} resting on the bedside tray.`,
        `${p.childName} sat beside the chair holding ${p.firstName} hand, neither feeling any need to fill the pauses between sentences.`,
        `faces from ${p.town} drifted behind closed eyelids without warning, ${p.motherName} at the sink, ${p.fatherName} with his cap, ${p.partnerName} laughing under a wet awning.`,
        `the nurse adjusted the blind so a warm bar of ${season} light fell across the blanket without troubling the eyes.`,
        `watching the dust turn slowly in the sunbeam, ${p.firstName} wondered idly how many pages a whole life would take if every ordinary afternoon were written down without skipping.`,
        `there was no panic left, only an immense tiredness and a strange tenderness for every flawed chair, kettle, and street corner ever inhabited.`,
        `the clock on the dresser ticked steadily, counting down the last small coins of time with polite impartiality.`,
      ];
      return rng.pick(scenes);
    }
  }
}

function composeEraTail(
  rng: SeededRng,
  p: LifeProfile,
  chapterIdx: number,
  age: number,
  episodeIndex: number
): string {
  const tails = [
    `before turning in, ${p.firstName} checked the latch twice and looked once out at the dark trees.`,
    `a passing cloud dimmed the table for a minute, then the pale glow returned to the woodwork.`,
    `somewhere in the next block a dog barked twice and went still again.`,
    `the kettle whistled softly until lifted from the burner, leaving a faint curl of steam against the glass.`,
    `nothing dramatic resolved that evening, yet the breath came a fraction easier afterward.`,
    `the ledger of the day closed with a modest entry, a few chores done and a few left for tomorrow.`,
    `years later, if asked what life in ${p.town} or after it had actually felt like, this exact hour would have been as honest an answer as any.`,
    `a faint draft slipped under the door, smelling of wet stone and distant chimneys.`,
    `in the quiet interval before sleep, names of old streets surfaced like stones in a low river.`,
    `even the small annoyance of a sticking drawer became, in hindsight, part of the texture of being alive.`,
    `outside, the light drained slowly from the rooftops until only the kitchen window remained bright.`,
    `that night the dream was indistinct, full of long corridors, pale wooden shelves, and voices just around the corner.`,
  ];
  // Vary slightly by chapter & episode index so adjacent paragraphs never echo
  const idx = (episodeIndex * 7 + chapterIdx * 3 + age + rng.int(0, tails.length - 1)) % tails.length;
  return tails[idx];
}

function buildFinalPagesLines(p: LifeProfile): string[] {
  const lines: string[] = [];
  const pushPara = (text: string) => {
    lines.push(...wrapParagraphTo80(text));
    lines.push(BLANK_LINE);
  };

  pushPara(
    `on the final afternoon of ${p.fullName}, at the age of ${NUMBER_WORDS[p.deathAge] ?? 'eighty'}, the light across the bedroom wall turned the color of old amber. ${p.childName} sat close enough to hear the shallow rhythm of each breath. outside the glass, wind moved once through the dry leaves along the gutter and dropped away.`
  );
  pushPara(
    `in the last lucid minute, there was no grand accounting, no courtroom of thunder or trumpet. there came instead a sudden bright flash of ${p.street} in ${p.town}, the smell of rain on warm bricks near ${p.landmark}, the weight of ${p.cherishedObject} in a coat pocket, the voice of ${p.partnerName} calling from another room, and the stubborn warmth of ${p.quietJoy}.`
  );
  pushPara(
    `then the breath went out and did not return. the room dissolved without sound. the white ceiling lifted away into warm dusk, replaced by the endless vertical hush of stone balconies, iron railings, and oak shelves receding into amber shadow above and below without visible roof or floor.`
  );
  pushPara(
    `across the narrow desk sat a tired clerk in a dark coat, tapping a brass pen against an empty blotter. you lived, the clerk said mildly. your whole story is four hundred and ten pages, forty lines to the page, eighty characters to the line, bound in plain cloth somewhere on these shelves. every book that could ever be written stands beside it. find the true volume of ${p.fullName}, drop it through any kiosk slot, and the door opens.`
  );
  pushPara(
    `here ends the true and complete life of ${p.fullName}, born in ${p.town} in ${yearToWords(p.birthYear)}, died in ${yearToWords(p.deathYear)}, remembered in full down to the final breath. whoever holds these four hundred and ten pages has reached the end of a very long stay.`
  );

  lines.push(BLANK_LINE);
  lines.push(centerLine80('end of the book of life'));
  lines.push(centerLine80(`${p.fullName}`));
  lines.push(centerLine80(`${yearToWords(p.birthYear)} to ${yearToWords(p.deathYear)}`));
  return lines;
}

/**
 * Pregenerates a complete, unique, strictly formatted 410-page life story:
 * - Exactly 410 pages
 * - Exactly 40 lines per page
 * - Exactly 80 characters per line
 * - Strictly using the 29-character Library of Babel alphabet (a-z, space, comma, period)
 * - Total = 1,312,000 characters
 */
export function generateLifeStory(seed: string, customName?: string): LifeStory {
  const profile = buildLifeProfile(seed, customName);
  const rng = new SeededRng(`lifestory::${seed}`);

  const allLines: string[] = [];
  const memories: MemoryAnchor[] = [];

  // Title Page opening lines (Page 1)
  allLines.push(BLANK_LINE);
  allLines.push(centerLine80('the true and complete life of'));
  allLines.push(centerLine80(profile.fullName));
  allLines.push(BLANK_LINE);
  allLines.push(
    centerLine80(
      `born ${profile.birthDayOrdinal} of ${profile.birthMonth}, ${yearToWords(profile.birthYear)}, in ${profile.town}`
    )
  );
  allLines.push(
    centerLine80(
      `passed at age ${NUMBER_WORDS[profile.deathAge] ?? profile.deathAge}, in the year ${yearToWords(profile.deathYear)}`
    )
  );
  allLines.push(BLANK_LINE);

  const openingPara =
    `this is the true account of ${profile.fullName}, born to ${profile.motherName} and ${profile.fatherName} in ${profile.town}, ${profile.region}. every ordinary morning, every small error, every quiet mercy, and every winter afternoon between the first cry on ${profile.street} and the final silence is recorded within these four hundred and ten pages.`;
  allLines.push(...wrapParagraphTo80(openingPara));
  allLines.push(BLANK_LINE);

  memories.push({
    id: 'mem-opening',
    era: 'Page 1 · Title & Birth',
    pageNumber: 1,
    title: `Birth in ${profile.town}`,
    excerpt: openingPara.slice(0, 220),
  });

  const finalLines = buildFinalPagesLines(profile);
  const bodyLineBudget = TOTAL_LINES - finalLines.length;

  // Scale chapter budgets proportionally so total chapters + opening + closing === 16,400 lines
  const rawChapterSum = CHAPTERS.reduce((s, c) => s + c.targetLines, 0);
  const remainingForChapters = bodyLineBudget - allLines.length;

  let linesAssigned = 0;
  let globalEpisode = 0;

  for (let cIdx = 0; cIdx < CHAPTERS.length; cIdx++) {
    const ch = CHAPTERS[cIdx];
    const isLast = cIdx === CHAPTERS.length - 1;
    const chapterTarget = isLast
      ? remainingForChapters - linesAssigned
      : Math.floor((ch.targetLines / rawChapterSum) * remainingForChapters);
    linesAssigned += chapterTarget;

    const chapterStartLine = allLines.length;
    const chapterEndTarget = chapterStartLine + chapterTarget;

    // Chapter heading
    if (allLines.length + 6 < chapterEndTarget) {
      allLines.push(BLANK_LINE);
      allLines.push(centerLine80(`chapter ${ch.numberWord}`));
      allLines.push(centerLine80(ch.title));
      allLines.push(BLANK_LINE);
    }

    const chapterMemoryLineTarget = chapterStartLine + Math.floor(chapterTarget * 0.35);
    let capturedChapterMemory = false;

    const ageSpan = Math.max(1, ch.ageEnd - ch.ageStart + 1);
    let localEp = 0;

    while (allLines.length < chapterEndTarget) {
      const progress = (allLines.length - chapterStartLine) / Math.max(1, chapterTarget);
      const age = Math.min(
        profile.deathAge,
        ch.ageStart + Math.floor(progress * ageSpan)
      );

      const paraText = composeEpisodeParagraph(rng, profile, cIdx, age, globalEpisode);
      const wrapped = wrapParagraphTo80(paraText);
      const remaining = chapterEndTarget - allLines.length;

      if (wrapped.length + 1 <= remaining) {
        if (!capturedChapterMemory && allLines.length >= chapterMemoryLineTarget) {
          capturedChapterMemory = true;
          const pageNum = Math.min(PAGES_PER_BOOK, Math.floor(allLines.length / LINES_PER_PAGE) + 1);
          memories.push({
            id: `mem-ch-${cIdx + 1}`,
            era: `Chapter ${cIdx + 1} · ${ch.title}`,
            pageNumber: pageNum,
            title: `Age ${age} (${profile.birthYear + age})`,
            excerpt: sanitizeToAlphabet(paraText).slice(0, 220),
          });
        }
        allLines.push(...wrapped);
        allLines.push(BLANK_LINE);
      } else if (wrapped.length <= remaining) {
        allLines.push(...wrapped);
      } else {
        // Fill exact remaining lines cleanly with a short closing line or blank line
        const shortClose = wrapParagraphTo80(
          `so that season in ${profile.town} closed quietly, leaving only small marks upon the wood and the slow turning of the year.`
        );
        if (shortClose.length <= remaining) {
          allLines.push(...shortClose);
        }
        while (allLines.length < chapterEndTarget) {
          allLines.push(BLANK_LINE);
        }
      }

      localEp++;
      globalEpisode++;
      if (localEp > 2000) break; // Safety guard
    }
  }

  // Append bespoke final pages lines
  const finalPageStart = Math.min(PAGES_PER_BOOK, Math.floor(allLines.length / LINES_PER_PAGE) + 1);
  memories.push({
    id: 'mem-final',
    era: `Page ${finalPageStart} · The Last Afternoon`,
    pageNumber: finalPageStart,
    title: `The Final Breath (${profile.deathYear})`,
    excerpt: sanitizeToAlphabet(finalLines.slice(0, 4).join(' ').replace(/  +/g, ' ')).slice(0, 220),
  });

  for (const line of finalLines) {
    if (allLines.length < TOTAL_LINES) {
      allLines.push(line);
    }
  }
  while (allLines.length < TOTAL_LINES) {
    allLines.push(BLANK_LINE);
  }
  if (allLines.length > TOTAL_LINES) {
    allLines.length = TOTAL_LINES;
  }

  // Assemble strictly 410 pages × 3,200 chars
  const pages: string[] = new Array(PAGES_PER_BOOK);
  let totalWords = 0;
  for (let pIdx = 0; pIdx < PAGES_PER_BOOK; pIdx++) {
    const start = pIdx * LINES_PER_PAGE;
    let pageStr = '';
    for (let l = 0; l < LINES_PER_PAGE; l++) {
      const line = allLines[start + l];
      pageStr += line.length === CHARS_PER_LINE
        ? line
        : line.slice(0, CHARS_PER_LINE).padEnd(CHARS_PER_LINE, ' ');
    }
    pages[pIdx] = pageStr;
    // Count words approximately
    const trimmed = pageStr.trim();
    if (trimmed.length > 0) {
      totalWords += trimmed.split(/ +/).length;
    }
  }

  return {
    seed,
    profile,
    pages,
    memories,
    wordCount: totalWords,
  };
}

export function verifyLifeStory(story: LifeStory): LifeStoryVerification {
  const allowed = new Set<string>(ALPHABET.split(''));
  let totalChars = 0;
  let invalidCharCount = 0;
  let badLengthPages = 0;
  const pageHashes = new Set<string>();

  for (let i = 0; i < story.pages.length; i++) {
    const pg = story.pages[i];
    totalChars += pg.length;
    if (pg.length !== CHARS_PER_PAGE) {
      badLengthPages++;
    }
    pageHashes.add(pg);
    for (let j = 0; j < pg.length; j++) {
      if (!allowed.has(pg[j])) {
        invalidCharCount++;
      }
    }
  }

  const valid =
    story.pages.length === PAGES_PER_BOOK &&
    totalChars === CHARS_PER_BOOK &&
    invalidCharCount === 0 &&
    badLengthPages === 0;

  return {
    valid,
    pageCount: story.pages.length,
    expectedPages: PAGES_PER_BOOK,
    totalChars,
    expectedChars: CHARS_PER_BOOK,
    invalidCharCount,
    badLengthPages,
    uniquePages: pageHashes.size,
  };
}

export function exportLifeStoryAsText(story: LifeStory, includePageMarkers: boolean): string {
  const parts: string[] = [];
  for (let p = 0; p < story.pages.length; p++) {
    if (includePageMarkers) {
      parts.push(`=== PAGE ${String(p + 1).padStart(3, '0')} / ${PAGES_PER_BOOK} ===`);
    }
    const pg = story.pages[p];
    for (let l = 0; l < LINES_PER_PAGE; l++) {
      parts.push(pg.slice(l * CHARS_PER_LINE, (l + 1) * CHARS_PER_LINE));
    }
  }
  return parts.join('\n');
}
