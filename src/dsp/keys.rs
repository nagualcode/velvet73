//! What each of the 88 tone generators is made of.
//!
//! Three kinds of number live here (tags as in docs/CIRCUIT.md):
//! - geometry, solved: the tines come from the Service Manual's cutting
//!   chart [MAN] through a beam solution with the tuning spring's mass and
//!   place found so that the note and its second bending mode are where
//!   recordings put them (`tine_table`, tools/gen_tine_table.py);
//! - trends, measured [MEASURED]: loss, how it grows with the swing, pitch
//!   droop, tone-bar modes, pickup height and gap, from recordings of three
//!   real pianos (docs/MEASUREMENTS.md);
//! - spread, measured: how far one key strays from the trend. No two notes
//!   of a real harp agree, and that disagreement is most of what the ear
//!   takes for "real". It is a fixed seed: the same piano every time you
//!   open it. CONDITION scales how far it has drifted since.

use super::tine_table::{NB, NS, TINES, Tine};
use super::{KEYS, Rng, key_hz};

/// Modes per tone generator. The first four ring long or low and are
/// always simulated; from `HF` on, the bending modes of the attack.
pub const M: usize = 12;
pub const FUND: usize = 0;
/// The tone bar's own modes, below and just beside the fundamental.
pub const BAR_A: usize = 1;
pub const BAR_B: usize = 2;
/// The whole generator bouncing on its rubber grommets.
pub const BOUNCE: usize = 3;
pub const HF: usize = 4;
/// What the tone bar still gives back after the felt has gripped the tine.
pub const TAIL: usize = 10;

#[derive(Clone, Copy, Default)]
pub struct Mode {
    pub hz: f64,
    /// Amplitude decay, dB/s (tine free, damper lifted).
    pub decay: f64,
    /// Tip-normalised shape at the striking line.
    pub at_strike: f64,
    /// Tip-normalised shape at the damper.
    pub at_damper: f64,
    /// Modal mass for tip-normalised coordinates, kg.
    pub mass: f64,
    pub on: bool,
}

/// The damper: a felt on an arm, let down by the returning key and pulled
/// against the tine by a leaf spring.
#[derive(Clone, Copy, Default)]
pub struct Damper {
    /// Felt stiffness, N/mm^1.5, and its loss, s/mm.
    pub k: f32,
    pub r: f32,
    /// The leaf's push, N, and the arm's friction, N·s/mm.
    pub preload: f32,
    pub loss: f32,
    /// mm/s² per N (1000 / arm mass in kg).
    pub inv_m: f32,
    /// How fast the key lets it down, mm/s.
    pub speed: f32,
    /// Share of the swing the tone bar gives back once the tine is gripped.
    pub tail: f32,
}

/// The playing-time controls that shape the tone generators.
#[derive(Clone, Copy, PartialEq)]
pub struct Regulation {
    /// 0 = on the pole's edge (bell), ~0.45 = factory, 1 = far off (deep).
    pub voicing: f32,
    /// Tip-to-pole gap, mm.
    pub gap_mm: f32,
    /// Hammer tip hardness scale (1 = factory neoprene).
    pub hammer: f32,
    /// 0 = freshly regulated, 1 = forty years on the road.
    pub condition: f32,
    pub a4: f32,
    pub stretch: bool,
}

#[derive(Clone, Copy, Default)]
pub struct KeyModel {
    pub f0: f64,
    /// Hammer speed against its neighbours' for the same touch.
    pub reach: f32,
    pub modes: [Mode; M],
    /// Extra loss of a wide swing, dB/s per mm.
    pub loss2: f64,
    /// Pitch droop of a wide swing, relative, per mm².
    pub soften: f64,
    pub hammer_mass: f64,
    /// Tip stiffness (N/mm^β), exponent, and loss (s/m).
    pub k_contact: f64,
    pub beta: f64,
    pub lambda: f64,
    pub damper: Damper,
    /// Rest height of the tip over the pole's edge, mm, the gap, and how
    /// fast the tip's arc opens it (1/mm).
    pub offset_mm: f32,
    pub gap_mm: f32,
    pub arc: f32,
    /// Share of the blow that reaches the frame.
    pub frame_gain: f32,
    /// Series/parallel harp: polarity of the group, divided by group size.
    pub harp_gain: f32,
    /// Distance along the harp, 0..1.
    pub harp_pos: f32,
}

