use std::collections::HashSet;
use std::sync::OnceLock;

const RAW_WORDS: &str = "\
the and for are but not you all can her was one our out day get has him his how man new now old see two way who boy did its let put say she too use \
dad mom sun sky sea air bed box car cat dog ear eye far fly god hat hot ice joy key law leg lie lot low map men met mud net oak odd oil own pay pen \
pet pie pig pit pot ran rat raw red rid rod row rub rug run sad sat saw say set she shy sin sit six sky son sow spa spy sum tab tag tan tap tar \
tax tea ten tie tin tip toe ton too top tow toy try tub tug urn use van vat vet vex vow wad wag war wax web wed wet why wig win \
wit woe wok won woo wow yak yam yap yaw yea yes yet yew yin yon yow zap zen zip zoo \
able ache acid acre aged aide also amid area army arts atom aunt auto away baby back bail bait bake bald bale ball balm band bane bang bank bare bark \
barn base bash bath bead beak beam bean bear beat beck beds beef been beer bees beet bell belt bend bent berg best beta bias bike bile bill bind bird \
bite blew blob bloc blot blow blue blur boar boat body boil bold bole bolt bomb bond bone bony book boom boon boot bore born boss both bout bowl bran \
bred brew brim brow buck buds buff bulb bulk bull bump burn burr bury bush busy buzz byte cafe cage cake calf call calm came camp cane cape card care \
carp cart case cash cask cast cave ceil cell cent chap char chat chef chew chin chip chop chow cite city clad clam clan clap claw clay clef clip \
clod clog club clue coal coat coax cock code coil coin coke cold cole colt coma comb come cone cook cool cope copy cord core cork corn cost cosy coup \
cove cowl crab crag cram crew crib crop crow crux cube cuff cult curb curd cure curl cusp cute dame damp dang dare dark darn dart dash data \
date dawn days dead deaf deal dean dear debt deck deed deem deep deer deft defy dell demo dent deny desk dial dice died diet dime dine ding dint \
dire dirt disc dish disk dive dock does dogs dole doll dome done doom door dope dose dote doth dove down doze drab drag dram draw drew drip drop \
drug drum dual duck duct dude duel duet duke dull duly dumb dump dune dung dusk dust duty each earl earn ease east easy eats echo eddy edge edgy \
edit eels eggs else emit ends envy epic etch even ever evil exam exit expo eyed eyes face fact fade fail fain fair fake fall \
fame fang fare farm fast fate fawn faze fear feat feed feel feet fell felt fend fern fest fete feud fiat fief fife figs file fill film find fine \
fink fire firm fish fist five fizz flag flak flam flap flat flaw flax flay flea fled flee flew flex flip flit floe flog flop flow flue flux foal \
foam foes fogs foil fold folk fond font food fool foot ford fore fork form fort foul four fowl fray free fret frog from fuel full fume fund funk \
furl fury fuse fuss fuzz gaff gage gain gait gala gale gall game gang gape garb gash gasp gate gave gawk gaze gear geld gene gent germ gets \
gibe gift gild gill gilt gird girl girt gist give glad glee glen glib glob glow glue glum glut goad goal goat gods goes gold golf gone \
gong good goof goon gore gory gosh gout gown grab grad gram gray grew grey grid grim grin grip grit grog grow grub gulf gull gulp gums gunk guns guru \
gush gust guts guys hack haft hail hair hale half hall halo halt hams hand hang hank hard hare hark harm harp hart hash hasp hast hate \
hath haul have hawk haze hazy head heal heap hear heat heck heed heel heft heir held hell helm help hemp hens herb herd here hero hers hewn hick hide \
high hike hill hilt hind hint hire hiss hive hoar hoax hobo hock hogs hold hole holy home hone honk hood hoof hook hoop hoot hope hops horn \
hose host hour hove howl hubs huck hued hues huff huge hull hump hums hung hunk hunt hurl hurt hush husk hymn hype iced ices \
icon idea idle idly idol ills imps inch info inks inky inns into ions iota iris iron isle itch item jabs jack jade jail jamb jams \
jars jaws jays jazz jean jeep jeer jell jerk jest jets jibe jigs jilt jinx jive jobs jock jogs john join joke jolt josh jots jowl \
joys judo jugs jump june junk jury just jute kale keel keen keep kegs kelp kept kern keys khan kick kids kill kiln kilo \
kilt kind king kink kins kirk kiss kite kits kiwi knee knew knit knob knot know lace lack lacy lade lads lady lags laid lain lair lake lama lamb lame lamp land lane lank laps lard lark lash lass last late lath lava lave \
lawn laws lays laze lazy lead leaf leak lean leap leek leer lees left legs lend lens lent less lest levy lewd liar lice lick lids lied \
lien lies lieu life lift like lilt lily limb lime limp line ling link lint lion lips lisp list lite live \
load loaf loam loan lobe loch lock loco lode loft logo logs loin loll lone long look loom loon loop loot lope lord lore lorn \
lose loss lost loth lots loud lour lout love lows lube luck luff luge lugs lull lump lune lung lure lurk lush lust lute \
lynx lyre mace mack made mage magi mags maid mail maim main make male mall malt mama mane mans many maps mare mark marl \
mars mart mash mask mass mast mate math mats maul maws mayo maze mazy mead meal mean meat meek meet mega meld mell \
melt memo mend menu meow mere mesa mesh mess meta mete mewl mice midi mien mike mild mile milk mill \
milt mime mind mine mini mink mint minx mire mirk miry miss mist mite mitt moan moat mobs mock \
mode mods moil mold mole moll molt monk mono mood mool moon moor moot mope more morn mors mort moss most mote moth move mown mows much muck muds muff mugs mule mull mumm mums murk muse mush musk muss must mute mutt myth \
nabs nada naff nags naif nail name nana nape naps narc nard nary nave navy neap near neat neck need neon nerd ness nest \
nets news newt next nibs nice nick nigh nill nine nips node nods noel noir none nook noon nope norm nose nosh nosy nota note noun nous nova nude \
nuke null numb nuns nuts oaks oars oath oats obey obit oboe odds odor offs ogle ogre ohia ohms oils oily oink okay okra olds olio omen omit once oner \
ones only onto onus onyx ooze oozy opal open opts opus oral orbs orca ores orgy oust outs ouzo oval oven over ovum owed owes owls owns oxen \
pace pack pact pads page paid pail pain pair pale pall palm palp pals pane pang pans pant papa \
paps pard pare park parr pars part pass past pate path pats pave pawl pawn paws pays peak peal pean pear peas peat peck \
peek peel peen peep peer pees pegs pelf pelt pend pens pent peon perk perm \
pert peso pest pets pews phat phew pica pick pics pied pier pies pigs pika pike \
pile pill pimp pine ping pink pins pint piny pion pipe pips pita pith pits pity pixy plan plat \
play plea pleb pled plod plop plot plow ploy plug plum plus pock pods poem poet poke poky pole poll polo poly pome \
pomp pond pone pong pony poof pooh pool poor pope pops pore pork porn port pose posh post posy pots pour pout pram pray prep prey prig prim prod prof prom prop pros prow pubs puce \
puck puds puff pugs puke pull pulp puma pump punk puns punt puny pupa pups pure purl \
purr purs push puss puts putt pyre pyro quad quag quay quid quin quip quit quiz race rack \
racy raff raft raga rage rags raid rail rain raja rake rale ramp rams rand rang rank rant rape raps rapt \
rare rash rasp rate rath rats rave raws rays raze razz read real ream reap rear reck redo reds reed reef reek reel \
refs rein rely rend rent repo reps rest rete rhea ribs rice rich rick ride rids \
rife riff rift rigs rile rill rime rims rimy rind ring rink riot ripe rips rise risk rite ritz road roam roan roar robe robs rock rode rods \
roes roil role roll romp roms rood roof rook room root rope ropy rose rosy rota rote rots roue rove rows rube rubs ruby ruck \
rude rued rues ruff rugs ruin rule ruly rump rums rune rung runs runt ruse rush rusk rust ruth ruts ryes sack sacs safe saga sage sago sags said sail sain sake saki sale salt same samp sand sane sang sank sans saps sari \
sark sash sass sate saul save sawn saws says scab scag scam scan scar scat scot scow scry scud scum seal seam sear seas seat \
secs sect seed seek seem seen seep seer sees self sell semi send sent sept sera sere serf sets \
sewn sews sext shad shag shah sham shat shaw shay shed shim shin ship shod shoe shoo shop shot show \
shun shut sibs sice sick side sift sigh sign silk sill silo silt sine sing sink sins \
sips sire sirs site sits size skat skew skid skim skin skip skis skit slab slag slam slap slat slaw slay \
sled slew slid slim slip slit slob sloe slog slop slot slow slub slue slug slum slur smit smog smug smut snag snap \
snip snit snob snog snot snow snub snug soak soap soar sobs sock soda sods sofa soft soil sola sold sole soli solo soma \
some song sons soon soot soph sora sorb sord sore sorn sort soul soup sour sous sown sows soya spam \
span spar spas spat spay spec sped spew spic spin spit spiv spot spry spud spun spur stab stag star stat stay stem step stew \
stir stop stow stub stud stum stun stye subs such suck suds sued sues suet suit sump sums sung sunk \
suns sure surf suss swab swag swam swan swap swat sway swig swim swop swot swum sync syne \
tabs tabu tack taco tact tads tags tail take talc tale tali talk tall tame tamp tams tang tank tans tape \
taps tare tarn taro tarp tars tart task tass tats taut taxi teak teal team tear teas teat tech teed teel teem \
teen tees tell temp tend tens tent term tern test text than that thaw thee them then thew they \
thin this thou thro thru thud thug thus tick tide tidy tied tier ties tiff tike tile till tilt time tine ting \
tins tint tiny tipi tips tire tiro tits toby tods toed toes toff tofu toga togs toil toke told toll tomb \
tome toms tone tong tons tony took tool toom toon toot tope topi topo tops torc tore tori torn tors tort tory tosh toss tost tote \
tots tour tout town tows toys trad tram trap tray tree tref trek tres trey trig trim trio trip trod trop trot trow troy true \
trug tsar tuba tube tubs tuck tufa tuff tuft tugs tule tump tuna tune tung turf turk turn tush tusk tuts tutu twas twee twig twin twit twos tyke tyne type typo tyre tyro \
udon ughs ulna umbo undo unit unto upon urea urge uric urns ursa used user uses \
vacs vail vain vair vale vamp vane vang vans vary vase vast vats veal veep \
veer vees veil vein vela veld vena vend vent vera verb vert very vest veto vets vext vial vias vice vide vied vies view vile vill \
vina vine vino viny viol visa vise vita viva vive void vole volt vote vows wade wadi wads waft wage wags waif wail wain wait wake wale walk wall wame wand wane wank want ward ware warm warn warp wars wart \
wary wash wasp wast watt wave wavy ways weak weal wean wear webs weds weed week ween weep weer weft \
weir weld well welt wend wens went wept were wert west wets wham whap what whee when whet whew whey whig whim whin whip whir whit whiz whoa \
whom whys wick wide wife wigs wild wile will wilt wily wimp wind wine wing wink wino wins winy wipe wire wiry wise wish wisp wist \
with wits wive woad woes woke woks wold wolf womb wont wood woof wool woos word wore work worm worn wort wove wows wrap wren writ \
yack yaks yams yang yank yaps yard yare yarn yawl yawn yawp yaws yeah yean year yeas yell yelp yens yerk yest yeti yews yids yoga yogi yoke yoks yolk yond yore your yous yowl yuan yuck yule yups yurt \
zany zaps zeal zebu zero zest zeta zigs zinc zine zing zips ziti zone zonk zoom zoon zoos \
about above abuse actor acute admit adopt adult after again agent agree ahead alarm album alert alike alive allow alone along alter among anger angle \
angry apart apple apply arena argue arise array aside asset audio audit avoid award aware badly baker bases basic basis beach began begin begun being \
below bench birth black blame blind block blood board boost booth bound brain brand bread break breed brief bring broad broke brown build built \
buyer cable carry catch cause chain chair chart chase cheap check chest chief child chose civil claim class clean clear click clock close \
coach coast could count court cover craft crash cream crime cross crowd crown curve cycle daily dance dated dealt death debut delay depth doing doubt \
dozen draft drama drawn dream dress drill drink drive drove dying eager early earth eight elite empty enemy enjoy enter entry equal error event every \
exact exist extra faith false fault fiber field fifth fifty fight final first fixed flash fleet floor fluid focus force forth forty forum found frame \
frank fraud fresh front fruit fully funny giant given glass globe going grace grade grand grant grass great green gross group grown guard guess guest \
guide happy heart heavy hence horse hotel house human ideal image index inner input issue joint judge known label large \
laser later laugh layer learn lease least leave legal level light limit links lives local logic loose lower lucky lunch lying magic major maker \
march match maybe mayor meant media metal might minor minus mixed model money month moral motor mount mouse mouth movie music needs never \
newly night noise north noted novel nurse occur ocean offer often order other ought paint panel paper party peace phase phone photo piece pilot \
pitch place plain plane plant plate point pound power press price pride prime print prior prize proof proud prove queen quick quiet quite radio raise \
range rapid ratio reach react ready refer right rival river robin rough round route royal rural scale scene scope score sense serve seven \
shall shape share sharp sheet shelf shell shift shirt shock shoot short shown sight since sixth sixty sized skill sleep slide small smart smile smith \
smoke solid solve sorry sound south space spare speak speed spend spent split spoke sport staff stage stake stand start state steam steel stick still \
stock stone stood store storm story strip stuck study stuff style sugar suite super sweet table taken taste taxes teach teeth thank theft \
their theme there these thick thing think third those three threw throw tight times tired title today topic total touch tough tower track trade train \
treat trend trial tried tries truck truly trust truth twice under undue union unity until upper upset urban usage usual valid value video virus visit \
vital voice waste watch water wheel where which while white whole whose woman women world worry worse worst worth would wound write wrong wrote \
yield young youth \
library heaven hell eternity silence corridor gallery balcony chasm shadow whisper breath memory chapter sorrow window winter autumn summer spring \
morning evening midnight lantern candle velvet leather paper parchment alphabet letter sentence story volume shelf floor stairs railing";

fn word_set() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| {
        RAW_WORDS
            .split_whitespace()
            .filter(|w| w.len() >= 3)
            .collect()
    })
}

/// Finds unique real English words (length >= 3) delimited by space/comma/period on a page.
pub fn scan_accidental_words(page: &str) -> Vec<String> {
    let set = word_set();
    let bytes = page.as_bytes();
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut token_start: Option<usize> = None;

    for i in 0..=bytes.len() {
        let is_letter = i < bytes.len() && bytes[i].is_ascii_lowercase();
        if is_letter {
            if token_start.is_none() {
                token_start = Some(i);
            }
        } else if let Some(start) = token_start.take() {
            let len = i - start;
            if (3..=12).contains(&len) {
                let word = &page[start..i];
                if set.contains(word) && seen.insert(word) {
                    found.push(word.to_string());
                }
            }
        }
    }

    found.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    found
}
