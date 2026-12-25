/**
 * Rich literary vocabulary and narrative components strictly compatible with
 * the 29-character Library of Babel alphabet (a-z, space, comma, period).
 */

export const FIRST_NAMES = [
  'soren', 'clara', 'arthur', 'maren', 'thomas', 'elena', 'jonah', 'miriam',
  'david', 'hannah', 'peter', 'ruth', 'martin', 'nora', 'samuel', 'helen',
  'caleb', 'iris', 'walter', 'agnes', 'felix', 'audrey', 'gideon', 'esther',
  'daniel', 'margaret', 'owen', 'claire', 'isaac', 'naomi', 'henry', 'lydia',
  'benjamin', 'simone', 'vincent', 'june', 'edward', 'bea', 'paul', 'vera',
] as const;

export const SURNAMES = [
  'lindholm', 'mercer', 'halvorsen', 'keller', 'ashford', 'brennan', 'calloway',
  'delgado', 'ellison', 'fairchild', 'granger', 'holloway', 'ingersoll', 'jensen',
  'kaufman', 'langley', 'morrison', 'novak', 'osborne', 'prescott', 'quinn',
  'radcliffe', 'sorensen', 'thorne', 'upton', 'vance', 'whitaker', 'zimmerman',
] as const;

export const TOWNS = [
  { name: 'alder creek', region: 'a damp river valley where fog clung to the bridges until noon', landmark: 'the old brick cannery above the weir' },
  { name: 'cedar falls', region: 'the northern timber hills where winter arrived before the apples were gathered', landmark: 'the rusted trestle over the quarry' },
  { name: 'port haven', region: 'a windward salt marsh beside an iron gray bay', landmark: 'the peeling lighthouse on the south spit' },
  { name: 'redstone', region: 'high desert country ringed by red mesas and dry juniper flats', landmark: 'the water tower painted twice with faded blue' },
  { name: 'millbrook', region: 'rolling dairy pasture split by a slow brown creek', landmark: 'the stone gristmill beside the covered bridge' },
  { name: 'bellingham flats', region: 'a quiet rail junction bordered by wheat fields and long freight sidings', landmark: 'the grain elevator that cast a shadow over half the town' },
  { name: 'ashland', region: 'narrow foothills scented with pine resin and coal smoke', landmark: 'the limestone courthouse on the steep square' },
  { name: 'linden shore', region: 'the flat windblown edge of an inland lake that froze into ridges each january', landmark: 'the wooden pier where boys fished for perch' },
] as const;

export const STREETS = [
  'sycamore lane', 'orchard street', 'maple terrace', 'elmwood avenue',
  'birch hollow road', 'chestnut street', 'clover hill', 'willow bend',
  'hawthorne drive', 'quarry road', 'millpond lane', 'linden avenue',
] as const;

export const OCCUPATIONS = [
  { title: 'high school history teacher', workplace: 'a chalk scented classroom overlooking the athletic field', dailyWork: 'grading essays on forgotten treaties and listening to chairs scrape before the final bell' },
  { title: 'municipal land surveyor', workplace: 'a drafting room stacked with rolled linen maps and brass plumb bobs', dailyWork: 'measuring boundary stakes along muddy ditches and reconciling old county deeds' },
  { title: 'hospital pharmacy technician', workplace: 'a brightly lit basement dispensary smelling of alcohol swabs and cardboard', dailyWork: 'counting capsules into amber vials and double checking handwritten charts through the night shift' },
  { title: 'cabinetmaker and finish carpenter', workplace: 'a narrow workshop ankle deep in cedar shavings and walnut dust', dailyWork: 'planing drawers until they slid without sound and rubbing linseed oil into beveled joints' },
  { title: 'local newspaper copy editor', workplace: 'a cramped second floor newsroom loud with ringing telephones and stale coffee', dailyWork: 'trimming bloated obituaries and checking the spelling of council names before the press deadline' },
  { title: 'botanical illustrator and archivist', workplace: 'a quiet museum annex lined with pressed specimens and glass fronted cases', dailyWork: 'ink stippling dried sedges under a green shaded lamp and indexing faded field notes' },
  { title: 'hydrology clerk', workplace: 'a concrete regional office overlooking the spillway gates', dailyWork: 'recording reservoir gauges in ledger columns and plotting snowpack runoff tables' },
  { title: 'watch and instrument repairman', workplace: 'a storefront bench scattered with tiny brass gears and glass domes', dailyWork: 'coaxing bent hairsprings back into rhythm under a jeweler loupe' },
] as const;

