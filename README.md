# Velvet73

*A Rhodes Mark I Stage 73 and the Fender Twin Reverb it was plugged into (or the Leslie, on the nights it was, or the Suitcase it was born with), modelled from the tine up.*

<a class="bmc" href="https://buymeacoffee.com/jardimsonoro" rel="noopener">
    <img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy Me a Coffee" width="217" height="60" loading="lazy">
</a>

AU · VST3 · CLAP · standalone. macOS (Apple Silicon), Windows and Linux (x86_64).

![Velvet73](docs/screenshot.png)

## What is it, exactly?

An electric piano that is not a recording of one. There are no samples in here. There are 73 tone generators (88 if you ask), and each of them is computed while you play: a neoprene-tipped hammer hits a tapered steel tine, the tine bends in seven ways at once, and its tip swings across the edge of a magnet whose field is anything but linear. Play softly and you get a sine wave with manners. Play hard and the tip sweeps past the edge and you get the bark. Nobody designed the bark. It is a side effect of a pickup, and it became a genre.

In version 0.5 the whole generator was taken apart and rebuilt, because it sounded like a synthesizer doing an impression. This time it learned from the real thing: 65 notes of a 1977 Stage and a chromatic scale of a Suitcase were measured, partial by partial, and the physics was adjusted until it agreed with them. The old pickup turned out to be the main offender (its upper harmonics were up to 20 dB too eager). The knock in the wood turned out to be missing. The damper turned out to be in too much of a hurry. By the yardstick we used, the plug-in is now about as far from a given Rhodes as another Rhodes is: 6.4 dB against 6.8. It used to be 8.5. The full confession, with tables, is in [docs/MEASUREMENTS.md](docs/MEASUREMENTS.md).

The pickups are wired in series and parallel into one inductive harp, which meets the Stage's nameboard: a Volume pot and a control called Bass Boost that, on inspection, cuts bass. Then a cable, and the Vibrato channel of a silverface Twin Reverb: two 7025 stages, the tone stack, a spring tank, an optical tremolo with the temperament of a neon lamp, a 12AT7 phase inverter, four 6L6GCs with negative feedback and a power supply that sags when you lean on it, a 2×12 cabinet and a microphone somebody left in front of it.

Or, on the other nights, a Leslie 147: a horn and a drum spinning in a wooden box, two microphones, and a mod wheel to change your mind with. Or the Suitcase's own amplifier: a transistor preamp, two twelves a side, and a stereo vibrato made of two light bulbs taking turns.

Every number has a source: the Rhodes Service Manual, five Rhodes and Fender patents, laser-vibrometer measurements of real tines (Gabrielli et al., 2020), and recordings of three real pianos. What is measured and what is a design decision is written down in [docs/CIRCUIT.md](docs/CIRCUIT.md).

## Installing

| System | What to do |
|---|---|
| macOS | Unzip, run `./install.sh` (or copy `Velvet73.component` / `.vst3` / `.clap` into `~/Library/Audio/Plug-Ins/…`). If macOS objects to an unsigned stranger: `xattr -cr ~/Library/Audio/Plug-Ins/Components/Velvet73.component` |
| Windows | Copy `Velvet73.vst3` to `C:\Program Files\Common Files\VST3` and/or `Velvet73.clap` to `C:\Program Files\Common Files\CLAP` |
| Linux | Copy `Velvet73.vst3` to `~/.vst3` and/or `Velvet73.clap` to `~/.clap` |

In Ableton Live it appears under Plug-ins → Jardim Sonoro → Velvet73. There is also a standalone application, for people who keep their pianos away from computers.

## First contact (in five minutes)

1. Load it. You get **Factory**: a 1975 Stage fresh off the regulation bench, into a Twin on 4.
2. Play a chord softly. That is the bell.
3. Play the same chord as if you meant it. That is the bark. If it barks too early or too late for your keyboard, move **Touch**.
4. Hold the sustain pedal (CC 64) and play something loud and low. When a key lands on its bed the whole piano jumps, and the free tines answer.
5. Turn **Voicing** towards Bell and listen to the octave appear over the note. Turn it towards Deep and it becomes a sine with good posture.
6. Switch the Twin to **DI**. That is the piano with no amplifier, straight into the desk. Switch back.
7. Raise **Intensity**. The Twin's "Vibrato" is a tremolo. Fender called it vibrato, and the vibrato on their guitars a tremolo. It has never been fixed.
8. Switch the amp to **Leslie** and push the mod wheel up. The horn is at speed in about a second. The drum takes five. That disagreement is most of the charm.
9. Switch it to **Suitcase** and raise **Intensity**. Left lamp, right lamp. Put headphones on for this one.

