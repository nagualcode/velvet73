use super::*;
use crate::dsp::engine::Engine;
use crate::params::controls_from_preset;
use crate::params::VelvetParamsParamId as P;
use std::time::Duration;
use truce_test::{InputSource, assert_no_audio_alloc, assertions, driver};

// With `--features rt-paranoid` this allocator counts what the audio thread
// asks for; without it the allocation test below proves nothing.
truce::enable_rt_paranoid!();

/// The alarm itself: it must be connected, and it must ring.
#[cfg(feature = "rt-paranoid")]
#[test]
fn the_allocation_alarm_rings() {
    assert!(truce_core::rt::is_active(), "the checking allocator is not installed");
    let ((), n) = truce_core::rt::audit(|| {
        let _audio = truce_core::rt::RtSection::enter();
        std::hint::black_box(vec![0u8; 64]);
    });
    assert!(n > 0, "an allocation on the audio thread went unnoticed");
}

#[test]
fn info_and_buses_are_valid() {
    truce_test::assert_valid_info::<Plugin>();
    truce_test::assert_bus_config_instrument::<Plugin>();
    truce_test::assert_no_duplicate_param_ids::<Plugin>();
    truce_test::assert_param_defaults_match::<Plugin>();
    truce_test::assert_au_type_codes_ascii::<Plugin>();
    truce_test::assert_fourcc_roundtrip::<Plugin>();
}

