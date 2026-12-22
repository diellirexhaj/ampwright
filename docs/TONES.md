# Making and sharing tones

A tone is a small text file (TOML). You can make one in the app and export it, or write it by hand. Files with mistakes are refused with a message that says what is wrong and where.

## Share a tone

1. Save your tone in the app and export it, or start from a file in [`presets/styles`](../presets/styles) or [`presets/guitars`](../presets/guitars).
2. Put it into `presets/community/<your-name>/<tone-name>.toml`.
3. Run `cargo xtask levels`, which measures how loud the tone is, and `cargo xtask check-presets`. The check also runs on every pull request.
4. Open a pull request. Say what guitar and pickup you used.

The next release then contains your tone, with your name on it.

You can also share a file directly: whoever gets it opens it in the app. A tone file holds settings and text only. It cannot run anything.

## Where the tones are

| Folder | What is in it |
| --- | --- |
| `presets/songs/<artist>/<title>.toml` | Songs, with one part for every guitar |
| `presets/guitars/<kind>/<tone>.toml` | Tones made for one kind of guitar |
| `presets/styles/` | Other general tones; `styles/neoclassical/` has those for neoclassical playing |
| `presets/community/<name>/<tone>.toml` | Your tones |
| `presets/genres.toml` | The styles of music of every artist in `songs` |
| `presets/levels.toml` | Written by `cargo xtask levels` |

## Licence

Say in the file how others may use the tone: `CC0-1.0` (free for everything) or `CC-BY-4.0` (free, with your name). Without a licence line it counts as `CC0-1.0`. Only share what you made yourself.

## Rules for the library

- Settings only, no audio and no impulse responses.
- Your own words in `gear`, `description` and `tips`.
- No claims that a tone is the same as a record.
- Name real gear only in `gear`, as a fact about a recording. Amps and pedals in the app have neutral names.
- Names of guitar makers only describe a kind of guitar ("for guitars like a Les Paul"). No tone comes from a maker or is named after one.
- For songs: every distinct guitar gets its own `[[part]]`, in the order they are first heard. `sources` has the web addresses where the gear is described. A new artist also needs a line in `presets/genres.toml`; the check fails without it.
- For tones in `presets/guitars`: name the guitar in `guitars`, use a pickup that such a guitar has, and say in `tips` how to set pickup, volume and tone knob.

## A complete example

```toml
schema = 1

[tone]
name = "Late night lead"
author = "Your name"
license = "CC0-1.0"
description = "Soft lead with a long echo."
guitars = ["strat", "hss"]
genres = ["blues"]

[[part]]
id = "main"
name = "Lead"
role = "lead"
target_pickup = "single-coil-neck"
confidence = "by-ear"
tips = "Turn the guitar's tone knob to 7."

[part.chain]
comp = { sustain = 3.0, level_db = 0.0 }
drive = { model = "transparent-overdrive", drive = 4.0, tone = 5.0, level = 6.0 }
amp = { model = "us-clean", gain = 5.0, bass = 5.0, middle = 6.0, treble = 5.5, presence = 4.5, master = 5.0 }
cab = { model = "2x12-us", mic = "ribbon", distance_cm = 8.0 }
delay = { kind = "tape", time_ms = 420.0, feedback = 0.3, mix = 0.2 }
reverb = { kind = "spring", decay_s = 2.0, mix = 0.15 }
```

A song has a `[song]` section with `title`, `artist` and `year` instead of `[tone]`.

## For which guitar and which style

Both fields belong to `[tone]` and are optional. The library uses them for browsing. Versions of the app from before these fields refuse a file that has them, so leave them out if you want to share a tone with somebody who has not updated.

`guitars` lists the kinds of guitar that a tone was made for. Leave it out when any guitar with the right pickup will do: a tone without it is offered for every guitar that has a pickup like `target_pickup`.

| Id | Kind of guitar |
| --- | --- |
| `les-paul`, `sg`, `prs`, `semi-hollow` | Two humbuckers: like a Les Paul, an SG, a PRS (also with split coils), an ES-335 |
| `hollow` | Hollow body with Filtertron pickups |
| `mini-humbucker`, `p90` | Two mini humbuckers, two P90 |
| `strat` | Three single coils, like a Stratocaster |
| `tele`, `offset` | Two single coils, like a Telecaster, or like a Jazzmaster or Jaguar |
| `hss`, `hsh` | One humbucker and two single coils, two humbuckers and one single coil |
| `superstrat`, `active` | Two hot humbuckers, two active humbuckers |
| `seven-string` | Seven strings |
| `acoustic` | Acoustic guitar with a pickup under the saddle |