## The panel, explained

**Piano** (amber): the regulation a technician would do with a screwdriver.

| Control | What it does |
|---|---|
| Voicing | Height of the tine tip against the pickup's edge. On the edge (Bell), the octave dominates. Slightly above (Factory), the richest tone. Well off (Deep), mostly the fundamental. |
| Pickup | Gap between tine and pickup. Closer is louder and barks sooner. The bass pickups sit closer than the rest, and a tine that sits high gets its pickup moved in, the way a technician evens out the level by ear. |
| Hammer | Hardness of the neoprene tips against the factory grading (30 to 90 durometer from bass to treble). |
| Touch | How much of your key velocity reaches the hammers. Lower keeps the bark for the loud notes. |
| Condition | Regulated, Studio, Gigged, Road worn. Tuning drift, uneven voicing, tired tines, worn dampers. The same piano every time you open it, just older. |
| Tuning | A4, 430 to 450 Hz. |
| Stretch tuning | The stretch chart from the service manual. Rhodes left the factory in equal temperament; tuners usually did not. |
| Keys | 73, or 88 with seven extra bass tines that have no tone bars (and sound like it). |

**Stage** (teal): the nameboard, in circuit with the harp.

| Control | What it does |
|---|---|
| Volume | The 10 kΩ pot. Loaded by the harp's inductance it is also a low-pass filter around 4 kHz. This is part of why a Stage sounds warm. |
| Bass Boost | A 50 kΩ rheostat across 47 nF. Fully up: flat. Turned down: less bass. The name is aspirational. |
| Harp | Inductance of the pickup harp, 0.33 to 0.85 H. Higher is darker. |
| Cable | Cable length, 1 to 15 m. Cables have capacitance. Capacitance has opinions. |
| Original / Modded / Direct | The factory nameboard, the technicians' favourite mod (50k, 250k, 10 nF, more top end), or the harp straight to the cable. |

**Twin Reverb** (blue): the Vibrato channel, which is where a Rhodes was plugged.

| Control | What it does |
|---|---|
| Volume, Treble, Middle, Bass | The amp's own knobs, 1 to 10. The tone stack is solved as a circuit, so the knobs interact as they do on the amp. |
| Reverb | The spring tank. Hit it hard and it splashes. |
| Speed, Intensity | The optical tremolo. At Intensity 1 it is off. |
| Mic | Microphone position, from the dust cap (brighter) to the cone edge (darker). |
| Noise | Hum and hiss as built (100%). Zero, if you must. |
| Output | Final level. |
| Twin / Line / DI / Leslie / Suitcase | Cabinet and mic, the amp's speaker tap without the cabinet, no amp at all, or one of the other two amplifiers. |
| Bright | The 120 pF bright cap. Most audible with the Volume low, as on the amp. |

**Leslie 147** (blue, when the amp is set to Leslie): the rotary speaker instead of the Twin, in stereo.

| Control | What it does |
|---|---|
| Drive | The combo preamp's level into the 147's 40 W amplifier. Past halfway it breaks up. |
| Horn/Drum | Balance between the rotating horn (treble) and the drum (bass). |
| Mic width | Angle between the two microphones: 0° is mono, 180° is one each side. |
| Rotor | Slow (chorale), Fast (tremolo), or Stop (motors off: the rotors coast to rest). The mod wheel (CC 1) also switches slow and fast, as organists do; touching Rotor takes control back. |
| Noise, Output | As on the Twin. |

![Velvet73 into the Leslie](docs/screenshot-leslie.png)

**Suitcase** (blue, when the amp is set to Suitcase): the piano's own 80 W amplifier and speakers, in stereo. It takes the harp before the nameboard, so the Stage panel's Volume and Bass Boost are out of the circuit, as they are on a Suitcase, which has neither.

