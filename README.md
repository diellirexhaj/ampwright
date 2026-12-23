# Ampwright

A free guitar amp for your computer, with a separate tone for every guitar part of a song. Runs as an app and as a VST3 or CLAP plugin. Written in Rust.

**[Hear it on the website](https://diellirexhaj.github.io/ampwright/)** or [download it](https://github.com/diellirexhaj/ampwright/releases/latest) for Windows, macOS and Linux.

![Bohemian Rhapsody in Ampwright: title and guitar part on the left, a wooden amp with a blue cabinet in the middle, pedals on white plinths on both sides](docs/pictures/bohemian-rhapsody.png)

Search for a song, pick the part you want to play, and plug in. *Bohemian Rhapsody* has seven tones, from the clean guitar under the piano to the hard rock riff. *Hotel California* has nine. The library has 487 songs by 254 artists, 1,165 guitar parts in all, and the website has [a page with the amp settings of every song](https://diellirexhaj.github.io/ampwright/songs/).

No song in mind? There are 132 general tones as well: 106 made for 16 kinds of guitar, from a Les Paul or a Stratocaster type to seven strings and an acoustic, 16 for neoclassical playing, and 10 others. Browse everything by band, style of music, kind of guitar and kind of sound. Once you have told the app which guitar you play, one click shows what suits it.

## What it does

- **Knows your guitar.** Tell it which pickups you have, and it changes the signal towards the pickup the tone was made for. Single coil, P90, humbucker, split coil, active, mini humbucker and more, in every switch position. Keep as many guitars as you own.
- **Tests your guitar.** On the first start you play hard for a few seconds, then try each pickup and knob. The app measures how loud your guitar arrives and how strong each pickup is, and every tone gets the level it was made for.
- **Answers at once.** On Windows the guitar needs about 5 ms through the computer, measured on a built-in Realtek device, when Ampwright has the device for itself. Shared with other programs it is 26 to 32 ms. The settings show the delay on your computer.
- **Switches while you play.** Put the parts of a song in order and go through them with the keyboard, a foot switch or the plugin's part control. Echoes ring out over the change.
- **Lets a fuzz clean up from the guitar.** On a real fuzz you turn down the volume knob and the sound becomes clean. An audio interface normally takes that away, because it loads the pickup differently. Ampwright calculates the missing circuit.
- **Holds notes.** The sustainer keeps a single note ringing as long as your finger stays down, as itself or as a high overtone, and follows bends and vibrato. Put it on a foot switch for solos.
- **Plays in another tuning.** Leave the guitar in standard, and it comes out in E flat, D or C standard. For drop tunings you turn the lowest string down by hand, and the app moves everything else. Single notes and power chords stay clean, full chords can warble a little.
- **Sounds right when it is quiet.** Turned down, an amp seems to lose its bass, because ears work that way. Set how loud you listen, and the app makes up for it.
- **Finds a tone from a recording.** Open an MP3 or WAV file with a distorted guitar on its own, and the app looks for the amp, the gain and the cabinet that come closest. It does not work with a full band, and not yet with clean sounds.
- **Tunes.** The tuner knows the tuning of the song you have open. On a simulated guitar with hum and hiss it is at most 0.4 cents off.
- **Lets you change everything.** Ten amps, eight pedals, nine cabinets, four microphones, equaliser, seven modulation effects, three echoes and four reverbs. You can load your own impulse responses.
- **Is open about its sources.** Every part says whether its gear is documented by the people who recorded it, reported by magazines, or our estimate, with links.

| Start page | A song in drop C, with the guitar in standard | Tuner |
| --- | --- | --- |
| ![The first of four steps asks where the guitar is plugged in](docs/pictures/start.png) | ![Chop Suey: a black high-gain amp. The window says to tune the low E down to D, the app does the rest](docs/pictures/drop-c.png) | ![The tuner shows that the A string is 8 cents too low](docs/pictures/tuner.png) |

The app can be used without a mouse, and every control has a name for screen readers. The plugin window cannot do that yet.

## Status

This is an early version. Everything was measured with a simulated guitar: the levels of all tones, the tuner, the sustainer, the tuning change, the search for a tone from a recording, and the plugin in a small test host. It has not been tried with real guitars, interfaces and music programs yet, so please [say so](https://github.com/diellirexhaj/ampwright/issues) when something does not work with yours.

## How close are the tones?

They are starting points. The amps, pedals and speakers are our own models of common circuit types, not measurements of real units. For 383 of the 1,165 parts no source describes the gear, so the tone is an estimate, and the app says so. Your fingers, guitar and strings make a large part of the sound, and records have mixing on top.

If you know better, please [send a better tone](docs/TONES.md).

## Download

Get the latest version from [Releases](https://github.com/diellirexhaj/ampwright/releases).

- **App:** unpack and start `ampwright`.
- **Plugin on Windows:** copy `Ampwright.vst3` to `C:\Program Files\Common Files\VST3`.
- **Plugin on macOS:** copy `Ampwright.vst3` to `~/Library/Audio/Plug-Ins/VST3`.
- **Plugin on Linux:** copy `Ampwright.vst3` to `~/.vst3`.

The files are not signed, so Windows and macOS warn you at the first start. [INSTALL.txt](docs/INSTALL.txt) says what to do then.

You need an audio interface with a guitar input. The app looks for the shortest delay that plays without gaps and shows it in the settings. How much of the guitar goes in is measured on the Input page; the level at the bottom left goes on top of that.

## Build it yourself

You need a current stable [Rust](https://rustup.rs).

```console
cargo run --release -p ampwright-app      # the app
cargo xtask bundle                        # plugin and app, into target/bundled
cargo xtask demo "bohemian rhapsody"      # hear every part of a song as WAV files, without a guitar
```

On Linux, the packages in [ci.yml](.github/workflows/ci.yml) are needed first.

## How it is built

| Folder | Content |
| --- | --- |
| `crates/engine` | The sound: pickups, pedals, amps, cabinets, effects. No dependencies on audio devices or windows |
| `crates/presets` | Reads, checks and searches tones |
| `crates/tonematch` | Finds a tone from a recording |
| `crates/session` | What is loaded, guitars, saved files, switching without gaps |
| `crates/ui` | The window, shared by the app and the plugin |
| `crates/plugin`, `crates/app` | VST3 and CLAP plugin, and the app |
| `crates/wasapi` | The way through Windows to the interface, with as little delay as it allows |
| `crates/web`, `site` | The same sound engine in a browser, and the website around it |
| `presets` | All tones as text files |
| `art` | Python that builds the amps and pedals in Blender |

One tone with amp and cabinet takes about 2.5% of one processor core at 48 kHz, and about 5% with every pedal and effect switched on (measured on a desktop PC with `cargo run --release -p ampwright-engine --example load`).

## Licence

MIT, see [LICENSE](LICENSE). The Inter font has its own licence in [`assets/fonts`](assets/fonts).

Song and artist names say which recording a tone is meant for. The project has no connection to the artists or to makers of guitar gear, and contains no recordings.
