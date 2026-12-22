# Notes on the song presets

`presets/songs/` holds 487 songs with 1,165 guitar parts. Every guitar part has its own tone, because most records use
more than one guitar sound.

## What these presets are

They are starting points built from published information about the gear on each recording. They were **not** checked by
ear against the records, and they contain no audio, impulse response or capture from any recording or from other people's
preset packs.

Three things follow from that:

- **The knob values are our own approximation.** Sources usually name a guitar, an amp and a pedal, and sometimes
  settings. We translated that into this app's models. A value is only close to an original setting where the `gear` text
  says a source gives settings.
- **Your guitar matters.** `target_pickup` says which pickup the part expects, so the app can adapt your guitar to it.
- **Playing, mixing and the room are part of a record.** A preset cannot supply them. The `tips` line says what helps
  most, such as playing with the fingers or recording a part twice.

### Order of the parts

The `[[part]]` blocks in a file stand in the order in which the parts are first played in the song, because the live mode
steps through them in that order. Parts that sound at the same time stay next to each other. A part that comes back later
is not listed twice.

Sources rarely say when a guitar enters, so the order is mostly our own knowledge of the song and was not checked against
the records. We are least sure about these: Highway to Hell, Surfing with the Alien, While My Guitar Gently Weeps, Touch
and Go, Sweet Child O' Mine (verse chords and Izzy Stradlin's rhythm), Stairway to Heaven (12-string and clean electric),
Hotel California (chorus chords and answer fills), Layla (verse rhythm and slide), Go Your Own Way (acoustic and electric
rhythm), Last Nite (which guitar starts), Bat Country (solos and clean section), Almost Easy (the filtered guitar), Nothing
Else Matters (the falling clean figure), Fear of the Dark (the two solos), Angel of Death (the solos), Toxicity (clean and heavy
guitars) and My Curse (clean and heavy guitars).

## Tunings

`tuning` holds the tuning of the record as a name that the app understands: `E standard`, `Eb standard`, `D standard`, `C
standard`, `F# standard`, `Drop D`, `Drop C#`, `Drop C`, `Drop B`, `Drop A`, `Open E`, `Open A`, `Open G`, `DADGAD` or `Nashville
tuning`. Anything else is written as plain string notes from the lowest string up, such as `D A D F A E`. A seven-string tuning
has seven notes.

- 77 songs are in two published lists of song charts for a guitar game, which give a tuning per song:
  <https://en.wikipedia.org/wiki/List_of_downloadable_songs_for_Rocksmith> and <https://en.wikipedia.org/wiki/Rocksmith_2014>.
  Our tunings follow them, except for "Walk" (see the table). A tuning can still differ between two parts of one song.
- 56 more songs were checked against another page. These pages are listed at the end of this file. For
  Metallica the pages support E standard only indirectly: one describes playing five of the songs a whole step lower than usual,
  the other says that the songs brought to the 1991 sessions were in E. Neither states the tuning of the 1983 to 1986 albums.