/// Shape of bending mode `n` at relative place `x` along the tine (0 = in
/// the block, 1 = tip), averaged over ± `half` (the width of the tip).
pub fn shape(t: &Tine, n: usize, x: f64, half: f64) -> f64 {
    let at = |x: f64| {
        let p = x.clamp(0.0, 1.0) * (NS - 1) as f64;
        let i = (p as usize).min(NS - 2);
        let u = p - i as f64;
        f64::from(t.shape[n][i]) * (1.0 - u) + f64::from(t.shape[n][i + 1]) * u
    };
    if half <= 0.0 { at(x) } else { (0..7).map(|k| at(x + half * (k as f64 - 3.0) / 3.0)).sum::<f64>() / 7.0 }
}

/// Straight lines between (MIDI note, value) points.
pub fn trend(p: &[(f64, f64)], m: f64) -> f64 {
    if m <= p[0].0 {
        return p[0].1;
    }
    for w in p.windows(2) {
        if m <= w[1].0 {
            return w[0].1 + (m - w[0].0) / (w[1].0 - w[0].0) * (w[1].1 - w[0].1);
        }
    }
    p[p.len() - 1].1
}

/// Stretch chart of the Service Manual (fig. 5-4), cents, by key.
fn stretch_cents(key: usize) -> f64 {
    const P: [(f64, f64); 13] =
        [(1.0, -20.0), (13.0, -7.0), (25.0, -4.0), (37.0, -2.5), (46.0, -1.0), (49.0, 0.0), (55.0, 1.0), (61.0, 3.0), (67.0, 6.0), (73.0, 10.0), (79.0, 17.0), (85.0, 25.0), (88.0, 30.0)];
    trend(&P, key as f64)
}

/// The fixed spread of this particular piano (seeded).
pub struct Unit {
    g: [[f32; DRAWS]; KEYS],
}

/// One draw per thing that varies from key to key.
#[derive(Clone, Copy)]
enum D {
    Tuning,
    Strike,
    Dud,
    Loss,
    Loss2,
    BarA,
    BarALoss,
    BarAMass,
    BarB,
    BarBLoss,
    BarBMass,
    Bounce,
    BounceMass,
    Wear,
    Felt,
    Grip,
    Offset,
    Gap,
    Knock,
    /// Pitch, loss and level of bending modes 2.. (six each).
    BendHz,
    BendLoss = 26,
    BendGain = 32,
}
const DRAWS: usize = 40;

impl Unit {
    pub fn new(serial: u32) -> Self {
        let mut r = Rng::new(serial.wrapping_mul(2_654_435_761) ^ 0x7313_0000);
        Self { g: std::array::from_fn(|_| std::array::from_fn(|_| r.gauss())) }
    }

    /// The trend itself, no key straying from it (bench).
    pub fn flat() -> Self {
        Self { g: [[0.0; DRAWS]; KEYS] }
    }

    pub fn tine_mm(&self, key: usize) -> f64 {
        f64::from(TINES[key - 1].len_mm)
    }

