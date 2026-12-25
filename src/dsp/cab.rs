//! The Twin's 2×12 open-back cabinet, or one side of the Suitcase's 4×12,
//! and a dynamic microphone close to the grille.
//!
//! A paper cone is a piston only up to about 800 Hz. Above that it bends:
//! dozens of modes, each adding to or taking from what the piston sends to
//! the microphone, which is why no two centimetres of a speaker sound the
//! same and why a smooth equaliser curve sounds like an equaliser. Here a
//! short chain gives the overall curve (open-back bass, presence, the fall
//! above 4 kHz) and 32 resonances give the ripple, in the amount measured on
//! real Twin cabinets: ±0.4 dB below 1 kHz, 2 dB rms at 2–5 kHz, 3.5 dB at
//! 5–9 kHz, notches included [MEASURED, statistics only: the modes are this
//! speaker's own]. Then what the mic hears a little later: the other
//! speaker, the floor, and the back of the cones off the wall behind.
//! MIC moves from the dust cap (brighter) to the cone's edge (darker).

use super::{Biquad, Bq, LowPass};

const K: usize = 32;
const LANES: usize = 8;

/// Cone modes: frequency, Q, and what each adds at the cap and at the edge.
const HZ: [f64; K] = [
    544.5, 617.2, 683.7, 744.0, 785.1, 902.7, 979.2, 1071.8, 1174.2, 1296.4, 1458.6, 1489.7, 1656.7, 1889.9, 1919.0, 2186.8, 2335.3, 2597.8, 2877.5, 2970.9, 3326.5, 3604.5, 4059.2, 4393.7, 5073.0,
    5274.2, 6106.3, 6348.3, 7063.3, 7687.4, 8408.1, 8951.8,
];
const Q: [f64; K] = [
    5.35, 5.49, 5.64, 6.36, 4.9, 5.82, 5.62, 4.75, 7.47, 6.54, 7.94, 12.83, 9.17, 9.68, 11.85, 13.18, 15.27, 10.2, 17.47, 12.15, 10.65, 11.72, 18.79, 17.86, 20.48, 13.3, 15.43, 13.1, 11.45, 16.94,
    23.33, 21.23,
];
const CAP: [f32; K] = [
    -0.16, 0.25, -0.128, 0.071, 0.191, -0.098, -0.209, 0.151, -0.041, -0.125, 0.14, -0.047, 0.096, -0.282, 0.215, -0.32, -0.135, -0.69, 0.448, 0.037, 0.19, -0.733, 0.073, -0.198, 0.669, -0.914,
    0.236, 0.73, -0.889, 0.077, -0.716, 0.027,
];
const EDGE: [f32; K] = [
    -0.031, 0.372, -0.039, -0.091, 0.215, -0.053, 0.097, -0.034, 0.232, -0.037, 0.122, 0.157, -0.058, -0.279, 0.244, -0.2, -0.061, -0.503, 0.148, 0.301, 0.774, -0.897, 0.636, 0.199, 0.9, -0.416,
    -0.278, 0.286, -0.93, -0.93, -0.436, 0.15,
];

/// Later arrivals at the microphone: ms, gain.
const LATE: [(f64, f32); 4] = [(0.95, 0.13), (2.7, 0.085), (9.3, -0.060), (14.6, 0.035)];
/// The Suitcase plays to the front and to the wall behind it.
const LATE_SUITCASE: [(f64, f32); 4] = [(1.3, 0.10), (3.1, 0.09), (6.8, 0.16), (13.2, 0.07)];

#[derive(Clone, Copy, PartialEq)]
pub enum Box12 {
    Twin,
    /// The Suitcase's closed box; two sides, two sets of cones [DESIGN: the
    /// outline follows the Twin's, with the bass of a closed back].
    SuitcaseLeft,
    SuitcaseRight,
}

/// The cone's bending modes: a bank of band-passes side by side.
struct Cone {
    b0: [f32; K],
    a1: [f32; K],
    a2: [f32; K],
    z1: [f32; K],
    z2: [f32; K],
    r: [f32; K],
}

