//! The tines nobody struck.
//!
//! A key played hard lands on its bed, the whole piano jumps, and every
//! tine whose damper is up answers at its own pitch. On a pedalled
//! chromatic scale of a real one, a free tine near 100 Hz comes up at the
//! same level to within a decibel whichever of the lower 30 keys was
//! struck: 16 dB under a loud note, 30 under a middling one, 50 under a
//! soft one. It is the landing that does it, not the hammer, and it grows
//! faster than the note. An octave up it is 20 dB weaker, and above the
//! middle of the keyboard there is next to nothing [MEASURED,
//! docs/MEASUREMENTS.md]. The damped tines answer too, for a few
//! hundredths of a second: part of the thump.
//!
//! These swings are small, so the pickup is a straight line for them and a
//! tine is one rotating number. All 88 turn side by side in a flat array; a
//! tine that gets struck leaves the bank and takes what it was doing with
//! it (`Voice::seed`).

use super::KEYS;
use super::keys::{FUND, KeyModel};

/// How fast a tine under its felt dies, dB/s.
const FELT_LOSS: f64 = 420.0;
/// How long the jump takes, s.
const JUMP_S: f64 = 0.005;

type Row = [f32; KEYS];

pub struct Halo {
    re: Row,
    im: Row,
    cr: Row,
    ci: Row,
    /// The turn with the felt up, with it down, and which is in use.
    free: [Row; 2],
    felt: [Row; 2],
    down: [bool; KEYS],
    /// The tine to the harp's voltage; zero while its voice is sounding.
    out: Row,
    out_all: Row,
    /// Push per sample and samples of it left.
    push: Row,
    left: usize,
    /// Samples a jump takes.
    pub jump: usize,
    pub active: bool,
}

impl Halo {
    pub fn new(fs: f64) -> Self {
        let z = [0.0; KEYS];
        Self { re: z, im: z, cr: z, ci: z, free: [z; 2], felt: [z; 2], down: [true; KEYS], out: z, out_all: z, push: z, left: 0, jump: (JUMP_S * fs) as usize, active: false }
    }

    /// Key `k` (0-based) as the technician left it. `slope`: volts per mm
    /// per sample at rest.
    pub fn set(&mut self, k: usize, km: &KeyModel, slope: f32, fs: f64) {
        let m = km.modes[FUND];
        let w = std::f64::consts::TAU * m.hz;
        let turn = |loss: f64| {
            let g = 10f64.powf(-loss / fs / 20.0);
            ((g * (w / fs).cos()) as f32, (g * (w / fs).sin()) as f32)
        };
        (self.free[0][k], self.free[1][k]) = turn(m.decay);
        (self.felt[0][k], self.felt[1][k]) = turn(m.decay + FELT_LOSS);
        // Volts from the change of position over a sample, −ω·im·dt.
        self.out_all[k] = -slope * (w / fs) as f32;
        if self.out[k] != 0.0 {
            self.out[k] = self.out_all[k];
        }
        self.damp(k, self.down[k]);
    }

    pub fn damp(&mut self, k: usize, down: bool) {
        let s = if down { &self.felt } else { &self.free };
        self.cr[k] = s[0][k];
        self.ci[k] = s[1][k];
        self.down[k] = down;
    }

    /// Tine `k` stands with the others again, still.
    pub fn join(&mut self, k: usize) {
        self.out[k] = self.out_all[k];
    }

    /// Tine `k` was struck: hands over its swing.
    pub fn leave(&mut self, k: usize) -> (f32, f32) {
        self.out[k] = 0.0;
        self.push[k] = 0.0;
        (std::mem::take(&mut self.re[k]), std::mem::take(&mut self.im[k]))
    }

    /// The piano jumps: `mm(k, damped)` is the swing it leaves in tine `k`.
    pub fn bump(&mut self, mm: impl Fn(usize, bool) -> f32) {
        let (left, n) = (self.left as f32, 1.0 / self.jump as f32);
        for k in 0..KEYS {
            let new = if self.out[k] != 0.0 { mm(k, self.down[k]) } else { 0.0 };
            self.push[k] = (self.push[k] * left + new) * n;
        }
        self.left = self.jump;
        self.active = true;
    }

    /// Adds the bank's voltage to `harp`.
    pub fn process(&mut self, harp: &mut [f32]) {
        if !self.active {
            return;
        }
        for h in harp.iter_mut() {
            if self.left > 0 {
                self.left -= 1;
                for k in 0..KEYS {
                    self.im[k] -= self.push[k];
                }
            }
            const L: usize = 8;
            let mut acc = [0.0f32; L];
            for g in 0..KEYS / L {
                for l in 0..L {
                    let k = g * L + l;
                    let (a, b) = (self.re[k], self.im[k]);
                    let i = self.ci[k] * a + self.cr[k] * b;
                    self.re[k] = self.cr[k] * a - self.ci[k] * b;
                    self.im[k] = i;
                    acc[l] += self.out[k] * i;
                }
            }
            *h += acc.iter().sum::<f32>();
        }
        let e: f32 = self.re.iter().chain(&self.im).map(|x| x * x).sum();
        if e < 1e-10 && self.left == 0 {
            self.still();
        }
    }

    /// Swing of tine `k`, mm.
    pub fn swing(&self, k: usize) -> f32 {
        (self.re[k] * self.re[k] + self.im[k] * self.im[k]).sqrt()
    }

    pub fn still(&mut self) {
        self.re = [0.0; KEYS];
        self.im = [0.0; KEYS];
        self.push = [0.0; KEYS];
        self.left = 0;
        self.active = false;
    }
}