    /// Build key `key` (1..=88).
    pub fn model(&self, key: usize, reg: &Regulation, fs: f64) -> KeyModel {
        let at = |i: usize| f64::from(self.g[key - 1][i]);
        let g = |d: D| at(d as usize);
        let cond = f64::from(reg.condition);
        let midi = key as f64 + 20.0;
        let t = (key as f64 - 1.0) / 87.0;
        let tine = &TINES[key - 1];
        let no_bar = key <= 7; // 88-key bottom keys: no tone bar [ART Gabrielli]
        // Every spread: a little even on the regulation bench.
        let sp = 0.45 + 1.4 * cond;
        let vary = |sd: f64, d: D| (sd * sp * g(d)).exp();
        // --- pitch -------------------------------------------------------
        let mut cents = if reg.stretch { stretch_cents(key) } else { 0.0 };
        cents += g(D::Tuning) * (0.7 + 6.0 * cond); // hand tuning, then drift
        let f0 = key_hz(key) * f64::from(reg.a4) / 440.0 * 2f64.powf(cents / 1200.0);
        // --- the tine -----------------------------------------------------
        let len = f64::from(tine.len_mm);
        let base = if no_bar { 6.0 } else { trend(&LOSS, midi) } * vary(0.28, D::Loss) * if g(D::Dud) > 1.7 { 1.0 + 1.5 * cond } else { 1.0 };
        let xs = trend(&STRIKE_AT, midi) + 0.012 * sp * g(D::Strike);
        let xd = trend(&DAMPER_AT, midi);
        let half = 0.5 * TIP_MM / len;
        let m1 = f64::from(tine.mass[0]);
        let mut modes = [Mode::default(); M];
        modes[FUND] = Mode { hz: f0, decay: base, at_strike: shape(tine, 0, xs, half), at_damper: shape(tine, 0, xd, 0.0), mass: m1, on: true };
        // --- tone bar and mounting ----------------------------------------
        let s1 = modes[FUND].at_strike;
        modes[BAR_A] = Mode {
            hz: f0 * (trend(&BAR_A_RATIO, midi) + 0.035 * g(D::BarA)),
            decay: trend(&BAR_A_LOSS, midi) * vary(0.3, D::BarALoss),
            at_strike: s1,
            at_damper: 0.0,
            mass: m1 * trend(&BAR_A_MASS, midi) * vary(0.35, D::BarAMass),
            on: !no_bar,
        };
        modes[BAR_B] = Mode {
            hz: f0 * (BAR_B_RATIO + 0.025 * g(D::BarB)),
            decay: trend(&BAR_B_LOSS, midi) * vary(0.4, D::BarBLoss),
            at_strike: s1,
            at_damper: 0.0,
            mass: m1 * trend(&BAR_B_MASS, midi) * vary(0.4, D::BarBMass),
            on: !no_bar,
        };
        modes[BOUNCE] = Mode { hz: trend(&BOUNCE_HZ, midi) * vary(0.2, D::Bounce), decay: 110.0, at_strike: 1.0, at_damper: 0.5, mass: trend(&BOUNCE_KG, midi) * vary(0.3, D::BounceMass), on: true };
        // --- bending modes -------------------------------------------------
        for n in 1..NB {
            // Where recordings show the mode, their ratio; above that, the
            // solved beam's.
            let ratio = if n <= BEND_RATIO.len() { trend(&BEND_RATIO[n - 1], midi) } else { f64::from(tine.ratio[n]) };
            let hz = f0 * ratio * (1.0 + 0.012 * at(D::BendHz as usize + n - 1));
            let decay = trend(&BEND_LOSS[(n - 1).min(3)], midi) * (0.45 * sp * at(D::BendLoss as usize + n - 1)).exp() * if n > 4 { 1.4 } else { 1.0 };
            let level = trend(&BEND_GAIN[(n - 1).min(3)], midi) * (0.5 * sp * at(D::BendGain as usize + n - 1)).exp();
            modes[HF + n - 1] = Mode { hz, decay, at_strike: shape(tine, n, xs, half) * level, at_damper: shape(tine, n, xd, 0.0), mass: f64::from(tine.mass[n]), on: hz < 13_000.0 && hz < 0.42 * fs };
        }
        // --- hammer -------------------------------------------------------
        // Harder tips up the keyboard: durometer 30 / 50 / 70 / 90 / wrapped
        // wood [MAN ch. 4]; the stiffness is what the contact times ask for.
        let k_contact = trend(&LN_TIP_K, midi).exp() * f64::from(reg.hammer).powf(1.3) * vary(0.22, D::Wear);
        // --- damper --------------------------------------------------------
        let felt = (1.0 - 0.5 * cond * (0.5 + 0.5 * g(D::Felt).abs()).min(1.0)).max(0.2);
        let preload = trend(&LEAF_N, midi) * felt;
        // The felt's loss that gives the measured grip on a small swing:
        // c = r·F₀ at the damper, σ = c φ² / 2m.
        let phi = modes[FUND].at_damper;
        let sigma = trend(&GRIP, midi) * vary(0.15, D::Grip) / 8.686;
        let damper = Damper {
            k: (trend(&FELT_K, midi) * felt) as f32,
            r: (2.0 * m1 * sigma / (phi * phi * preload) * 1e-3 * felt) as f32,
            preload: preload as f32,
            loss: 2e-4,
            inv_m: (1000.0 / trend(&ARM_KG, midi)) as f32,
            speed: 110.0,
            tail: trend(&TAIL_AT, midi) as f32,
        };
        modes[TAIL] = Mode { hz: f0 * 0.985, decay: 190.0, at_strike: 0.0, at_damper: 0.0, mass: m1, on: true };
        // --- pickup --------------------------------------------------------
        // The technician sets the timbre by eye and by ear, and then moves
        // the pickup until the key is as loud as its neighbours [MAN ch. 4]:
        // a tine left too high sits closer.
        let v = f64::from(reg.voicing);
        let dy = 0.24 * sp * g(D::Offset);
        let offset = 0.05 + 5.4 * v.powf(1.6) * trend(&OFFSET_TREND, midi) * dy.exp();
        let gap = f64::from(reg.gap_mm) * trend(&GAP_TREND, midi) * (-LEVELLING * dy).exp() * vary(0.10, D::Gap);
        // Harp wiring: 73-key harps use a group of 4 at the bottom (keys
        // 8..11) then groups of 3; the 88's extra keys come in 3s and a 4.
        let (group, size) = if key >= 12 {
            ((key - 12) / 3 + 1, 3)
        } else if key >= 8 {
            (0, 4)
        } else if key >= 4 {
            (100, 4)
        } else {
            (101, 3)
        };
        KeyModel {
            f0,
            reach: trend(&REACH, midi) as f32,
            modes,
            loss2: trend(&LOSS2, midi) * vary(0.35, D::Loss2),
            soften: 0.5 / (len * len),
            hammer_mass: HAMMER_KG,
            k_contact,
            beta: TIP_BETA,
            lambda: TIP_LOSS,
            damper,
            offset_mm: offset.clamp(0.0, 7.0) as f32,
            gap_mm: gap.clamp(0.3, 5.0) as f32,
            arc: (0.6 / len) as f32,
            frame_gain: (trend(&KNOCK, midi) * (0.35 * g(D::Knock)).exp()) as f32,
            harp_gain: if group % 2 == 0 { 1.0 } else { -1.0 } / size as f32,
            harp_pos: t as f32,
        }
    }
}