| Control | What it does |
|---|---|
| Volume, Bass, Treble | The transistor preamp. It stays clean longer than the Twin and is less charming about it when it stops. |
| Speed, Intensity | The stereo vibrato, which is a pan. Each side comes on in ten milliseconds and fades over a hundred, because that is how light bulbs and photocells behave (measured on a real one). At Intensity 1 it is off. |
| Mic | As on the Twin, one microphone per side. |
| Noise, Output | As on the Twin. |

![Velvet73 as a Suitcase](docs/screenshot-suitcase.png)

The two lamps in the panel are the two lamps in the circuit. As for the Leslie: the horn and the drum, seen from above, turn in the panel at the speed they are really turning. The pitch wobble is not an LFO: the horn's mouth really travels towards and away from each microphone, and so do its reflections off the cabinet walls, each with its own Doppler shift.

MIDI CC 120 (All Sound Off) silences everything at once. The **Pedal** lamp shows CC 64. The **harp** display shows each tine swinging; the glow is how far its tip moves.

## The presets

They live inside the plug-in (the selector at the top), not in your DAW's browser.

| Category | Presets |
|---|---|
| Stage | Factory, Bark, Bell, Deep Ballad |
| Twin | Vibrato Channel, Pushed Twin, Spring Wash |
| Suitcase | Suitcase 73, Slow Pan, Fusion |
| Leslie | Chorale, Gospel Grit |
| Studio | DI Console, Modded Stage, Twin Line Out |
| Worn | Road Worn, Stage 88 |

Changing preset resets the tines, so nothing from the last piano keeps ringing into the next one.

## Observations (recipes)

- **Seventies fusion:** Bark, Touch around 60%, play the left hand hard.
- **Ballad on a small stage:** Vibrato Channel, Speed 3, Intensity 5, sustain pedal down.
- **The record that was mixed through the desk:** DI Console, Bass Boost at 70%.
- **The piano in the rehearsal room nobody has serviced since 1983:** Road Worn, Noise 130%.
- **Glass:** Bell, Hammer above Factory, Bright on.
- **Slow song, 1974:** Slow Pan, sustain pedal down, left hand in tenths.
- **Sunday morning:** Chorale, sustain pedal down, mod wheel up for the last chorus.

## Questions occasionally asked

**Is it a sample library?** No. Every tine, hammer and pickup is computed while you play.

**Is there AI in it?** No. There is physics, a few circuits and some patience.

**Why is the output mono?** Because the Twin is mono. Switch to the Leslie or the Suitcase and it is stereo.

**You measured recordings. Is that sampling?** No. The recordings told us where the harmonics are, how fast they fade and how the damper lands. None of that audio is in the plug-in or in this repository.

**It distorts too early.** Lower Touch, raise Pickup a little, or turn the Twin down. A real Stage into a Twin on 7 also distorts early.

**Is this affiliated with Rhodes, Fender or Leslie?** No. Rhodes, Fender and Leslie are trademarks of their owners and are named here only to say what was modelled.

## Roadmap

- The 100 W (Janus) Suitcase preamp, and its speakers measured instead of deduced
- Double strikes, and tines touching the pickup

Found something that sounds wrong? Open an issue with the preset, the register and how hard you played. Pull requests are welcome.

## Building from source

```
cargo test --release --lib
cargo truce install --au2 --user     # or --vst3 / --clap
```

Rust, [truce](https://crates.io/crates/truce) and egui. The engineering record is in [docs/CIRCUIT.md](docs/CIRCUIT.md), the measurements in [docs/MEASUREMENTS.md](docs/MEASUREMENTS.md), the research in [docs/RESEARCH.md](docs/RESEARCH.md) and the pickup analysis in [docs/PICKUP_ANALYSIS.md](docs/PICKUP_ANALYSIS.md).

## Thanks

To the people who recorded their pianos properly and let others study them: J. Learman ([jRhodes3d](https://github.com/sfzinstruments/jlearman.jRhodes3d), CC BY 4.0), Matt Blostein, and the RWC Music Database (AIST). They have no part in this plug-in beyond having been listened to very carefully.

## Licence

MIT, Jardim Sonoro. Not affiliated with, endorsed by or connected to Rhodes, Fender, Leslie, CBS, Hammond or their successors.
