//! The knock: what a blow does to the wood and steel around the tine.
//!
//! The hammer's push does not stop at the wire. It goes through the tone
//! bar and its grommets into the harp, that patch of harp jumps, and the
//! pickup, screwed to it, jumps under the tine: a wooden "tock" 30 dB
//! under the note, whatever the dynamics, different on every key, there
//! again when the damper comes home. In the top octaves, where a tine is
//! little more than a sine, it is half of what makes the note a struck one.
//!
//! Below 320 Hz the modes are the ones three real pianos agree on, from a
//! joint fit of damped sinusoids to the first 0.45 s of their treble notes,
//! whose own sound starts above the band. Above it they lie too close to
//! count; their levels and rates of fall follow the same three pianos,
//! octave by octave up to 1.4 kHz [MEASURED, docs/MEASUREMENTS.md], and go
//! on falling from there [INFER].
//!
//! It stays local. If the whole harp moved this much, a treble blow with
//! the pedal down would set the bass tines ringing 40 dB louder than it
//! does on the real thing (same document: a hypothesis tried and dropped).

use super::Rng;

/// Modes with a name, and all of them.
const NLOW: usize = 20;
pub const NK: usize = 44;
/// Internal samples per turn of the modes (they stop at 3 kHz).
const SLOW: u32 = 4;

/// Frequency (Hz), loss (dB/s), and weight.
const LOW: [(f64, f64, f64); NLOW] = [
    (31.6, 60.0, 0.10),
    (49.0, 140.0, 0.20),
    (64.8, 80.0, 0.20),
    (73.0, 85.0, 0.15),
    (79.0, 95.0, 0.31),
    (90.0, 145.0, 0.50),
    (100.3, 260.0, 0.38),
    (105.5, 200.0, 0.18),
    (126.8, 75.0, 0.02),
    (138.5, 330.0, 0.18),
    (150.5, 80.0, 0.07),
    (163.0, 165.0, 0.30),
    (175.0, 140.0, 0.50),
    (193.0, 170.0, 0.65),
    (200.6, 140.0, 0.83),
    (207.0, 150.0, 0.37),
    (231.0, 220.0, 0.65),
    (249.0, 270.0, 0.42),
    (283.0, 400.0, 0.34),
    (318.0, 420.0, 0.22),
];
/// The crowd above: seven or eight an octave, every other one duller.
fn high(j: usize, stray: f64) -> (f64, f64, f64) {
    let hz = 350.0 * 2f64.powf((j as f64 + 0.5 + 0.35 * stray) / 7.6);
    let (sharp, dull) = if hz < 720.0 {
        (300.0, 600.0)
    } else if hz < 1440.0 {
        (260.0, 900.0)
    } else {
        (700.0, 1800.0)
    };
    // Levels: a dip near 500 Hz, a crest near 850.
    const W: [f64; 12] = [0.83, 0.79, 0.76, 0.72, 0.76, 0.89, 1.04, 1.22, 1.40, 1.51, 1.38, 1.24];
    (hz, if j % 2 == 0 { sharp } else { dull }, if j < 12 { W[j] } else { 1.22 })
}

/// Mass that jumps, kg: the tone generator on its grommets and what holds
/// them.
const PATCH_KG: f64 = 0.19;

#[derive(Clone, Copy, Default)]
struct Thud {
    phase: f32,
    step: f32,
    newtons: f32,
}

pub struct Knock {
    re: [f32; NK],
    im: [f32; NK],
    cr: [f32; NK],
    ci: [f32; NK],
    /// Response, mm per N·s.
    inv: [f32; NK],
    acc: f32,
    now: f32,
    step: f32,
    phase: u32,
    thud: [Thud; 2],
    dt: f32,
    /// Modes still moving: all, or the slow ones.
    n: usize,
    pub active: bool,
}