export const PARENT_JOBS = [
  'postal clerk', 'seamstress', 'freight dispatcher', 'dental hygienist',
  'hardware store bookkeeper', 'lineman for the power company', 'school cafeteria cook',
  'machinist', 'piano teacher', 'librarian at the branch desk', 'auto body painter',
  'nursery grower', 'telephone operator', 'welder', 'tailor', 'night watchman',
] as const;

export const PET_NAMES = [
  'barney', 'clover', 'milo', 'pepper', 'rusty', 'wren', 'biscuit', 'finn', 'sadie', 'otis',
] as const;

export const PET_KINDS = [
  'three legged terrier', 'gray tabby with a torn ear', 'slow hound with white eyebrows',
  'ginger cat who slept on the radiator', 'black mutt found near the rail yard',
] as const;

export const MONTHS = [
  'january', 'february', 'march', 'april', 'may', 'june',
  'july', 'august', 'september', 'october', 'november', 'december',
] as const;

export const ORDINALS = [
  'first', 'second', 'third', 'fourth', 'fifth', 'sixth', 'seventh', 'eighth',
  'ninth', 'tenth', 'eleventh', 'twelfth', 'thirteenth', 'fourteenth', 'fifteenth',
  'sixteenth', 'seventeenth', 'eighteenth', 'nineteenth', 'twentieth',
  'twenty first', 'twenty second', 'twenty third', 'twenty fourth', 'twenty fifth',
  'twenty sixth', 'twenty seventh', 'twenty eighth',
] as const;

export const SEASONS = ['winter', 'spring', 'summer', 'autumn'] as const;

export const WEATHER_BY_SEASON: Record<string, readonly string[]> = {
  winter: [
    'dry snow drifted across the sill in thin pale ribbons',
    'freezing rain coated every telephone wire until the branches bowed',
    'a brittle clear frost turned the mud ruts hard as cast iron',
    'pale january sun hung low behind the bare elms without warming the glass',
    'gray sleet ticked steadily against the storm window all afternoon',
    'the wind came off the north ridge smelling of wood smoke and raw cold',
    'wet slush soaked the hems of coats along the salted curb',
    'the sky stayed the color of unwashed wool from breakfast until dusk',
  ],
  spring: [
    'warm rain softened the thawing earth and brought earthworms onto the brick walk',
    'gusts shook white petals loose from the pear trees into the gutters',
    'a bright cool morning smelled of damp moss and fresh cut grass',
    'low clouds raced across the valley with brief silver shafts of light between them',
    'muddy creeks ran high under the culverts and frogs sang from the reeds',
    'pale green buds broke open along the fence row after three days of drizzle',
    'afternoon thunder rolled distantly behind the hills before fading to mist',
    'the air turned suddenly mild enough to prop the kitchen door open with a brick',
  ],
  summer: [
    'heavy july heat pressed down over the roofs until the tar softened in the street',
    'cicadas sawed steadily in the high oaks through the long bright afternoon',
    'a sudden late storm drummed on the porch roof and left steam rising from the gravel',
    'dust hung gold in the evening slant while sprinklers clicked across neighboring lawns',
    'the lake breeze died before noon and left the bedroom curtains motionless',
    'swallows dipped low over the meadow as the western sky bruised purple',
    'warm dry wind rattled the corn leaves and carried the scent of clover',
    'a clear hot morning promised no relief until well after nine in the evening',
  ],
  autumn: [
    'wet maple leaves stuck flat to the windshield and darkened the porch steps',
    'wood smoke lingered in the hollow as early twilight settled before five',
    'crisp october air smelled of bruised apples and damp chimney soot',
    'high thin geese crossed a brass colored sky heading south',
    'cold drizzle fell through thinning branches all tuesday without stopping',
    'morning mist sat thick in the low fields until the sun burned it ragged',
    'dry oak leaves scraped across the asphalt like paper slippers',
    'a sudden bright afternoon made every brick wall glow like banked coals',
  ],
};