- "Dear God" and "So Far Away" rest on fan tabs only.
- 34 older entries have no tuning source yet:
  Highway to Hell, Back in Black, I Bet You Look Good on the Dancefloor, Do I Wanna Know?, Revolution, While My Guitar
  Gently Weeps, Song 2, Mr. Tambourine Man, “Heroes”, Sultans of Swing, Money for Nothing, Take Me Out, All Along the
  Watchtower, I Love Rock 'n Roll, Whole Lotta Love, Black Dog, Rock and Roll, Stairway to Heaven, Rumble, Sweet Home
  Alabama, Beat It, Come As You Are, Shine On You Crazy Diamond (Parts I-V), Another Brick in the Wall, Part 2, Purple
  Rain, Under the Bridge, Otherside, Scar Tissue, (I Can't Get No) Satisfaction, Start Me Up, Anarchy in the U.K.,
  Reelin' in the Years, Ain't Talkin' 'bout Love, La Grange. Almost all of them are in E standard.

These tunings are the least certain:

| Song | We use | Why it is uncertain |
|---|---|---|
| Hail to the King | Eb standard | A tab of the intro and the usual key of E flat minor point to Eb standard. Other tabs say Drop C# or Drop D. Eb standard and Drop C# differ only in the lowest string. |
| Dear God | Drop D | Sources give Drop D, E standard, E standard with a capo at fret 5, and D standard. |
| Buried Alive | E standard | Full transcriptions say standard tuning; a solo tab and a bass tab say Drop D. |
| Almost Easy | Drop C# | A lesson says Drop D tuned down a half step; some tabs say plain Drop D. |
| Seize the Day | Drop D, acoustic in E standard | Only fan tabs give this split. |
| So Far Away | E standard | Only fan tabs. |
| Unholy Confessions | Drop D | Only fan tabs, but they all agree. |
| A Little Piece of Heaven | Drop D | Only fan tabs. |
| Bat Country | Drop D, clean part in E standard | The clean part follows one guitar lesson. |
| Whiskey in the Jar | D standard | An article about Eric Bell's guest appearance and most tabs agree; one chord page says a half step. |
| Psychosocial | Drop A | Two tuning guides and most tabs agree; one tab uses another tuning, and an interview about the album only mentions a lowest string of B. |
| Stranded | D standard | Two fan tabs agree; other listings differ. |
| Needled 24/7 | D standard | An album article calls this the band's usual tuning and names other songs as the exceptions; one tab site lists C standard. |
| Du hast | E standard | Fan tabs and the key of E minor fit; players also argue for Drop D. |
| Hallowed Be Thy Name | E standard | Only tab listings, but the charts give the same tuning for the band's other songs of that time. |
| Plug In Baby | E standard | Fan tabs; one tone guide suggests Drop D for playing at home. |
| Only Shallow | E B E F# B E | A community tuning archive; Kevin Shields has not confirmed it. |
| My Iron Lung | E G D G B D | A magazine lesson and a song chart agree on this; another magazine article says standard tuning. |
| Walk | D standard | Dimebag Darrell's own column gives D standard; a song chart says Drop D. The recording is said to be about a quarter step flat. |
| Cherub Rock | E standard | An encyclopedia article and a song chart agree; a tone guide says Eb standard. |
| In the End | Drop C# | A song chart and several tabs agree; other lists say Eb standard. |

The song charts also say that a few records are not at concert pitch: "Cemetery Gates" (A = 434 Hz), "Voodoo Child (Slight Return)" (A = 437 Hz), "Black Hole Sun" (A = 455 Hz), "You Really Got Me" (A = 461 Hz).
These four files carry the figure as `reference_hz`; the app offers it to the tuner and includes it when it shifts the guitar to the
song's tuning.

### Songs added later

318 of the songs came in a second round. Their tunings were checked less closely: mostly against community tabs and tone
templates, and for some well-known songs not at all. We are least sure about these.

- **Sources disagree:** Metal Health, Scarified, Of Sins and Shadows, Inferno, Critical Acclaim, Dream Warriors, Nightrain,
  Panic Attack (here Bb standard), Welcome Home by Coheed and Cambria (here Eb standard) and Windowpane (here capo 2).
- **From our own knowledge, against a template:** Detroit Rock City (Eb standard) and Sober (Drop D).
- **Not sure:** Fortunate Son, Surfin' U.S.A., Heart-Shaped Box and the capo of This Charming Man.
- **Not modelled:** the special tuning of Rock Lobster and the low tuning that Albert King played in.
- **Not at concert pitch on the record:** Davidian and Halo are a little sharp.

## Confidence labels

| Label | Meaning | Parts |
|---|---|---|
| `documented` | The player, producer or engineer described the gear or the recording of this part, or a reputable article reports it from them. The page is listed. | 353 |
| `reported` | Gear articles, magazines or databases report it. The page is listed. | 429 |
| `estimated` | A reasoned guess from the era, the player's usual rig or the style. The `gear` text says that it is a guess. | 383 |

The label describes how well the main gear claim is supported, not how close the tone is to the record. A `documented` part
can still contain a choice of ours, for example the pickup position. The `gear` text says so where that is the case, and it
also says when sources disagree.

## How they were made

1. Search for interviews, studio articles and gear research for the song.
2. Split the song into its guitar parts, and name a player only when a source or the credits make it clear. Which parts a song
   has, and what they are called, is our own knowledge of the song.
3. Choose the nearest amp, cabinet, pickup and effects in this app, then set the knobs to typical values for that gear and
   that amount of break-up.
4. Check every file with a script: required fields, known ids, value ranges, unique part ids and sources.
5. Reopen a random sample and the riskier claims, compare them with their sources, and correct what did not hold.

## Known limits

- **The pitch block holds one fixed interval.** It is used where the record had an octave or pitch unit at a fixed setting:
  "Seven Nation Army", "My Iron Lung", "Killing in the Name" and "Owner of a Lonely Heart". It cannot follow a foot pedal or
  bend a ringing note, so the solo of "Killing in the Name" stays at two octaves up and "Lonely Boy" goes without it.
- **No talk box, multi-voice harmoniser, reverse reverb or synth.** Songs that need one use a stand-in, and the `gear` text
  says so ("Livin' on a Prayer", "Man in the Box", "Jambi", "How Soon Is Now?", "Surfing with the Alien", "Crazy Train",
  "Only Shallow", "Every Breath You Take").
- **More stand-ins.** "Kiss" uses a hard tremolo instead of the gate that a hi-hat opens and closes, and the sustain block
  replaces the e-bow in "Champagne Supernova" and the Infinite Guitar in "With or Without You".
- **Other instruments are only hinted at.** "Wherever I May Roam" starts with an electric sitar, "Dear God" has a steel guitar,
  and the distorted line at the start of "For Whom the Bell Tolls" is a bass.
- **Harmony leads are one voice.** Record the second line on its own track.
- **Dead stops need good muting by the player as well.** Seven songs with riffs that live from silent gaps use a gate that
  closes faster than usual ("Psychosocial", "Walk", "Laid to Rest", "Cowboys from Hell", "Du hast", "Down with the Sickness",
  "Symphony of Destruction"). Its times are estimated.
- **Many amps share one model.** The table shows which model stands in for amps that the app does not have.

  | Amp or pedal on the record | Model used here |
  |---|---|
  | Bogner Uberschall, Diezel Herbert and VH4, Peavey and EVH 5150, Peavey 3120, Orange Rockerverb, Rivera, VHT Pitbull, Soldano, Mesa/Boogie Rectifier | `us-high-gain` |
  | Mesa/Boogie Mark series, tube preamps for leads by Bogner and Bradshaw, Fender Tone Master | `us-lead` |
  | Schecter Hellwin, Laney of the 1980s and later, Bogner-designed preamps for rhythm | `brit-800` |
  | Solid-state Randall | `hard-distortion` into `solid-state-clean` |
  | SansAmp | `hard-distortion` into `direct` |
  | Boss, Maxon and Ibanez overdrives | `green-overdrive` |
  | Divided by 13 | `brit-chime` |
- **The automatic wah is not a foot pedal.** If you own a wah, put it in front and switch the wah block off.
- **One amp per part.** Where a record blends several amps, the layers are separate parts ("Them Bones", "Jambi", the solo
  of "Owner of a Lonely Heart").
- **Capo and tuning can differ inside a song.** A part's own `capo` or `tuning` replaces the one of the song, as in "Hotel
  California" (capo on the two 12-string parts only) and "Start Me Up" (open G for one guitar).
- **Pickup phase is used only with a source.** `pickup_phase = "out"` is set for the "Bohemian Rhapsody" solo, where Brian May
  describes it.
- **Some links may block automated checks or need a subscription.** All of them were found or opened during research.

## How to contribute a correction

Corrections are welcome, above all from people who can point to a source.

1. Find the file in `presets/songs/<artist>/<song>.toml` and the `[[part]]` with the right `id`.
2. Change what is wrong, and describe the source in the `gear` text in your own words.
3. Add the page to `sources`, and set `confidence` by the table above. An interview about a tour rig does not document a
   recording.
4. If you only have a better guess, keep `estimated` and say why your guess is better.
5. Keep the parts in the order in which they are first played. If you add a part, put it where it first enters the song.
6. Do not add lyrics, tabs, long quotes, audio, impulse responses or settings copied from someone else's preset pack.

If you compared a preset with the record by ear, please say which guitar, pickup and interface you used.

## Pages used to check tunings

- Hells Bells (E standard): <https://www.guitarworld.com/gear/the-secrets-behind-angus-youngs-guitar-tone-on-acdcs-hells-bells>
- Thunderstruck (E standard): <https://www.guitarworld.com/artists/acdc-thunderstruck-secrets-behind-malcolm-young-guitar-sound-tonal-recall>
- Unholy Confessions (Drop D): <https://www.chords-and-tabs.net/song/name/avenged-sevenfold-unholy-confessions-17>
- Seize the Day (Drop D): <https://www.chords-and-tabs.net/song/name/avenged-sevenfold-seize-the-day-5>
- A Little Piece of Heaven (Drop D): <https://pg.zachmanson.com/tab/avenged-sevenfold/a-little-piece-of-heaven-tabs-717440>
- Almost Easy (Drop C#): <https://www.licklibrary.com/lessons/1071/avenged-sevenfold/almost-easy>
- Buried Alive (E standard): <https://paidtabs.com/search/buried_alive_official_avenged_sevenfold_chords_tabs_sheet_music>
- Hail to the King (Eb standard): <https://www.guitartabsexplorer.com/avenged-sevenfold/hail-to-the-king-intro>
- Iron Man (E standard): <https://www.guitarworld.com/artists/tonal-recall-part-1>
- Paranoid (E standard): <https://www.guitarplayer.com/lessons/tony-iommi-heavy-metal-guitar>
- War Pigs (E standard): <https://www.guitarplayer.com/lessons/tony-iommi-heavy-metal-guitar>
- Touch and Go (E standard): <https://www.guitarworld.com/features/the-secrets-behind-elliot-eastons-tone-on-the-cars-touch-and-go>
- Needled 24/7 (D standard): <https://en.wikipedia.org/wiki/Hate_Crew_Deathroll>
- Sunshine of Your Love (E standard): <https://www.guitarworld.com/features/eric-clapton-cream-sunshine-of-your-love-tone>
- Layla (E standard): <https://en.wikipedia.org/wiki/Layla>
- Hotel California (E standard): <https://www.guitarworld.com/artists/hear-isolated-guitar-tracks-eagles-hotel-california>
- Stay with Me (Open E): <https://www.guitarworld.com/gear/the-secrets-behind-ron-woods-crunchy-tone-on-the-faces-stay-with-me>
- Stranded (D standard): <https://tabs.ultimate-guitar.com/tab/gojira/stranded-tabs-1838505>
- Sweet Child O' Mine (Eb standard): <https://guitarlobby.com/songs-in-e-flat-tuning>
- Welcome to the Jungle (Eb standard): <https://www.guitarworld.com/artists/tone-secrets-behind-welcome-jungle-guns-roses-slash-gnr-appetite-destruction>
- Hallowed Be Thy Name (E standard): <https://paidtabs.com/search/hallowed_be_thy_name_iron_maiden_chords_tabs_sheet_music>
- Freeway Jam (E standard): <https://www.guitarworld.com/features/jeff-beck-freeway-jam-guitar-tone>
- Freak on a Leash (A D G C F A D): <https://line6.com/tone-templates-diagrams/james-_munky_-shaffer--follow-the-leader-tour-rig.html>
- Kashmir (DADGAD): <https://www.soundonsound.com/techniques/classic-tracks-led-zeppelin-kashmir>
- Seek & Destroy (E standard): <https://www.guitarworld.com/artists/what-if-metallica-played-whole-step-down>
- Creeping Death (E standard): <https://guitarworld.com/news/bob-rock-recalls-the-first-time-he-asked-metallica-to-tune-down-james-hetfield-looked-like-he-wanted-to-kill-me>
- Fade to Black (E standard): <https://guitarworld.com/news/bob-rock-recalls-the-first-time-he-asked-metallica-to-tune-down-james-hetfield-looked-like-he-wanted-to-kill-me>
- For Whom the Bell Tolls (E standard): <https://www.guitarworld.com/artists/what-if-metallica-played-whole-step-down>
- Battery (E standard): <https://guitarworld.com/news/bob-rock-recalls-the-first-time-he-asked-metallica-to-tune-down-james-hetfield-looked-like-he-wanted-to-kill-me>
- Master of Puppets (E standard): <https://guitarworld.com/news/bob-rock-recalls-the-first-time-he-asked-metallica-to-tune-down-james-hetfield-looked-like-he-wanted-to-kill-me>
- Welcome Home (Sanitarium) (E standard): <https://guitarworld.com/news/bob-rock-recalls-the-first-time-he-asked-metallica-to-tune-down-james-hetfield-looked-like-he-wanted-to-kill-me>
- One (E standard): <https://www.guitarworld.com/artists/what-if-metallica-played-whole-step-down>
- Enter Sandman (E standard): <https://www.guitarworld.com/artists/what-if-metallica-played-whole-step-down>
- Nothing Else Matters (E standard): <https://en.wikipedia.org/wiki/Nothing_Else_Matters>
- Sad But True (D standard): <https://www.guitarworld.com/gear/secrets-behind-metallica-sad-but-true>
- The Unforgiven (E standard): <https://guitarworld.com/news/bob-rock-recalls-the-first-time-he-asked-metallica-to-tune-down-james-hetfield-looked-like-he-wanted-to-kill-me>
- Wherever I May Roam (E standard): <https://www.guitarworld.com/artists/what-if-metallica-played-whole-step-down>
- Whiskey in the Jar (D standard): <https://guitar.com/news/music-news/eric-bell-metallica-whiskey-in-the-jar/>
- Plug In Baby (E standard): <https://tabs.ultimate-guitar.com/tab/muse/plug-in-baby-tabs-22192>
- Only Shallow (E B E F# B E): <https://ragajunglism.org/tunings/menu/only-shallow/>
- Smells Like Teen Spirit (E standard): <https://www.guitarworld.com/features/the-secrets-behind-kurt-cobains-guitar-tone-on-nirvanas-smells-like-teen-spirit>
- Crazy Train (E standard): <https://www.guitarworld.com/features/randy-rhoads-crazy-train-tone-secrets>
- No More Tears (Drop C#): <https://www.guitarworld.com/features/the-secrets-behind-zakk-wyldes-guitar-tone-on-ozzy-osbournes-no-more-tears>
- Comfortably Numb (E standard): <https://guitarworld.com/features/the-secrets-behind-david-gilmours-tone-on-pink-floyds-comfortably-numb>
- Run Like Hell (Drop D): <https://line6.com/tone-templates-diagrams/david-gilmour--run-like-hell.html>
- Walking on the Moon (E standard): <https://www.guitarworld.com/gear/tonal-recall-the-police-andy-summers>
- Du hast (E standard): <https://tabs.ultimate-guitar.com/tab/rammstein/du-hast-tabs-199202>
- Bridge of Sighs (E standard): <https://www.guitarworld.com/features/the-secrets-behind-robin-trowers-guitar-tone-on-bridge-of-sighs>
- Duality (Drop B): <https://www.musicianwave.com/best-songs-in-drop-b-tuning/>
- Psychosocial (Drop A): <https://www.guitarlobby.com/drop-a-tuning-guide-with-songs>
- How Soon Is Now? (F# standard): <https://www.guitarworld.com/features/the-secrets-behind-johnny-marrs-tone-on-the-smiths-how-soon-is-now>
- Rock This Town (E standard): <https://www.guitarworld.com/artists/the-secrets-behind-brian-setzers-guitar-sound-on-stray-cats-rock-this-town>
- Chop Suey! (Drop C): <https://www.thomannmusic.com/blog/gear/system-of-a-down-guitars-amps-the-soad-sound/>
- Jambi (Drop D): <https://www.guitarworld.com/artists/the-secrets-behind-adam-jones-guitar-tone-on-tools-jambi>
- Everybody Wants Some!! (Eb standard): <https://www.guitarworld.com/features/the-secrets-behind-eddie-van-halens-guitar-tone-on-everybody-wants-some>
- Won't Get Fooled Again (E standard): <https://www.guitarworld.com/gear/the-secrets-behind-pete-townshends-tone-on-the-whos-wont-get-fooled-again>

## Trademarks

Song titles, artist names and gear brands belong to their owners. They are used here only to describe what a preset aims
for. This project is not affiliated with or endorsed by any of them.

## Index

| Song | Artist | Year | Tuning | Parts | Confidence per part |
|---|---|---|---|---|---|
| [Highway to Hell](../presets/songs/ac-dc/highway-to-hell.toml) | AC/DC | 1979 | E standard | 3 | Angus's rhythm guitar: reported<br>Malcolm's rhythm guitar: reported<br>Solo: reported |
| [Back in Black](../presets/songs/ac-dc/back-in-black.toml) | AC/DC | 1980 | E standard | 3 | Angus Young rhythm riff: documented<br>Malcolm Young rhythm riff: documented<br>Solo: documented |
| [Hells Bells](../presets/songs/ac-dc/hells-bells.toml) | AC/DC | 1980 | E standard | 3 | Angus Young rhythm and intro arpeggio: reported<br>Malcolm Young rhythm: estimated<br>Solo and centre overdub: reported |
| [Thunderstruck](../presets/songs/ac-dc/thunderstruck.toml) | AC/DC | 1990 | E standard | 3 | Angus Young fretted intro riff: estimated<br>Malcolm Young rhythm: reported<br>Solo: estimated |
| [Balls to the Wall](../presets/songs/accept/balls-to-the-wall.toml) | Accept | 1983 | E standard | 2 | Main riff: estimated<br>Solo: estimated |
| [Walk This Way](../presets/songs/aerosmith/walk-this-way.toml) | Aerosmith | 1975 | E standard | 4 | Main riff (Joe Perry): reported<br>Brad Whitford rhythm (right side): estimated<br>Second solo: reported<br>Outro solo with fuzz: reported |
| [Race with Devil on Spanish Highway](../presets/songs/al-di-meola/race-with-devil-on-spanish-highway.toml) | Al Di Meola | 1977 | E standard | 3 | Main riffs: reported<br>Fast muted solos: reported<br>Overdub with low octave: reported |
| [Born Under a Bad Sign](../presets/songs/albert-king/born-under-a-bad-sign.toml) | Albert King | 1967 | E standard | 2 | Stinging bends: reported<br>Rhythm with the horns: reported |
| [Jet to Jet](../presets/songs/alcatrazz/jet-to-jet.toml) | Alcatrazz | 1983 | E standard | 2 | Driving rhythm: estimated<br>Solo: estimated |
| [Man in the Box](../presets/songs/alice-in-chains/man-in-the-box.toml) | Alice in Chains | 1990 | Eb standard | 3 | Main riff: documented<br>Talk-box line: reported<br>Solo: documented |
| [Them Bones](../presets/songs/alice-in-chains/them-bones.toml) | Alice in Chains | 1992 | Drop C# | 4 | Rhythm layer: lows: documented<br>Rhythm layer: mids: documented<br>Rhythm layer: highs: documented<br>Solo: estimated |
| [Blackbird](../presets/songs/alter-bridge/blackbird.toml) | Alter Bridge | 2007 | Eb standard | 4 | Picked introduction: estimated<br>Heavy rhythm: documented<br>First solo: documented<br>Second solo: documented |
| [Twilight of the Thunder God](../presets/songs/amon-amarth/twilight-of-the-thunder-god.toml) | Amon Amarth | 2008 | B standard | 2 | Main melody riff: estimated<br>Solo: estimated |
| [Carry On](../presets/songs/angra/carry-on.toml) | Angra | 1993 | E standard | 2 | Fast rhythm: estimated<br>Harmony leads and solo: estimated |
| [Alison Hell](../presets/songs/annihilator/alison-hell.toml) | Annihilator | 1989 | E standard | 3 | Clean introduction: estimated<br>Main riffs: estimated<br>Solo: estimated |
| [Madhouse](../presets/songs/anthrax/madhouse.toml) | Anthrax | 1985 | E standard | 2 | Main riff: documented<br>Solo: estimated |
| [Caught in a Mosh](../presets/songs/anthrax/caught-in-a-mosh.toml) | Anthrax | 1987 | E standard | 2 | Main riffs: documented<br>Solo: estimated |
| [Nemesis](../presets/songs/arch-enemy/nemesis.toml) | Arch Enemy | 2005 | C standard | 3 | Main riff: estimated<br>Chorus harmony lead: estimated<br>Solo: estimated |
| [I Bet You Look Good on the Dancefloor](../presets/songs/arctic-monkeys/i-bet-you-look-good-on-the-dancefloor.toml) | Arctic Monkeys | 2005 | E standard | 2 | Intro riff, main guitar and solo: documented<br>Second guitar: estimated |
| [Do I Wanna Know?](../presets/songs/arctic-monkeys/do-i-wanna-know.toml) | Arctic Monkeys | 2013 | E standard | 1 | Main riff: reported |
| [Nothing Left](../presets/songs/as-i-lay-dying/nothing-left.toml) | As I Lay Dying | 2007 | Drop C | 2 | Main riff: estimated<br>Harmony lead: estimated |
| [Blinded by Fear](../presets/songs/at-the-gates/blinded-by-fear.toml) | At the Gates | 1995 | B standard | 2 | Main riff: reported<br>Solo: estimated |
| [Chapter Four](../presets/songs/avenged-sevenfold/chapter-four.toml) | Avenged Sevenfold | 2003 | Drop D | 2 | Main riff: estimated<br>Lead melodies: estimated |
| [Second Heartbeat](../presets/songs/avenged-sevenfold/second-heartbeat.toml) | Avenged Sevenfold | 2003 | Drop D | 3 | Opening and verse riffs: estimated<br>Harmony leads: estimated<br>Solo: estimated |
| [Unholy Confessions](../presets/songs/avenged-sevenfold/unholy-confessions.toml) | Avenged Sevenfold | 2003 | Drop D | 2 | Main riffs and breakdown: estimated<br>Harmonised riff lines: estimated |
| [Bat Country](../presets/songs/avenged-sevenfold/bat-country.toml) | Avenged Sevenfold | 2005 | Drop D; E standard (clean) | 4 | Main riffs and chorus chords: reported<br>Harmony leads over the riff: reported<br>Solos: reported<br>Clean section: reported |
| [Beast and the Harlot](../presets/songs/avenged-sevenfold/beast-and-the-harlot.toml) | Avenged Sevenfold | 2005 | Drop D | 3 | Opening lead riff: reported<br>Rhythm guitars: reported<br>Solo: reported |
| [M.I.A.](../presets/songs/avenged-sevenfold/m-i-a.toml) | Avenged Sevenfold | 2005 | Drop D | 3 | Clean introduction: reported<br>Main riffs: reported<br>Solos: reported |
| [Seize the Day](../presets/songs/avenged-sevenfold/seize-the-day.toml) | Avenged Sevenfold | 2005 | Drop D; E standard (acoustic) | 4 | Acoustic picking and strumming: reported<br>Lead fills between the vocals: estimated<br>Electric chorus chords: reported<br>Main solo and closing dual leads: estimated |
| [Sidewinder](../presets/songs/avenged-sevenfold/sidewinder.toml) | Avenged Sevenfold | 2005 | Drop D | 3 | Main riff: reported<br>Spanish guitar ending: estimated<br>Electric solo: estimated |
| [A Little Piece of Heaven](../presets/songs/avenged-sevenfold/a-little-piece-of-heaven.toml) | Avenged Sevenfold | 2007 | Drop D | 2 | Rhythm guitars under the orchestra: estimated<br>Lead lines and solo: estimated |
| [Afterlife](../presets/songs/avenged-sevenfold/afterlife.toml) | Avenged Sevenfold | 2007 | Drop D | 3 | Main riffs: reported<br>Lead melody and harmonies: estimated<br>Solo: reported |
| [Almost Easy](../presets/songs/avenged-sevenfold/almost-easy.toml) | Avenged Sevenfold | 2007 | Drop C# | 4 | Main riffs: reported<br>Dual harmony leads: estimated<br>Main solo: estimated<br>Narrow, filtered guitar: reported |
| [Critical Acclaim](../presets/songs/avenged-sevenfold/critical-acclaim.toml) | Avenged Sevenfold | 2007 | Drop D | 3 | Main riff: reported<br>Introduction lead: estimated<br>Harmony licks: estimated |
| [Dear God](../presets/songs/avenged-sevenfold/dear-god.toml) | Avenged Sevenfold | 2007 | Drop D | 4 | Strummed acoustic guitar: reported<br>Slide lines (stand-in for steel guitar): reported<br>Country-style electric fills: estimated<br>Electric solo near the end: estimated |
| [Gunslinger](../presets/songs/avenged-sevenfold/gunslinger.toml) | Avenged Sevenfold | 2007 | Drop D | 3 | Acoustic introduction and verse: estimated<br>Heavy rhythm: reported<br>Solo: estimated |
| [Scream](../presets/songs/avenged-sevenfold/scream.toml) | Avenged Sevenfold | 2007 | Drop C# | 2 | Main riff: reported<br>Solo: estimated |
| [Buried Alive](../presets/songs/avenged-sevenfold/buried-alive.toml) | Avenged Sevenfold | 2010 | E standard | 4 | Clean intro and verse picking: estimated<br>Lead melody over the intro: estimated<br>Heavy rhythm guitars: documented<br>Solos and harmony lines: documented |
| [Nightmare](../presets/songs/avenged-sevenfold/nightmare.toml) | Avenged Sevenfold | 2010 | Drop D | 5 | Clean intro picking: estimated<br>Main riff, Bogner layer: documented<br>Main riff, Marshall layer: documented<br>Harmonised dual leads: documented<br>Solo: documented |
| [Save Me](../presets/songs/avenged-sevenfold/save-me.toml) | Avenged Sevenfold | 2010 | Drop D | 3 | Odd-metre riffs: documented<br>Clean interlude: estimated<br>Solos: documented |
| [So Far Away](../presets/songs/avenged-sevenfold/so-far-away.toml) | Avenged Sevenfold | 2010 | E standard | 4 | Acoustic guitar: estimated<br>Singing lead melody: documented<br>Electric chorus chords: documented<br>Solo: documented |
| [Welcome to the Family](../presets/songs/avenged-sevenfold/welcome-to-the-family.toml) | Avenged Sevenfold | 2010 | Drop D | 2 | Main riffs: documented<br>Harmonised leads: documented |
| [Carry On](../presets/songs/avenged-sevenfold/carry-on.toml) | Avenged Sevenfold | 2012 | Drop D | 3 | Harmony lead theme: estimated<br>Galloping rhythm: estimated<br>Solo: estimated |
| [Crimson Day](../presets/songs/avenged-sevenfold/crimson-day.toml) | Avenged Sevenfold | 2013 | E standard | 2 | Clean guitar: documented<br>Solo: estimated |
| [Hail to the King](../presets/songs/avenged-sevenfold/hail-to-the-king.toml) | Avenged Sevenfold | 2013 | Eb standard | 3 | Fast picked intro line: documented<br>Main riff: documented<br>Solo: documented |
| [Shepherd of Fire](../presets/songs/avenged-sevenfold/shepherd-of-fire.toml) | Avenged Sevenfold | 2013 | Drop D | 2 | Main riff: estimated<br>Solo: estimated |
| [The Stage](../presets/songs/avenged-sevenfold/the-stage.toml) | Avenged Sevenfold | 2016 | Drop D | 3 | Main riff: reported<br>Opening lead and solos: reported<br>Clean parts and ending: reported |
| [Nobody](../presets/songs/avenged-sevenfold/nobody.toml) | Avenged Sevenfold | 2023 | Drop D | 2 | Main riff: estimated<br>Solo: estimated |
| [The Thrill Is Gone](../presets/songs/b-b-king/the-thrill-is-gone.toml) | B.B. King | 1969 | E standard | 2 | Singing lead: reported<br>Soft minor chords: estimated |
| [Iron Man](../presets/songs/black-sabbath/iron-man.toml) | Black Sabbath | 1970 | E standard | 2 | Main riff: reported<br>Solo: reported |
| [Paranoid](../presets/songs/black-sabbath/paranoid.toml) | Black Sabbath | 1970 | E standard | 2 | Main riff and verse: documented<br>Buzzy solo: estimated |
| [War Pigs](../presets/songs/black-sabbath/war-pigs.toml) | Black Sabbath | 1970 | E standard | 2 | Opening chords and main riffs: documented<br>Solos: documented |
| [Children of the Grave](../presets/songs/black-sabbath/children-of-the-grave.toml) | Black Sabbath | 1971 | C# standard | 2 | Main riff: reported<br>Solo: reported |
| [Heaven and Hell](../presets/songs/black-sabbath/heaven-and-hell.toml) | Black Sabbath | 1980 | Eb standard | 3 | Main riff: reported<br>Solo: reported<br>Quiet verse arpeggio: estimated |
| [All the Small Things](../presets/songs/blink-182/all-the-small-things.toml) | blink-182 | 1999 | E standard | 2 | Wall of chords: estimated<br>Muted verse picking: estimated |
| [Hanging on the Telephone](../presets/songs/blondie/hanging-on-the-telephone.toml) | Blondie | 1978 | E standard | 2 | Tight power chords: documented<br>Overdubs with echo: estimated |
| [(Don't Fear) The Reaper](../presets/songs/blue-oyster-cult/dont-fear-the-reaper.toml) | Blue Öyster Cult | 1976 | E standard | 2 | Picked main riff: reported<br>Middle section solo: reported |
| [Song 2](../presets/songs/blur/song-2.toml) | Blur | 1997 | E standard | 2 | Clean opening riff: estimated<br>Loud chorus: reported |
| [Bo Diddley](../presets/songs/bo-diddley/bo-diddley.toml) | Bo Diddley | 1955 | Open E | 1 | Throbbing tremolo rhythm: reported |
| [Livin' on a Prayer](../presets/songs/bon-jovi/livin-on-a-prayer.toml) | Bon Jovi | 1986 | E standard | 3 | Talk-box riff: reported<br>Rhythm guitars: estimated<br>Solo: estimated |
| [Green Onions](../presets/songs/booker-t-and-the-mgs/green-onions.toml) | Booker T. & the M.G.'s | 1962 | E standard | 1 | Cutting stabs and solo: documented |
| [More Than a Feeling](../presets/songs/boston/more-than-a-feeling.toml) | Boston | 1976 | E standard | 3 | 12-string intro: reported<br>Harmonised lead melody and solo: reported<br>Chorus power chords, layered: reported |
| [Shadow Moses](../presets/songs/bring-me-the-horizon/shadow-moses.toml) | Bring Me the Horizon | 2013 | Bb F Bb Eb G C | 2 | Main riff: documented<br>High theme: estimated |
| [Born to Run](../presets/songs/bruce-springsteen/born-to-run.toml) | Bruce Springsteen | 1975 | E standard | 2 | Twanging main melody: estimated<br>Wall of rhythm: estimated |
| [Run to You](../presets/songs/bryan-adams/run-to-you.toml) | Bryan Adams | 1984 | E standard | 3 | Picked intro and verse riff: estimated<br>Wide chorus chords: documented<br>Solo: documented |
| [Damn Right, I've Got the Blues](../presets/songs/buddy-guy/damn-right-ive-got-the-blues.toml) | Buddy Guy | 1991 | E standard | 2 | Piercing lead: reported<br>Whispering fills: reported |
| [Peggy Sue](../presets/songs/buddy-holly/peggy-sue.toml) | Buddy Holly | 1957 | E standard | 1 | Machine-gun rhythm and solo: estimated |
| [Tears Don't Fall](../presets/songs/bullet-for-my-valentine/tears-dont-fall.toml) | Bullet for My Valentine | 2005 | Drop C | 4 | Clean intro and verse: estimated<br>Heavy rhythm guitars: documented<br>Twin harmony leads: estimated<br>Solo: estimated |
| [Waking the Demon](../presets/songs/bullet-for-my-valentine/waking-the-demon.toml) | Bullet for My Valentine | 2008 | Drop C | 3 | Main riff: estimated<br>Half-time breakdown: estimated<br>Solo: estimated |
| [Speed Metal Symphony](../presets/songs/cacophony/speed-metal-symphony.toml) | Cacophony | 1987 | E standard | 4 | Speed metal rhythm: estimated<br>Harmony leads: estimated<br>Exotic bends solo: documented<br>Sweeping solo: documented |
| [The Ninja](../presets/songs/cacophony/the-ninja.toml) | Cacophony | 1987 | E standard | 3 | Clean introduction: estimated<br>Main riff: estimated<br>Solos: estimated |
| [Le Freak](../presets/songs/chic/le-freak.toml) | Chic | 1978 | E standard | 1 | Chopped rhythm: reported |
| [Downfall](../presets/songs/children-of-bodom/downfall.toml) | Children of Bodom | 1999 | D standard | 2 | Rhythm guitar: documented<br>Lead and keyboard duels: documented |
| [Everytime I Die](../presets/songs/children-of-bodom/everytime-i-die.toml) | Children of Bodom | 2000 | D standard | 3 | Main riff: documented<br>Harmony melody: estimated<br>Solo: documented |
| [Needled 24/7](../presets/songs/children-of-bodom/needled-24-7.toml) | Children of Bodom | 2003 | D standard | 2 | Main riffs: reported<br>Solo: estimated |
| [Are You Dead Yet?](../presets/songs/children-of-bodom/are-you-dead-yet.toml) | Children of Bodom | 2005 | C G C F A D | 2 | Main riff: estimated<br>Solo: estimated |
| [Wicked Game](../presets/songs/chris-isaak/wicked-game.toml) | Chris Isaak | 1989 | E standard | 2 | Floating intro and lead: documented<br>Soft rhythm: estimated |
| [Johnny B. Goode](../presets/songs/chuck-berry/johnny-b-goode.toml) | Chuck Berry | 1958 | E standard | 2 | Intro lead and fills: reported<br>Boogie rhythm: estimated |
| [Move It](../presets/songs/cliff-richard/move-it.toml) | Cliff Richard | 1958 | E standard | 2 | Intro and fills: documented<br>Plain rhythm: estimated |
| [Welcome Home](../presets/songs/coheed-and-cambria/welcome-home.toml) | Coheed and Cambria | 2005 | Eb standard | 3 | Main riff: reported<br>Acoustic introduction: estimated<br>Final solo: estimated |
| [Sunshine of Your Love](../presets/songs/cream/sunshine-of-your-love.toml) | Cream | 1967 | E standard | 2 | Main riff and verse chords: reported<br>Solo (woman tone): reported |
| [Bad Moon Rising](../presets/songs/creedence-clearwater-revival/bad-moon-rising.toml) | Creedence Clearwater Revival | 1969 | D standard | 2 | Bouncy riff and rhythm: estimated<br>Twangy fills and solo: estimated |
| [Born on the Bayou](../presets/songs/creedence-clearwater-revival/born-on-the-bayou.toml) | Creedence Clearwater Revival | 1969 | E standard | 2 | Swampy riff: documented<br>Solo: estimated |
| [Fortunate Son](../presets/songs/creedence-clearwater-revival/fortunate-son.toml) | Creedence Clearwater Revival | 1969 | E standard | 2 | Growling riff and rhythm: documented<br>Second rhythm: documented |
| [Get Lucky](../presets/songs/daft-punk/get-lucky.toml) | Daft Punk | 2013 | E standard | 2 | Silky disco lick: documented<br>Second rhythm layer: estimated |
| [Mother](../presets/songs/danzig/mother.toml) | Danzig | 1988 | E standard | 3 | Main riff: estimated<br>Verse guitar: estimated<br>Solo: estimated |
| [Moonage Daydream](../presets/songs/david-bowie/moonage-daydream.toml) | David Bowie | 1972 | E standard | 3 | Big opening chords: documented<br>Soaring outro solo: reported<br>Strummed acoustic: reported |
| [Ziggy Stardust](../presets/songs/david-bowie/ziggy-stardust.toml) | David Bowie | 1972 | E standard | 2 | Proud main riff: documented<br>Acoustic underneath: reported |
| [Rebel Rebel](../presets/songs/david-bowie/rebel-rebel.toml) | David Bowie | 1974 | E standard | 1 | Stones-like riff: estimated |
| [“Heroes”](../presets/songs/david-bowie/heroes.toml) | David Bowie | 1977 | E standard | 2 | Sustained feedback lead: documented<br>Funk-influenced riff and rhythm: documented |
| [Let's Dance](../presets/songs/david-bowie/lets-dance.toml) | David Bowie | 1983 | E standard | 2 | Stinging blues solo: documented<br>Echoing rhythm stabs: estimated |
| [Holiday in Cambodia](../presets/songs/dead-kennedys/holiday-in-cambodia.toml) | Dead Kennedys | 1980 | E standard | 2 | Haunted echo riff: reported<br>Surf-punk rhythm and solo: reported |
| [Crystal Mountain](../presets/songs/death/crystal-mountain.toml) | Death | 1995 | D standard | 3 | Main riffs: reported<br>Solo: reported<br>Acoustic ending: estimated |
| [Smoke on the Water](../presets/songs/deep-purple/smoke-on-the-water.toml) | Deep Purple | 1972 | E standard | 2 | Main riff: reported<br>Solo: reported |
| [Photograph](../presets/songs/def-leppard/photograph.toml) | Def Leppard | 1983 | E standard | 3 | Main riff: documented<br>Clean arpeggio layer: documented<br>Solo: documented |
| [Hysteria](../presets/songs/def-leppard/hysteria.toml) | Def Leppard | 1987 | E standard | 2 | Clean chorus guitars: documented<br>Solo: documented |
| [Pour Some Sugar on Me](../presets/songs/def-leppard/pour-some-sugar-on-me.toml) | Def Leppard | 1987 | E standard | 2 | Main riff: documented<br>Chorus layers: documented |
| [My Own Summer (Shove It)](../presets/songs/deftones/my-own-summer-shove-it.toml) | Deftones | 1997 | Drop C# | 2 | Main riff: reported<br>Verse figure: estimated |
| [Layla](../presets/songs/derek-and-the-dominos/layla.toml) | Derek and the Dominos | 1970 | E standard | 3 | Main riff and harmony layers: documented<br>Verse rhythm: documented<br>High slide guitar: documented |
| [Misirlou](../presets/songs/dick-dale/misirlou.toml) | Dick Dale and His Del-Tones | 1962 | E standard | 1 | Double-picked melody: documented |
| [Holy Diver](../presets/songs/dio/holy-diver.toml) | Dio | 1983 | E standard | 2 | Main riff and verses: reported<br>Solo: reported |
| [Rainbow in the Dark](../presets/songs/dio/rainbow-in-the-dark.toml) | Dio | 1983 | E standard | 2 | Main riff: documented<br>Solo: documented |
| [The Last in Line](../presets/songs/dio/the-last-in-line.toml) | Dio | 1984 | E standard | 3 | Quiet introduction: estimated<br>Main riff: estimated<br>Solo: estimated |
| [Sultans of Swing](../presets/songs/dire-straits/sultans-of-swing.toml) | Dire Straits | 1978 | E standard | 2 | Lead fills and solos: reported<br>Rhythm guitar: estimated |
| [Money for Nothing](../presets/songs/dire-straits/money-for-nothing.toml) | Dire Straits | 1985 | E standard | 2 | Main fingerpicked riff: documented<br>Riff double and answers: documented |
| [Down with the Sickness](../presets/songs/disturbed/down-with-the-sickness.toml) | Disturbed | 2000 | Drop C# | 1 | Main riff and choruses: reported |
| [Dream Warriors](../presets/songs/dokken/dream-warriors.toml) | Dokken | 1987 | Eb standard | 3 | Rhythm guitar: reported<br>Clean arpeggios: reported<br>Solo: reported |
| [Mr. Scary](../presets/songs/dokken/mr-scary.toml) | Dokken | 1987 | E standard | 2 | Main riff: estimated<br>Lead lines: estimated |
| [Through the Fire and Flames](../presets/songs/dragonforce/through-the-fire-and-flames.toml) | DragonForce | 2006 | E standard | 3 | Extremely fast rhythm: estimated<br>Opening tapping line: estimated<br>Twin solos: estimated |
| [Pull Me Under](../presets/songs/dream-theater/pull-me-under.toml) | Dream Theater | 1992 | E standard | 3 | Introduction arpeggio: estimated<br>Main riff: reported<br>Solo: reported |
| [Panic Attack](../presets/songs/dream-theater/panic-attack.toml) | Dream Theater | 2005 | Bb standard | 2 | Main riff: reported<br>Solo: reported |
| [Rebel-'Rouser](../presets/songs/duane-eddy/rebel-rouser.toml) | Duane Eddy | 1958 | E standard | 1 | Low twang melody: documented |
| [Guitars, Cadillacs](../presets/songs/dwight-yoakam/guitars-cadillacs.toml) | Dwight Yoakam | 1986 | E standard | 1 | Biting Bakersfield twang: documented |
| [Hotel California](../presets/songs/eagles/hotel-california.toml) | Eagles | 1976 | E standard; capo 7 (intro-12-string-mic, intro-12-string-swirl) | 9 | Intro 12-string, miked acoustic (centre): documented<br>Intro 12-string, swirling amps (left and right): documented<br>Verse reggae chop: estimated<br>Chorus sustained chords: estimated<br>Verse and chorus answer fills: estimated<br>Lead 1, opens the solo (Les Paul): documented<br>Lead 2, the answering phrases (Telecaster): documented<br>Closing harmony section, Les Paul side: reported<br>Closing harmony section, Telecaster side: reported |
| [Life in the Fast Lane](../presets/songs/eagles/life-in-the-fast-lane.toml) | Eagles | 1976 | E standard | 2 | Funky main riff: reported<br>Cutting second guitar: estimated |
| [The Killing Moon](../presets/songs/echo-and-the-bunnymen/the-killing-moon.toml) | Echo & the Bunnymen | 1984 | E standard | 3 | Miked 12-string solo: documented<br>Ringing 12-string at the end: documented<br>Muted, shadowy rhythm: documented |
| [Summertime Blues](../presets/songs/eddie-cochran/summertime-blues.toml) | Eddie Cochran | 1958 | E standard | 2 | Driving acoustic riff: reported<br>Electric answer: estimated |
| [That's All Right](../presets/songs/elvis-presley/thats-all-right.toml) | Elvis Presley | 1954 | E standard | 2 | Fills and solo: reported<br>Driving acoustic: estimated |
| [Mystery Train](../presets/songs/elvis-presley/mystery-train.toml) | Elvis Presley | 1955 | E standard | 1 | Train rhythm and fills: documented |
| [Left Hand Path](../presets/songs/entombed/left-hand-path.toml) | Entombed | 1990 | B standard | 3 | Buzzsaw rhythm: documented<br>Second rhythm side: documented<br>Horror theme lead: estimated |
| [Wonderful Tonight](../presets/songs/eric-clapton/wonderful-tonight.toml) | Eric Clapton | 1977 | E standard | 2 | Tender main melody: reported<br>Gentle picked chords: estimated |
| [Cliffs of Dover](../presets/songs/eric-johnson/cliffs-of-dover.toml) | Eric Johnson | 1990 | E standard | 3 | Free-time intro: reported<br>Main melody and most of the solo: reported<br>Clean backing chords: estimated |
| [The Final Countdown](../presets/songs/europe/the-final-countdown.toml) | Europe | 1986 | E standard | 2 | Solo: estimated<br>Rhythm guitar: estimated |
| [Bring Me to Life](../presets/songs/evanescence/bring-me-to-life.toml) | Evanescence | 2003 | Drop D | 2 | Chorus guitars: documented<br>Marshall side: documented |
| [Bonded by Blood](../presets/songs/exodus/bonded-by-blood.toml) | Exodus | 1985 | E standard | 2 | Main riff: estimated<br>Traded solos: estimated |
| [Get the Funk Out](../presets/songs/extreme/get-the-funk-out.toml) | Extreme | 1990 | Eb standard | 2 | Funk metal riff: reported<br>Solo: estimated |
| [More Than Words](../presets/songs/extreme/more-than-words.toml) | Extreme | 1990 | Eb standard | 1 | Acoustic guitar: estimated |
| [Stay with Me](../presets/songs/faces/stay-with-me.toml) | Faces | 1971 | Open E | 1 | Rhythm and slide riff: reported |
| [Albatross](../presets/songs/fleetwood-mac/albatross.toml) | Fleetwood Mac | 1968 | E standard | 3 | Drifting melody: documented<br>High answering line: documented<br>Harmony guitar: documented |
| [Go Your Own Way](../presets/songs/fleetwood-mac/go-your-own-way.toml) | Fleetwood Mac | 1976 | E standard | 3 | Acoustic rhythm: documented<br>Electric rhythm: estimated<br>Solo: documented |
| [Hocus Pocus](../presets/songs/focus/hocus-pocus.toml) | Focus | 1971 | E standard | 1 | Main riff and solos: reported |
| [Everlong](../presets/songs/foo-fighters/everlong.toml) | Foo Fighters | 1997 | Drop D | 3 | Opening and verse riff: reported<br>Loud chorus guitars: reported<br>High overdubbed line: estimated |
| [Take Me Out](../presets/songs/franz-ferdinand/take-me-out.toml) | Franz Ferdinand | 2004 | E standard | 2 | Guitar 1 (main riffs): documented<br>Guitar 2 (chops and answers): documented |
| [Hide Away](../presets/songs/freddie-king/hide-away.toml) | Freddie King | 1961 | E standard | 2 | Instrumental lead: reported<br>Shuffle behind the lead: estimated |
| [All Right Now](../presets/songs/free/all-right-now.toml) | Free | 1970 | E standard | 2 | Main riff: reported<br>Solo: reported |
| [When My Train Pulls In](../presets/songs/gary-clark-jr/when-my-train-pulls-in.toml) | Gary Clark Jr. | 2012 | E standard | 2 | Smouldering blues riff: reported<br>Second solo with wah: reported |
| [Parisienne Walkways](../presets/songs/gary-moore/parisienne-walkways.toml) | Gary Moore | 1978 | E standard | 2 | Main melody: documented<br>Mandolin-like rhythm: documented |
| [Still Got the Blues](../presets/songs/gary-moore/still-got-the-blues.toml) | Gary Moore | 1990 | E standard | 2 | Main melody and solo: reported<br>Clean chords: reported |
| [Firth of Fifth](../presets/songs/genesis/firth-of-fifth.toml) | Genesis | 1973 | E standard | 1 | Long solo: documented |
| [Cirice](../presets/songs/ghost/cirice.toml) | Ghost | 2015 | D standard | 3 | Main riff: estimated<br>Quiet verse guitar: estimated<br>Solo: estimated |
| [Wichita Lineman](../presets/songs/glen-campbell/wichita-lineman.toml) | Glen Campbell | 1968 | E standard | 2 | Deep tremolo solo: reported<br>Soft strummed rhythm: estimated |
| [Flying Whales](../presets/songs/gojira/flying-whales.toml) | Gojira | 2005 | D standard | 2 | Quiet introduction: estimated<br>Main riff: estimated |
| [Silvera](../presets/songs/gojira/silvera.toml) | Gojira | 2016 | D standard | 2 | Tapped riff: documented<br>Chorus guitar: documented |
| [Stranded](../presets/songs/gojira/stranded.toml) | Gojira | 2016 | D standard | 2 | Main riff: documented<br>Telecaster layer in the chorus: documented |
| [Basket Case](../presets/songs/green-day/basket-case.toml) | Green Day | 1994 | Eb standard | 2 | Rhythm left (and intro): documented<br>Rhythm right: documented |
| [When I Come Around](../presets/songs/green-day/when-i-come-around.toml) | Green Day | 1994 | Eb standard | 2 | Bouncing palm-muted riff: reported<br>Short, plain solo: estimated |
| [American Idiot](../presets/songs/green-day/american-idiot.toml) | Green Day | 2004 | E standard | 3 | Opening riff, cleaner amp: reported<br>Main rhythm guitars: reported<br>Short solo: estimated |
| [Nightrain](../presets/songs/guns-n-roses/nightrain.toml) | Guns N' Roses | 1987 | Eb standard | 3 | Main riffs: reported<br>Second rhythm guitar: estimated<br>Solos: estimated |
| [Paradise City](../presets/songs/guns-n-roses/paradise-city.toml) | Guns N' Roses | 1987 | Eb standard | 3 | Clean introduction: estimated<br>Main riff: reported<br>Double-time solo: estimated |
| [Sweet Child O' Mine](../presets/songs/guns-n-roses/sweet-child-o-mine.toml) | Guns N' Roses | 1987 | Eb standard | 6 | Opening string-skipping riff: reported<br>Clean verse chords: documented<br>Izzy Stradlin rhythm guitar: reported<br>Slash chorus and solo rhythm: reported<br>Solo, warm first half: documented<br>Solo, wah climax: reported |
| [Welcome to the Jungle](../presets/songs/guns-n-roses/welcome-to-the-jungle.toml) | Guns N' Roses | 1987 | Eb standard | 4 | Echo intro: reported<br>Main riff and verse: reported<br>Second guitar: estimated<br>Solo and slide accents: reported |
| [Estranged](../presets/songs/guns-n-roses/estranged.toml) | Guns N' Roses | 1991 | Eb standard | 2 | Main guitar melody: reported<br>Clean guitar: estimated |
| [November Rain](../presets/songs/guns-n-roses/november-rain.toml) | Guns N' Roses | 1991 | Eb standard | 3 | First two solos: reported<br>Outro solo: reported<br>Rhythm guitar: estimated |
| [Barracuda](../presets/songs/heart/barracuda.toml) | Heart | 1977 | E standard | 2 | Galloping riff with flanger: reported<br>Second riff guitar: reported |
| [Eagle Fly Free](../presets/songs/helloween/eagle-fly-free.toml) | Helloween | 1988 | E standard | 2 | Fast rhythm: estimated<br>Twin leads and solos: estimated |
| [I Want Out](../presets/songs/helloween/i-want-out.toml) | Helloween | 1988 | E standard | 2 | Harmony lead theme: estimated<br>Rhythm guitar: estimated |
| [Killing Floor](../presets/songs/howlin-wolf/killing-floor.toml) | Howlin' Wolf | 1964 | E standard | 1 | Nervous sliding riff: reported |
| [Somewhere Over the Rainbow](../presets/songs/impellitteri/somewhere-over-the-rainbow.toml) | Impellitteri | 1988 | E standard | 2 | Slow theme: estimated<br>Fast runs: estimated |
| [Only for the Weak](../presets/songs/in-flames/only-for-the-weak.toml) | In Flames | 2000 | C standard | 2 | Main riff: documented<br>Melody theme: estimated |
| [Slow Hands](../presets/songs/interpol/slow-hands.toml) | Interpol | 2004 | E standard | 2 | Sharp, tense riff: documented<br>Second guitar: estimated |
| [Hallowed Be Thy Name](../presets/songs/iron-maiden/hallowed-be-thy-name.toml) | Iron Maiden | 1982 | E standard | 4 | Quiet opening section: estimated<br>Main riffs: reported<br>Twin guitar melodies: reported<br>Solos: estimated |
| [Run to the Hills](../presets/songs/iron-maiden/run-to-the-hills.toml) | Iron Maiden | 1982 | E standard | 2 | Galloping rhythm: estimated<br>Solo: reported |
| [The Number of the Beast](../presets/songs/iron-maiden/the-number-of-the-beast.toml) | Iron Maiden | 1982 | E standard | 3 | Main riff and verse: reported<br>First solo: reported<br>Second solo: reported |
| [The Trooper](../presets/songs/iron-maiden/the-trooper.toml) | Iron Maiden | 1983 | E standard | 2 | Dave Murray's guitar: reported<br>Adrian Smith's guitar: reported |
| [2 Minutes to Midnight](../presets/songs/iron-maiden/2-minutes-to-midnight.toml) | Iron Maiden | 1984 | E standard | 3 | Main riff: documented<br>Smith's solo: documented<br>Murray's solo: estimated |
| [Aces High](../presets/songs/iron-maiden/aces-high.toml) | Iron Maiden | 1984 | E standard | 2 | Harmony introduction: estimated<br>Fast rhythm: documented |
| [Wasted Years](../presets/songs/iron-maiden/wasted-years.toml) | Iron Maiden | 1986 | E standard | 2 | Introduction riff: estimated<br>Solo: estimated |
| [Fear of the Dark](../presets/songs/iron-maiden/fear-of-the-dark.toml) | Iron Maiden | 1992 | E standard | 5 | Clean intro and verse: estimated<br>Intro melody and harmonies: estimated<br>Fast rhythm guitars: estimated<br>Janick Gers's solo: estimated<br>Dave Murray's solo: estimated |
| [Theme from Shaft](../presets/songs/isaac-hayes/theme-from-shaft.toml) | Isaac Hayes | 1971 | E standard | 1 | Sixteenth-note wah: reported |
| [Papa's Got a Brand New Bag](../presets/songs/james-brown/papas-got-a-brand-new-bag.toml) | James Brown | 1965 | E standard | 1 | Scratching ninth chords: reported |
| [Funk #49](../presets/songs/james-gang/funk-49.toml) | James Gang | 1970 | E standard | 1 | Snappy riff and rhythm: reported |
| [Air](../presets/songs/jason-becker/air.toml) | Jason Becker | 1988 | E standard | 2 | Clean counterpoint: estimated<br>Low voice: estimated |
| [Altitudes](../presets/songs/jason-becker/altitudes.toml) | Jason Becker | 1988 | E standard | 3 | Clean backing arpeggios: estimated<br>Main melody: reported<br>Sweep-picked arpeggios: reported |
| [Perpetual Burn](../presets/songs/jason-becker/perpetual-burn.toml) | Jason Becker | 1988 | E standard | 2 | Fast rhythm: reported<br>Lead lines: reported |
| [Cause We've Ended as Lovers](../presets/songs/jeff-beck/cause-weve-ended-as-lovers.toml) | Jeff Beck | 1975 | E standard | 2 | Main melody: reported<br>Climax of the solo: reported |
| [Freeway Jam](../presets/songs/jeff-beck/freeway-jam.toml) | Jeff Beck | 1975 | E standard | 1 | Lead melody and solos: reported |
| [Hallelujah](../presets/songs/jeff-buckley/hallelujah.toml) | Jeff Buckley | 1994 | E standard, capo 5 | 1 | Lonely picked electric: reported |
| [Aqualung](../presets/songs/jethro-tull/aqualung.toml) | Jethro Tull | 1971 | E standard; capo 3 (acoustic) | 3 | Main riff: documented<br>Solo: documented<br>Quiet acoustic verse: reported |
| [Little Wing](../presets/songs/jimi-hendrix/little-wing.toml) | The Jimi Hendrix Experience | 1967 | Eb standard | 2 | Chord melody: reported<br>Solo: estimated |
| [Purple Haze](../presets/songs/jimi-hendrix/purple-haze.toml) | The Jimi Hendrix Experience | 1967 | E standard | 2 | Main riff and rhythm: reported<br>Solo with octave fuzz: documented |
| [All Along the Watchtower](../presets/songs/jimi-hendrix/all-along-the-watchtower.toml) | The Jimi Hendrix Experience | 1968 | Eb standard | 5 | 12-string acoustic rhythm: documented<br>Six-string acoustic rhythm: documented<br>Intro lead, fills and first solo: reported<br>Slide section of the solo: estimated<br>Wah section of the solo: estimated |
| [Voodoo Child (Slight Return)](../presets/songs/jimi-hendrix/voodoo-child-slight-return.toml) | The Jimi Hendrix Experience | 1968 | Eb standard | 3 | Wah intro: reported<br>Main riff and verses: reported<br>Solos: reported |
| [I Love Rock 'n Roll](../presets/songs/joan-jett/i-love-rock-n-roll.toml) | Joan Jett & the Blackhearts | 1981 | E standard | 2 | Main riff: reported<br>Lead guitar: documented |
| [Always with Me, Always with You](../presets/songs/joe-satriani/always-with-me-always-with-you.toml) | Joe Satriani | 1987 | E standard | 2 | Clean arpeggio: documented<br>Main melody: estimated |
| [Satch Boogie](../presets/songs/joe-satriani/satch-boogie.toml) | Joe Satriani | 1987 | E standard | 3 | Boogie theme: documented<br>Solo: documented<br>Tapped middle section: estimated |
| [Surfing with the Alien](../presets/songs/joe-satriani/surfing-with-the-alien.toml) | Joe Satriani | 1987 | E standard | 2 | Rhythm guitar: reported<br>Lead melody and solos: documented |
| [Rocky Mountain Way](../presets/songs/joe-walsh/rocky-mountain-way.toml) | Joe Walsh | 1973 | E standard | 3 | Dense rhythm stack: reported<br>Slide lead: documented<br>Talk-box break: reported |
| [James Bond Theme](../presets/songs/john-barry-orchestra/james-bond-theme.toml) | John Barry Orchestra | 1962 | E standard | 1 | Spy riff: documented |
| [All Your Love](../presets/songs/john-mayall/all-your-love.toml) | John Mayall & the Bluesbreakers | 1966 | E standard | 2 | Minor blues lead: reported<br>Fast middle section: reported |
| [Slow Dancing in a Burning Room](../presets/songs/john-mayer/slow-dancing-in-a-burning-room.toml) | John Mayer | 2006 | E standard | 3 | Main riff and rhythm: documented<br>Vocal lead lines: documented<br>Chorus chords: documented |
| [Folsom Prison Blues](../presets/songs/johnny-cash/folsom-prison-blues.toml) | Johnny Cash | 1955 | E standard | 2 | Boom-chicka lead: reported<br>Paper-snare rhythm: reported |
| [Love Will Tear Us Apart](../presets/songs/joy-division/love-will-tear-us-apart.toml) | Joy Division | 1980 | E standard | 2 | Strummed 12-string: reported<br>Buzzing electric layer: reported |
| [Breaking the Law](../presets/songs/judas-priest/breaking-the-law.toml) | Judas Priest | 1980 | E standard | 2 | Opening riff: reported<br>Palm-muted verse guitar: reported |
| [Electric Eye](../presets/songs/judas-priest/electric-eye.toml) | Judas Priest | 1982 | E standard | 2 | Main riff: reported<br>Solo: reported |
| [You've Got Another Thing Comin'](../presets/songs/judas-priest/youve-got-another-thing-comin.toml) | Judas Priest | 1982 | E standard | 2 | Main riff: reported<br>Solo: estimated |
| [Painkiller](../presets/songs/judas-priest/painkiller.toml) | Judas Priest | 1990 | E standard | 3 | Main riffs: estimated<br>First solo: estimated<br>Second solo: estimated |
| [Carry On Wayward Son](../presets/songs/kansas/carry-on-wayward-son.toml) | Kansas | 1976 | E standard | 2 | Main riff: reported<br>Lead fills and solo: reported |
| [Maria También](../presets/songs/khruangbin/maria-tambien.toml) | Khruangbin | 2018 | E standard | 1 | Dry, plucky lead: documented |
| [Eighties](../presets/songs/killing-joke/eighties.toml) | Killing Joke | 1984 | D standard | 2 | Chiming main riff: reported<br>Brighter chorus and solo: reported |
| [The End of Heartache](../presets/songs/killswitch-engage/the-end-of-heartache.toml) | Killswitch Engage | 2004 | Drop C | 3 | Main riff: reported<br>Octave melody: estimated<br>Clean verse: estimated |
| [My Curse](../presets/songs/killswitch-engage/my-curse.toml) | Killswitch Engage | 2006 | Drop C | 3 | Opening lead melody: estimated<br>Heavy rhythm guitars: reported<br>Clean verse and bridge picking: estimated |
| [21st Century Schizoid Man](../presets/songs/king-crimson/21st-century-schizoid-man.toml) | King Crimson | 1969 | E standard | 2 | Main riff: reported<br>Solo: reported |
| [Red](../presets/songs/king-crimson/red.toml) | King Crimson | 1974 | E standard | 2 | Main theme: documented<br>Rising octave line: documented |
| [Abigail](../presets/songs/king-diamond/abigail.toml) | King Diamond | 1987 | E standard | 2 | Rhythm guitar: reported<br>Solo: reported |
| [Sex on Fire](../presets/songs/kings-of-leon/sex-on-fire.toml) | Kings of Leon | 2008 | E standard | 2 | Spacious high riff: documented<br>Pushing eighth notes: documented |
| [Detroit Rock City](../presets/songs/kiss/detroit-rock-city.toml) | Kiss | 1976 | Eb standard | 2 | Main riff: reported<br>Harmony solo: reported |
| [Blind](../presets/songs/korn/blind.toml) | Korn | 1994 | A D G C F A D | 2 | Main riff: reported<br>Dissonant introduction: estimated |
| [Freak on a Leash](../presets/songs/korn/freak-on-a-leash.toml) | Korn | 1998 | A D G C F A D | 2 | Eerie intro and verse line: estimated<br>Heavy riffs: reported |
| [Laid to Rest](../presets/songs/lamb-of-god/laid-to-rest.toml) | Lamb of God | 2004 | Drop D | 2 | Mark Morton's guitar: reported<br>Willie Adler's guitar: reported |
| [Redneck](../presets/songs/lamb-of-god/redneck.toml) | Lamb of God | 2006 | Drop D | 3 | Main riff: documented<br>Second rhythm guitar: reported<br>Solo: estimated |
| [Room 335](../presets/songs/larry-carlton/room-335.toml) | Larry Carlton | 1978 | E standard | 3 | Main melody: documented<br>Solo: documented<br>Clean chord figure: estimated |
| [Whole Lotta Love](../presets/songs/led-zeppelin/whole-lotta-love.toml) | Led Zeppelin | 1969 | E standard | 2 | Main riff: documented<br>Solo breaks: estimated |
| [Black Dog](../presets/songs/led-zeppelin/black-dog.toml) | Led Zeppelin | 1971 | E standard | 2 | Main riff, three layered takes: documented<br>Solo: estimated |
| [Rock and Roll](../presets/songs/led-zeppelin/rock-and-roll.toml) | Led Zeppelin | 1971 | E standard | 2 | Main rhythm guitar: reported<br>Stabs, solo and outro: reported |
| [Stairway to Heaven](../presets/songs/led-zeppelin/stairway-to-heaven.toml) | Led Zeppelin | 1971 | E standard | 6 | Intro fingerpicked acoustic: documented<br>Electric 12-string chords (left and right): documented<br>Clean electric doubling the picking: estimated<br>Main solo: documented<br>Slide answers behind the solo: estimated<br>Heavy closing section: estimated |
| [Kashmir](../presets/songs/led-zeppelin/kashmir.toml) | Led Zeppelin | 1975 | DADGAD | 2 | Main riff, layered: documented<br>Descending 12-string overdub: documented |
| [Are You Gonna Go My Way](../presets/songs/lenny-kravitz/are-you-gonna-go-my-way.toml) | Lenny Kravitz | 1993 | E standard | 2 | Raw funk-rock riff: documented<br>Woman-tone solo: documented |
| [Rumble](../presets/songs/link-wray/rumble.toml) | Link Wray | 1958 | E standard | 1 | Main guitar: reported |
| [In the End](../presets/songs/linkin-park/in-the-end.toml) | Linkin Park | 2000 | Drop C# | 2 | Verse harmonics and picking: estimated<br>Chorus wall: reported |
| [Cult of Personality](../presets/songs/living-colour/cult-of-personality.toml) | Living Colour | 1988 | E standard | 2 | Main riff: estimated<br>Solo: estimated |
| [Free Bird](../presets/songs/lynyrd-skynyrd/free-bird.toml) | Lynyrd Skynyrd | 1973 | E standard | 3 | Slide melody: reported<br>Rhythm guitar in the fast section: reported<br>Long closing solo: reported |
| [Sweet Home Alabama](../presets/songs/lynyrd-skynyrd/sweet-home-alabama.toml) | Lynyrd Skynyrd | 1974 | E standard | 2 | Main picking riff and solos: documented<br>Overdubbed rhythm guitars: documented |
| [Freaking Out the Neighborhood](../presets/songs/mac-demarco/freaking-out-the-neighborhood.toml) | Mac DeMarco | 2012 | E standard | 1 | Woozy lead riff: documented |
| [Davidian](../presets/songs/machine-head/davidian.toml) | Machine Head | 1994 | Drop B | 3 | Main riff: documented<br>Flanged effects guitar: documented<br>Solo: estimated |
| [Halo](../presets/songs/machine-head/halo.toml) | Machine Head | 2007 | Drop B | 2 | Verse and chorus riff: reported<br>Harmony lead: estimated |
| [Birds of Fire](../presets/songs/mahavishnu-orchestra/birds-of-fire.toml) | Mahavishnu Orchestra | 1973 | E standard | 2 | Opening arpeggio: estimated<br>Lead: reported |
| [Thunder March](../presets/songs/marty-friedman/thunder-march.toml) | Marty Friedman | 1988 | E standard | 2 | Marching rhythm: reported<br>Melody: reported |
| [Blood and Thunder](../presets/songs/mastodon/blood-and-thunder.toml) | Mastodon | 2004 | D standard | 2 | Main riff: reported<br>Second guitar: estimated |
| [Peace Sells](../presets/songs/megadeth/peace-sells.toml) | Megadeth | 1986 | E standard | 2 | Main riff: documented<br>Solos: estimated |
| [Hangar 18](../presets/songs/megadeth/hangar-18.toml) | Megadeth | 1990 | E standard | 3 | Main riff: documented<br>Friedman's solos: documented<br>Mustaine's solos: estimated |
| [Holy Wars... The Punishment Due](../presets/songs/megadeth/holy-wars.toml) | Megadeth | 1990 | E standard | 2 | Main riffs: reported<br>Marty Friedman's lead sound: reported |
| [Tornado of Souls](../presets/songs/megadeth/tornado-of-souls.toml) | Megadeth | 1990 | E standard | 2 | Main riffs: reported<br>Long solo: reported |
| [Symphony of Destruction](../presets/songs/megadeth/symphony-of-destruction.toml) | Megadeth | 1992 | E standard | 3 | Main riff: reported<br>Picked chords in the chorus: reported<br>Solo: reported |
| [A Tout le Monde](../presets/songs/megadeth/a-tout-le-monde.toml) | Megadeth | 1994 | Eb standard | 3 | Clean verse: estimated<br>Chorus rhythm: estimated<br>Solo: estimated |
| [Evil](../presets/songs/mercyful-fate/evil.toml) | Mercyful Fate | 1983 | E standard | 3 | Main riffs: documented<br>Second guitar: documented<br>Solos: estimated |
| [Bleed](../presets/songs/meshuggah/bleed.toml) | Meshuggah | 2008 | F Bb Eb Ab Db Gb Bb Eb | 2 | Main riff: reported<br>Legato solo: estimated |
| [Seek & Destroy](../presets/songs/metallica/seek-and-destroy.toml) | Metallica | 1983 | E standard | 2 | Main riffs: documented<br>Solos: documented |
| [The Four Horsemen](../presets/songs/metallica/the-four-horsemen.toml) | Metallica | 1983 | E standard | 2 | Main riff: reported<br>Double-tracked solo: documented |
| [Creeping Death](../presets/songs/metallica/creeping-death.toml) | Metallica | 1984 | E standard | 2 | Main riffs: documented<br>Solo: documented |
| [Fade to Black](../presets/songs/metallica/fade-to-black.toml) | Metallica | 1984 | E standard | 6 | Acoustic intro and verse guitar: documented<br>First solo over the acoustic intro: documented<br>Clean arpeggios behind the verses: documented<br>Heavy rhythm guitars: documented<br>Harmonised middle solo: documented<br>Long closing solo: documented |
| [For Whom the Bell Tolls](../presets/songs/metallica/for-whom-the-bell-tolls.toml) | Metallica | 1984 | E standard | 3 | Distorted intro line (a bass on the record): estimated<br>Main riffs and verse chords: documented<br>Lead lines: estimated |
| [The Call of Ktulu](../presets/songs/metallica/the-call-of-ktulu.toml) | Metallica | 1984 | E standard | 3 | Clean introduction: estimated<br>Heavy riff: estimated<br>Solo with wah: documented |
| [Battery](../presets/songs/metallica/battery.toml) | Metallica | 1986 | E standard | 3 | Layered acoustic intro: documented<br>Fast main riff: documented<br>Solo: documented |
| [Master of Puppets](../presets/songs/metallica/master-of-puppets.toml) | Metallica | 1986 | E standard | 5 | Main rhythm (left and right): documented<br>Rhythm layer through the second rig: documented<br>Clean interlude arpeggio: estimated<br>Interlude harmony leads: documented<br>Fast solo: documented |
| [Orion](../presets/songs/metallica/orion.toml) | Metallica | 1986 | E standard | 3 | Main riff: reported<br>Quiet middle section: estimated<br>Harmony leads: documented |
| [Welcome Home (Sanitarium)](../presets/songs/metallica/welcome-home-sanitarium.toml) | Metallica | 1986 | E standard | 5 | Clean picked verses: documented<br>First solo over the clean guitar: documented<br>Heavy rhythm guitars: documented<br>Harmonised second solo: documented<br>Solo with wah: documented |
| [Blackened](../presets/songs/metallica/blackened.toml) | Metallica | 1988 | E standard | 2 | Main riff: documented<br>Solo: documented |
| [One](../presets/songs/metallica/one.toml) | Metallica | 1988 | E standard | 4 | Opening clean guitars: estimated<br>Opening melodic solo: estimated<br>Chorus and double-bass section riffs: documented<br>Fast tapped solo: documented |
| [Enter Sandman](../presets/songs/metallica/enter-sandman.toml) | Metallica | 1991 | E standard | 3 | Intro clean picking: estimated<br>Main riff, three stacked takes: documented<br>Solo with wah: documented |
| [Nothing Else Matters](../presets/songs/metallica/nothing-else-matters.toml) | Metallica | 1991 | E standard | 4 | Clean fingerpicked intro and verses: reported<br>Falling clean figure with reverb: reported<br>Distorted chords: documented<br>Solo: documented |
| [Sad But True](../presets/songs/metallica/sad-but-true.toml) | Metallica | 1991 | D standard | 3 | Main riff: reported<br>Baritone layer under the riff: reported<br>Solo with wah: reported |
| [The Unforgiven](../presets/songs/metallica/the-unforgiven.toml) | Metallica | 1991 | E standard | 4 | Nylon-string guitar: reported<br>Distorted verse guitar: reported<br>Clean chorus guitar: documented<br>Solo: documented |
| [Wherever I May Roam](../presets/songs/metallica/wherever-i-may-roam.toml) | Metallica | 1991 | E standard | 3 | Electric sitar intro: reported<br>Main riffs: documented<br>Solos: documented |
| [Hero of the Day](../presets/songs/metallica/hero-of-the-day.toml) | Metallica | 1996 | Eb standard | 2 | Clean theme: documented<br>Heavy middle part: documented |
| [Fuel](../presets/songs/metallica/fuel.toml) | Metallica | 1997 | Eb standard | 2 | Main riff: estimated<br>Solo: documented |
| [Whiskey in the Jar](../presets/songs/metallica/whiskey-in-the-jar.toml) | Metallica | 1998 | D standard | 3 | Rhythm guitars: reported<br>Lead melody: estimated<br>Solo: estimated |
| [Moth into Flame](../presets/songs/metallica/moth-into-flame.toml) | Metallica | 2016 | E standard | 3 | Main riff: estimated<br>Harmony lead theme: estimated<br>Solo with wah: estimated |
| [Beat It](../presets/songs/michael-jackson/beat-it.toml) | Michael Jackson | 1982 | Eb standard | 2 | Main riff: documented<br>Solo: estimated |
| [Black or White](../presets/songs/michael-jackson/black-or-white.toml) | Michael Jackson | 1991 | E standard | 4 | Main riff: documented<br>Slammed acoustic: documented<br>Funk part in the rap: documented<br>Heavy guitars in the bridge: documented |
| [Chromazone](../presets/songs/mike-stern/chromazone.toml) | Mike Stern | 1988 | E standard | 2 | Theme with chorus: reported<br>Overdriven solo: reported |
| [Shout at the Devil](../presets/songs/motley-crue/shout-at-the-devil.toml) | Mötley Crüe | 1983 | D standard | 2 | Main riff: reported<br>Solo: estimated |
| [Dr. Feelgood](../presets/songs/motley-crue/dr-feelgood.toml) | Mötley Crüe | 1989 | D standard | 2 | Main riff: documented<br>Solo: estimated |
| [Kickstart My Heart](../presets/songs/motley-crue/kickstart-my-heart.toml) | Mötley Crüe | 1989 | D standard | 3 | Main riff: documented<br>Motorbike introduction: estimated<br>Talk box solo: documented |
| [Ace of Spades](../presets/songs/motorhead/ace-of-spades.toml) | Motörhead | 1980 | Eb standard | 2 | Main riff: reported<br>Solo: reported |
| [Addicted to That Rush](../presets/songs/mr-big/addicted-to-that-rush.toml) | Mr. Big | 1989 | E standard | 3 | Opening tapping duel: estimated<br>Main groove: estimated<br>Solo: estimated |
| [Daddy, Brother, Lover, Little Boy](../presets/songs/mr-big/daddy-brother-lover-little-boy.toml) | Mr. Big | 1991 | E standard | 2 | Main riff: estimated<br>Cordless drill solo: estimated |
| [Plug In Baby](../presets/songs/muse/plug-in-baby.toml) | Muse | 2001 | E standard | 2 | Main riff: reported<br>Verse and chorus chords: estimated |
| [Only Shallow](../presets/songs/my-bloody-valentine/only-shallow.toml) | My Bloody Valentine | 1991 | E B E F# B E | 2 | Bending main riff, layered: documented<br>Reverse-reverb overdub: documented |
| [Cinnamon Girl](../presets/songs/neil-young/cinnamon-girl.toml) | Neil Young & Crazy Horse | 1969 | Double drop D | 2 | Fat riff: estimated<br>Second guitar: estimated |
| [Hey Hey, My My (Into the Black)](../presets/songs/neil-young/hey-hey-my-my.toml) | Neil Young & Crazy Horse | 1979 | E standard | 1 | Torn, collapsing riff: reported |
| [This Godless Endeavor](../presets/songs/nevermore/this-godless-endeavor.toml) | Nevermore | 2005 | Bb Eb Ab Db Gb Bb Eb | 3 | Main riffs: reported<br>Neoclassical solo: reported<br>Quiet introduction: estimated |
| [Personality Crisis](../presets/songs/new-york-dolls/personality-crisis.toml) | New York Dolls | 1973 | E standard | 2 | Loose rhythm: documented<br>Wailing lead: documented |
| [Come As You Are](../presets/songs/nirvana/come-as-you-are.toml) | Nirvana | 1991 | D standard | 3 | Watery main riff: documented<br>Loud chorus guitars: reported<br>Solo: estimated |
| [Smells Like Teen Spirit](../presets/songs/nirvana/smells-like-teen-spirit.toml) | Nirvana | 1991 | E standard | 5 | Intro clean strum: reported<br>Verse two-note line: reported<br>Pre-chorus, distortion and chorus together: reported<br>Chorus power chords (double-track and pan): reported<br>Solo: reported |
| [Heart-Shaped Box](../presets/songs/nirvana/heart-shaped-box.toml) | Nirvana | 1993 | Db Ab Db Gb Bb Eb | 3 | Eerie clean verse: reported<br>Bursting chorus: reported<br>Wobbling solo: reported |
| [Spirit in the Sky](../presets/songs/norman-greenbaum/spirit-in-the-sky.toml) | Norman Greenbaum | 1969 | E standard | 2 | Buzzing fuzz riff: documented<br>Beeping lead lines: estimated |
| [Supersonic](../presets/songs/oasis/supersonic.toml) | Oasis | 1994 | E standard | 2 | Lead riff and solo: reported<br>Barre-chord rhythm: reported |
| [Champagne Supernova](../presets/songs/oasis/champagne-supernova.toml) | Oasis | 1995 | E standard | 4 | Acoustic opening: estimated<br>Bowed-sounding layers: documented<br>Big rhythm chords: documented<br>Solo: documented |
| [Wonderwall](../presets/songs/oasis/wonderwall.toml) | Oasis | 1995 | E standard, capo 2 | 1 | Strummed acoustic, layered: documented |
| [Windowpane](../presets/songs/opeth/windowpane.toml) | Opeth | 2003 | E standard, capo 2 | 2 | Clean arpeggios: estimated<br>Solo: estimated |
| [Ghost of Perdition](../presets/songs/opeth/ghost-of-perdition.toml) | Opeth | 2005 | D A D F A E | 4 | Quiet opening chords: estimated<br>Heavy riffs: estimated<br>Acoustic sections: estimated<br>Lead lines and solo: estimated |
| [(Sittin' On) The Dock of the Bay](../presets/songs/otis-redding/dock-of-the-bay.toml) | Otis Redding | 1968 | E standard | 1 | Chords and answering fills: documented |
| [Crazy Train](../presets/songs/ozzy-osbourne/crazy-train.toml) | Ozzy Osbourne | 1980 | E standard | 3 | Main riff, centre guitar: reported<br>Doubled rhythm at the sides: reported<br>Solo, triple-tracked: documented |
| [Mr. Crowley](../presets/songs/ozzy-osbourne/mr-crowley.toml) | Ozzy Osbourne | 1980 | E standard | 3 | Rhythm guitar: estimated<br>First solo: documented<br>Outro solo: documented |
| [Suicide Solution](../presets/songs/ozzy-osbourne/suicide-solution.toml) | Ozzy Osbourne | 1980 | E standard | 2 | Main riff: estimated<br>Fills and harmonics: estimated |
| [Diary of a Madman](../presets/songs/ozzy-osbourne/diary-of-a-madman.toml) | Ozzy Osbourne | 1981 | Eb standard | 3 | Classical introduction: estimated<br>Heavy riff: reported<br>Solo: documented |
| [Over the Mountain](../presets/songs/ozzy-osbourne/over-the-mountain.toml) | Ozzy Osbourne | 1981 | Eb standard | 2 | Main riff: reported<br>Solo: reported |
| [Bark at the Moon](../presets/songs/ozzy-osbourne/bark-at-the-moon.toml) | Ozzy Osbourne | 1983 | E standard | 2 | Main riff: estimated<br>Solos: estimated |
| [Miracle Man](../presets/songs/ozzy-osbourne/miracle-man.toml) | Ozzy Osbourne | 1988 | Eb standard | 2 | Main riff: reported<br>Solo: reported |
| [No More Tears](../presets/songs/ozzy-osbourne/no-more-tears.toml) | Ozzy Osbourne | 1991 | Drop C# | 2 | Heavy rhythm: reported<br>Solo: reported |
| [Cemetery Gates](../presets/songs/pantera/cemetery-gates.toml) | Pantera | 1990 | E standard | 4 | Acoustic intro: reported<br>Quiet lead over the acoustic guitar: estimated<br>Heavy rhythm guitars: reported<br>Solo and closing screams: documented |
| [Cowboys from Hell](../presets/songs/pantera/cowboys-from-hell.toml) | Pantera | 1990 | E standard | 2 | Main riffs: reported<br>Solo: documented |
| [This Love](../presets/songs/pantera/this-love.toml) | Pantera | 1992 | Eb standard | 3 | Clean verse: estimated<br>Heavy chorus riff: reported<br>Solo: reported |
| [Walk](../presets/songs/pantera/walk.toml) | Pantera | 1992 | D standard | 2 | Main riff, three tight takes: documented<br>Solo: reported |
| [Floods](../presets/songs/pantera/floods.toml) | Pantera | 1996 | C# standard | 4 | Clean arpeggios: estimated<br>Heavy riff: reported<br>Solo: reported<br>Closing guitar figure: estimated |
| [Carrion](../presets/songs/parkway-drive/carrion.toml) | Parkway Drive | 2007 | Drop B | 2 | Opening lead melody: estimated<br>Verse and breakdown: estimated |
| [Alive](../presets/songs/pearl-jam/alive.toml) | Pearl Jam | 1991 | E standard | 2 | Main riff and rhythm: reported<br>Closing solo: reported |
| [Even Flow](../presets/songs/pearl-jam/even-flow.toml) | Pearl Jam | 1991 | E standard; Open D (riff) | 2 | Heavy groove riff: reported<br>Wah-soaked lead: reported |
| [Shine On You Crazy Diamond (Parts I-V)](../presets/songs/pink-floyd/shine-on-you-crazy-diamond.toml) | Pink Floyd | 1975 | E standard | 3 | Opening clean solos: reported<br>Four-note theme: reported<br>Driven solos and outro theme: reported |
| [Another Brick in the Wall, Part 2](../presets/songs/pink-floyd/another-brick-in-the-wall-part-2.toml) | Pink Floyd | 1979 | E standard | 3 | Clean rhythm, doubled: reported<br>Distorted fills: reported<br>Solo: reported |
| [Comfortably Numb](../presets/songs/pink-floyd/comfortably-numb.toml) | Pink Floyd | 1979 | E standard; Nashville tuning (chorus-acoustic) | 5 | Intro and verse pedal steel swells: reported<br>Chorus strummed acoustic (high strung): reported<br>Chorus and solo power chords: reported<br>First solo: reported<br>Second solo and outro: reported |
| [Run Like Hell](../presets/songs/pink-floyd/run-like-hell.toml) | Pink Floyd | 1979 | Drop D | 1 | Echo rhythm, layered: reported |
| [Where Is My Mind?](../presets/songs/pixies/where-is-my-mind.toml) | Pixies | 1988 | E standard | 3 | Simple haunting line: documented<br>Strummed acoustic: estimated<br>Rough chorus chords: documented |
| [Monkey Gone to Heaven](../presets/songs/pixies/monkey-gone-to-heaven.toml) | Pixies | 1989 | E standard | 2 | Rhythm guitar: documented<br>Lead guitar: documented |
| [G.O.A.T.](../presets/songs/polyphia/g-o-a-t.toml) | Polyphia | 2018 | E standard | 2 | Main riff: documented<br>Second guitar: estimated |
| [Playing God](../presets/songs/polyphia/playing-god.toml) | Polyphia | 2022 | E standard | 2 | Nylon-string lead: documented<br>Second nylon guitar: estimated |
| [Trains](../presets/songs/porcupine-tree/trains.toml) | Porcupine Tree | 2002 | E standard; capo 5 (acoustic) | 3 | Main acoustic guitar: documented<br>Electric chorus guitar: estimated<br>Slide-like lead: estimated |
| [Purple Rain](../presets/songs/prince/purple-rain.toml) | Prince and the Revolution | 1984 | E standard | 2 | Opening chords: documented<br>Closing solo: reported |
| [Kiss](../presets/songs/prince/kiss.toml) | Prince and the Revolution | 1986 | E standard | 2 | Dry funk lick and break: documented<br>Chopped acoustic chords: documented |
| [Common People](../presets/songs/pulp/common-people.toml) | Pulp | 1995 | E standard | 3 | Rising electric rhythm: documented<br>Jangling layer: estimated<br>Acoustic that glues it together: documented |
| [Bohemian Rhapsody](../presets/songs/queen/bohemian-rhapsody.toml) | Queen | 1975 | E standard | 7 | Ballad clean guitar under the piano: reported<br>Second verse, driven chords and swells: reported<br>Guitar solo before the opera section: documented<br>Hard rock section, main riff: documented<br>Fast panned runs after the riff: estimated<br>Outro harmony guitars: estimated<br>Outro soft closing phrases: estimated |
| [Tie Your Mother Down](../presets/songs/queen/tie-your-mother-down.toml) | Queen | 1976 | E standard | 2 | Main riff and rhythm: reported<br>Solo and slide lines: reported |
| [No One Knows](../presets/songs/queens-of-the-stone-age/no-one-knows.toml) | Queens of the Stone Age | 2002 | C standard | 2 | Main riff: reported<br>Chorus layer: reported |
| [Eyes of a Stranger](../presets/songs/queensryche/eyes-of-a-stranger.toml) | Queensrÿche | 1988 | E standard | 3 | Main riff: estimated<br>Clean verse guitar: estimated<br>Harmony solo: estimated |
| [Metal Health (Bang Your Head)](../presets/songs/quiet-riot/metal-health-bang-your-head.toml) | Quiet Riot | 1983 | E standard | 2 | Main riff: estimated<br>Solo: estimated |
| [Radio Free Europe](../presets/songs/r-e-m/radio-free-europe.toml) | R.E.M. | 1983 | E standard | 2 | Picked verse and bright chords: documented<br>Compressed overdub: documented |
| [Scarified](../presets/songs/racer-x/scarified.toml) | Racer X | 1987 | Eb standard | 3 | Rhythm guitar: estimated<br>Twin lead lines: estimated<br>Solo: estimated |
| [Technical Difficulties](../presets/songs/racer-x/technical-difficulties.toml) | Racer X | 1999 | E standard | 2 | Main riff and runs: estimated<br>Solo: estimated |
| [Creep](../presets/songs/radiohead/creep.toml) | Radiohead | 1992 | E standard | 3 | Clean arpeggios: estimated<br>Muted stabs and loud chorus: reported<br>High tremolo-picked solo: reported |
| [My Iron Lung](../presets/songs/radiohead/my-iron-lung.toml) | Radiohead | 1994 | E G D G B D | 2 | Octave-up melody: reported<br>Loud sections: reported |
| [Paranoid Android](../presets/songs/radiohead/paranoid-android.toml) | Radiohead | 1997 | E standard | 3 | Picked opening: estimated<br>Heavy riff: reported<br>Shrieking solo: reported |
| [Killing in the Name](../presets/songs/rage-against-the-machine/killing-in-the-name.toml) | Rage Against the Machine | 1992 | Drop D | 3 | Main riffs: reported<br>Les Paul backing track: documented<br>Solo with pitch pedal: reported |
| [Man on the Silver Mountain](../presets/songs/rainbow/man-on-the-silver-mountain.toml) | Rainbow | 1975 | E standard | 2 | Main riff: documented<br>Slide and lead solo: documented |
| [Stargazer](../presets/songs/rainbow/stargazer.toml) | Rainbow | 1976 | E standard | 3 | Main riff: documented<br>Solo: documented<br>Slide parts: estimated |
| [Gates of Babylon](../presets/songs/rainbow/gates-of-babylon.toml) | Rainbow | 1978 | E standard | 2 | Oriental riff: estimated<br>Solo: documented |
| [Kill the King](../presets/songs/rainbow/kill-the-king.toml) | Rainbow | 1978 | E standard | 2 | Fast riff: estimated<br>Solo: documented |
| [Du hast](../presets/songs/rammstein/du-hast.toml) | Rammstein | 1997 | E standard | 2 | Main riff, tube amp layer: reported<br>Main riff, direct layer: reported |
| [Sonne](../presets/songs/rammstein/sonne.toml) | Rammstein | 2001 | Drop D | 2 | Main riff: estimated<br>Melody guitar: estimated |
| [Blitzkrieg Bop](../presets/songs/ramones/blitzkrieg-bop.toml) | Ramones | 1976 | E standard | 1 | Down-stroke guitar: documented |
| [Round and Round](../presets/songs/ratt/round-and-round.toml) | Ratt | 1984 | Eb standard | 2 | Main riff: reported<br>Solo with harmony ending: estimated |
| [Under the Bridge](../presets/songs/red-hot-chili-peppers/under-the-bridge.toml) | Red Hot Chili Peppers | 1991 | E standard | 2 | Intro and verse: documented<br>Chorus chords: estimated |
| [Californication](../presets/songs/red-hot-chili-peppers/californication.toml) | Red Hot Chili Peppers | 1999 | E standard | 2 | Hollow verse picking: reported<br>Fragile solo: reported |
| [Otherside](../presets/songs/red-hot-chili-peppers/otherside.toml) | Red Hot Chili Peppers | 1999 | E standard | 2 | Verse and chorus guitar: documented<br>Breakdown and solo: documented |
| [Scar Tissue](../presets/songs/red-hot-chili-peppers/scar-tissue.toml) | Red Hot Chili Peppers | 1999 | E standard | 3 | Main two-note riff: documented<br>First slide solo: documented<br>Second slide solo with fuzz: documented |
| [Can't Stop](../presets/songs/red-hot-chili-peppers/cant-stop.toml) | Red Hot Chili Peppers | 2002 | E standard | 2 | Percussive riff: reported<br>Ringing chorus chords: estimated |
| [Snow (Hey Oh)](../presets/songs/red-hot-chili-peppers/snow-hey-oh.toml) | Red Hot Chili Peppers | 2006 | E standard | 2 | Running riff: reported<br>Organ-like octave layer: reported |
| [Bridge of Sighs](../presets/songs/robin-trower/bridge-of-sighs.toml) | Robin Trower | 1974 | E standard | 2 | Main riff and lead: reported<br>Overdubbed echo riff near the end: reported |
| [Oh, Pretty Woman](../presets/songs/roy-orbison/oh-pretty-woman.toml) | Roy Orbison | 1964 | E standard | 3 | Stacked riff: documented<br>Fatter second riff guitar: documented<br>Acoustic rhythm: estimated |
| [La Villa Strangiato](../presets/songs/rush/la-villa-strangiato.toml) | Rush | 1978 | E standard | 3 | Volume swells and clean parts: documented<br>Slow building solo: documented<br>Main theme and riffs: documented |
| [Limelight](../presets/songs/rush/limelight.toml) | Rush | 1981 | E standard | 2 | Main riff: documented<br>Solo: documented |
| [Red Barchetta](../presets/songs/rush/red-barchetta.toml) | Rush | 1981 | E standard | 2 | Rhythm, harmonics and chorus chords: reported<br>Solo: reported |
| [Tom Sawyer](../presets/songs/rush/tom-sawyer.toml) | Rush | 1981 | E standard | 2 | Main riff and chords: documented<br>Solo: documented |
| [Soul Man](../presets/songs/sam-and-dave/soul-man.toml) | Sam & Dave | 1967 | E standard | 1 | Sliding licks and chops: reported |
| [Black Magic Woman / Gypsy Queen](../presets/songs/santana/black-magic-woman.toml) | Santana | 1970 | E standard | 3 | Sustaining lead: reported<br>Minor chord rhythm: estimated<br>Fast Gypsy Queen riffing: reported |
| [Samba Pa Ti](../presets/songs/santana/samba-pa-ti.toml) | Santana | 1970 | E standard | 2 | Tender melody: documented<br>Livelier second half: estimated |
| [Hall of the Mountain King](../presets/songs/savatage/hall-of-the-mountain-king.toml) | Savatage | 1987 | C G C F A D | 2 | Main riff: estimated<br>Solo: estimated |
| [The Sails of Charon](../presets/songs/scorpions/the-sails-of-charon.toml) | Scorpions | 1977 | Eb standard | 2 | Main riff: reported<br>Lead with fixed wah: reported |
| [No One Like You](../presets/songs/scorpions/no-one-like-you.toml) | Scorpions | 1982 | E standard | 3 | Harmony lead theme: estimated<br>Verse arpeggios: estimated<br>Chorus rhythm: reported |
| [Rock You Like a Hurricane](../presets/songs/scorpions/rock-you-like-a-hurricane.toml) | Scorpions | 1984 | E standard | 2 | Main riff: documented<br>Solos: reported |
| [Refuse/Resist](../presets/songs/sepultura/refuse-resist.toml) | Sepultura | 1993 | D standard | 2 | Main riff: reported<br>Solo: estimated |
| [Roots Bloody Roots](../presets/songs/sepultura/roots-bloody-roots.toml) | Sepultura | 1996 | B standard | 2 | Main riff: estimated<br>Swirling effects guitar: estimated |
| [Anarchy in the U.K.](../presets/songs/sex-pistols/anarchy-in-the-u-k.toml) | Sex Pistols | 1976 | E standard | 3 | Rhythm track 1: documented<br>Rhythm track 2: documented<br>Solo and feedback fills: reported |
| [Spellbound](../presets/songs/siouxsie-and-the-banshees/spellbound.toml) | Siouxsie and the Banshees | 1981 | E standard | 2 | Whirling picked riff: reported<br>Rushing acoustic strum: estimated |
| [18 and Life](../presets/songs/skid-row/18-and-life.toml) | Skid Row | 1989 | E standard | 3 | Clean arpeggios: estimated<br>Heavy chorus rhythm: estimated<br>Solo: estimated |
| [Angel of Death](../presets/songs/slayer/angel-of-death.toml) | Slayer | 1986 | Eb standard | 3 | Main riffs: reported<br>Kerry King's leads: reported<br>Jeff Hanneman's leads: reported |
| [Raining Blood](../presets/songs/slayer/raining-blood.toml) | Slayer | 1986 | Eb standard | 2 | Kerry King's guitar: reported<br>Jeff Hanneman's guitar: reported |
| [South of Heaven](../presets/songs/slayer/south-of-heaven.toml) | Slayer | 1988 | Eb standard | 2 | Opening and main riff: estimated<br>Solos: estimated |
| [Seasons in the Abyss](../presets/songs/slayer/seasons-in-the-abyss.toml) | Slayer | 1990 | Eb standard | 3 | Clean introduction: estimated<br>Main riff: estimated<br>Solo: estimated |
| [Wait and Bleed](../presets/songs/slipknot/wait-and-bleed.toml) | Slipknot | 1999 | Drop B | 3 | Main riff: documented<br>Second rhythm guitar: documented<br>Verse figure: estimated |
| [Before I Forget](../presets/songs/slipknot/before-i-forget.toml) | Slipknot | 2004 | Drop B | 2 | Main riff: reported<br>Second rhythm guitar: reported |
| [Duality](../presets/songs/slipknot/duality.toml) | Slipknot | 2004 | Drop B | 2 | Jim Root's rhythm guitar: reported<br>Mick Thomson's rhythm guitar: reported |
| [Psychosocial](../presets/songs/slipknot/psychosocial.toml) | Slipknot | 2008 | Drop A | 3 | Jim Root's rhythm guitar: documented<br>Mick Thomson's rhythm guitar: documented<br>Solo: documented |
| [Teen Age Riot](../presets/songs/sonic-youth/teen-age-riot.toml) | Sonic Youth | 1988 | G A B D E G | 2 | Ringing main riff: reported<br>Answering guitar: estimated |
| [Black Hole Sun](../presets/songs/soundgarden/black-hole-sun.toml) | Soundgarden | 1994 | Drop D | 3 | Verse arpeggio through the rotating speaker: reported<br>Chorus rhythm: reported<br>Solo: estimated |
| [Rockin' All Over the World](../presets/songs/status-quo/rockin-all-over-the-world.toml) | Status Quo | 1977 | E standard | 3 | Tight boogie rhythm: estimated<br>Looser second rhythm: estimated<br>Slide at the end: estimated |
| [Reelin' in the Years](../presets/songs/steely-dan/reelin-in-the-years.toml) | Steely Dan | 1972 | E standard | 2 | Intro and main solo: documented<br>Rhythm guitar: estimated |
| [Eugene's Trick Bag](../presets/songs/steve-vai/eugenes-trick-bag.toml) | Steve Vai | 1986 | E standard | 2 | Classical duel piece: documented<br>Arpeggio section on the neck pickup: documented |
| [For the Love of God](../presets/songs/steve-vai/for-the-love-of-god.toml) | Steve Vai | 1990 | E standard | 2 | Main theme: documented<br>Climax with wah: documented |
| [Tender Surrender](../presets/songs/steve-vai/tender-surrender.toml) | Steve Vai | 1995 | E standard | 2 | Soft octave theme: estimated<br>Screaming lead: estimated |
| [Pride and Joy](../presets/songs/stevie-ray-vaughan/pride-and-joy.toml) | Stevie Ray Vaughan and Double Trouble | 1983 | Eb standard | 2 | Shuffle rhythm, verses and first solo: reported<br>Second solo and outro: reported |
| [Couldn't Stand the Weather](../presets/songs/stevie-ray-vaughan/couldnt-stand-the-weather.toml) | Stevie Ray Vaughan and Double Trouble | 1984 | Eb standard | 2 | Funky riff and rhythm: reported<br>Solo: reported |
| [Plush](../presets/songs/stone-temple-pilots/plush.toml) | Stone Temple Pilots | 1992 | E standard | 3 | Swirling verse chords: reported<br>Thick chorus rhythm: reported<br>Melodic lead: estimated |
| [Black Diamond](../presets/songs/stratovarius/black-diamond.toml) | Stratovarius | 1997 | Eb standard | 2 | Fast power metal rhythm: estimated<br>Solo: estimated |
| [Hunting High and Low](../presets/songs/stratovarius/hunting-high-and-low.toml) | Stratovarius | 2000 | Eb standard | 3 | Verse and chorus rhythm: estimated<br>Clean verse guitar: estimated<br>Solo: estimated |
| [Rock This Town](../presets/songs/stray-cats/rock-this-town.toml) | Stray Cats | 1981 | E standard | 2 | Rhythm, fills and solos (one guitar): reported<br>Stage version through a brown-face amp: reported |
| [Of Sins and Shadows](../presets/songs/symphony-x/of-sins-and-shadows.toml) | Symphony X | 1996 | E standard | 2 | Opening riff and verse: documented<br>Solo: documented |
| [Sea of Lies](../presets/songs/symphony-x/sea-of-lies.toml) | Symphony X | 1996 | D standard | 2 | Main riff: documented<br>Solo: estimated |
| [Inferno (Unleash the Fire)](../presets/songs/symphony-x/inferno-unleash-the-fire.toml) | Symphony X | 2002 | D standard | 3 | Main riff: documented<br>Solo: documented<br>Clean passages: documented |
| [Set the World on Fire (The Lie of Lies)](../presets/songs/symphony-x/set-the-world-on-fire-the-lie-of-lies.toml) | Symphony X | 2007 | D standard | 2 | Main riff: documented<br>Solo: documented |
| [Chop Suey!](../presets/songs/system-of-a-down/chop-suey.toml) | System of a Down | 2001 | Drop C | 2 | Quiet picking: estimated<br>Heavy riffs: reported |
| [Toxicity](../presets/songs/system-of-a-down/toxicity.toml) | System of a Down | 2001 | Drop C | 3 | Clean picked verses: estimated<br>Heavy riffs, Mesa/Boogie layer: documented<br>Heavy riffs, Marshall layer: documented |
| [B.Y.O.B.](../presets/songs/system-of-a-down/b-y-o-b.toml) | System of a Down | 2005 | Drop C# | 2 | Fast and heavy riffs: reported<br>Cleaner chorus guitar: reported |
| [Get It On](../presets/songs/t-rex/get-it-on.toml) | T. Rex | 1971 | E standard | 2 | Chugging boogie: estimated<br>Answering licks: estimated |
| [Telegram Sam](../presets/songs/t-rex/telegram-sam.toml) | T. Rex | 1972 | E standard | 1 | Swaggering riff: documented |
| [Marquee Moon](../presets/songs/television/marquee-moon.toml) | Television | 1977 | E standard | 2 | Trilling rhythm and long solo: reported<br>Double-stop riff and first solo: reported |
| [Hunger Strike](../presets/songs/temple-of-the-dog/hunger-strike.toml) | Temple of the Dog | 1991 | E standard | 3 | Clean picked figure: documented<br>Heavy choruses: estimated<br>Lead lines: estimated |
| [Into the Pit](../presets/songs/testament/into-the-pit.toml) | Testament | 1988 | E standard | 2 | Main riff: estimated<br>Solo: estimated |
| [Statesboro Blues](../presets/songs/the-allman-brothers-band/statesboro-blues.toml) | The Allman Brothers Band | 1971 | E standard; Open E (slide) | 2 | Slide lead: reported<br>Rhythm and second lead: reported |
| [Jessica](../presets/songs/the-allman-brothers-band/jessica.toml) | The Allman Brothers Band | 1973 | E standard | 3 | Cheerful melody and solo: estimated<br>Harmony line: estimated<br>Rolling acoustic rhythm: estimated |
| [The House of the Rising Sun](../presets/songs/the-animals/house-of-the-rising-sun.toml) | The Animals | 1964 | E standard | 1 | Rolling arpeggios: reported |
| [Rock Lobster](../presets/songs/the-b-52s/rock-lobster.toml) | The B-52's | 1979 | E standard | 1 | Spy-surf riff: reported |
| [Surfin' U.S.A.](../presets/songs/the-beach-boys/surfin-usa.toml) | The Beach Boys | 1963 | Eb standard | 2 | Reverb-drenched intro and fills: estimated<br>Rock and roll rhythm: estimated |
| [A Hard Day's Night](../presets/songs/the-beatles/a-hard-days-night.toml) | The Beatles | 1964 | E standard | 3 | 12-string rhythm and first chord: reported<br>Fast solo: reported<br>Electro-acoustic rhythm: reported |
| [I Feel Fine](../presets/songs/the-beatles/i-feel-fine.toml) | The Beatles | 1964 | E standard | 2 | Bright riff: reported<br>Darker riff and feedback: reported |
| [Ticket to Ride](../presets/songs/the-beatles/ticket-to-ride.toml) | The Beatles | 1965 | E standard | 3 | 12-string riff: reported<br>Fills and ending lead: reported<br>Steady rhythm: reported |
| [Taxman](../presets/songs/the-beatles/taxman.toml) | The Beatles | 1966 | E standard | 2 | Chopped chords: reported<br>Wild solo: reported |
| [Revolution](../presets/songs/the-beatles/revolution.toml) | The Beatles | 1968 | E standard | 2 | Distorted guitar 1: documented<br>Distorted guitar 2: documented |
| [While My Guitar Gently Weeps](../presets/songs/the-beatles/while-my-guitar-gently-weeps.toml) | The Beatles | 1968 | E standard | 3 | Acoustic rhythm: documented<br>Lead guitar: documented<br>Electric rhythm: estimated |
| [Something](../presets/songs/the-beatles/something.toml) | The Beatles | 1969 | E standard | 2 | Gliding lead: reported<br>Soft picked chords: estimated |
| [Lonely Boy](../presets/songs/the-black-keys/lonely-boy.toml) | The Black Keys | 2011 | E standard | 1 | Main riff: documented |
| [Mr. Tambourine Man](../presets/songs/the-byrds/mr-tambourine-man.toml) | The Byrds | 1965 | E standard | 1 | 12-string intro and rhythm: documented |
| [Touch and Go](../presets/songs/the-cars/touch-and-go.toml) | The Cars | 1980 | E standard | 3 | Chorus arpeggios, doubled: reported<br>12-string chords with echo: reported<br>Solo: reported |
| [Pipeline](../presets/songs/the-chantays/pipeline.toml) | The Chantays | 1962 | E standard | 2 | Rolling low rhythm: estimated<br>Distant lead: estimated |
| [White Riot](../presets/songs/the-clash/white-riot.toml) | The Clash | 1977 | E standard | 2 | Furious rhythm: documented<br>Overdubbed riffs: estimated |
| [London Calling](../presets/songs/the-clash/london-calling.toml) | The Clash | 1979 | E standard | 2 | Stabbing minor chords: reported<br>Echoing lead and solo: reported |
| [Linger](../presets/songs/the-cranberries/linger.toml) | The Cranberries | 1993 | E standard | 3 | Soft electric chords: documented<br>Chorused picking: documented<br>Acoustic rhythm: documented |
| [Zombie](../presets/songs/the-cranberries/zombie.toml) | The Cranberries | 1994 | E standard | 3 | Quiet verse chords: estimated<br>Distorted chorus guitars: documented<br>Lead melody: documented |
| [She Sells Sanctuary](../presets/songs/the-cult/she-sells-sanctuary.toml) | The Cult | 1985 | E standard | 2 | Swirling intro and riff: documented<br>Driving rhythm: documented |
| [Fire Woman](../presets/songs/the-cult/fire-woman.toml) | The Cult | 1989 | E standard | 3 | Introduction with echo: reported<br>Main riff: reported<br>Solo with wah: reported |
| [A Forest](../presets/songs/the-cure/a-forest.toml) | The Cure | 1980 | E standard | 2 | Flanged picked chords: documented<br>Doubled lead line at the end: documented |
| [Love Me Two Times](../presets/songs/the-doors/love-me-two-times.toml) | The Doors | 1967 | E standard | 1 | Blues riff: reported |
| [American Woman](../presets/songs/the-guess-who/american-woman.toml) | The Guess Who | 1970 | E standard | 2 | Smooth, endless lead: documented<br>Crunchy riff: documented |
| [That Lady](../presets/songs/the-isley-brothers/that-lady.toml) | The Isley Brothers | 1973 | E standard | 2 | Swirling fuzz lead: reported<br>Clean funk rhythm: reported |
| [The Eton Rifles](../presets/songs/the-jam/the-eton-rifles.toml) | The Jam | 1979 | E standard | 2 | Slashing rhythm: documented<br>Harmony and doubled parts: estimated |
| [Mr. Brightside](../presets/songs/the-killers/mr-brightside.toml) | The Killers | 2003 | Eb standard | 2 | Picked main riff: documented<br>Chorus chords: estimated |
| [You Really Got Me](../presets/songs/the-kinks/you-really-got-me.toml) | The Kinks | 1964 | E standard | 2 | Distorted riff: documented<br>Solo: documented |
| [My Sharona](../presets/songs/the-knack/my-sharona.toml) | The Knack | 1979 | E standard | 2 | Octave riff and rhythm: documented<br>Long solo, two layers: documented |
| [Cissy Strut](../presets/songs/the-meters/cissy-strut.toml) | The Meters | 1969 | E standard | 2 | Greasy unison riff: reported<br>Tight ninth-chord chops: estimated |
| [Another Girl, Another Planet](../presets/songs/the-only-ones/another-girl-another-planet.toml) | The Only Ones | 1978 | E standard | 3 | Intro lead and solo: documented<br>Harmony over the intro: estimated<br>Strummed rhythm: documented |
| [Message in a Bottle](../presets/songs/the-police/message-in-a-bottle.toml) | The Police | 1979 | E standard | 2 | Stretching arpeggio riff: documented<br>Harmony on top: documented |
| [Walking on the Moon](../presets/songs/the-police/walking-on-the-moon.toml) | The Police | 1979 | E standard | 1 | Ringing chord stabs with echo: reported |
| [Every Breath You Take](../presets/songs/the-police/every-breath-you-take.toml) | The Police | 1983 | E standard | 2 | Muted arpeggio: documented<br>Guitar synth swells: documented |
| [Back on the Chain Gang](../presets/songs/the-pretenders/back-on-the-chain-gang.toml) | The Pretenders | 1982 | E standard | 3 | Ringing rhythm and picking: documented<br>12-string layer: estimated<br>Solo: documented |
| [(I Can't Get No) Satisfaction](../presets/songs/the-rolling-stones/satisfaction.toml) | The Rolling Stones | 1965 | E standard | 2 | Fuzz riff: reported<br>Clean electric chords: estimated |
| [Jumpin' Jack Flash](../presets/songs/the-rolling-stones/jumpin-jack-flash.toml) | The Rolling Stones | 1968 | E standard; Open D (cassette-acoustic) | 3 | Overloaded acoustic riff: documented<br>Electric rhythm: estimated<br>Lead fills: estimated |
| [Sympathy for the Devil](../presets/songs/the-rolling-stones/sympathy-for-the-devil.toml) | The Rolling Stones | 1968 | E standard | 1 | Sharp, spiky solo: reported |
| [Gimme Shelter](../presets/songs/the-rolling-stones/gimme-shelter.toml) | The Rolling Stones | 1969 | Open E; E standard (lead) | 2 | Intro and chord guitar: reported<br>Lead lines: estimated |
| [Brown Sugar](../presets/songs/the-rolling-stones/brown-sugar.toml) | The Rolling Stones | 1971 | Open G; E standard (second) | 2 | Open-tuned riff: reported<br>Second guitar: estimated |
| [Can't You Hear Me Knocking](../presets/songs/the-rolling-stones/cant-you-hear-me-knocking.toml) | The Rolling Stones | 1971 | Open G; E standard (outro-lead) | 2 | Biting opening riff: reported<br>Long Latin-flavoured solo: reported |
| [Start Me Up](../presets/songs/the-rolling-stones/start-me-up.toml) | The Rolling Stones | 1981 | E standard; Open G (riff) | 2 | Main riff: documented<br>Second guitar: documented |
| [Apache](../presets/songs/the-shadows/apache.toml) | The Shadows | 1960 | E standard | 2 | Echoed melody: reported<br>Acoustic rhythm: reported |
| [Cherub Rock](../presets/songs/the-smashing-pumpkins/cherub-rock.toml) | The Smashing Pumpkins | 1993 | E standard | 2 | Layered fuzz rhythm: reported<br>Solo with tape flanging: documented |
| [Mayonaise](../presets/songs/the-smashing-pumpkins/mayonaise.toml) | The Smashing Pumpkins | 1993 | Eb standard; Eb Bb Bb Gb Bb D (clean, fuzz) | 3 | Clean chords: reported<br>Huge fuzz chords: reported<br>Phased fuzz solo: reported |
| [This Charming Man](../presets/songs/the-smiths/this-charming-man.toml) | The Smiths | 1983 | E standard, capo 2 | 2 | Bright intro riff: documented<br>Jangling second layer: documented |
| [How Soon Is Now?](../presets/songs/the-smiths/how-soon-is-now.toml) | The Smiths | 1984 | F# standard | 3 | Pulsing rhythm: documented<br>Wailing slide: reported<br>Chorus melody: reported |
| [The Queen Is Dead](../presets/songs/the-smiths/the-queen-is-dead.toml) | The Smiths | 1986 | E standard | 2 | Driving rhythm with wah: reported<br>Wah feedback: documented |
| [Fools Gold](../presets/songs/the-stone-roses/fools-gold.toml) | The Stone Roses | 1989 | E standard | 3 | Main funk riff: reported<br>Wah licks between the lines: reported<br>Lead lines: reported |
| [I Wanna Be Your Dog](../presets/songs/the-stooges/i-wanna-be-your-dog.toml) | The Stooges | 1969 | E standard | 2 | Droning fuzz riff: reported<br>Wah and fuzz solo: reported |
| [Last Nite](../presets/songs/the-strokes/last-nite.toml) | The Strokes | 2001 | E standard | 2 | Choppy rhythm and solo: reported<br>Riff and second guitar: reported |
| [Reptilia](../presets/songs/the-strokes/reptilia.toml) | The Strokes | 2003 | E standard | 2 | Driving riff and solo: reported<br>Tight chord rhythm: reported |
| [Teenage Kicks](../presets/songs/the-undertones/teenage-kicks.toml) | The Undertones | 1978 | E standard | 2 | Fuzzy downstroke rhythm: documented<br>Lead breaks: documented |
| [Walk, Don't Run](../presets/songs/the-ventures/walk-dont-run.toml) | The Ventures | 1960 | E standard | 2 | Crisp melody: estimated<br>Galloping rhythm: estimated |
| [Ball and Biscuit](../presets/songs/the-white-stripes/ball-and-biscuit.toml) | The White Stripes | 2003 | E standard | 2 | Lazy blues riff: reported<br>Screaming octave solo: reported |
| [Seven Nation Army](../presets/songs/the-white-stripes/seven-nation-army.toml) | The White Stripes | 2003 | Open A | 3 | Octave-down main riff: reported<br>Loud slide rhythm chords: reported<br>Slide solo: reported |
| [My Generation](../presets/songs/the-who/my-generation.toml) | The Who | 1965 | D standard | 2 | Two-chord attack: reported<br>Feedback at the end: estimated |
| [Pinball Wizard](../presets/songs/the-who/pinball-wizard.toml) | The Who | 1969 | E standard | 2 | Racing acoustic intro: reported<br>Electric hits: estimated |
| [Baba O'Riley](../presets/songs/the-who/baba-oriley.toml) | The Who | 1971 | E standard | 1 | Crashing power chords: reported |
| [Won't Get Fooled Again](../presets/songs/the-who/wont-get-fooled-again.toml) | The Who | 1971 | E standard | 2 | Electric power chords: reported<br>Lead fills and breaks: reported |
| [The Boys Are Back in Town](../presets/songs/thin-lizzy/the-boys-are-back-in-town.toml) | Thin Lizzy | 1976 | Eb standard | 3 | Chord rhythm: reported<br>Harmony lead, upper line: documented<br>Harmony lead, lower line: documented |
| [American Girl](../presets/songs/tom-petty/american-girl.toml) | Tom Petty and the Heartbreakers | 1976 | E standard | 2 | Ringing opening rhythm: documented<br>Double-stop lead at the end: documented |
| [Runnin' Down a Dream](../presets/songs/tom-petty/runnin-down-a-dream.toml) | Tom Petty | 1989 | E standard | 2 | Descending riff: estimated<br>Racing solo: reported |
| [Learning to Fly](../presets/songs/tom-petty/learning-to-fly.toml) | Tom Petty and the Heartbreakers | 1991 | E standard | 2 | Strummed Telecaster: documented<br>12-string lead lines: documented |
| [Edge of Insanity](../presets/songs/tony-macalpine/edge-of-insanity.toml) | Tony MacAlpine | 1986 | E standard | 2 | Rhythm guitar: estimated<br>Lead melody and runs: estimated |
| [Tears of Sahara](../presets/songs/tony-macalpine/tears-of-sahara.toml) | Tony MacAlpine | 1987 | E standard | 2 | Main riff: documented<br>Lead melody: documented |
| [Sober](../presets/songs/tool/sober.toml) | Tool | 1993 | Drop D | 2 | Verse figure: reported<br>Chorus guitars: reported |
| [Forty Six & 2](../presets/songs/tool/forty-six-2.toml) | Tool | 1996 | Drop D | 3 | Muted introduction and verse: reported<br>Heavy riff: estimated<br>Solo with wah: estimated |
| [Schism](../presets/songs/tool/schism.toml) | Tool | 2001 | Drop D | 3 | Quiet guitar layer: documented<br>Heavy riff: documented<br>Middle section with wah: documented |
| [Jambi](../presets/songs/tool/jambi.toml) | Tool | 2006 | Drop D | 3 | Rhythm, high-gain head: reported<br>Rhythm, British bass head: reported<br>Talk-box solo: reported |
| [Pull Harder on the Strings of Your Martyr](../presets/songs/trivium/pull-harder-on-the-strings-of-your-martyr.toml) | Trivium | 2005 | Drop D | 3 | Main riff: documented<br>Harmony lead: documented<br>Solo: estimated |
| [In Waves](../presets/songs/trivium/in-waves.toml) | Trivium | 2011 | Drop C# | 3 | Rhythm guitars, left and right: documented<br>Rhythm guitar in the centre: documented<br>First solo: documented |
| [Black No. 1 (Little Miss Scare-All)](../presets/songs/type-o-negative/black-no-1-little-miss-scare-all.toml) | Type O Negative | 1993 | B standard | 2 | Slow heavy riff: estimated<br>Clean verse: estimated |
| [Where the Streets Have No Name](../presets/songs/u2/where-the-streets-have-no-name.toml) | U2 | 1987 | E standard | 2 | Echo arpeggio: reported<br>Verse and chorus drive: estimated |
| [With or Without You](../presets/songs/u2/with-or-without-you.toml) | U2 | 1987 | E standard | 2 | Endless, singing notes: documented<br>Pulsing arpeggios: estimated |
| [Vertigo](../presets/songs/u2/vertigo.toml) | U2 | 2004 | E standard | 2 | Distorted main riff: reported<br>Clean break with echo: reported |
| [Ain't Talkin' 'bout Love](../presets/songs/van-halen/aint-talkin-bout-love.toml) | Van Halen | 1978 | Eb standard | 3 | Main riff and rhythm: reported<br>Solo guitar: reported<br>Electric sitar double of the solo: documented |
| [Eruption](../presets/songs/van-halen/eruption.toml) | Van Halen | 1978 | Eb standard | 1 | Guitar solo: reported |
| [Everybody Wants Some!!](../presets/songs/van-halen/everybody-wants-some.toml) | Van Halen | 1980 | Eb standard | 3 | Intro rhythm with phaser: reported<br>Verse and chorus rhythm: reported<br>Solo: reported |
| [Unchained](../presets/songs/van-halen/unchained.toml) | Van Halen | 1981 | Drop C# | 2 | Main riff: reported<br>Solo: estimated |
| [Hot for Teacher](../presets/songs/van-halen/hot-for-teacher.toml) | Van Halen | 1984 | Eb standard | 2 | Tapping introduction: reported<br>Boogie riff: reported |
| [Panama](../presets/songs/van-halen/panama.toml) | Van Halen | 1984 | Eb standard | 3 | Main riff: reported<br>Solo: reported<br>Quiet middle section: estimated |
| [Daydream](../presets/songs/vinnie-moore/daydream.toml) | Vinnie Moore | 1986 | E standard | 3 | Main melody: reported<br>Fast picked runs: reported<br>Clean backing: estimated |
| [Say It Ain't So](../presets/songs/weezer/say-it-aint-so.toml) | Weezer | 1994 | Eb standard | 3 | Clean verse: estimated<br>Heavy chorus: documented<br>Solo: reported |
| [Thunder Kiss '65](../presets/songs/white-zombie/thunder-kiss-65.toml) | White Zombie | 1992 | E standard | 2 | Main riff: reported<br>Wah lead: reported |
| [Is This Love](../presets/songs/whitesnake/is-this-love.toml) | Whitesnake | 1987 | E standard | 2 | Clean guitar: reported<br>Solo: estimated |
| [Still of the Night](../presets/songs/whitesnake/still-of-the-night.toml) | Whitesnake | 1987 | E standard | 2 | Main riff: reported<br>Solo: reported |
| [Seventeen](../presets/songs/winger/seventeen.toml) | Winger | 1988 | Eb standard | 2 | Main riff: reported<br>Solo with tapping: reported |
| [Los Angeles](../presets/songs/x/los-angeles.toml) | X | 1980 | E standard | 1 | Main guitar: reported |
| [Roundabout](../presets/songs/yes/roundabout.toml) | Yes | 1971 | E standard | 3 | Acoustic introduction: documented<br>Electric riff and chords: documented<br>Lead lines: documented |
| [Owner of a Lonely Heart](../presets/songs/yes/owner-of-a-lonely-heart.toml) | Yes | 1983 | E standard | 4 | Intro riff: reported<br>Verse arpeggios: reported<br>Solo, straight amp: reported<br>Solo, second amp a fifth up: reported |
| [Black Star](../presets/songs/yngwie-malmsteen/black-star.toml) | Yngwie Malmsteen | 1984 | Eb standard | 3 | Nylon-string introduction: documented<br>Main melody: documented<br>Fast solo passages: estimated |
| [Far Beyond the Sun](../presets/songs/yngwie-malmsteen/far-beyond-the-sun.toml) | Yngwie Malmsteen | 1984 | Eb standard | 3 | Main theme and fast runs: documented<br>Singing neck pickup lines: documented<br>Galloping rhythm: estimated |
| [Icarus' Dream Suite Op. 4](../presets/songs/yngwie-malmsteen/icarus-dream-suite-op-4.toml) | Yngwie Malmsteen | 1984 | Eb standard | 3 | Slow clean theme: estimated<br>Violin-like lead: reported<br>Fast picked runs: estimated |
| [I'll See the Light Tonight](../presets/songs/yngwie-malmsteen/ill-see-the-light-tonight.toml) | Yngwie Malmsteen | 1985 | Eb standard | 2 | Main riff: estimated<br>Solo: estimated |
| [Trilogy Suite Op: 5](../presets/songs/yngwie-malmsteen/trilogy-suite-op-5.toml) | Yngwie Malmsteen | 1986 | Eb standard | 3 | Main themes: estimated<br>Arpeggio section: estimated<br>Quiet middle section: estimated |
| [You Don't Remember, I'll Never Forget](../presets/songs/yngwie-malmsteen/you-dont-remember-ill-never-forget.toml) | Yngwie Malmsteen | 1986 | Eb standard | 2 | Verse and chorus rhythm: estimated<br>Solo: estimated |
| [Rising Force](../presets/songs/yngwie-malmsteen/rising-force.toml) | Yngwie Malmsteen | 1988 | Eb standard | 2 | Main riff: estimated<br>Solo: estimated |
| [La Grange](../presets/songs/zz-top/la-grange.toml) | ZZ Top | 1973 | E standard | 2 | Intro boogie: documented<br>Full-band rhythm and solo: documented |
