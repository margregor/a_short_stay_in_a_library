/**
 * Scans a 3,200-character Library page for accidental real English words (length >= 3)
 * delimited by spaces/commas/periods — capturing the eerie thrill of meaning crystallizing
 * out of uniform random noise.
 */

const RAW_WORDS = `
the and for are but not you all can her was one our out day get has him his how man new now old see two way who boy did its let put say she too use
dad mom sun sky sea air bed box car cat dog ear eye far fly god hat hot ice joy key law leg lie lot low map men met mud net oak odd oil own pay pen
pet pie pig pit pot ran rat raw red rid rod row rub rug run sad sat saw say set she shy sin sit six sky son sow spa spy sum sun tab tag tan tap tar
tax tea ten the tie tin tip toe ton too top tow toy try tub tug two urn use van vat vet vex vow wad wag war was wax way web wed wet who why wig win
wit woe wok won woo wow yak yam yap yaw yea yes yet yew yin yon you yow zap zen zip zoo
able ache acid acre aged aide also amid area army arts atom aunt auto away baby back bail bait bake bald bale ball balm band bane bang bank bare bark
barn base bash bath bead beak beam bean bear beat beck beds beef been beer bees beet bell belt bend bent berg best beta bias bike bile bill bind bird
bite blew blob bloc blot blow blue blur boar boat body boil bold bole bolt bomb bond bone bony book boom boon boot bore born boss both bout bowl bran
bred brew brim brow buck buds buff bulb bulk bull bump burn burr bury bush busy buzz byte cafe cage cake calf call calm came camp cane cape card care
carp cart case cash cask cast cave ceil cell cent chad chap char chat chef chew chin chip chop chow cite city clad clam clan clap claw clay clef clip
clod clog club clue coal coat coax cock code coil coin coke cold cole colt coma comb come cone cook cool cope copy cord core cork corn cost cosy coup
cove cowl crab crag cram crew crib crop crow crux cube cuff cult curb curd cure curl cusp cute cyst dada dame damp dang dare dark darn dart dash data
date dawn days dead deaf deal dean dear debt deck deed deem deep deer deft defy deli dell demo dent deny desk dial dice died diet dime dine ding dint
dire dirt disc dish disk dive dock does doge dogs dole doll dome done doom door dope dose dote doth dove down doze drab drag dram draw drew drip drop
drug drum dual duck duct dude duel duet duke dull duly dumb dump dune dung dusk dust duty dyad each earl earn ease east easy eats echo eddy edge edgy
edit eels eggs egis else emir emit ends envy epic ergo erne etch even ever evil exam exec exit expo eyed eyes face fact fade fail fain fair fake fall
fame fang fare farm fast fate fawn faze fear feat feed feel feet fell felt fend fern fest fete feud fiat fibs fief fife figs file fill film find fine
fink fire firm fish fist five fizz flab flag flak flam flap flat flaw flax flay flea fled flee flew flex flip flit floe flog flop flow flue flux foal
foam foci foes fogs foil fold folk fond font food fool foot ford fore fork form fort foul four fowl fray free fret frog from fuel full fume fund funk
furl fury fuse fuss fuzz gaff gage gain gait gala gale gall game gang gape garb gash gasp gate gave gawk gaze gear geek geld gelt gene gent germ gets
ghee gibe gift gild gill gilt gird girl girt gist give glad glee glen glib glob glom glop glow glue glum glut goad goal goat gods goes gold golf gone
gong good goof goon gore gory gosh gout gown grab grad gram gray grew grey grid grim grin grip grit grog grow grub gulf gull gulp gums gunk guns guru
gush gust guts guys gyre gyro hack haft hail hair hake hale half hall halo halt hams hand hang hank hard hare hark harm harp hart hash hasp hast hate
hath haul have hawk haze hazy head heal heap hear heat heck heed heel heft heir held hell helm help hemp hens herb herd here hero hers hewn hick hide
high hike hill hilt hind hint hire hiss hive hoar hoax hobo hock hoed hoes hogs hold hole holy home hone honk hood hoof hook hoop hoot hope hops horn
hose host hour hove howl hubs huck hued hues huff huge hula hulk hull hump hums hung hunk hunt hurl hurt hush husk hymn hype hypo ibex ibis iced ices
icky icon idea idem idle idly idol ills imam imps inch info inks inky inns into ions iota iris iron isle itch item iwis jabs jack jade jail jamb jams
jape jars jaws jays jazz jean jeep jeer jell jerk jest jets jibe jibs jiff jigs jilt jinx jive jobs jock joey jogs john join joke jolt josh jots jowl
joys judo jugs jump june junk jury just jute jutes kale keel keen keep kegs kelp kelt kemp keno kept kerb kerf kern keys khan kick kids kill kiln kilo
kilt kind kine king kink kino kins kips kirk kiss kist kite kith kits kiwi knee knew knit knob knop knot know koan kohl kola kook kope kops koto kudo
kudu lace lack lacy lade lads lady lags laid lain lair lake lama lamb lame lamp land lane lank laps lard lark lash lass last late lath lauds lava lave
lawn laws lays laze lazy lead leaf leak lean leap leas lech leek leer lees left legs leis lend lens lent less lest levy lewd liar lice lick lids lied
lien lier lies lieu life lift like lilt lily limb lime limn limo limp limy line ling link lino lins lint liny lion lips lira lire lisp list lite live
load loaf loam loan lobe lobs loch lock loco lode loft loge logo logs logy loin loll lone long look loom loon loop loos loot lope lops lord lore lorn
lose loss lost loth lots loud loup lour lout love lows luau lube luck lues luff luge lugs lull lulu lump lune lung lunk lunt lure lurk lush lust lute
luxe lynx lyre mace mach mack made mads mage magi mags maid mail maim main make male mall malm malt mama mane mans many maps mara marc mare mark marl
mars mart mash mask mass mast mate math mats maul maut mawn maws maxi maya mayo mays maze mazy mead meal mean meat meed meek meet mega megg meld mell
melt memo mend meno menu meow merc mere merk mesa mesh mess meta mete mewl mews mica mice mick midi mids mien miff migg migs mike mild mile milk mill
milo milt mime mina mind mine ming mini mink mino mint minx mire miri mirk mirs miry mise miso miss mist mite mitt mity mixt moan moas moat mobs mock
mode modi mods moil mojo moke mola mold mole moll mols molt moly mome momi moms monk mono mons mony mood mool moon moor moos moot mope mops mopy mora
more morn mors mort mosh mosk moss most mote moth mots mott moue move mown mows moxa mozo much muck muds muff mugg mugs mule mull mumm mump mums mumu
mung muni muns muons mura mure murk murr muse mush musk muss must mute muts mutt mycs myna myth naan nabe nabs nada naff nags naif nail nala name
nana nans naoi naos napa nape naps narc nard nark nary nave navy nays neap near neat nebs neck need neem neep negs neif nema nene neon nerd ness nest
nets nett neuk neum neve nevi news newt next nibs nice nick nide nidi nigh nill nils nims nine nipa nips nisi nite nits nixy nobs nock node nodi nods
noel noes nogg nogs noil noir nolo noma nome noms nona none nong nook noon nope nori norm nose nosh nosy nota note noun nous nova nows nowt nubs nude
nuke null numb nuns nurd nurl nuts oafs oaks oaky oars oast oath oats obas obes obey obia obis obit oboe obol ocas odah odas odds odea odes odic odor
odyl ofay offs ogam ogee ogle ogre ohed ohia ohms oils oily oink okas okay okeh okes okra olds oldy olea oleo oles olio olla omen omer omit once oner
ones only onos onto onus onyx oohs ooms oons oont oops oose oosy oots ooze oozy opah opal oped open opes opts opus orad oral orbs orby orca orcs ordo
ores orfe orgy orle orra orts oryx orzo osar oses ossa otic otto ouds ouph ours oust outs ouzo oval oven over ovum owed owes owls owns owse oxes oxid
oxim oyer oyes oyez paca pace pack pacs pact pacy padi pads page paid paik pail pain pair pale pall palm palp pals paly pams pane pang pans pant papa
paps para pard pare park parr pars part pase pash pass past pate path pats paty pave pawl pawn paws pays peag peak peal pean pear peas peat pech peck
pecs peds peed peek peel peen peep peer pees pegs pehs pein peke pele pelf pelt pend pene peni penk pens pent peon pepe pepo peps pere peri perk perm
perp pert perv peso pest pets pews pfft pfui phat phew phis phiz phoh phon phot phut pial pian pias pica pice pick pics pied pier pies pigs pika pike
piki pila pile pili pill pily pima pimp pina pine ping pink pins pint piny pion pipe pips pipy pirn pish piso piss pita pith pits pity pixy plan plat
play plea pleb pled plew plex plie plod plop plot plow ploy plug plum plus pock poco pods poem poet pogy pois poke poky pole poll polo pols poly pome
pomo pomp poms pond pone pong pons pony pood poof pooh pook pool poon poop poor poos poot pope pops pore pork porn port pose posh post posy pots pouf
pour pout pows poxy pram prao prat prau pray pree prep prex prey prez prig prim proa prod prof prog prom prop pros prow prys psis psst ptui pubs puce
puck puds puff pugh pugs puja puke pula pule puli pulk pull pulp puls pulu puly puma pump puna pung punk puns punt puny pupa pups pupu pure puri purl
purr purs push puss puts putt putz pyas pyes pyic pyin pyre pyro qadi qaid qats qoph quad quag quai quay quey quid quin quip quit quiz quod race rack
racy rads raff raft raga rage ragg ragi rags raia raid rail rain rais raja rake raki raku rale rami ramp rams rand rang rani rank rant rape raps rapt
rare rase rash rasp rate rath rato rats rave raws raya rays raze razz read real ream reap rear rebs reck recs redd rede redo reds reed reef reek reel
rees refs reft regs reif rein reis rely rems rend rent repo repp reps resh rest rete rets revS rhea rhos rhus rial rias ribs rice rich rick ride rids
rife riff rifs rift rigs rile rill rime rims rimy rind ring rink rins riot ripe rips rise risk rite ritz road roam roan roar robe robs rock rode rods
roes roil role rolf roll roma romp roms rood roof rook room root rope ropy rose rosy rota rote roti rotl roto rots roue rove rows rube rubs ruby ruck
rudd rude rued ruer rues ruff ruga rugs ruin rule ruly rump rums rune rung runs runt ruse rush rusk rust ruth ruts ryas ryes ryke rynd ryot sabe sabs
sack sacs sade sadi safe saga sage sago sags sagy said sail sain sake saki sale sall salp sals salt same samp sand sane sang sank sans saps sard sari
sark sash sass sate sati saul save sawn saws says scab scad scag scam scan scar scat scop scot scow scry scud scum scup scut seal seam sear seas seat
secs sect seed seek seel seem seen seep seer sees sego segs seif seis self sell sels seme semi send sene sent sept sera sere serf sers seta sets sett
sewn sews sext sexy shad shag shah sham shat shaw shay shea shed shes shew shim shin ship shit shiv shmo shod shoe shog shoo shop shot show shri shul
shun shut shwa sial sibb sibs sice sick sics side sidh sift sigh sign sika sike sild silk sill silo silt sima simp sims sine sing sinh sink sins sipe
sips sire siri sirs site sith sits size sizy skag skas skat skee skeg skep skew skid skim skin skip skis skit skua slab slag slam slap slat slaw slay
sled slew slid slim slip slit slob sloe slog slop slot slow slub slue slug slum slur slut smew smit smog smug smut snab snag snap snaw sneb sned snib
snip snit snob snog snot snow snub snug snyd snye soak soap soar sobs soca sock soda sods sofa soft soil soja soke sola sold sole soli solo sols soma
some soms sone song sons sook soon soot soph sops sora sorb sord sore sori sorn sort soth sots souk soul soup sour sous sown sows soya soys spae spam
span spar spas spat spay spaz spec sped spew spic spik spin spit spiv spot spry spud spue spun spur sris stab stag star stat staw stay stem step stew
stey stir stoa stob stop stot stow stub stud stum stun stye suba subs such suck sudd suds sued suer sues suet sugh suit sulo suls sump sums sung sunk
sunn suns supe sups suqs sura surd sure surf suss swab swag swam swan swap swat sway swig swim swob swop swot swum sybo syce syke syli sync syne syph
tabs tabu tace tach tack taco tact tads tael tags tahr tail tain taka take tala talc tale tali talk tall tame tamp tams tang tank tans taos tapa tape
taps tare tarn taro tarp tars tart task tass tate tats taus taut tavs taws taxa taxi teak teal team tear teas teat tech teds tedy teed teek teel teem
teen tees teff tegg tegs tela tele tell tels temp tend tens tent tepa term tern test teth tets tews text thae than that thaw thee them then thew they
thig thin thio thir this thou thro thru thud thug thus tick tics tide tidy tied tier ties tiff tige tigs tike tiki tile till tils tilt time tine ting
tins tint tiny tipi tips tire tirl tiro titi tits toby tods tody toea toed toes toff toft tofu toga togs toil toit toke tola told tole toll tolt tolu tomb
tome toms tone tong tons tony took tool toom toon toot tope toph topi topo tops tora torc tore tori torn toro torr tors tort tory tosh toss tost tote
tots toup tour tout town tows towy toyo toys trad tram trap tray tree tref trek tres tret trey trig trim trio trip trod trog trop trot trow troy true
trug tsar tsks tuba tube tubs tuck tufa tuff tuft tugs tuis tule tump tuna tune tung tuns tuft tufa tugs tuis tule tump tuna tune tung tuns tups turd
turf turk turn tush tusk tuts tutu twae twas twat twee twig twin twit twos tyee tyer tyes tyin tyke tyne type typo typp typy tyre tyro tyte udon udos
ughs ukes ulan ulna ulus ulva umbo umps unai unau unbe unci unco unde undo undy unit unto upas upby updo upon urbs urds urea urge uric urns urps ursa
urus used user uses utas utes uvea vacs vagi vail vain vair vale vamp vane vang vans vara vars vary vasa vase vast vats vatu vaus vavs vaws veal veep
veer vees veil vein vela veld vena vend vent vera verb vert very vest veto vets vext vial vias vice vide vids vied vier vies view viga vigs vile vill
vims vina vine vino viny viol virl visa vise vita viva vive voes void vole volt vote vows vrow vugg vugh vugs vuln wabs wack wade wadi wads wady waes
waff waft wage wags waif wail wain wair wait wake wale walk wall waly wame wand wane wank wans want wany waps ward ware wark warm warn warp wars wart
wary wash wasp wast wats watt wauk waul waur wave wavy wawl waws waxy ways weak weal wean wear webs weds weed week weel ween weep weer wees weet weft
weir weka weld well welt wend wens went wept were wert west wets wham whap what whee when whet whew whey whid whig whim whin whip whir whit whiz whoa
whom whop whup whys wich wick wide wife wigs wild wile will wilt wily wimp wind wine wing wink wino wins winy wipe wire wiry wise wish wisp wiss wist
wite with wits wive woad woes wogs woke woks wold wolf womb wonk wons wont wood woof wool woon woos woot wops word wore work worm worn wort wost wots
wove wows wrap wren writ wuss wych wyes wyle wynd wynn wyns wyte xyst yack yaff yagi yags yahs yaks yald yams yang yank yaps yard yare yarn yaud yaup
yawl yawn yawp yaws yays yeah yean year yeas yech yegg yeld yelk yell yelp yens yeps yerk yesk yest yeti yett yeuk yews yids yill yins yipe yips yird
yirk yirr yite ylem yobs yock yode yodh yods yoga yogh yogi yoke yoks yolk yond yoni yore your yous yowe yowl yows yuan yuca yuch yuck yuga yuks yule
yups yurt yutz ywis zags zany zaps zarf zeal zebu zeds zees zein zeks zeps zerk zero zest zeta zigs zill zinc zine zing zins zips ziti zits zoae zoas
zoea zoic zona zone zonk zoom zoon zoos zori zouk zyme
about above abuse actor acute admit adopt adult after again agent agree ahead alarm album alert alike alive allow alone along alter among anger angle
angry apart apple apply arena argue arise array aside asset audio audit avoid award aware badly baker bases basic basis beach began begin begun being
below bench billy birth black blame blind block blood board boost booth bound brain brand bread break breed brief bring broad broke brown build built
buyer cable calif carry catch cause chain chair chart chase cheap check chest chief child china chose civil claim class clean clear click clock close
coach coast could count court cover craft crash cream crime cross crowd crown curve cycle daily dance dated dealt death debut delay depth doing doubt
dozen draft drama drawn dream dress drill drink drive drove dying eager early earth eight elite empty enemy enjoy enter entry equal error event every
exact exist extra faith false fault fiber field fifth fifty fight final first fixed flash fleet floor fluid focus force forth forty forum found frame
frank fraud fresh front fruit fully funny giant given glass globe going grace grade grand grant grass great green gross group grown guard guess guest
guide happy harry heart heavy hence henry horse hotel house human ideal image index inner input issue japan jimmy joint jones judge known label large
laser later laugh layer learn lease least leave legal level lewis light limit links lives local logic loose lower lucky lunch lying magic major maker
march maria match maybe mayor meant media metal might minor minus mixed model money month moral motor mount mouse mouth movie music needs never
newly night noise north noted novel nurse occur ocean offer often order other ought paint panel paper party peace peter phase phone photo piece pilot
pitch place plain plane plant plate point pound power press price pride prime print prior prize proof proud prove queen quick quiet quite radio raise
range rapid ratio reach react ready refer right rival river robin roger roman rough round route royal rural scale scene scope score sense serve seven
shall shape share sharp sheet shelf shell shift shirt shock shoot short shown sight since sixth sixty sized skill sleep slide small smart smile smith
smoke solid solve sorry sound south space spare speak speed spend spent split spoke sport staff stage stake stand start state steam steel stick still
stock stone stood store storm story strip stuck study stuff style sugar suite super sweet table taken taste taxes teach teeth terry texas thank theft
their theme there these thick thing think third those three threw throw tight times tired title today topic total touch tough tower track trade train
treat trend trial tried tries truck truly trust truth twice under undue union unity until upper upset urban usage usual valid value video virus visit
vital voice waste watch water wheel where which while white whole whose woman women world worry worse worst worth would wound write wrong wrote
yield young youth
library heaven hell eternity silence corridor gallery balcony chasm shadow whisper breath memory chapter sorrow window winter autumn summer spring
morning evening midnight lantern candle velvet leather paper parchment alphabet letter sentence story volume shelf floor stairs bridge railing demon
`;

const WORD_SET = new Set<string>(
  RAW_WORDS.trim()
    .split(/\s+/)
    .map((w) => w.toLowerCase())
    .filter((w) => w.length >= 3)
);

export interface AccidentalWordMatch {
  start: number; // inclusive index in 3,200-char page
  end: number; // exclusive
  word: string;
}

/**
 * Finds space/punctuation-bounded real English words in a 3,200-character page.
 */
export function scanAccidentalWords(page: string): AccidentalWordMatch[] {
  const matches: AccidentalWordMatch[] = [];
  let tokenStart = -1;

  for (let i = 0; i <= page.length; i++) {
    const ch = i < page.length ? page[i] : ' ';
    const isLetter = ch >= 'a' && ch <= 'z';

    if (isLetter) {
      if (tokenStart === -1) tokenStart = i;
    } else if (tokenStart !== -1) {
      const len = i - tokenStart;
      if (len >= 3 && len <= 12) {
        const word = page.slice(tokenStart, i);
        if (WORD_SET.has(word)) {
          matches.push({ start: tokenStart, end: i, word });
        }
      }
      tokenStart = -1;
    }
  }

  return matches;
}