`genres` lists styles of music: `rock-n-roll`, `blues`, `surf`, `classic-rock`, `hard-rock`, `heavy-metal`, `thrash-metal`, `modern-metal`, `neoclassical`, `prog`, `psychedelic`, `punk`, `grunge`, `alternative`, `indie`, `pop`, `funk-soul`, `country`, `folk`, `jazz-fusion`.

Songs do not name their style. It comes from the artist's line in `presets/genres.toml`, where the name is the folder of the artist and the most fitting style stands first:

```toml
ac-dc = ["hard-rock", "classic-rock"]
```

The kind of sound (clean, crunch, heavy, lead, fuzz, acoustic, echo and hall) is not written down anywhere. The app works it out from the role, the pickup and the settings of the part.

## Fields of a part

| Field | Meaning |
| --- | --- |
| `id` | Short name in lower case with dashes, unique in the file |
| `name` | What people see |
| `role` | `rhythm`, `lead`, `clean`, `acoustic`, `riff` or `texture` |
| `target_pickup` | The pickup the tone was made with, as type and position: `humbucker-bridge`, `p90-neck` |
| `pickup_phase` | `"out"` when two pickups work against each other |
| `confidence` | `documented`, `reported`, `estimated` or `by-ear` |
| `sources` | Web addresses, needed for `documented` and `reported` |
| `player`, `gear`, `tips`, `tuning`, `capo` | Optional |

Pickup types: `single-coil`, `single-coil-hot`, `single-coil-stacked`, `p90`, `humbucker`, `humbucker-hot`, `humbucker-active`, `humbucker-mini`, `split-coil`, `filtertron`, `lipstick`, `gold-foil`, `piezo`.
Positions: `neck`, `neck-middle`, `middle`, `middle-bridge`, `both`, `bridge`.

## The chain

Everything is optional; what is not in the file is off. Knobs go from 0 to 10. The order of the sound is the order of this table.

| Section | Settings |
| --- | --- |
| `sustain` | `mode`: `natural`, `mix`, `harmonic`; `amount`. Holds single notes, for parts played with a sustainer or in front of a loud amp |
| `gate` | `threshold_db`, `hold_ms`, `release_ms` |
| `pitch` | `semitones` (-24 to 24), `mix` |
| `comp` | `sustain`, `level_db` |
| `wah` | `mode`: `cocked`, `auto`; `freq_hz` |
| `drive` | `model`: `clean-boost`, `treble-boost`, `green-overdrive`, `transparent-overdrive`, `hard-distortion`, `round-fuzz`, `big-fuzz`, `octave-fuzz`; `drive`, `tone`, `level` |
| `amp` | `model`: `us-tweed`, `us-clean`, `us-lead`, `us-high-gain`, `brit-chime`, `brit-plexi`, `brit-800`, `brit-loud-clean`, `solid-state-clean`, `direct`; `gain`, `bass`, `middle`, `treble`, `presence`, `master` |
| `cab` | `model`: `1x12-us`, `2x12-us`, `4x10-tweed`, `2x12-blue`, `4x12-green`, `4x12-v30`, `2x12-solid`, `acoustic-body`, `none`; `mic`: `dynamic-center`, `dynamic-edge`, `ribbon`, `condenser`; `distance_cm` |
| `eq` | Up to 5 bands: `eq = [{ freq_hz = 800.0, gain_db = -2.0, q = 0.8 }]` |
| `mod` | `kind`: `chorus`, `flanger`, `phaser`, `vibe`, `tremolo`, `vibrato`, `rotary`; `rate_hz`, `depth`, `mix` |
| `delay` | `kind`: `tape`, `analog`, `digital`; `time_ms`, `feedback`, `mix` |
| `reverb` | `kind`: `spring`, `plate`, `room`, `hall`; `decay_s`, `mix` |
| `level_db` | Volume of the part. The app levels tones by itself, so leave it at 0 unless a part should stand out |

## Checking a tone without hearing it

`cargo xtask compare` plays a synthetic guitar through the general tones and prints what it measures: distortion, how much the tone evens out loud and soft playing, the centre of the spectrum, the share of boomy, muddy and fizzy frequencies, the hiss, and which other tone is most similar. `cargo xtask compare guitars/strat` does it for the tones whose name begins like that. Tones with a distance below 2.5 are nearly the same tone twice. The numbers find mistakes; they do not say whether a tone is good.