impl Knock {
    /// `seed`: the key; no two places on the harp sound alike.
    pub fn new(seed: u32, fs: f64) -> Self {
        let mut r = Rng::new(seed.wrapping_mul(40_503) ^ 0x0F2A_5E11);
        let mut k = Self {
            re: [0.0; NK],
            im: [0.0; NK],
            cr: [0.0; NK],
            ci: [0.0; NK],
            inv: [0.0; NK],
            acc: 0.0,
            now: 0.0,
            step: 0.0,
            phase: 0,
            thud: [Thud::default(); 2],
            dt: (1.0 / fs) as f32,
            n: NK,
            active: false,
        };
        let h = f64::from(SLOW) / fs;
        for m in 0..NK {
            let (hz, loss, weight) = if m < NLOW { LOW[m] } else { high(m - NLOW, f64::from(r.gauss())) };
            let w = std::f64::consts::TAU * hz * (1.0 + 0.012 * f64::from(r.gauss()));
            let g = 10f64.powf(-loss * h / 20.0);
            k.cr[m] = (g * (w * h).cos()) as f32;
            k.ci[m] = (g * (w * h).sin()) as f32;
            // Pushed and felt at the same place, so every mode answers in
            // the same sense; only how much varies.
            k.inv[m] = (1000.0 * weight * f64::from(0.6 * r.gauss()).exp() / (PATCH_KG * w)) as f32;
        }
        k
    }

    /// A push that is not the hammer's: a key on its bed, a hammer falling
    /// back. Half a sine of `newtons`, `ms` long.
    pub fn thud(&mut self, newtons: f32, ms: f32) {
        let i = usize::from(self.thud[0].newtons != 0.0);
        self.thud[i] = Thud { phase: 0.0, step: std::f32::consts::PI * self.dt * 1000.0 / ms, newtons };
        self.active = true;
    }

    /// One sample: the force going in (N), the motion coming out (mm).
    #[inline]
    pub fn run(&mut self, force: f32) -> f32 {
        self.acc += force;
        if force != 0.0 {
            self.n = NK;
        }
        self.phase += 1;
        if self.phase == SLOW {
            self.phase = 0;
            self.turn();
        }
        self.now += self.step;
        self.now
    }

    fn turn(&mut self) {
        for t in &mut self.thud {
            if t.newtons != 0.0 {
                self.acc += SLOW as f32 * t.newtons * t.phase.sin();
                t.phase += SLOW as f32 * t.step;
                if t.phase >= std::f32::consts::PI {
                    t.newtons = 0.0;
                }
            }
        }
        let j = std::mem::take(&mut self.acc) * self.dt;
        let mut s = [0.0f32; 4];
        for g in 0..self.n / 4 {
            for (l, s) in s.iter_mut().enumerate() {
                let m = 4 * g + l;
                let (a, b) = (self.re[m], self.im[m] - j * self.inv[m]);
                self.re[m] = self.cr[m] * a - self.ci[m] * b;
                self.im[m] = self.ci[m] * a + self.cr[m] * b;
                *s += self.re[m];
            }
        }
        self.step = ((s[0] + s[1]) + (s[2] + s[3]) - self.now) * (1.0 / SLOW as f32);
    }

    /// Falls asleep once nothing moves (below a ten-thousandth of a hair).
    pub fn rest(&mut self) {
        let energy = |a: usize, b: usize| self.re[a..b].iter().chain(&self.im[a..b]).map(|x| x * x).sum::<f32>();
        let (slow, fast) = (energy(0, NLOW), energy(NLOW, NK));
        if self.n == NK && fast < 1e-13 {
            self.n = NLOW;
            self.re[NLOW..].fill(0.0);
            self.im[NLOW..].fill(0.0);
        }
        if slow < 1e-13 && fast < 1e-13 && self.thud.iter().all(|t| t.newtons == 0.0) {
            self.clear();
        }
    }

    /// Bench: scales mode `m`.
    #[doc(hidden)]
    pub fn scale(&mut self, m: usize, g: f32) {
        self.inv[m] *= g;
    }

    pub fn now(&self) -> f32 {
        self.now
    }

    pub fn clear(&mut self) {
        self.re = [0.0; NK];
        self.im = [0.0; NK];
        self.acc = 0.0;
        self.now = 0.0;
        self.step = 0.0;
        self.phase = 0;
        self.thud = [Thud::default(); 2];
        self.n = NK;
        self.active = false;
    }
}