export const FOOD_DETAILS = [
  'burnt toast scraped over the sink with salted butter',
  'thick lentil soup heated twice in a chipped enamel pot',
  'cold roast chicken eaten standing beside the open refrigerator',
  'weak black coffee in a stoneware mug with a hairline crack',
  'oatmeal with brown sugar and sliced tart apples',
  'fried eggs with crisp brown edges and pepper',
  'warm bread torn by hand over a bowl of stew',
  'steeped mint tea that smelled of the back fence garden',
  'baked potatoes split open with chives and sour milk',
  'salty broth and dry crackers when the stomach felt uneasy',
  'canned peaches spooned slowly at the kitchen table',
  'fried onions and potatoes cooked in an old cast iron skillet',
] as const;

export const SOUNDS = [
  'the refrigerator humming through its loose copper coil',
  'a freight train horn echoing four miles down the valley',
  'the hallway radiator ticking as the boiler cooled',
  'distant lawnmowers rising and falling behind the hedges',
  'rainwater gurgling inside the zinc downspout beside the porch',
  'the kitchen clock ticking unevenly whenever the battery weakened',
  'sparrows quarreling in the eaves before sunrise',
  'tires hissing on wet pavement two blocks over',
  'a screen door slapping shut somewhere down the street',
  'the dry rustle of newspaper pages turned in the next room',
  'wind whistling faintly around the loose attic sash',
  'shoes tapping lightly down the stairwell and fading into the lobby',
] as const;

export const SMALL_OBJECTS = [
  'a brass pocket compass with a cracked bezel',
  'a green fountain pen that leaked whenever the weather changed',
  'a tin box of mismatched buttons and foreign coins',
  'a folded county road map torn along the eastern crease',
  'a chipped blue teacup kept on the highest pantry shelf',
  'a dull jackknife with a bone handle',
  'a leather bound almanac full of pencil margins',
  'a wooden ruler worn smooth at the fourth inch mark',
  'an old silver wristwatch that gained two minutes each week',
  'a bundle of postcards tied with butcher twine',
] as const;

export const HOBBIES = [
  'repairing old wooden chairs bought cheap at church rummage sales',
  'sketching birds in pencil from the back step with a pair of scratched binoculars',
  'keeping a neat ledger of rainfall and first frost dates across the seasons',
  'baking dense rye loaves on sunday mornings while the house was still asleep',
  'restoring water damaged second hand books with linen tape and wheat paste',
  'tending heirloom tomatoes and crooked rows of beans behind the garage',
  'solving chess endings from torn magazine clippings at the dining table',
  'walking long unpaved back roads at dawn to map abandoned stone walls',
] as const;

export const REGRETS = [
  'failing to return a borrowed letter before an old argument hardened into ten years of silence',
  'leaving a sick room twenty minutes early out of impatience and never hearing the last sentence spoken there',
  'speaking too sharply at a dinner table over a trivial sum of money that meant nothing a month later',
  'turning down a winter journey north because the work week seemed too urgent to abandon',
  'never admitting aloud how much quiet gratitude sat behind years of stiff politeness',
] as const;

