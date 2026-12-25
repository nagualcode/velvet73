//! The Suitcase's own amplifier (80 W, Peterson, 1970–77): the harp into a
//! transistor preamp with Bass and Treble, the stereo "vibrato", two power
//! amplifiers and a box with two twelves a side.
//!
//! The vibrato is a pan. An oscillator lights two #19 lamps in turn, each
//! facing a photocell that lets one channel through [MAN fig. 11-8]. A lamp
//! and a cadmium cell are quick to wake and slow to forget, so each side
//! comes on in about ten milliseconds, holds, and sinks away over a tenth of
//! a second: neither a sine nor a square. Rise, hold and fall are read from
//! a chromatic scale of a real Suitcase recorded with the vibrato on, one
//! channel at 3.4 Hz [MEASURED, docs/MEASUREMENTS.md]. How far down INTENSITY
//! takes a side at its maximum is [DESIGN].

use super::amp::AmpKnobs;
use super::stage::audio;
use super::{HighPass, LowPass, Rng};

/// Lamp and cell: seconds to wake and to forget.
const WAKE_S: f64 = 0.004;
const FORGET_S: f64 = 0.045;
/// Supply rails of a power amplifier, V.
const RAIL: f32 = 27.0;

pub struct Suitcase {
    in_hp: HighPass,
    bass: LowPass,
    treble: LowPass,
    mid_hp: HighPass,
    phase: f64,
    /// Photocells, left and right, 0 (dark) to 1.
    pub cell: [f32; 2],
    wake: f32,
    forget: f32,
    out_hp: [HighPass; 2],
    noise: Rng,
    fs: f64,
    set: Option<AmpKnobs>,
    gain: f32,
    low: f32,
    high: f32,
}

impl Suitcase {
    pub fn new(fs: f64) -> Self {
        Self {
            in_hp: HighPass::new(12.0, fs),
            bass: LowPass::new(260.0, fs),
            treble: LowPass::new(2300.0, fs),
            mid_hp: HighPass::new(14.0, fs),
            phase: 0.0,
            cell: [1.0; 2],
            wake: (1.0 / (WAKE_S * fs)) as f32,
            forget: (1.0 / (FORGET_S * fs)) as f32,
            out_hp: [HighPass::new(25.0, fs); 2],
            noise: Rng::new(0x5C73),
            fs,
            set: None,
            gain: 1.0,
            low: 0.0,
            high: 0.0,
        }
    }

    pub fn set(&mut self, k: &AmpKnobs) {
        if self.set.as_ref() == Some(k) {
            return;
        }
        self.set = Some(*k);
        // Volume at 4 plays a mezzo-forte chord at a few clean watts.
        self.gain = 3.0 + 950.0 * audio(f64::from(k.volume)) as f32;
        let shelf = |rotation: f32| 10f32.powf((rotation - 0.5) * 28.0 / 20.0) - 1.0;
        self.low = shelf(k.bass);
        self.high = shelf(k.treble);
    }

    /// Volts from the harp in, volts across the two speaker pairs out.
    #[inline]
    pub fn run(&mut self, vin: f32, noise: f32) -> [f32; 2] {
        let k = self.set.expect("knobs");
        let hiss = if noise > 0.0 { self.noise.hiss() * 6e-6 * noise } else { 0.0 };
        let x = self.in_hp.run(vin) + hiss;
        // Two shelves over a flat middle.
        let x = x + self.low * self.bass.run(x);
        let x = x + self.high * (x - self.treble.run(x));
        // One transistor: a hint of even order, then its own ceiling.
        let u = x * self.gain * (1.0 / 40.0);
        let u = u + 0.08 * u * u;
        let y = self.mid_hp.run(knee(u)) * 40.0;
        // The lamps.
        let hz = 0.9 + 8.6 * k.speed * k.speed;
        self.phase += f64::from(hz) / self.fs;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        let depth = 0.93 * k.intensity;
        let mut out = [0.0; 2];
        for (side, o) in out.iter_mut().enumerate() {
            let lit = depth <= 0.0 || (self.phase < 0.5) == (side == 0);
            let c = &mut self.cell[side];
            *c += if lit { (1.0 - *c) * self.wake } else { -*c * self.forget };
            // A lit cell tires a little.
            let g = 1.0 - depth * (1.0 - *c);
            *o = RAIL * knee(self.out_hp[side].run(y * g) * (1.0 / RAIL));
        }
        out
    }

    pub fn clear(&mut self) {
        self.in_hp.clear();
        self.bass.clear();
        self.treble.clear();
        self.mid_hp.clear();
        for h in &mut self.out_hp {
            h.clear();
        }
        self.cell = [1.0; 2];
        self.phase = 0.0;
    }
}

/// Straight until close to the rail, as solid-state stages with feedback
/// are: x / (1 + x⁴)^¼.
#[inline]
fn knee(x: f32) -> f32 {
    let x2 = x * x;
    x / (1.0 + x2 * x2).sqrt().sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn knobs(intensity: f32) -> AmpKnobs {
        AmpKnobs { volume: 0.33, treble: 0.5, middle: 0.5, bass: 0.5, bright: false, reverb: 0.0, speed: 0.54, intensity }
    }

    /// Vibrato off: two equal channels. On: they take turns, and each one
    /// wakes several times faster than it fades (as recorded).
    #[test]
    fn the_vibrato_is_a_lopsided_pan() {
        let fs = 96_000.0;
        let mut s = Suitcase::new(fs);
        s.set(&knobs(0.0));
        for k in 0..20_000 {
            let [l, r] = s.run((k as f32 * 0.03).sin() * 0.05, 0.0);
            assert!((l - r).abs() < 1e-6);
        }
        s.set(&knobs(0.8));
        let mut cells = Vec::new();
        for _ in 0..192_000 {
            s.run(0.0, 0.0);
            cells.push(s.cell);
        }
        let late = &cells[96_000..];
        let together = late.iter().filter(|c| c[0] > 0.6 && c[1] > 0.6).count();
        assert!(together < late.len() / 5, "the sides do not take turns: {together}");
        // Time from a tenth to nine tenths of the span, both ways.
        let (lo, hi) = late.iter().fold((1.0f32, 0.0f32), |(a, b), c| (a.min(c[0]), b.max(c[0])));
        let (a, b) = (lo + 0.1 * (hi - lo), lo + 0.9 * (hi - lo));
        let up = late.windows(2).filter(|w| w[1][0] > w[0][0] && w[0][0] > a && w[0][0] < b).count();
        let down = late.windows(2).filter(|w| w[1][0] < w[0][0] && w[0][0] > a && w[0][0] < b).count();
        assert!(down > 5 * up, "up {up} down {down}");
    }
}
