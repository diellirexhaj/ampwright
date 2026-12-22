# Making and sharing tones

A tone is a small text file (TOML). You can make one in the app and export it, or write it by hand. Files with mistakes are refused with a message that says what is wrong and where.

## Share a tone

1. Save your tone in the app and export it, or start from a file in [`presets/styles`](../presets/styles).
2. Put it into `presets/community/<your-name>/<tone-name>.toml`.
3. Run `cargo xtask levels`, which measures how loud the tone is, and `cargo xtask check-presets`. The check also runs on every pull request.
4. Open a pull request. Say what guitar and pickup you used.

The next release then contains your tone, with your name on it.

You can also share a file directly: whoever gets it opens it in the app. A tone file holds settings and text only. It cannot run anything.

## Licence

Say in the file how others may use the tone: `CC0-1.0` (free for everything) or `CC-BY-4.0` (free, with your name). Without a licence line it counts as `CC0-1.0`. Only share what you made yourself.

## Rules for the library

- Settings only, no audio and no impulse responses.
- Your own words in `gear`, `description` and `tips`.
- No claims that a tone is the same as a record.
- Name real gear only in `gear`, as a fact about a recording. Amps and pedals in the app have neutral names.
- For songs: every distinct guitar gets its own `[[part]]`, in the order they are first heard. `sources` has the web addresses where the gear is described.

## A complete example

```toml
schema = 1

[tone]
name = "Late night lead"
author = "Your name"
license = "CC0-1.0"
description = "Soft lead with a long echo."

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