impl Cone {
    fn new(kind: Box12, fs: f64) -> Self {
        // No two cones are cut from the same paper.
        let pitch = match kind {
            Box12::Twin => 1.0,
            Box12::SuitcaseLeft => 1.07,
            Box12::SuitcaseRight => 1.10,
        };
        let mut c = Self { b0: [0.0; K], a1: [0.0; K], a2: [0.0; K], z1: [0.0; K], z2: [0.0; K], r: [0.0; K] };
        for i in 0..K {
            let hz = HZ[i] * pitch;
            if hz < 0.45 * fs {
                let w = std::f64::consts::TAU * hz / fs;
                let al = w.sin() / (2.0 * Q[i]);
                c.b0[i] = (al / (1.0 + al)) as f32;
                c.a1[i] = (-2.0 * w.cos() / (1.0 + al)) as f32;
                c.a2[i] = ((1.0 - al) / (1.0 + al)) as f32;
            }
        }
        c
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let mut acc = [0.0f32; LANES];
        for g in 0..K / LANES {
            for l in 0..LANES {
                let i = g * LANES + l;
                let y = self.b0[i] * x + self.z1[i];
                self.z1[i] = self.z2[i] - self.a1[i] * y;
                self.z2[i] = -self.b0[i] * x - self.a2[i] * y;
                acc[l] += self.r[i] * y;
            }
        }
        acc.iter().sum()
    }
}

pub struct Cab {
    bq: [Biquad; 7],
    cone: Cone,
    ring: Vec<f32>,
    mask: usize,
    pos: usize,
    taps: [(usize, f32); 4],
    late_lp: LowPass,
    kind: Box12,
    fs: f64,
    mic: f32,
}

impl Cab {
    pub fn new(kind: Box12, fs: f64) -> Self {
        let late = if kind == Box12::Twin { LATE } else { LATE_SUITCASE };
        let len = ((0.016 * fs) as usize + 2).next_power_of_two();
        let mut c = Self {
            bq: [Biquad::default(); 7],
            cone: Cone::new(kind, fs),
            ring: vec![0.0; len],
            mask: len - 1,
            pos: 0,
            taps: std::array::from_fn(|i| (((late[i].0 * 1e-3 * fs) as usize).max(1), late[i].1)),
            late_lp: LowPass::new(1700.0, fs),
            kind,
            fs,
            mic: -1.0,
        };
        c.set_mic(0.35);
        c
    }

