//! The whole instrument: 88 tone generators (73 playable on the Stage
//! 73), the harp, the nameboard, the Twin (or a DI, or a Leslie), cabinet
//! and mic.

use super::amp::{AmpKnobs, Twin};
use super::cab::{Box12, Cab};
use super::halo::Halo;
use super::keys::{Regulation, THUD_MS, THUD_N, THUD_UP, Unit};
use super::leslie::{Leslie, LeslieKnobs, LesliePower};
use super::resample::{Decimator, factor_for};
use super::stage::{Board, Nameboard};
use super::suitcase::Suitcase;
use super::voice::Voice;
use super::{HighPass, KEYS, MIDI_LOW, Rng, Smooth};

pub const MAX_CHUNK: usize = 256;
/// Hammer speed of a loud note, m/s.
const LOUD: f32 = 2.4;

#[derive(Clone, Copy, PartialEq)]
pub enum AmpMode {
    /// Fender Twin Reverb, Vibrato channel, 2×12 and a mic.
    Twin,
    /// Twin line out (no cabinet).
    TwinLine,
    /// Straight into the console through a DI.
    Di,
    /// A Leslie 147 with two microphones (stereo).
    Leslie,
    /// The Suitcase's own preamp, vibrato and speakers (stereo).
    Suitcase,
}

impl AmpMode {
    pub fn stereo(self) -> bool {
        matches!(self, Self::Leslie | Self::Suitcase)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Controls {
    // Piano.
    pub voicing: f32,
    pub gap_mm: f32,
    pub hammer: f32,
    pub touch: f32,
    pub condition: f32,
    pub a4: f32,
    pub stretch: bool,
    pub keys88: bool,
    // Stage.
    pub stage_volume: f32,
    pub bass_boost: f32,
    pub harp_h: f32,
    pub cable_m: f32,
    pub board: Board,
    // Amp.
    pub amp: AmpMode,
    pub knobs: AmpKnobs,
    pub leslie: LeslieKnobs,
    pub mic: f32,
    pub noise: f32,
    pub output_db: f32,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            voicing: 0.45,
            gap_mm: 2.0,
            hammer: 1.0,
            touch: 0.5,
            condition: 0.25,
            a4: 440.0,
            stretch: true,
            keys88: false,
            stage_volume: 1.0,
            bass_boost: 0.8,
            harp_h: 0.5,
            cable_m: 5.0,
            board: Board::Original,
            amp: AmpMode::Twin,
            knobs: AmpKnobs { volume: 0.4, treble: 0.5, middle: 0.4, bass: 0.45, bright: false, reverb: 0.22, speed: 0.4, intensity: 0.0 },
            leslie: LeslieKnobs::default(),
            mic: 0.35,
            noise: 1.0,
            output_db: 0.0,
        }
    }
}

pub struct Engine {
    host: f64,
    factor: usize,
    fs: f64,
    unit: Unit,
    voices: Vec<Voice>,
    reg: Option<Regulation>,
    reg_s: [Smooth; 3],
    board: Option<(Board, f32, f32, f32, f32, bool)>,
    board_s: [Smooth; 2],
    nameboard: Nameboard,
    twin: Twin,
    cab: Cab,
    leslie_power: LesliePower,
    pub leslie: Leslie,
    pub suitcase: Suitcase,
    box_l: Cab,
    box_r: Cab,
    dec: Decimator,
    dec_r: Decimator,
    dc: HighPass,
    dc_r: HighPass,
    /// Decimated speaker-line signal and the right channel, host rate.
    line: Vec<f32>,
    right: Vec<f32>,
    harp: Vec<f32>,
    /// Every tine not struck, and the swing (mm) a hard-played key leaves
    /// in each when it lands on its bed.
    halo: Halo,
    jump: [f32; KEYS],
    luck: Rng,
    /// Keys whose regulation is behind the knobs, and the next to catch up.
    stale: [bool; KEYS],
    cursor: usize,
    over: Vec<f32>,
    over_r: Vec<f32>,
    line_r: Vec<f32>,
    sustain: bool,
    /// The mains, as a phasor.
    hum: (f64, f64),
    asleep: bool,
    quiet: usize,
    pub levels: [f32; KEYS],
    /// Peak volts at the jack and across the speaker since last read (analysis).
    pub probe: [f32; 2],
}