// ---------------------------------------------------------------------------
// Measured trends, by MIDI note
// ---------------------------------------------------------------------------

type Trend<const N: usize> = [(f64, f64); N];

/// Loss of a small swing, dB/s.
pub const LOSS: Trend<10> = [(28.0, 1.3), (40.0, 1.5), (50.0, 2.0), (60.0, 2.8), (70.0, 4.4), (76.0, 7.0), (84.0, 8.4), (90.0, 12.5), (96.0, 24.0), (100.0, 34.0)];
/// Its growth with the swing, dB/s per mm.
pub const LOSS2: Trend<7> = [(28.0, 0.08), (40.0, 0.25), (50.0, 0.65), (60.0, 1.0), (70.0, 2.2), (80.0, 2.8), (100.0, 5.0)];
/// Tone bar mode under the note: ratio, loss (dB/s), mass re the tine.
pub const BAR_A_RATIO: Trend<6> = [(28.0, 0.67), (40.0, 0.66), (50.0, 0.59), (56.0, 0.52), (66.0, 0.49), (100.0, 0.45)];
pub const BAR_A_LOSS: Trend<5> = [(28.0, 45.0), (44.0, 48.0), (50.0, 60.0), (55.0, 170.0), (90.0, 340.0)];
pub const BAR_A_MASS: Trend<6> = [(28.0, 55.0), (45.0, 40.0), (55.0, 16.0), (66.0, 14.0), (76.0, 35.0), (100.0, 50.0)];
/// And the one just beside it.
pub const BAR_B_RATIO: f64 = 0.985;
pub const BAR_B_LOSS: Trend<4> = [(28.0, 90.0), (45.0, 150.0), (60.0, 300.0), (100.0, 800.0)];
pub const BAR_B_MASS: Trend<3> = [(28.0, 40.0), (42.0, 13.0), (100.0, 10.0)];
/// The generator on its grommets: Hz, kg.
pub const BOUNCE_HZ: Trend<4> = [(28.0, 34.0), (45.0, 60.0), (60.0, 105.0), (100.0, 140.0)];
pub const BOUNCE_KG: Trend<4> = [(28.0, 0.60), (42.0, 0.35), (58.0, 0.17), (100.0, 0.06)];
/// Bending modes 2..5: pitch re the note.
pub const BEND_RATIO: [Trend<7>; 4] = [
    [(28.0, 7.20), (45.0, 7.30), (58.0, 7.36), (76.0, 7.30), (82.0, 6.90), (90.0, 6.50), (100.0, 6.20)],
    [(28.0, 20.60), (45.0, 20.55), (50.0, 20.28), (55.0, 19.94), (60.0, 19.05), (72.0, 18.20), (100.0, 16.30)],
    [(28.0, 38.80), (42.0, 38.70), (50.0, 37.50), (55.0, 36.20), (60.0, 34.60), (72.0, 33.50), (100.0, 32.60)],
    [(28.0, 61.50), (42.0, 61.50), (50.0, 60.00), (55.0, 58.50), (60.0, 56.50), (72.0, 54.00), (100.0, 51.00)],
];
/// Their loss, dB/s.
pub const BEND_LOSS: [Trend<8>; 4] = [
    [(28.0, 300.0), (40.0, 320.0), (47.0, 170.0), (58.0, 75.0), (65.0, 30.0), (71.0, 90.0), (81.0, 380.0), (90.0, 800.0)],
    [(28.0, 25.0), (36.0, 14.0), (48.0, 14.0), (55.0, 32.0), (59.0, 130.0), (63.0, 300.0), (70.0, 850.0), (90.0, 1300.0)],
    [(28.0, 200.0), (36.0, 60.0), (45.0, 60.0), (50.0, 100.0), (56.0, 200.0), (62.0, 260.0), (66.0, 560.0), (90.0, 900.0)],
    [(28.0, 120.0), (36.0, 60.0), (45.0, 250.0), (50.0, 300.0), (55.0, 400.0), (62.0, 500.0), (66.0, 700.0), (90.0, 1000.0)],
];
/// Their level against the bare beam's.
pub const BEND_GAIN: [Trend<4>; 4] = [
    [(28.0, 0.15), (45.0, 0.80), (60.0, 1.40), (90.0, 1.0)],
    [(28.0, 2.0), (42.0, 2.0), (56.0, 1.2), (90.0, 1.0)],
    [(28.0, 1.2), (45.0, 1.7), (56.0, 0.9), (90.0, 1.0)],
    [(28.0, 0.3), (45.0, 0.7), (56.0, 0.8), (90.0, 0.8)],
];
/// Hammer: mass; tip stiffness (ln of N/mm^β), exponent, and loss (s/m).
pub const HAMMER_KG: f64 = 0.0075;
pub const LN_TIP_K: Trend<10> = [(28.0, 0.35), (35.0, 1.15), (45.0, 2.05), (50.0, 2.5), (59.0, 3.05), (65.0, 3.8), (70.0, 4.7), (76.0, 5.4), (88.0, 6.8), (100.0, 7.8)];
/// Hammer speed along the keyboard for the same touch. The takes of the
/// sampled piano ask for the low hammers to arrive slower [MEASURED]; the
/// lowest octave a little slower still, for a defined bass, with the
/// pickups closer to keep its level [DESIGN, docs/CIRCUIT.md §12].
pub const REACH: Trend<8> = [(28.0, 0.38), (36.0, 0.48), (45.0, 0.55), (53.0, 0.77), (60.0, 1.0), (78.0, 1.0), (90.0, 0.8), (100.0, 0.55)];
pub const TIP_BETA: f64 = 1.5;
pub const TIP_LOSS: f64 = 0.25;
/// Where the hammer lands, as a part of the tine's length (77 mm from the
/// block at the bottom, 9 mm at the top: read back from the recordings),
/// and the width of its tip, mm.
pub const STRIKE_AT: Trend<7> = [(28.0, 0.50), (35.0, 0.49), (45.0, 0.41), (55.0, 0.33), (65.0, 0.28), (72.0, 0.23), (100.0, 0.24)];
pub const TIP_MM: f64 = 6.0;
/// Damper: place along the tine, felt, leaf spring and arm.
pub const DAMPER_AT: Trend<2> = [(28.0, 0.62), (100.0, 0.8)];
pub const FELT_K: Trend<4> = [(28.0, 0.12), (42.0, 0.15), (62.0, 0.85), (82.0, 1.5)];
/// How fast it stops a small swing, dB/s.
pub const GRIP: Trend<6> = [(28.0, 140.0), (40.0, 200.0), (50.0, 280.0), (60.0, 380.0), (72.0, 480.0), (100.0, 600.0)];
/// What comes back from the tone bar, re the swing.
pub const TAIL_AT: Trend<4> = [(28.0, 0.30), (45.0, 0.22), (60.0, 0.07), (80.0, 0.025)];
pub const LEAF_N: Trend<2> = [(28.0, 0.45), (100.0, 0.2)];
pub const ARM_KG: Trend<2> = [(28.0, 0.005), (100.0, 0.003)];
/// Share of the blow that reaches the harp, against `knock`'s own scale.
pub const KNOCK: Trend<7> = [(28.0, 1.0), (50.0, 1.0), (56.0, 0.4), (70.0, 0.4), (78.0, 1.0), (88.0, 1.0), (100.0, 1.6)];
/// The key landing on its bed when played loud, N, and how long, ms.
pub const THUD_N: f32 = 2.0;
pub const THUD_MS: f32 = 7.0;
/// The key coming back up, N.
pub const THUD_UP: f32 = 0.5;
/// How high tines are left against VOICING: the longest and the shortest
/// sit higher.
pub const OFFSET_TREND: Trend<5> = [(28.0, 1.40), (45.0, 1.0), (64.0, 1.0), (80.0, 1.30), (100.0, 1.40)];
/// Gap against the PICKUP control, and how far the technician closes it
/// for a tine that sits high.
pub const GAP_TREND: Trend<4> = [(28.0, 0.40), (45.0, 0.55), (64.0, 0.62), (100.0, 0.56)];
pub const LEVELLING: f64 = 0.5;

#[cfg(test)]
mod tests {
    use super::*;

    /// The solved tines: heavy and slow in the bass, and the second mode
    /// near seven times the note, as every recording has it.
    #[test]
    fn solved_tines_have_measured_ratios() {
        for k in [8usize, 20, 32, 44] {
            let r = TINES[k - 1].ratio[1];
            assert!((6.9..7.5).contains(&r), "key {k}: {r}");
        }
        assert!(TINES[7].mass[0] > 2.0 * TINES[50].mass[0]);
    }
}