    pub fn set_mic(&mut self, mic: f32) {
        if (mic - self.mic).abs() < 1e-4 {
            return;
        }
        self.mic = mic;
        let fs = self.fs;
        let m = f64::from(mic);
        let at = |a: f64, b: f64| a + m * (b - a);
        if self.kind == Box12::Twin {
            // Open-back bass: the cone's own resonance and little below it.
            self.bq[0].set(Bq::Hp, 78.0, 0.9, fs);
            self.bq[1].set(Bq::Peak(at(2.2, 2.0)), 100.0, 1.3, fs);
            self.bq[2].set(Bq::Peak(at(1.9, 2.4)), 230.0, 0.6, fs);
            // Presence: a hole near 2.2 kHz that grows towards the edge, a
            // rise near 3.7, and a steep fall.
            self.bq[3].set(Bq::Peak(at(-1.6, -7.1)), 2250.0, 1.3, fs);
            self.bq[4].set(Bq::Peak(at(3.5, 5.3)), 3700.0, 2.2, fs);
            self.bq[5].set(Bq::Lp, at(3715.0, 2500.0), at(1.33, 0.86), fs);
        } else {
            self.bq[0].set(Bq::Hp, 60.0, 1.0, fs);
            self.bq[1].set(Bq::Peak(at(2.8, 3.0)), 95.0, 1.1, fs);
            self.bq[2].set(Bq::Peak(at(1.2, 2.0)), 210.0, 0.6, fs);
            self.bq[3].set(Bq::Peak(at(-1.0, -5.0)), 1900.0, 1.2, fs);
            self.bq[4].set(Bq::Peak(at(3.0, 4.0)), 3300.0, 1.8, fs);
            self.bq[5].set(Bq::Lp, at(4300.0, 2900.0), at(1.2, 0.85), fs);
        }
        self.bq[6].set(Bq::Lp, at(6757.0, 7717.0), 0.62, fs);
        for i in 0..K {
            // The same cones seen from other places: residues change sign
            // and trade ends.
            let (a, b) = match self.kind {
                Box12::Twin => (CAP[i], EDGE[i]),
                Box12::SuitcaseLeft => (EDGE[i], CAP[i]),
                Box12::SuitcaseRight => (if i % 3 == 0 { -CAP[i] } else { CAP[i] }, if i % 3 == 1 { -EDGE[i] } else { EDGE[i] }),
            };
            self.cone.r[i] = a + mic * (b - a);
        }
    }

    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        let mut y = x;
        for b in &mut self.bq {
            y = b.run(y);
        }
        y += self.cone.run(y);
        self.ring[self.pos] = y;
        let mut late = 0.0;
        for (d, g) in self.taps {
            late += g * self.ring[(self.pos + self.mask + 1 - d) & self.mask];
        }
        self.pos = (self.pos + 1) & self.mask;
        y + self.late_lp.run(late)
    }

    pub fn clear(&mut self) {
        for b in &mut self.bq {
            b.clear();
        }
        self.cone.z1 = [0.0; K];
        self.cone.z2 = [0.0; K];
        self.ring.fill(0.0);
        self.pos = 0;
        self.late_lp.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db_at(c: &mut Cab, f: f64, fs: f64) -> f64 {
        c.clear();
        let n = (0.25 * fs) as usize;
        let mut acc = 0.0;
        for k in 0..n {
            let y = c.run((std::f64::consts::TAU * f * k as f64 / fs).sin() as f32);
            if k > n / 2 {
                acc += f64::from(y).powi(2);
            }
        }
        10.0 * (acc / (n / 2) as f64 * 2.0).log10()
    }

    /// Third-octave average level re 1 kHz.
    fn third(c: &mut Cab, f: f64, fs: f64) -> f64 {
        let m = |c: &mut Cab, f0: f64| (0..9).map(|k| 10f64.powf(db_at(c, f0 * 2f64.powf((k as f64 - 4.0) / 24.0), fs) / 10.0)).sum::<f64>() / 9.0;
        10.0 * (m(c, f) / m(c, 1000.0)).log10()
    }

    /// The outline real Twins share: a couple of dB up at 100–300 Hz, dead
    /// above 5 kHz, darker towards the cone's edge.
    #[test]
    fn outline_of_a_twin() {
        let fs = 48_000.0;
        let mut c = Cab::new(Box12::Twin, fs);
        for mic in [0.0f32, 1.0] {
            c.set_mic(mic);
            let (lo, hi, top) = (third(&mut c, 160.0, fs), third(&mut c, 5000.0, fs), third(&mut c, 8000.0, fs));
            assert!((0.5..5.0).contains(&lo), "mic {mic}: 160 Hz {lo}");
            assert!(hi < 0.0 && top < -14.0, "mic {mic}: {hi} {top}");
        }
        let edge = third(&mut c, 2500.0, fs);
        c.set_mic(0.0);
        assert!(third(&mut c, 2500.0, fs) > edge + 3.0);
    }

    /// The ripple of a bending cone is there, and in the measured amount.
    #[test]
    fn the_cone_breaks_up() {
        let fs = 48_000.0;
        let mut c = Cab::new(Box12::Twin, fs);
        c.set_mic(0.35);
        let l: Vec<f64> = (0..64).map(|k| db_at(&mut c, 2000.0 * 2f64.powf(k as f64 / 48.0), fs)).collect();
        // Deviation from a moving average of a third of an octave.
        let mut d = 0.0;
        for k in 8..56 {
            let m = l[k - 8..=k + 8].iter().sum::<f64>() / 17.0;
            d += (l[k] - m).powi(2);
        }
        let d = (d / 48.0).sqrt();
        assert!((0.8..4.0).contains(&d), "{d}");
    }
}