impl Engine {
    pub fn new(host: f64, serial: u32) -> Self {
        let factor = factor_for(host);
        let fs = host * factor as f64;
        let unit = Unit::new(serial);
        let c = Controls::default();
        let reg = regulation(&c);
        let voices = (1..=KEYS).map(|k| Voice::new(unit.model(k, &reg, fs), serial.wrapping_mul(97).wrapping_add(k as u32), fs)).collect();
        let k = (1.0 - (-1.0 / (0.02 * host / 64.0)).exp()) as f32;
        let mut e = Self {
            host,
            factor,
            fs,
            unit,
            voices,
            reg: Some(reg),
            reg_s: [Smooth::new(c.voicing, k), Smooth::new(c.gap_mm, k), Smooth::new(c.hammer, k)],
            board: None,
            board_s: [Smooth::new(c.stage_volume, k), Smooth::new(c.bass_boost, k)],
            nameboard: Nameboard::new(fs),
            twin: Twin::new(fs),
            cab: Cab::new(Box12::Twin, host),
            leslie_power: LesliePower::new(fs),
            leslie: Leslie::new(host),
            suitcase: Suitcase::new(fs),
            box_l: Cab::new(Box12::SuitcaseLeft, host),
            box_r: Cab::new(Box12::SuitcaseRight, host),
            dec: Decimator::new(factor),
            dec_r: Decimator::new(factor),
            dc: HighPass::new(10.0, host),
            dc_r: HighPass::new(10.0, host),
            line: vec![0.0; MAX_CHUNK],
            right: vec![0.0; MAX_CHUNK],
            harp: vec![0.0; MAX_CHUNK * 2],
            halo: Halo::new(fs),
            jump: [0.0; KEYS],
            luck: Rng::new(serial ^ 0x5EED),
            stale: [false; KEYS],
            cursor: 0,
            over: vec![0.0; MAX_CHUNK * 2],
            over_r: vec![0.0; MAX_CHUNK * 2],
            line_r: vec![0.0; MAX_CHUNK],
            sustain: false,
            hum: (1.0, 0.0),
            asleep: false,
            quiet: 0,
            levels: [0.0; KEYS],
            probe: [0.0; 2],
        };
        e.twin.set(&c.knobs);
        for k in 0..KEYS {
            let v = &e.voices[k];
            e.halo.set(k, &v.km, v.rest_gain(), fs);
            e.halo.join(k);
            e.jump[k] = jump_mm(v.km.f0) * (0.6 * e.luck.gauss()).exp();
        }
        e
    }

    /// Brings one key's regulation up to the knobs.
    fn regulate(&mut self, k: usize) {
        let Some(reg) = self.reg else { return };
        let km = self.unit.model(k + 1, &reg, self.fs);
        let v = &mut self.voices[k];
        v.retune(km, self.fs);
        self.halo.set(k, &v.km, v.rest_gain(), self.fs);
        v.resync_pickup();
        self.stale[k] = false;
    }

    fn damper(&mut self, k: usize, down: bool) {
        self.voices[k].set_damper(down);
        self.halo.damp(k, down);
    }

    pub fn host_rate(&self) -> f64 {
        self.host
    }
    pub fn latency(&self) -> f64 {
        self.dec.latency()
    }
    pub fn is_asleep(&self) -> bool {
        self.asleep
    }

    fn key_of(note: u8, c: &Controls) -> Option<usize> {
        let k = i32::from(note) - i32::from(MIDI_LOW) + 1;
        let (lo, hi) = if c.keys88 { (1, 88) } else { (8, 80) };
        (lo..=hi).contains(&k).then_some(k as usize)
    }

