# Notes on the song presets

`presets/songs/` holds 169 songs with 455 guitar parts. Every guitar part has its own tone, because most records use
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

## Confidence labels

| Label | Meaning | Parts |
|---|---|---|
| `documented` | The player, producer or engineer described the gear or the recording of this part, or a reputable article reports it from them. The page is listed. | 150 |
| `reported` | Gear articles, magazines or databases report it. The page is listed. | 213 |
| `estimated` | A reasoned guess from the era, the player's usual rig or the style. The `gear` text says that it is a guess. | 92 |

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
| [Walk This Way](../presets/songs/aerosmith/walk-this-way.toml) | Aerosmith | 1975 | E standard | 4 | Main riff (Joe Perry): reported<br>Brad Whitford rhythm (right side): estimated<br>Second solo: reported<br>Outro solo with fuzz: reported |
| [Man in the Box](../presets/songs/alice-in-chains/man-in-the-box.toml) | Alice in Chains | 1990 | Eb standard | 3 | Main riff: documented<br>Talk-box line: reported<br>Solo: documented |
| [Them Bones](../presets/songs/alice-in-chains/them-bones.toml) | Alice in Chains | 1992 | Drop C# | 4 | Rhythm layer: lows: documented<br>Rhythm layer: mids: documented<br>Rhythm layer: highs: documented<br>Solo: estimated |
| [I Bet You Look Good on the Dancefloor](../presets/songs/arctic-monkeys/i-bet-you-look-good-on-the-dancefloor.toml) | Arctic Monkeys | 2005 | E standard | 2 | Intro riff, main guitar and solo: documented<br>Second guitar: estimated |
| [Do I Wanna Know?](../presets/songs/arctic-monkeys/do-i-wanna-know.toml) | Arctic Monkeys | 2013 | E standard | 1 | Main riff: reported |
| [Unholy Confessions](../presets/songs/avenged-sevenfold/unholy-confessions.toml) | Avenged Sevenfold | 2003 | Drop D | 2 | Main riffs and breakdown: estimated<br>Harmonised riff lines: estimated |
| [Bat Country](../presets/songs/avenged-sevenfold/bat-country.toml) | Avenged Sevenfold | 2005 | Drop D; E standard (clean) | 4 | Main riffs and chorus chords: reported<br>Harmony leads over the riff: reported<br>Solos: reported<br>Clean section: reported |
| [Beast and the Harlot](../presets/songs/avenged-sevenfold/beast-and-the-harlot.toml) | Avenged Sevenfold | 2005 | Drop D | 3 | Opening lead riff: reported<br>Rhythm guitars: reported<br>Solo: reported |
| [Seize the Day](../presets/songs/avenged-sevenfold/seize-the-day.toml) | Avenged Sevenfold | 2005 | Drop D; E standard (acoustic) | 4 | Acoustic picking and strumming: reported<br>Lead fills between the vocals: estimated<br>Electric chorus chords: reported<br>Main solo and closing dual leads: estimated |
| [A Little Piece of Heaven](../presets/songs/avenged-sevenfold/a-little-piece-of-heaven.toml) | Avenged Sevenfold | 2007 | Drop D | 2 | Rhythm guitars under the orchestra: estimated<br>Lead lines and solo: estimated |
| [Afterlife](../presets/songs/avenged-sevenfold/afterlife.toml) | Avenged Sevenfold | 2007 | Drop D | 3 | Main riffs: reported<br>Lead melody and harmonies: estimated<br>Solo: reported |
| [Almost Easy](../presets/songs/avenged-sevenfold/almost-easy.toml) | Avenged Sevenfold | 2007 | Drop C# | 4 | Main riffs: reported<br>Dual harmony leads: estimated<br>Main solo: estimated<br>Narrow, filtered guitar: reported |
| [Dear God](../presets/songs/avenged-sevenfold/dear-god.toml) | Avenged Sevenfold | 2007 | Drop D | 4 | Strummed acoustic guitar: reported<br>Slide lines (stand-in for steel guitar): reported<br>Country-style electric fills: estimated<br>Electric solo near the end: estimated |
| [Buried Alive](../presets/songs/avenged-sevenfold/buried-alive.toml) | Avenged Sevenfold | 2010 | E standard | 4 | Clean intro and verse picking: estimated<br>Lead melody over the intro: estimated<br>Heavy rhythm guitars: documented<br>Solos and harmony lines: documented |
| [Nightmare](../presets/songs/avenged-sevenfold/nightmare.toml) | Avenged Sevenfold | 2010 | Drop D | 5 | Clean intro picking: estimated<br>Main riff, Bogner layer: documented<br>Main riff, Marshall layer: documented<br>Harmonised dual leads: documented<br>Solo: documented |
| [So Far Away](../presets/songs/avenged-sevenfold/so-far-away.toml) | Avenged Sevenfold | 2010 | E standard | 4 | Acoustic guitar: estimated<br>Singing lead melody: documented<br>Electric chorus chords: documented<br>Solo: documented |
| [Hail to the King](../presets/songs/avenged-sevenfold/hail-to-the-king.toml) | Avenged Sevenfold | 2013 | Eb standard | 3 | Fast picked intro line: documented<br>Main riff: documented<br>Solo: documented |
| [Revolution](../presets/songs/the-beatles/revolution.toml) | The Beatles | 1968 | E standard | 2 | Distorted guitar 1: documented<br>Distorted guitar 2: documented |
| [While My Guitar Gently Weeps](../presets/songs/the-beatles/while-my-guitar-gently-weeps.toml) | The Beatles | 1968 | E standard | 3 | Acoustic rhythm: documented<br>Lead guitar: documented<br>Electric rhythm: estimated |
| [Lonely Boy](../presets/songs/the-black-keys/lonely-boy.toml) | The Black Keys | 2011 | E standard | 1 | Main riff: documented |
| [Iron Man](../presets/songs/black-sabbath/iron-man.toml) | Black Sabbath | 1970 | E standard | 2 | Main riff: reported<br>Solo: reported |
| [Paranoid](../presets/songs/black-sabbath/paranoid.toml) | Black Sabbath | 1970 | E standard | 2 | Main riff and verse: documented<br>Buzzy solo: estimated |
| [War Pigs](../presets/songs/black-sabbath/war-pigs.toml) | Black Sabbath | 1970 | E standard | 2 | Opening chords and main riffs: documented<br>Solos: documented |
| [(Don't Fear) The Reaper](../presets/songs/blue-oyster-cult/dont-fear-the-reaper.toml) | Blue Öyster Cult | 1976 | E standard | 2 | Picked main riff: reported<br>Middle section solo: reported |
| [Song 2](../presets/songs/blur/song-2.toml) | Blur | 1997 | E standard | 2 | Clean opening riff: estimated<br>Loud chorus: reported |
| [Livin' on a Prayer](../presets/songs/bon-jovi/livin-on-a-prayer.toml) | Bon Jovi | 1986 | E standard | 3 | Talk-box riff: reported<br>Rhythm guitars: estimated<br>Solo: estimated |
| [More Than a Feeling](../presets/songs/boston/more-than-a-feeling.toml) | Boston | 1976 | E standard | 3 | 12-string intro: reported<br>Harmonised lead melody and solo: reported<br>Chorus power chords, layered: reported |
| [Tears Don't Fall](../presets/songs/bullet-for-my-valentine/tears-dont-fall.toml) | Bullet for My Valentine | 2005 | Drop C | 4 | Clean intro and verse: estimated<br>Heavy rhythm guitars: documented<br>Twin harmony leads: estimated<br>Solo: estimated |
| [Mr. Tambourine Man](../presets/songs/the-byrds/mr-tambourine-man.toml) | The Byrds | 1965 | E standard | 1 | 12-string intro and rhythm: documented |
| [Touch and Go](../presets/songs/the-cars/touch-and-go.toml) | The Cars | 1980 | E standard | 3 | Chorus arpeggios, doubled: reported<br>12-string chords with echo: reported<br>Solo: reported |
| [Needled 24/7](../presets/songs/children-of-bodom/needled-24-7.toml) | Children of Bodom | 2003 | D standard | 2 | Main riffs: reported<br>Solo: estimated |
| [Johnny B. Goode](../presets/songs/chuck-berry/johnny-b-goode.toml) | Chuck Berry | 1958 | E standard | 2 | Intro lead and fills: reported<br>Boogie rhythm: estimated |
| [Zombie](../presets/songs/the-cranberries/zombie.toml) | The Cranberries | 1994 | E standard | 3 | Quiet verse chords: estimated<br>Distorted chorus guitars: documented<br>Lead melody: documented |
| [Sunshine of Your Love](../presets/songs/cream/sunshine-of-your-love.toml) | Cream | 1967 | E standard | 2 | Main riff and verse chords: reported<br>Solo (woman tone): reported |
| [“Heroes”](../presets/songs/david-bowie/heroes.toml) | David Bowie | 1977 | E standard | 2 | Sustained feedback lead: documented<br>Funk-influenced riff and rhythm: documented |
| [Smoke on the Water](../presets/songs/deep-purple/smoke-on-the-water.toml) | Deep Purple | 1972 | E standard | 2 | Main riff: reported<br>Solo: reported |
| [Layla](../presets/songs/derek-and-the-dominos/layla.toml) | Derek and the Dominos | 1970 | E standard | 3 | Main riff and harmony layers: documented<br>Verse rhythm: documented<br>High slide guitar: documented |
| [Holy Diver](../presets/songs/dio/holy-diver.toml) | Dio | 1983 | E standard | 2 | Main riff and verses: reported<br>Solo: reported |
| [Sultans of Swing](../presets/songs/dire-straits/sultans-of-swing.toml) | Dire Straits | 1978 | E standard | 2 | Lead fills and solos: reported<br>Rhythm guitar: estimated |
| [Money for Nothing](../presets/songs/dire-straits/money-for-nothing.toml) | Dire Straits | 1985 | E standard | 2 | Main fingerpicked riff: documented<br>Riff double and answers: documented |
| [Down with the Sickness](../presets/songs/disturbed/down-with-the-sickness.toml) | Disturbed | 2000 | Drop C# | 1 | Main riff and choruses: reported |
| [Hotel California](../presets/songs/eagles/hotel-california.toml) | Eagles | 1976 | E standard; capo 7 (intro-12-string-mic, intro-12-string-swirl) | 9 | Intro 12-string, miked acoustic (centre): documented<br>Intro 12-string, swirling amps (left and right): documented<br>Verse reggae chop: estimated<br>Chorus sustained chords: estimated<br>Verse and chorus answer fills: estimated<br>Lead 1, opens the solo (Les Paul): documented<br>Lead 2, the answering phrases (Telecaster): documented<br>Closing harmony section, Les Paul side: reported<br>Closing harmony section, Telecaster side: reported |
| [Cliffs of Dover](../presets/songs/eric-johnson/cliffs-of-dover.toml) | Eric Johnson | 1990 | E standard | 3 | Free-time intro: reported<br>Main melody and most of the solo: reported<br>Clean backing chords: estimated |
| [Stay with Me](../presets/songs/faces/stay-with-me.toml) | Faces | 1971 | Open E | 1 | Rhythm and slide riff: reported |
| [Go Your Own Way](../presets/songs/fleetwood-mac/go-your-own-way.toml) | Fleetwood Mac | 1976 | E standard | 3 | Acoustic rhythm: documented<br>Electric rhythm: estimated<br>Solo: documented |
| [Hocus Pocus](../presets/songs/focus/hocus-pocus.toml) | Focus | 1971 | E standard | 1 | Main riff and solos: reported |
| [Everlong](../presets/songs/foo-fighters/everlong.toml) | Foo Fighters | 1997 | Drop D | 3 | Opening and verse riff: reported<br>Loud chorus guitars: reported<br>High overdubbed line: estimated |
| [Take Me Out](../presets/songs/franz-ferdinand/take-me-out.toml) | Franz Ferdinand | 2004 | E standard | 2 | Guitar 1 (main riffs): documented<br>Guitar 2 (chops and answers): documented |
| [All Right Now](../presets/songs/free/all-right-now.toml) | Free | 1970 | E standard | 2 | Main riff: reported<br>Solo: reported |
| [Still Got the Blues](../presets/songs/gary-moore/still-got-the-blues.toml) | Gary Moore | 1990 | E standard | 2 | Main melody and solo: reported<br>Clean chords: reported |
| [Stranded](../presets/songs/gojira/stranded.toml) | Gojira | 2016 | D standard | 2 | Main riff: documented<br>Telecaster layer in the chorus: documented |
| [Basket Case](../presets/songs/green-day/basket-case.toml) | Green Day | 1994 | Eb standard | 2 | Rhythm left (and intro): documented<br>Rhythm right: documented |
| [American Idiot](../presets/songs/green-day/american-idiot.toml) | Green Day | 2004 | E standard | 3 | Opening riff, cleaner amp: reported<br>Main rhythm guitars: reported<br>Short solo: estimated |
| [Sweet Child O' Mine](../presets/songs/guns-n-roses/sweet-child-o-mine.toml) | Guns N' Roses | 1987 | Eb standard | 6 | Opening string-skipping riff: reported<br>Clean verse chords: documented<br>Izzy Stradlin rhythm guitar: reported<br>Slash chorus and solo rhythm: reported<br>Solo, warm first half: documented<br>Solo, wah climax: reported |
| [Welcome to the Jungle](../presets/songs/guns-n-roses/welcome-to-the-jungle.toml) | Guns N' Roses | 1987 | Eb standard | 4 | Echo intro: reported<br>Main riff and verse: reported<br>Second guitar: estimated<br>Solo and slide accents: reported |
| [Barracuda](../presets/songs/heart/barracuda.toml) | Heart | 1977 | E standard | 2 | Galloping riff with flanger: reported<br>Second riff guitar: reported |
| [Hallowed Be Thy Name](../presets/songs/iron-maiden/hallowed-be-thy-name.toml) | Iron Maiden | 1982 | E standard | 4 | Quiet opening section: estimated<br>Main riffs: reported<br>Twin guitar melodies: reported<br>Solos: estimated |
| [The Number of the Beast](../presets/songs/iron-maiden/the-number-of-the-beast.toml) | Iron Maiden | 1982 | E standard | 3 | Main riff and verse: reported<br>First solo: reported<br>Second solo: reported |
| [The Trooper](../presets/songs/iron-maiden/the-trooper.toml) | Iron Maiden | 1983 | E standard | 2 | Dave Murray's guitar: reported<br>Adrian Smith's guitar: reported |
| [Fear of the Dark](../presets/songs/iron-maiden/fear-of-the-dark.toml) | Iron Maiden | 1992 | E standard | 5 | Clean intro and verse: estimated<br>Intro melody and harmonies: estimated<br>Fast rhythm guitars: estimated<br>Janick Gers's solo: estimated<br>Dave Murray's solo: estimated |
| [Freeway Jam](../presets/songs/jeff-beck/freeway-jam.toml) | Jeff Beck | 1975 | E standard | 1 | Lead melody and solos: reported |
| [Purple Haze](../presets/songs/jimi-hendrix/purple-haze.toml) | The Jimi Hendrix Experience | 1967 | E standard | 2 | Main riff and rhythm: reported<br>Solo with octave fuzz: documented |
| [All Along the Watchtower](../presets/songs/jimi-hendrix/all-along-the-watchtower.toml) | The Jimi Hendrix Experience | 1968 | Eb standard | 5 | 12-string acoustic rhythm: documented<br>Six-string acoustic rhythm: documented<br>Intro lead, fills and first solo: reported<br>Slide section of the solo: estimated<br>Wah section of the solo: estimated |
| [Voodoo Child (Slight Return)](../presets/songs/jimi-hendrix/voodoo-child-slight-return.toml) | The Jimi Hendrix Experience | 1968 | Eb standard | 3 | Wah intro: reported<br>Main riff and verses: reported<br>Solos: reported |
| [I Love Rock 'n Roll](../presets/songs/joan-jett/i-love-rock-n-roll.toml) | Joan Jett & the Blackhearts | 1981 | E standard | 2 | Main riff: reported<br>Lead guitar: documented |
| [Surfing with the Alien](../presets/songs/joe-satriani/surfing-with-the-alien.toml) | Joe Satriani | 1987 | E standard | 2 | Rhythm guitar: reported<br>Lead melody and solos: documented |
| [Breaking the Law](../presets/songs/judas-priest/breaking-the-law.toml) | Judas Priest | 1980 | E standard | 2 | Opening riff: reported<br>Palm-muted verse guitar: reported |
| [Painkiller](../presets/songs/judas-priest/painkiller.toml) | Judas Priest | 1990 | E standard | 3 | Main riffs: estimated<br>First solo: estimated<br>Second solo: estimated |
| [Mr. Brightside](../presets/songs/the-killers/mr-brightside.toml) | The Killers | 2003 | Eb standard | 2 | Picked main riff: documented<br>Chorus chords: estimated |
| [My Curse](../presets/songs/killswitch-engage/my-curse.toml) | Killswitch Engage | 2006 | Drop C | 3 | Opening lead melody: estimated<br>Heavy rhythm guitars: reported<br>Clean verse and bridge picking: estimated |
| [You Really Got Me](../presets/songs/the-kinks/you-really-got-me.toml) | The Kinks | 1964 | E standard | 2 | Distorted riff: documented<br>Solo: documented |
| [My Sharona](../presets/songs/the-knack/my-sharona.toml) | The Knack | 1979 | E standard | 2 | Octave riff and rhythm: documented<br>Long solo, two layers: documented |
| [Freak on a Leash](../presets/songs/korn/freak-on-a-leash.toml) | Korn | 1998 | A D G C F A D | 2 | Eerie intro and verse line: estimated<br>Heavy riffs: reported |
| [Laid to Rest](../presets/songs/lamb-of-god/laid-to-rest.toml) | Lamb of God | 2004 | Drop D | 2 | Mark Morton's guitar: reported<br>Willie Adler's guitar: reported |
| [Whole Lotta Love](../presets/songs/led-zeppelin/whole-lotta-love.toml) | Led Zeppelin | 1969 | E standard | 2 | Main riff: documented<br>Solo breaks: estimated |
| [Black Dog](../presets/songs/led-zeppelin/black-dog.toml) | Led Zeppelin | 1971 | E standard | 2 | Main riff, three layered takes: documented<br>Solo: estimated |
| [Rock and Roll](../presets/songs/led-zeppelin/rock-and-roll.toml) | Led Zeppelin | 1971 | E standard | 2 | Main rhythm guitar: reported<br>Stabs, solo and outro: reported |
| [Stairway to Heaven](../presets/songs/led-zeppelin/stairway-to-heaven.toml) | Led Zeppelin | 1971 | E standard | 6 | Intro fingerpicked acoustic: documented<br>Electric 12-string chords (left and right): documented<br>Clean electric doubling the picking: estimated<br>Main solo: documented<br>Slide answers behind the solo: estimated<br>Heavy closing section: estimated |
| [Kashmir](../presets/songs/led-zeppelin/kashmir.toml) | Led Zeppelin | 1975 | DADGAD | 2 | Main riff, layered: documented<br>Descending 12-string overdub: documented |
| [Rumble](../presets/songs/link-wray/rumble.toml) | Link Wray | 1958 | E standard | 1 | Main guitar: reported |
| [In the End](../presets/songs/linkin-park/in-the-end.toml) | Linkin Park | 2000 | Drop C# | 2 | Verse harmonics and picking: estimated<br>Chorus wall: reported |
| [Free Bird](../presets/songs/lynyrd-skynyrd/free-bird.toml) | Lynyrd Skynyrd | 1973 | E standard | 3 | Slide melody: reported<br>Rhythm guitar in the fast section: reported<br>Long closing solo: reported |
| [Sweet Home Alabama](../presets/songs/lynyrd-skynyrd/sweet-home-alabama.toml) | Lynyrd Skynyrd | 1974 | E standard | 2 | Main picking riff and solos: documented<br>Overdubbed rhythm guitars: documented |
| [Holy Wars... The Punishment Due](../presets/songs/megadeth/holy-wars.toml) | Megadeth | 1990 | E standard | 2 | Main riffs: reported<br>Marty Friedman's lead sound: reported |
| [Tornado of Souls](../presets/songs/megadeth/tornado-of-souls.toml) | Megadeth | 1990 | E standard | 2 | Main riffs: reported<br>Long solo: reported |
| [Symphony of Destruction](../presets/songs/megadeth/symphony-of-destruction.toml) | Megadeth | 1992 | E standard | 3 | Main riff: reported<br>Picked chords in the chorus: reported<br>Solo: reported |
| [Seek & Destroy](../presets/songs/metallica/seek-and-destroy.toml) | Metallica | 1983 | E standard | 2 | Main riffs: documented<br>Solos: documented |
| [Creeping Death](../presets/songs/metallica/creeping-death.toml) | Metallica | 1984 | E standard | 2 | Main riffs: documented<br>Solo: documented |
| [Fade to Black](../presets/songs/metallica/fade-to-black.toml) | Metallica | 1984 | E standard | 6 | Acoustic intro and verse guitar: documented<br>First solo over the acoustic intro: documented<br>Clean arpeggios behind the verses: documented<br>Heavy rhythm guitars: documented<br>Harmonised middle solo: documented<br>Long closing solo: documented |
| [For Whom the Bell Tolls](../presets/songs/metallica/for-whom-the-bell-tolls.toml) | Metallica | 1984 | E standard | 3 | Distorted intro line (a bass on the record): estimated<br>Main riffs and verse chords: documented<br>Lead lines: estimated |
| [Battery](../presets/songs/metallica/battery.toml) | Metallica | 1986 | E standard | 3 | Layered acoustic intro: documented<br>Fast main riff: documented<br>Solo: documented |
| [Master of Puppets](../presets/songs/metallica/master-of-puppets.toml) | Metallica | 1986 | E standard | 5 | Main rhythm (left and right): documented<br>Rhythm layer through the second rig: documented<br>Clean interlude arpeggio: estimated<br>Interlude harmony leads: documented<br>Fast solo: documented |
| [Welcome Home (Sanitarium)](../presets/songs/metallica/welcome-home-sanitarium.toml) | Metallica | 1986 | E standard | 5 | Clean picked verses: documented<br>First solo over the clean guitar: documented<br>Heavy rhythm guitars: documented<br>Harmonised second solo: documented<br>Solo with wah: documented |
| [One](../presets/songs/metallica/one.toml) | Metallica | 1988 | E standard | 4 | Opening clean guitars: estimated<br>Opening melodic solo: estimated<br>Chorus and double-bass section riffs: documented<br>Fast tapped solo: documented |
| [Enter Sandman](../presets/songs/metallica/enter-sandman.toml) | Metallica | 1991 | E standard | 3 | Intro clean picking: estimated<br>Main riff, three stacked takes: documented<br>Solo with wah: documented |
| [Nothing Else Matters](../presets/songs/metallica/nothing-else-matters.toml) | Metallica | 1991 | E standard | 4 | Clean fingerpicked intro and verses: reported<br>Falling clean figure with reverb: reported<br>Distorted chords: documented<br>Solo: documented |
| [Sad But True](../presets/songs/metallica/sad-but-true.toml) | Metallica | 1991 | D standard | 3 | Main riff: reported<br>Baritone layer under the riff: reported<br>Solo with wah: reported |
| [The Unforgiven](../presets/songs/metallica/the-unforgiven.toml) | Metallica | 1991 | E standard | 4 | Nylon-string guitar: reported<br>Distorted verse guitar: reported<br>Clean chorus guitar: documented<br>Solo: documented |
| [Wherever I May Roam](../presets/songs/metallica/wherever-i-may-roam.toml) | Metallica | 1991 | E standard | 3 | Electric sitar intro: reported<br>Main riffs: documented<br>Solos: documented |
| [Whiskey in the Jar](../presets/songs/metallica/whiskey-in-the-jar.toml) | Metallica | 1998 | D standard | 3 | Rhythm guitars: reported<br>Lead melody: estimated<br>Solo: estimated |
| [Beat It](../presets/songs/michael-jackson/beat-it.toml) | Michael Jackson | 1982 | Eb standard | 2 | Main riff: documented<br>Solo: estimated |
| [Plug In Baby](../presets/songs/muse/plug-in-baby.toml) | Muse | 2001 | E standard | 2 | Main riff: reported<br>Verse and chorus chords: estimated |
| [Only Shallow](../presets/songs/my-bloody-valentine/only-shallow.toml) | My Bloody Valentine | 1991 | E B E F# B E | 2 | Bending main riff, layered: documented<br>Reverse-reverb overdub: documented |
| [Come As You Are](../presets/songs/nirvana/come-as-you-are.toml) | Nirvana | 1991 | D standard | 3 | Watery main riff: documented<br>Loud chorus guitars: reported<br>Solo: estimated |
| [Smells Like Teen Spirit](../presets/songs/nirvana/smells-like-teen-spirit.toml) | Nirvana | 1991 | E standard | 5 | Intro clean strum: reported<br>Verse two-note line: reported<br>Pre-chorus, distortion and chorus together: reported<br>Chorus power chords (double-track and pan): reported<br>Solo: reported |
| [Supersonic](../presets/songs/oasis/supersonic.toml) | Oasis | 1994 | E standard | 2 | Lead riff and solo: reported<br>Barre-chord rhythm: reported |
| [Ghost of Perdition](../presets/songs/opeth/ghost-of-perdition.toml) | Opeth | 2005 | D A D F A E | 4 | Quiet opening chords: estimated<br>Heavy riffs: estimated<br>Acoustic sections: estimated<br>Lead lines and solo: estimated |
| [Crazy Train](../presets/songs/ozzy-osbourne/crazy-train.toml) | Ozzy Osbourne | 1980 | E standard | 3 | Main riff, centre guitar: reported<br>Doubled rhythm at the sides: reported<br>Solo, triple-tracked: documented |
| [No More Tears](../presets/songs/ozzy-osbourne/no-more-tears.toml) | Ozzy Osbourne | 1991 | Drop C# | 2 | Heavy rhythm: reported<br>Solo: reported |
| [Cemetery Gates](../presets/songs/pantera/cemetery-gates.toml) | Pantera | 1990 | E standard | 4 | Acoustic intro: reported<br>Quiet lead over the acoustic guitar: estimated<br>Heavy rhythm guitars: reported<br>Solo and closing screams: documented |
| [Cowboys from Hell](../presets/songs/pantera/cowboys-from-hell.toml) | Pantera | 1990 | E standard | 2 | Main riffs: reported<br>Solo: documented |
| [Walk](../presets/songs/pantera/walk.toml) | Pantera | 1992 | D standard | 2 | Main riff, three tight takes: documented<br>Solo: reported |
| [Alive](../presets/songs/pearl-jam/alive.toml) | Pearl Jam | 1991 | E standard | 2 | Main riff and rhythm: reported<br>Closing solo: reported |
| [Shine On You Crazy Diamond (Parts I-V)](../presets/songs/pink-floyd/shine-on-you-crazy-diamond.toml) | Pink Floyd | 1975 | E standard | 3 | Opening clean solos: reported<br>Four-note theme: reported<br>Driven solos and outro theme: reported |
| [Another Brick in the Wall, Part 2](../presets/songs/pink-floyd/another-brick-in-the-wall-part-2.toml) | Pink Floyd | 1979 | E standard | 3 | Clean rhythm, doubled: reported<br>Distorted fills: reported<br>Solo: reported |
| [Comfortably Numb](../presets/songs/pink-floyd/comfortably-numb.toml) | Pink Floyd | 1979 | E standard; Nashville tuning (chorus-acoustic) | 5 | Intro and verse pedal steel swells: reported<br>Chorus strummed acoustic (high strung): reported<br>Chorus and solo power chords: reported<br>First solo: reported<br>Second solo and outro: reported |
| [Run Like Hell](../presets/songs/pink-floyd/run-like-hell.toml) | Pink Floyd | 1979 | Drop D | 1 | Echo rhythm, layered: reported |
| [Monkey Gone to Heaven](../presets/songs/pixies/monkey-gone-to-heaven.toml) | Pixies | 1989 | E standard | 2 | Rhythm guitar: documented<br>Lead guitar: documented |
| [Walking on the Moon](../presets/songs/the-police/walking-on-the-moon.toml) | The Police | 1979 | E standard | 1 | Ringing chord stabs with echo: reported |
| [Every Breath You Take](../presets/songs/the-police/every-breath-you-take.toml) | The Police | 1983 | E standard | 2 | Muted arpeggio: documented<br>Guitar synth swells: documented |
| [Purple Rain](../presets/songs/prince/purple-rain.toml) | Prince and the Revolution | 1984 | E standard | 2 | Opening chords: documented<br>Closing solo: reported |
| [Bohemian Rhapsody](../presets/songs/queen/bohemian-rhapsody.toml) | Queen | 1975 | E standard | 7 | Ballad clean guitar under the piano: reported<br>Second verse, driven chords and swells: reported<br>Guitar solo before the opera section: documented<br>Hard rock section, main riff: documented<br>Fast panned runs after the riff: estimated<br>Outro harmony guitars: estimated<br>Outro soft closing phrases: estimated |
| [Tie Your Mother Down](../presets/songs/queen/tie-your-mother-down.toml) | Queen | 1976 | E standard | 2 | Main riff and rhythm: reported<br>Solo and slide lines: reported |
| [No One Knows](../presets/songs/queens-of-the-stone-age/no-one-knows.toml) | Queens of the Stone Age | 2002 | C standard | 2 | Main riff: reported<br>Chorus layer: reported |
| [Creep](../presets/songs/radiohead/creep.toml) | Radiohead | 1992 | E standard | 3 | Clean arpeggios: estimated<br>Muted stabs and loud chorus: reported<br>High tremolo-picked solo: reported |
| [My Iron Lung](../presets/songs/radiohead/my-iron-lung.toml) | Radiohead | 1994 | E G D G B D | 2 | Octave-up melody: reported<br>Loud sections: reported |
| [Killing in the Name](../presets/songs/rage-against-the-machine/killing-in-the-name.toml) | Rage Against the Machine | 1992 | Drop D | 3 | Main riffs: reported<br>Les Paul backing track: documented<br>Solo with pitch pedal: reported |
| [Du hast](../presets/songs/rammstein/du-hast.toml) | Rammstein | 1997 | E standard | 2 | Main riff, tube amp layer: reported<br>Main riff, direct layer: reported |
| [Blitzkrieg Bop](../presets/songs/ramones/blitzkrieg-bop.toml) | Ramones | 1976 | E standard | 1 | Down-stroke guitar: documented |
| [Under the Bridge](../presets/songs/red-hot-chili-peppers/under-the-bridge.toml) | Red Hot Chili Peppers | 1991 | E standard | 2 | Intro and verse: documented<br>Chorus chords: estimated |
| [Otherside](../presets/songs/red-hot-chili-peppers/otherside.toml) | Red Hot Chili Peppers | 1999 | E standard | 2 | Verse and chorus guitar: documented<br>Breakdown and solo: documented |
| [Scar Tissue](../presets/songs/red-hot-chili-peppers/scar-tissue.toml) | Red Hot Chili Peppers | 1999 | E standard | 3 | Main two-note riff: documented<br>First slide solo: documented<br>Second slide solo with fuzz: documented |
| [Bridge of Sighs](../presets/songs/robin-trower/bridge-of-sighs.toml) | Robin Trower | 1974 | E standard | 2 | Main riff and lead: reported<br>Overdubbed echo riff near the end: reported |
| [(I Can't Get No) Satisfaction](../presets/songs/the-rolling-stones/satisfaction.toml) | The Rolling Stones | 1965 | E standard | 2 | Fuzz riff: reported<br>Clean electric chords: estimated |
| [Gimme Shelter](../presets/songs/the-rolling-stones/gimme-shelter.toml) | The Rolling Stones | 1969 | Open E; E standard (lead) | 2 | Intro and chord guitar: reported<br>Lead lines: estimated |
| [Start Me Up](../presets/songs/the-rolling-stones/start-me-up.toml) | The Rolling Stones | 1981 | E standard; Open G (riff) | 2 | Main riff: documented<br>Second guitar: documented |
| [Red Barchetta](../presets/songs/rush/red-barchetta.toml) | Rush | 1981 | E standard | 2 | Rhythm, harmonics and chorus chords: reported<br>Solo: reported |
| [Anarchy in the U.K.](../presets/songs/sex-pistols/anarchy-in-the-u-k.toml) | Sex Pistols | 1976 | E standard | 3 | Rhythm track 1: documented<br>Rhythm track 2: documented<br>Solo and feedback fills: reported |
| [Angel of Death](../presets/songs/slayer/angel-of-death.toml) | Slayer | 1986 | Eb standard | 3 | Main riffs: reported<br>Kerry King's leads: reported<br>Jeff Hanneman's leads: reported |
| [Raining Blood](../presets/songs/slayer/raining-blood.toml) | Slayer | 1986 | Eb standard | 2 | Kerry King's guitar: reported<br>Jeff Hanneman's guitar: reported |
| [Duality](../presets/songs/slipknot/duality.toml) | Slipknot | 2004 | Drop B | 2 | Jim Root's rhythm guitar: reported<br>Mick Thomson's rhythm guitar: reported |
| [Psychosocial](../presets/songs/slipknot/psychosocial.toml) | Slipknot | 2008 | Drop A | 3 | Jim Root's rhythm guitar: documented<br>Mick Thomson's rhythm guitar: documented<br>Solo: documented |
| [Cherub Rock](../presets/songs/the-smashing-pumpkins/cherub-rock.toml) | The Smashing Pumpkins | 1993 | E standard | 2 | Layered fuzz rhythm: reported<br>Solo with tape flanging: documented |
| [How Soon Is Now?](../presets/songs/the-smiths/how-soon-is-now.toml) | The Smiths | 1984 | F# standard | 3 | Pulsing rhythm: documented<br>Wailing slide: reported<br>Chorus melody: reported |
| [Black Hole Sun](../presets/songs/soundgarden/black-hole-sun.toml) | Soundgarden | 1994 | Drop D | 3 | Verse arpeggio through the rotating speaker: reported<br>Chorus rhythm: reported<br>Solo: estimated |
| [Reelin' in the Years](../presets/songs/steely-dan/reelin-in-the-years.toml) | Steely Dan | 1972 | E standard | 2 | Intro and main solo: documented<br>Rhythm guitar: estimated |
| [Pride and Joy](../presets/songs/stevie-ray-vaughan/pride-and-joy.toml) | Stevie Ray Vaughan | 1983 | Eb standard | 2 | Shuffle rhythm, verses and first solo: reported<br>Second solo and outro: reported |
| [Rock This Town](../presets/songs/stray-cats/rock-this-town.toml) | Stray Cats | 1981 | E standard | 2 | Rhythm, fills and solos (one guitar): reported<br>Stage version through a brown-face amp: reported |
| [Last Nite](../presets/songs/the-strokes/last-nite.toml) | The Strokes | 2001 | E standard | 2 | Choppy rhythm and solo: reported<br>Riff and second guitar: reported |
| [Chop Suey!](../presets/songs/system-of-a-down/chop-suey.toml) | System of a Down | 2001 | Drop C | 2 | Quiet picking: estimated<br>Heavy riffs: reported |
| [Toxicity](../presets/songs/system-of-a-down/toxicity.toml) | System of a Down | 2001 | Drop C | 3 | Clean picked verses: estimated<br>Heavy riffs, Mesa/Boogie layer: documented<br>Heavy riffs, Marshall layer: documented |
| [B.Y.O.B.](../presets/songs/system-of-a-down/b-y-o-b.toml) | System of a Down | 2005 | Drop C# | 2 | Fast and heavy riffs: reported<br>Cleaner chorus guitar: reported |
| [The Boys Are Back in Town](../presets/songs/thin-lizzy/the-boys-are-back-in-town.toml) | Thin Lizzy | 1976 | Eb standard | 3 | Chord rhythm: reported<br>Harmony lead, upper line: documented<br>Harmony lead, lower line: documented |
| [Jambi](../presets/songs/tool/jambi.toml) | Tool | 2006 | Drop D | 3 | Rhythm, high-gain head: reported<br>Rhythm, British bass head: reported<br>Talk-box solo: reported |
| [In Waves](../presets/songs/trivium/in-waves.toml) | Trivium | 2011 | Drop C# | 3 | Rhythm guitars, left and right: documented<br>Rhythm guitar in the centre: documented<br>First solo: documented |
| [Where the Streets Have No Name](../presets/songs/u2/where-the-streets-have-no-name.toml) | U2 | 1987 | E standard | 2 | Echo arpeggio: reported<br>Verse and chorus drive: estimated |
| [Vertigo](../presets/songs/u2/vertigo.toml) | U2 | 2004 | E standard | 2 | Distorted main riff: reported<br>Clean break with echo: reported |
| [Ain't Talkin' 'bout Love](../presets/songs/van-halen/aint-talkin-bout-love.toml) | Van Halen | 1978 | Eb standard | 3 | Main riff and rhythm: reported<br>Solo guitar: reported<br>Electric sitar double of the solo: documented |
| [Everybody Wants Some!!](../presets/songs/van-halen/everybody-wants-some.toml) | Van Halen | 1980 | Eb standard | 3 | Intro rhythm with phaser: reported<br>Verse and chorus rhythm: reported<br>Solo: reported |
| [Say It Ain't So](../presets/songs/weezer/say-it-aint-so.toml) | Weezer | 1994 | Eb standard | 3 | Clean verse: estimated<br>Heavy chorus: documented<br>Solo: reported |
| [Seven Nation Army](../presets/songs/the-white-stripes/seven-nation-army.toml) | The White Stripes | 2003 | Open A | 3 | Octave-down main riff: reported<br>Loud slide rhythm chords: reported<br>Slide solo: reported |
| [Won't Get Fooled Again](../presets/songs/the-who/wont-get-fooled-again.toml) | The Who | 1971 | E standard | 2 | Electric power chords: reported<br>Lead fills and breaks: reported |
| [Los Angeles](../presets/songs/x/los-angeles.toml) | X | 1980 | E standard | 1 | Main guitar: reported |
| [Owner of a Lonely Heart](../presets/songs/yes/owner-of-a-lonely-heart.toml) | Yes | 1983 | E standard | 4 | Intro riff: reported<br>Verse arpeggios: reported<br>Solo, straight amp: reported<br>Solo, second amp a fifth up: reported |
| [La Grange](../presets/songs/zz-top/la-grange.toml) | ZZ Top | 1973 | E standard | 2 | Intro boogie: documented<br>Full-band rhythm and solo: documented |