export const QUIET_JOYS = [
  'waking before dawn on a saturday with nowhere required to be until noon',
  'hearing rain strike the bedroom roof while the wool blanket stayed warm to the chin',
  'catching the exact scent of cedar and damp earth after a long dry month',
  'laughing so hard in a parked car that the windshield fogged completely over',
  'finding a forgotten twenty dollar bill folded inside a winter coat pocket',
  'watching light move inch by inch across the floorboards while the kettle began to sing',
] as const;

export const BOOKS_READ = [
  'a worn volume of northern sea voyages with salt stained margins',
  'an old translation of ancient fables bought from a cardboard box outside a thrift shop',
  'a thick biography of a forgotten canal builder',
  'a thin collection of winter poems kept beside the bedside lamp',
  'a field guide to moths and beetles with faded watercolor plates',
  'a library novel whose final two pages had been torn out by an earlier borrower',
] as const;

export const QUIRKS = [
  'counting stairs quietly under the breath whenever climbing to an unfamiliar landing',
  'always checking the stove knobs twice before locking the front deadbolt',
  'folding grocery receipts into tiny neat squares before dropping them into a coat pocket',
  'keeping the salt cellar strictly to the left of the pepper mill without knowing why',
  'listening closely to the cadence of strangers voices in waiting rooms',
] as const;

export const NUMBER_WORDS: Record<number, string> = {
  0: 'zero', 1: 'one', 2: 'two', 3: 'three', 4: 'four', 5: 'five', 6: 'six',
  7: 'seven', 8: 'eight', 9: 'nine', 10: 'ten', 11: 'eleven', 12: 'twelve',
  13: 'thirteen', 14: 'fourteen', 15: 'fifteen', 16: 'sixteen', 17: 'seventeen',
  18: 'eighteen', 19: 'nineteen', 20: 'twenty', 21: 'twenty one', 22: 'twenty two',
  23: 'twenty three', 24: 'twenty four', 25: 'twenty five', 26: 'twenty six',
  27: 'twenty seven', 28: 'twenty eight', 29: 'twenty nine', 30: 'thirty',
  31: 'thirty one', 32: 'thirty two', 33: 'thirty three', 34: 'thirty four',
  35: 'thirty five', 36: 'thirty six', 37: 'thirty seven', 38: 'thirty eight',
  39: 'thirty nine', 40: 'forty', 41: 'forty one', 42: 'forty two', 43: 'forty three',
  44: 'forty four', 45: 'forty five', 46: 'forty six', 47: 'forty seven',
  48: 'forty eight', 49: 'forty nine', 50: 'fifty', 51: 'fifty one', 52: 'fifty two',
  53: 'fifty three', 54: 'fifty four', 55: 'fifty five', 56: 'fifty six',
  57: 'fifty seven', 58: 'fifty eight', 59: 'fifty nine', 60: 'sixty',
  61: 'sixty one', 62: 'sixty two', 63: 'sixty three', 64: 'sixty four',
  65: 'sixty five', 66: 'sixty six', 67: 'sixty seven', 68: 'sixty eight',
  69: 'sixty nine', 70: 'seventy', 71: 'seventy one', 72: 'seventy two',
  73: 'seventy three', 74: 'seventy four', 75: 'seventy five', 76: 'seventy six',
  77: 'seventy seven', 78: 'seventy eight', 79: 'seventy nine', 80: 'eighty',
  81: 'eighty one', 82: 'eighty two', 83: 'eighty three', 84: 'eighty four',
  85: 'eighty five', 86: 'eighty six', 87: 'eighty seven', 88: 'eighty eight',
};

export function yearToWords(year: number): string {
  const century = Math.floor(year / 100);
  const rem = year % 100;
  const cWord = century === 19 ? 'nineteen' : 'twenty';
  if (rem === 0) return `${cWord} hundred`;
  if (rem < 10) return `${cWord} oh ${NUMBER_WORDS[rem]}`;
  return `${cWord} ${NUMBER_WORDS[rem] ?? String(rem)}`;
}