    pub fn note_on(&mut self, note: u8, vel: f32, c: &Controls) {
        let Some(k) = Self::key_of(note, c) else {
            return;
        };
        if vel <= 0.0 {
            self.note_off(note, c);
            return;
        }
        let k = k - 1;
        if self.stale[k] {
            self.regulate(k);
        }
        let v0 = hammer_speed(vel, c.touch) * self.voices[k].km.reach * (1.0 + 0.012 * self.luck.gauss());
        self.damper(k, false);
        let v = &mut self.voices[k];
        if !v.active {
            // It may have been ringing along with the others.
            let (re, im) = self.halo.leave(k);
            v.seed(re, im);
        }
        v.strike(v0);
        // The key lands on its bed: a thud under this pickup, and a jump
        // of the whole piano that grows faster than the note does.
        let landing = (v0 / LOUD).powf(2.4);
        v.knock.thud(THUD_N * landing, THUD_MS);
        let jump = landing * (1.0 - 0.65 * v.km.harp_pos) * (0.3 * self.luck.gauss()).exp();
        let mm = &self.jump;
        self.halo.bump(|i, damped| jump * mm[i] * if damped { 0.3 } else { 1.0 });
        for (i, o) in self.voices.iter_mut().enumerate() {
            if i != k && o.active && !o.damped() {
                o.bump(jump * mm[i], self.halo.jump as u32);
            }
        }
        self.asleep = false;
        self.quiet = 0;
    }

    pub fn note_off(&mut self, note: u8, c: &Controls) {
        let Some(k) = Self::key_of(note, c) else {
            return;
        };
        let k = k - 1;
        if self.voices[k].held {
            // The key comes back up and the hammer falls on it.
            self.voices[k].knock.thud(-THUD_UP, 1.4 * THUD_MS);
        }
        self.voices[k].held = false;
        if !self.sustain {
            self.damper(k, true);
        }
    }