/// Renders the editor for the README.
/// `cargo test --release --lib screenshots -- --ignored`
#[test]
#[ignore]
fn screenshots() {
    let params = Arc::new(VelvetParams::new());
    let preset = crate::presets::library().iter().find(|p| p.name == "Factory").unwrap();
    for (k, v) in &preset.values {
        if let Some(id) = crate::ui::key_id(k) {
            params.set_plain(id.into(), *v);
        }
    }
    let ui = &params.ui;
    // A pedalled F major 9 ringing out.
    for (key, mm) in [(21usize, 3.4f32), (32, 2.6), (35, 2.2), (37, 1.9), (40, 1.6), (44, 0.9), (56, 0.4), (28, 0.3), (47, 0.25), (52, 0.2)] {
        store_f32(&ui.level[key - 1], mm);
    }
    ui.sustain.store(1, Ordering::Relaxed);
    std::fs::create_dir_all("docs").unwrap();
    let mut editor = Velvet::editor(params.clone());
    editor.set_scale_factor(2.0);
    if let Some((px, w, h)) = editor.screenshot(params.clone()) {
        truce_test::save_png(std::path::Path::new("docs/screenshot.png"), &px, w, h);
    }
    // The same piano into the Leslie, horn and drum caught mid-turn.
    params.set_plain(P::Amp.into(), 3.0);
    params.set_plain(P::Rotor.into(), 1.0);
    store_f32(&ui.horn, 2.4);
    store_f32(&ui.drum, 0.7);
    ui.rotor.store(1, Ordering::Relaxed);
    let mut editor = Velvet::editor(params.clone());
    editor.set_scale_factor(2.0);
    if let Some((px, w, h)) = editor.screenshot(params.clone()) {
        truce_test::save_png(std::path::Path::new("docs/screenshot-leslie.png"), &px, w, h);
    }
    // And on its own legs, the left lamp just gone out.
    let preset = crate::presets::library().iter().find(|p| p.name == "Slow Pan").unwrap();
    for (k, v) in &preset.values {
        if let Some(id) = crate::ui::key_id(k) {
            params.set_plain(id.into(), *v);
        }
    }
    store_f32(&ui.lamp[0], 0.25);
    store_f32(&ui.lamp[1], 1.0);
    let mut editor = Velvet::editor(params.clone());
    editor.set_scale_factor(2.0);
    if let Some((px, w, h)) = editor.screenshot(params.clone()) {
        truce_test::save_png(std::path::Path::new("docs/screenshot-suitcase.png"), &px, w, h);
    }
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

#[test]
fn state_round_trips_and_survives_garbage() {
    truce_test::assert_state_round_trip::<Plugin>();
    truce_test::assert_corrupt_state_no_crash::<Plugin>();
    truce_test::assert_empty_state_no_crash::<Plugin>();
}

/// Untouched, only the amp's own hum and hiss (well below −60 dBFS).
#[test]
fn untouched_it_is_quiet() {
    let r = driver!(Plugin).sample_rate(48_000.0).channels(2).block_size(256).duration(Duration::from_millis(1200)).input(InputSource::Silence).run();
    assertions::assert_no_nans(&r);
    let db = 20.0 * rms(&r.output[0][24_000..]).max(1e-9).log10();
    assert!(db < -60.0, "idle floor too loud: {db:.1} dBFS");
}

#[test]
fn a_key_sounds_and_fades() {
    let r = driver!(Plugin)
        .sample_rate(44_100.0)
        .channels(2)
        .block_size(128)
        .duration(Duration::from_millis(3000))
        .script(|s| {
            s.wait_ms(100);
            s.note_on(57, 0.8);
            s.wait_ms(800);
            s.note_off(57);
        })
        .run();
    assertions::assert_no_nans(&r);
    let sr = 44_100;
    let on = 20.0 * rms(&r.output[0][sr / 4..sr * 8 / 10]).max(1e-9).log10();
    let late = 20.0 * rms(&r.output[0][sr * 5 / 2..sr * 3]).max(1e-9).log10();
    assert!(on > -36.0, "key too quiet: {on:.1} dBFS");
    assert!(late < on - 40.0, "note does not fade after the damper: {on:.1} -> {late:.1}");
}

/// The pitch of the fundamental (from zero crossings of the DI signal at
/// low velocity, where the pickup adds little).
#[test]
fn keys_are_in_tune() {
    let fs = 96_000.0;
    let mut c = VelvetParams::new().controls();
    c.amp = crate::dsp::engine::AmpMode::Di;
    c.stretch = false;
    c.condition = 0.0;
    c.noise = 0.0;
    c.voicing = 1.0; // far off the axis: the fundamental dominates
    for note in [33u8, 45, 57, 69, 81] {
        let mut e = Engine::new(fs, SERIAL);
        e.note_on(note, 0.3, &c);
        let mut buf = vec![0.0f32; 96_000];
        e.process(&c, &mut buf);
        let seg = &buf[20_000..90_000];
        let mut crossings = Vec::new();
        for k in 1..seg.len() {
            if seg[k - 1] < 0.0 && seg[k] >= 0.0 {
                let t = (k - 1) as f64 + f64::from(-seg[k - 1] / (seg[k] - seg[k - 1]));
                crossings.push(t);
            }
        }
        let n = crossings.len() - 1;
        let f = n as f64 * fs / (crossings[n] - crossings[0]);
        let want = 440.0 * 2f64.powf((f64::from(note) - 69.0) / 12.0);
        let cents = 1200.0 * (f / want).log2();
        assert!(cents.abs() < 3.0, "note {note}: {f:.2} Hz, {cents:+.1} cents");
    }
}

#[test]
fn panic_silences_everything_at_once() {
    let r = driver!(Plugin)
        .sample_rate(48_000.0)
        .block_size(64)
        .duration(Duration::from_millis(1600))
        .script(|s| {
            s.cc(64, 1.0);
            for n in [41, 52, 55, 57, 60] {
                s.note_on(n, 1.0);
            }
            s.wait_ms(1000);
            s.cc(120, 0.0); // All Sound Off
            s.wait_ms(580);
        })
        .run();
    assertions::assert_no_nans(&r);
    let sr = 48_000;
    let before = rms(&r.output[0][sr * 8 / 10..sr]);
    let after = rms(&r.output[0][sr + sr / 10..sr + sr / 4]);
    assert!(before > 0.005, "nothing sounding before the panic");
    assert!(after < before * 0.05, "panic did not silence: {before} -> {after}");
}

#[test]
fn process_is_allocation_free() {
    assert_no_audio_alloc(|| {
        driver!(Plugin)
            .duration(Duration::from_millis(200))
            .script(|s| {
                s.cc(64, 1.0);
                s.note_on(60, 0.9);
                s.note_on(67, 0.5);
                s.set_param(P::Voicing, 0.1);
                s.set_param(P::Gap, 0.9);
                s.set_param(P::Treble, 1.0);
                s.set_param(P::Intensity, 0.8);
                s.wait_ms(40);
                s.note_on(72, 0.7);
                s.set_param(P::Board, 0.5);
                s.set_param(P::Condition, 1.0);
                s.set_param(P::Keys, 1.0);
                s.wait_ms(40);
                s.cc(64, 0.0);
                s.note_off(60);
                s.set_param(P::Amp, 3.0); // the Leslie (the driver writes plain values)
                s.cc(1, 1.0);
                s.note_on(64, 0.8);
                s.set_param(P::LeslieWidth, 0.2);
                s.wait_ms(20);
                s.set_param(P::Amp, 4.0); // the Suitcase
                s.set_param(P::Speed, 8.0);
                s.set_param(P::Intensity, 9.0);
                s.note_on(43, 1.0);
                s.wait_ms(20);
                s.cc(120, 0.0);
            })
            .run()
    });
}

/// The Leslie: stereo (the two microphones differ), the mod wheel takes
/// the rotor to fast and back, and nothing runs away.
#[test]
fn the_leslie_is_stereo_and_follows_the_wheel() {
    let r = driver!(Plugin)
        .sample_rate(48_000.0)
        .channels(2)
        .block_size(128)
        .duration(Duration::from_millis(3000))
        .script(|s| {
            s.set_param(P::Amp, 3.0);
            s.cc(64, 1.0);
            for n in [41, 52, 55, 57, 60] {
                s.note_on(n, 0.8);
            }
            s.wait_ms(500);
            s.cc(1, 1.0);
        })
        .run();
    assertions::assert_no_nans(&r);
    let (l, rr) = (&r.output[0], &r.output[1]);
    let diff: f32 = l.iter().zip(rr).map(|(a, b)| (a - b) * (a - b)).sum::<f32>() / l.len() as f32;
    let tot: f32 = l.iter().map(|a| a * a).sum::<f32>() / l.len() as f32;
    assert!(diff > 0.01 * tot, "left and right are the same: {diff} vs {tot}");
    let peak = l.iter().chain(rr).fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(peak < 1.0, "peak {peak}");
}

/// The Suitcase: stereo only through its vibrato and its two sets of
/// cones, and the two sides take turns being the louder one.
#[test]
fn the_suitcase_pans() {
    let fs = 48_000.0;
    let mut c = Controls { amp: crate::dsp::engine::AmpMode::Suitcase, noise: 0.0, ..Controls::default() };
    c.knobs.speed = 0.55; // about 3.5 Hz
    c.knobs.intensity = 0.8;
    let mut e = Engine::new(fs, SERIAL);
    for n in [45u8, 57, 60, 64] {
        e.note_on(n, 0.7, &c);
    }
    let n = 96_000;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    e.process_stereo(&c, &mut l, &mut r);
    let mut turns = 0;
    let mut last = 0i32;
    for k in 0..n / 960 {
        let (a, b) = (rms(&l[k * 960..(k + 1) * 960]), rms(&r[k * 960..(k + 1) * 960]));
        let side = if a > 1.5 * b { 1 } else if b > 1.5 * a { -1 } else { 0 };
        if side != 0 && side != last {
            turns += 1;
            last = side;
        }
    }
    assert!((10..=16).contains(&turns), "{turns} turns in two seconds");
    c.knobs.intensity = 0.0;
    e.process_stereo(&c, &mut l, &mut r);
    let (a, b) = (rms(&l[48_000..]), rms(&r[48_000..]));
    assert!((a / b - 1.0).abs() < 0.3, "off, the sides should match: {a} {b}");
}

/// The host's block size is not part of the sound.
#[test]
fn any_block_size_sounds_the_same() {
    let run = |block: usize| {
        let c = Controls { noise: 0.0, ..Controls::default() };
        let mut e = Engine::new(48_000.0, SERIAL);
        e.sustain(true);
        let mut out = vec![0.0f32; 24_000];
        for (k, n) in [(0usize, 40u8), (6_000, 52), (9_000, 55), (12_000, 64)] {
            let end = [6_000, 9_000, 12_000, 24_000][[0usize, 6_000, 9_000, 12_000].iter().position(|x| *x == k).unwrap()];
            e.note_on(n, 0.8, &c);
            for b in out[k..end].chunks_mut(block) {
                e.process(&c, b);
            }
        }
        out
    };
    let (a, b) = (run(256), run(37));
    let d: Vec<f32> = a.iter().zip(&b).map(|(x, y)| x - y).collect();
    let db = 20.0 * (rms(&d) / rms(&a)).max(1e-9).log10();
    assert!(db < -80.0, "blocks of 37 and 256 differ by {db:.0} dB");
}

/// Partials of a note against its fundamental, dB, 0.15 s in.
fn partials(x: &[f32], fs: f64, f0: f64, n: usize) -> Vec<f64> {
    let from = (0.15 * fs) as usize;
    let len = 16_384;
    let seg = &x[from..from + len];
    let mag = |f: f64| {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (k, v) in seg.iter().enumerate() {
            let w = 0.5 - 0.5 * (std::f64::consts::TAU * k as f64 / len as f64).cos();
            let ph = std::f64::consts::TAU * f * k as f64 / fs;
            re += w * f64::from(*v) * ph.cos();
            im += w * f64::from(*v) * ph.sin();
        }
        (re * re + im * im).sqrt()
    };
    let one = mag(f0);
    (1..=n).map(|h| 20.0 * (mag(h as f64 * f0) / one).log10()).collect()
}

/// D4 on the sampled 1977 Stage, as its bark grows: partials 2 to 5 against
/// the fundamental. The piano off the regulation bench (no key straying)
/// has to pass through the same points [MEASURED, docs/MEASUREMENTS.md].
#[test]
fn bark_grows_as_on_the_real_one() {
    use crate::dsp::keys::{Regulation, Unit};
    use crate::dsp::voice::Voice;
    let fs = 96_000.0;
    let real = [[-23.0, -36.0, -60.0], [-17.0, -24.0, -42.0], [-11.0, -15.0, -30.0], [-3.0, -6.0, -25.0]];
    let reg = Regulation { voicing: 0.45, gap_mm: 2.0, hammer: 1.0, condition: 0.0, a4: 440.0, stretch: false };
    let km = Unit::flat().model(62 - 20, &reg, fs);
    let mut curves = Vec::new();
    for k in 0..40 {
        let mut v = Voice::new(km, 1, fs);
        v.set_damper(false);
        v.strike(0.15 * 1.09f32.powi(k));
        let mut out = vec![0.0f32; 32_768];
        for b in out.chunks_mut(64) {
            v.process(b);
        }
        curves.push(partials(&out, fs, km.f0, 4));
    }
    for r in real {
        let c = curves.iter().min_by(|a, b| (a[1] - r[0]).abs().total_cmp(&(b[1] - r[0]).abs())).unwrap();
        assert!((c[1] - r[0]).abs() < 1.5, "H2 {} never reached", r[0]);
        assert!((c[2] - r[1]).abs() < 5.0, "at H2 {}: H3 {:.0}, real {}", r[0], c[2], r[1]);
        assert!((c[3] - r[2]).abs() < 9.0, "at H2 {}: H4 {:.0}, real {}", r[0], c[3], r[2]);
    }
}

/// The felt lands softly and grips over a few hundredths of a second: the
/// note is 15 dB down within 80 ms of the key coming up, and still audible
/// at 20 [MEASURED].
#[test]
fn the_damper_takes_its_time() {
    let fs = 48_000.0;
    let c = Controls { amp: crate::dsp::engine::AmpMode::Di, noise: 0.0, ..Controls::default() };
    for note in [50u8, 62, 74] {
        let mut e = Engine::new(fs, SERIAL);
        e.note_on(note, 0.7, &c);
        let mut out = vec![0.0f32; 24_000];
        e.process(&c, &mut out);
        let before = rms(&out[20_000..]);
        e.note_off(note, &c);
        e.process(&c, &mut out);
        let at = |ms: usize| 20.0 * (rms(&out[ms * 48..(ms + 10) * 48]) / before).log10();
        assert!(at(5) > -12.0, "note {note} cut dead: {:.0} dB at 10 ms", at(5));
        assert!(at(80) < -15.0, "note {note} not damped: {:.0} dB at 85 ms", at(80));
    }
}

#[test]
fn extreme_settings_stay_finite_and_bounded() {
    let r = driver!(Plugin)
        .sample_rate(48_000.0)
        .duration(Duration::from_millis(2500))
        .script(|s| {
            for p in [P::Voicing, P::Hammer, P::Touch, P::Condition, P::AmpVolume, P::Treble, P::Bass, P::Middle, P::Reverb, P::Intensity, P::Noise, P::Output, P::Keys] {
                s.set_param(p, 1.0);
            }
            s.set_param(P::Gap, 0.0);
            s.cc(64, 1.0);
            for n in 21..109 {
                s.note_on(n, 1.0);
            }
            s.wait_ms(2000);
        })
        .run();
    assertions::assert_no_nans(&r);
    assertions::assert_peak_below(&r, 1.0);
}

#[test]
fn every_preset_parses_sounds_and_stays_bounded() {
    let mut count = 0;
    for cat in std::fs::read_dir("factory").unwrap() {
        for file in std::fs::read_dir(cat.unwrap().path()).unwrap() {
            let path = file.unwrap().path();
            let c = controls_from_preset(&std::fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let mut e = Engine::new(48_000.0, SERIAL);
            e.sustain(true);
            for n in [41u8, 52, 55, 57, 60] {
                e.note_on(n, 0.8, &c);
            }
            let mut buf = vec![0.0f32; 512];
            let mut peak = 0.0f32;
            for _ in 0..150 {
                e.process(&c, &mut buf);
                for s in &buf {
                    assert!(s.is_finite() && s.abs() <= 1.0, "{}", path.display());
                    peak = peak.max(s.abs());
                }
            }
            assert!(peak > 0.02, "{} is silent ({peak})", path.display());
            count += 1;
        }
    }
    assert!(count >= 1);
}

/// With nothing ringing and no noise, the engine stops simulating and
/// emits exact zeros; a key wakes it at once.
#[test]
fn a_silent_piano_sleeps_and_wakes_on_a_key() {
    let fs = 48_000.0;
    let mut c = VelvetParams::new().controls();
    c.noise = 0.0;
    let mut e = Engine::new(fs, SERIAL);
    let mut buf = [0.0f32; 64];
    e.note_on(60, 0.7, &c);
    for _ in 0..200 {
        e.process(&c, &mut buf);
    }
    assert!(!e.is_asleep(), "asleep under a held key");
    e.note_off(60, &c);
    for _ in 0..(fs as usize * 8 / 64) {
        e.process(&c, &mut buf);
    }
    assert!(e.is_asleep(), "still simulating eight seconds after the release");
    assert!(buf.iter().all(|v| *v == 0.0));
    e.note_on(64, 0.7, &c);
    let mut peak = 0.0f32;
    for _ in 0..200 {
        e.process(&c, &mut buf);
        peak = buf.iter().fold(peak, |m, v| m.max(v.abs()));
    }
    assert!(!e.is_asleep() && peak > 0.01, "no sound after waking: {peak}");
}

/// Harder playing barks: the pickup's harmonics grow faster than the
/// fundamental (the defining Rhodes behaviour).
#[test]
fn harder_playing_barks() {
    let fs = 96_000.0;
    let mut c = VelvetParams::new().controls();
    c.amp = crate::dsp::engine::AmpMode::Di;
    c.noise = 0.0;
    let ratio = |vel: f32| {
        let mut e = Engine::new(fs, SERIAL);
        e.note_on(53, vel, &c);
        let mut buf = vec![0.0f32; 48_000];
        e.process(&c, &mut buf);
        let seg = &buf[9_600..9_600 + 16_384];
        let f0 = 174.61;
        let mag = |f: f64| {
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (k, x) in seg.iter().enumerate() {
                let ph = std::f64::consts::TAU * f * k as f64 / fs;
                re += f64::from(*x) * ph.cos();
                im += f64::from(*x) * ph.sin();
            }
            (re * re + im * im).sqrt()
        };
        20.0 * (mag(2.0 * f0) / mag(f0)).log10()
    };
    let soft = ratio(0.25);
    let hard = ratio(0.9);
    assert!(hard > soft + 10.0, "2nd harmonic re fundamental: pp {soft:.1} dB, ff {hard:.1} dB");
}

/// A key held down (damper lifted, no pedal) catches the jump of the piano
/// when another key lands hard; a key at rest does not stay ringing.
#[test]
fn a_held_key_catches_the_landing() {
    let c = Controls::default();
    let fs = 48_000.0;
    let run = |hold: bool, strike: bool| -> f32 {
        let mut out = vec![0.0f32; 256];
        let mut e = Engine::new(fs, SERIAL);
        if hold {
            // G#2 (104 Hz) pressed softly and held while it rings down.
            e.note_on(44, 0.02, &c);
            for _ in 0..(fs as usize * 4 / 256) {
                e.process(&c, &mut out);
            }
        }
        if strike {
            e.note_on(53, 1.0, &c); // F3, hard
        }
        for _ in 0..40 {
            e.process(&c, &mut out);
        }
        e.tip_mm(44)
    };
    let held = (run(true, true) - run(true, false)).abs();
    let rest = run(false, true);
    eprintln!("G#2 tip change from an F3 blow: held {held:.4} mm (of {:.4}), at rest {rest:.6} mm", run(true, false));
    assert!(held > 1e-2, "held key did not ring: {held}");
    assert!(rest < 1e-4, "damped key rang: {rest}");
}

/// Tip excursion and pickup gap across the register (analysis).
#[test]
#[ignore]
fn register_probe() {
    let c = Controls::default();
    let fs = 48_000.0;
    let mut out = vec![0.0f32; 256];
    for note in [28u8, 33, 36, 40, 45, 53, 60, 72] {
        let mut line = format!("midi {note:3}:");
        for vel in [0.5f32, 0.787, 1.0] {
            let mut e = Engine::new(fs, SERIAL);
            e.note_on(note, vel, &c);
            let mut peak = 0.0f32;
            for _ in 0..(fs as usize / 4 / 256) {
                e.process(&c, &mut out);
                peak = peak.max(e.tip_mm(note));
            }
            line += &format!("  v{vel:.2} tip {peak:5.2} mm");
        }
        eprintln!("{line}");
    }
}

/// Re-strikes under the pedal against fresh strikes at the same velocity:
/// high-frequency (>5 kHz) energy in the first 15 ms (analysis).
#[test]
#[ignore]
fn restrike_onsets() {
    use crate::dsp::{Biquad, Bq};
    let mut c = Controls::default();
    if std::env::var("AMP_DI").is_ok() {
        c.amp = crate::dsp::engine::AmpMode::Di;
    }
    if let Ok(h) = std::env::var("HAMMER") {
        c.hammer = h.parse().unwrap();
    }
    let fs = 48_000.0;
    let vels = [0.35f32, 0.5, 0.42, 0.55, 0.3, 0.48, 0.38, 0.52, 0.45, 0.33, 0.58, 0.4];
    let gaps = [0.31f64, 0.23, 0.37, 0.27, 0.41, 0.19, 0.33, 0.29, 0.43, 0.21, 0.35, 0.3];
    let hf = |e: &mut Engine, n: usize| -> (f32, f32) {
        let mut out = vec![0.0f32; n];
        e.process(&c, &mut out);
        let mut hp = Biquad::new(Bq::Hp, 5000.0, 0.7, fs);
        let mut hp2 = Biquad::new(Bq::Hp, 5000.0, 0.7, fs);
        let h: f32 = out.iter().map(|&x| hp2.run(hp.run(x)).powi(2)).sum();
        let a: f32 = out.iter().map(|x| x * x).sum();
        (h.sqrt(), a.sqrt())
    };
    let win = (0.015 * fs) as usize;
    for note in [60u8, 72, 84] {
        let mut seq = Engine::new(fs, SERIAL);
        seq.sustain(true);
        let mut line = format!("note {note}:");
        for k in 0..12 {
            let mut fresh = Engine::new(fs, SERIAL);
            fresh.sustain(true);
            fresh.note_on(note, vels[k], &c);
            let (hf0, a0) = hf(&mut fresh, win);
            let before = seq.mode_mm(note);
            seq.note_on(note, vels[k], &c);
            let (hf1, a1) = hf(&mut seq, win);
            if std::env::var("MODES").is_ok() && note == 60 {
                let m1 = seq.mode_mm(note);
                let m0 = fresh.mode_mm(note);
                eprintln!("  k{k} touches {} vel {:.2}: before fund {:.3} | inharm (7.1x 20x 40x) seq {:.4} {:.4} {:.4} fresh {:.4} {:.4} {:.4}", seq.touches(note), vels[k], before[0] + before[1], m1[4], m1[5], m1[6], m0[4], m0[5], m0[6]);
            }
            let rest = (gaps[k] * fs) as usize - win;
            let mut out = vec![0.0f32; rest];
            seq.process(&c, &mut out);
            line += &format!(" {:+.0}", 20.0 * ((hf1 / a1) / (hf0 / a0)).log10());
        }
        eprintln!("{line}   (HF/total re fresh strike, dB)");
    }
}

/// Standard MIDI: CC 64 is the sustain pedal and nothing else is. A chord
/// released under CC 64 keeps ringing; the same chord released with the
/// mod wheel (CC 1) all the way up is damped at once.
#[test]
fn only_cc64_is_the_pedal() {
    let run = |cc: u8| {
        let r = driver!(Plugin)
            .sample_rate(48_000.0)
            .block_size(128)
            .duration(Duration::from_millis(1000))
            .script(move |s| {
                s.cc(cc, 1.0);
                for n in [52, 55, 60] {
                    s.note_on(n, 0.8);
                }
                s.wait_ms(200);
                for n in [52, 55, 60] {
                    s.note_off(n);
                }
                s.wait_ms(790);
            })
            .run();
        let sr = 48_000;
        rms(&r.output[0][sr * 8 / 10..sr * 9 / 10])
    };
    let pedal = run(64);
    let wheel = run(1);
    assert!(pedal > 0.01, "CC 64 did not hold the chord: {pedal}");
    assert!(wheel < pedal * 0.1, "CC 1 held the chord like a pedal: {pedal} vs {wheel}");
}