    pub fn sustain(&mut self, on: bool) {
        self.sustain = on;
        for k in 0..KEYS {
            if on {
                self.damper(k, false);
            } else if !self.voices[k].held {
                self.damper(k, true);
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        self.sustain = false;
        for k in 0..KEYS {
            self.voices[k].held = false;
            self.damper(k, true);
        }
    }

    /// Everything to silence at once (panic, preset change).
    pub fn panic(&mut self) {
        self.sustain = false;
        for k in 0..KEYS {
            self.voices[k].held = false;
            self.voices[k].silence();
            self.damper(k, true);
            self.halo.join(k);
        }
        self.halo.still();
        self.nameboard.clear();
        self.twin.clear();
        self.cab.clear();
        self.leslie_power.clear();
        self.leslie.clear();
        self.suitcase.clear();
        self.box_l.clear();
        self.box_r.clear();
        self.dec.reset();
        self.dec_r.reset();
        self.dc.clear();
        self.dc_r.clear();
        self.levels = [0.0; KEYS];
    }

    fn update(&mut self, c: &Controls) {
        let moving = self.reg_s[0].step(c.voicing) | self.reg_s[1].step(c.gap_mm) | self.reg_s[2].step(c.hammer);
        let mut reg = regulation(c);
        reg.voicing = self.reg_s[0].v;
        reg.gap_mm = self.reg_s[1].v;
        reg.hammer = self.reg_s[2].v;
        if self.reg != Some(reg) || moving {
            self.stale = [true; KEYS];
            self.reg = Some(reg);
        }
        // A technician has two hands: a few keys per block, the sounding
        // ones first. A key struck before its turn is done on the spot.
        if self.stale.contains(&true) {
            let mut left = 8;
            for sounding in [true, false] {
                for _ in 0..KEYS {
                    let k = self.cursor;
                    self.cursor = (self.cursor + 1) % KEYS;
                    if left > 0 && self.stale[k] && self.voices[k].active == sounding {
                        self.regulate(k);
                        left -= 1;
                    }
                }
            }
        }
        self.board_s[0].step(c.stage_volume);
        self.board_s[1].step(c.bass_boost);
        let b = if c.amp == AmpMode::Suitcase {
            // No nameboard pots: the harp goes straight to the preamp, whose
            // 10 kΩ input loads it as the Stage's Volume does.
            (Board::Original, 1.0, 1.0, c.harp_h, 0.5, c.keys88)
        } else {
            (c.board, self.board_s[0].v, self.board_s[1].v, c.harp_h, c.cable_m, c.keys88)
        };
        if self.board != Some(b) {
            self.nameboard.set(b.0, f64::from(b.1), f64::from(b.2), f64::from(b.3), f64::from(b.4), b.5);
            self.board = Some(b);
        }
        self.twin.set(&c.knobs);
        self.suitcase.set(&c.knobs);
        self.cab.set_mic(c.mic);
        self.box_l.set_mic(c.mic);
        self.box_r.set_mic(c.mic);
    }

    /// Host-rate mono output (the Leslie's two microphones summed).
    pub fn process(&mut self, c: &Controls, out: &mut [f32]) {
        let mut done = 0;
        while done < out.len() {
            let len = (out.len() - done).min(MAX_CHUNK);
            let mut right = std::mem::take(&mut self.right);
            self.chunk(c, &mut out[done..done + len], &mut right[..len]);
            if c.amp.stereo() {
                for (o, r) in out[done..done + len].iter_mut().zip(&right[..len]) {
                    *o = 0.5 * (*o + r);
                }
            }
            self.right = right;
            done += len;
        }
    }

    /// Host-rate stereo output. The Leslie and the Suitcase are stereo;
    /// everything else is the same signal on both sides.
    pub fn process_stereo(&mut self, c: &Controls, left: &mut [f32], right: &mut [f32]) {
        let mut done = 0;
        while done < left.len() {
            let len = (left.len() - done).min(MAX_CHUNK);
            self.chunk(c, &mut left[done..done + len], &mut right[done..done + len]);
            done += len;
        }
    }

    fn chunk(&mut self, c: &Controls, out: &mut [f32], out_r: &mut [f32]) {
        let n = out.len();
        let ni = n * self.factor;
        let any = self.halo.active || self.voices.iter().any(|v| v.active);
        if self.asleep && !any && c.noise <= 0.0 {
            out.fill(0.0);
            out_r.fill(0.0);
            // The rotors keep turning in silence.
            if c.amp == AmpMode::Leslie {
                self.leslie.spin(c.leslie.rotor, n);
            }
            return;
        }
        self.update(c);
        let harp = &mut self.harp[..ni];
        harp.fill(0.0);
        for (k, v) in self.voices.iter_mut().enumerate() {
            if v.active {
                v.process(harp);
                self.levels[k] = v.level_mm;
                if !v.active {
                    self.halo.join(k);
                }
            } else {
                self.levels[k] = if self.halo.active { self.halo.swing(k) } else { 0.0 };
            }
        }
        self.halo.process(harp);
        // The phasor drifts by rounding alone; once a block is plenty.
        let m = 1.0 / (self.hum.0 * self.hum.0 + self.hum.1 * self.hum.1).sqrt();
        self.hum = (self.hum.0 * m, self.hum.1 * m);
        // Mains hum induced in the harp: the alternating group polarity
        // cancels most of it; what remains is a few tens of µV of 60, 180
        // and 300 Hz, all from one turning phasor.
        let hum = 4e-5 * c.noise;
        let (hs, hc) = (std::f64::consts::TAU * 60.0 / self.fs).sin_cos();
        // Keeps the presets as loud as they were before v0.5.
        let gain = 0.65 * 10f32.powf(c.output_db / 20.0);
        for i in 0..ni {
            let mut e = self.harp[i];
            if hum > 0.0 {
                let (x, y) = self.hum;
                let (x, s) = (x * hc - y * hs, x * hs + y * hc);
                self.hum = (x, s);
                let s2 = s * s;
                // sin 3φ and sin 5φ from sin φ.
                let (third, fifth) = (s * (3.0 - 4.0 * s2), s * (5.0 + s2 * (16.0 * s2 - 20.0)));
                e += hum * (s + 0.4 * third + 0.15 * fifth) as f32;
            }
            let jack = self.nameboard.run(e);
            self.over[i] = match c.amp {
                AmpMode::Twin | AmpMode::TwinLine => self.twin.run(jack, c.noise),
                AmpMode::Di => jack,
                AmpMode::Leslie => self.leslie_power.run(jack, c.leslie.drive, c.noise),
                AmpMode::Suitcase => {
                    let [l, r] = self.suitcase.run(jack, c.noise);
                    self.over_r[i] = r;
                    l
                }
            };
            self.probe[0] = self.probe[0].max(jack.abs());
            self.probe[1] = self.probe[1].max(self.over[i].abs());
        }
        for j in 0..n {
            self.line[j] = self.dec.process(&self.over[j * self.factor..(j + 1) * self.factor]);
        }
        if c.amp == AmpMode::Leslie {
            self.leslie.run_block(&c.leslie, &self.line[..n], out, out_r);
        } else if c.amp == AmpMode::Suitcase {
            for j in 0..n {
                self.line_r[j] = self.dec_r.process(&self.over_r[j * self.factor..(j + 1) * self.factor]);
                let (l, r) = (self.box_l.run(self.line[j]), self.box_r.run(self.line_r[j]));
                // Each microphone hears a little of the other side.
                out[j] = l + 0.18 * r;
                out_r[j] = r + 0.18 * l;
            }
        } else {
            for j in 0..n {
                let x = self.line[j];
                out[j] = match c.amp {
                    // Speaker volts → full scale at ~16 V across the voice coil.
                    AmpMode::Twin => self.cab.run(x) * (1.0 / 20.0),
                    AmpMode::TwinLine => x * (1.0 / 25.0),
                    // Console line: the DI's ~+12 dB.
                    _ => x * 2.0,
                };
            }
        }
        let stereo = c.amp.stereo();
        let trim = if c.amp == AmpMode::Leslie { 1.0 / 24.0 } else { 1.0 / 26.0 };
        let mut loud = 0.0f32;
        // Safety ceiling (the console, not the instrument): transparent
        // below −1 dBFS.
        let ceil = |y: f32| {
            if y.abs() > 0.89 { y.signum() * (0.89 + 0.11 * ((y.abs() - 0.89) / 0.11).tanh()) } else { y }
        };
        for j in 0..n {
            if stereo {
                let l = ceil(self.dc.run(out[j] * trim) * gain);
                let r = ceil(self.dc_r.run(out_r[j] * trim) * gain);
                loud = loud.max(l.abs()).max(r.abs());
                out[j] = l;
                out_r[j] = r;
            } else {
                let y = ceil(self.dc.run(out[j]) * gain);
                loud = loud.max(y.abs());
                out[j] = y;
                out_r[j] = y;
            }
        }
        // Sleep: no tine moving, no noise, reverb drained, output silent.
        if !any && c.noise <= 0.0 && loud < 3e-6 {
            self.quiet += n;
            if self.quiet as f64 > 0.5 * self.host {
                self.asleep = true;
                out.fill(0.0);
                out_r.fill(0.0);
            }
        } else {
            self.quiet = 0;
            self.asleep = false;
        }
    }

    /// Hammer–tine touches in a key's last blow (analysis).
    pub fn touches(&self, note: u8) -> u32 {
        let k = i32::from(note) - i32::from(MIDI_LOW);
        if (0..KEYS as i32).contains(&k) { self.voices[k as usize].touches } else { 0 }
    }

    /// Amplitude of each mode of a key (mm), for analysis.
    pub fn mode_mm(&self, note: u8) -> Vec<f32> {
        let k = i32::from(note) - i32::from(MIDI_LOW);
        if (0..KEYS as i32).contains(&k) { self.voices[k as usize].mode_mm() } else { Vec::new() }
    }

    /// Tip excursion of a key (mm), for analysis.
    pub fn tip_mm(&self, note: u8) -> f32 {
        let k = i32::from(note) - i32::from(MIDI_LOW);
        if (0..KEYS as i32).contains(&k) { self.voices[k as usize].tip_amplitude_mm() } else { 0.0 }
    }
}

/// Key velocity (0..1) → hammer speed, m/s. The curve keeps the touch its
/// owner set by hand on the old engine: each velocity gives the bark it gave
/// there (partials against the fundamental, A-weighted, MIDI 41–70), soft up
/// to 80, loud from 100 [DESIGN, docs/MEASUREMENTS.md].
pub fn hammer_speed(vel: f32, touch: f32) -> f32 {
    0.08 + 2.7 * vel.clamp(0.0, 1.0).powf(3.75 - 2.0 * touch)
}

/// Swing (mm) a loud key landing on its bed leaves in a free tine of
/// frequency `f0`: strongest around 100 Hz, 20 dB per octave down above it
/// [MEASURED, docs/MEASUREMENTS.md].
fn jump_mm(f0: f64) -> f32 {
    let x = f0 / 110.0;
    (0.6 / (1.0 + x.powf(4.0)).sqrt() / x.max(0.6)) as f32
}

fn regulation(c: &Controls) -> Regulation {
    Regulation { voicing: c.voicing, gap_mm: c.gap_mm, hammer: c.hammer, condition: c.condition, a4: c.a4, stretch: c.stretch }
}
