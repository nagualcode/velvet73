//! The pickup: a chisel-edged pole piece with a magnet behind it and a
//! steel wire swinging across its edge.
//!
//! The flux through the coil as a function of where the tip of the tine is
//! comes from a boundary-element solution of the two iron bodies
//! (tools/gen_pickup_table.py): the pole a truncated wedge, its long edge
//! across the swing, the tine a thin rod of high permeability. The shape was
//! not assumed. It was read back from recordings of three real pianos: with a
//! sinusoidal swing the harmonics of every moment of every note give the
//! curve, and a sharp edge explains them within a few tenths of a decibel
//! where a point over a cone does not (docs/PICKUP_ANALYSIS.md).
//! The coil voltage is −N dΦ/dt: the difference of Φ between samples.

use super::keys::KeyModel;
use super::pickup_table::{GAP_N, GAP_STEP_MM, GAP0_MM, LN_FLUX, Y_N, Y_STEP_MM};

/// Swing covered by a slice, ± mm, and its step.
const REACH: f32 = 16.0;
const STEP: f32 = 0.08;
pub const SLICE: usize = 401;

/// Flux at height `y` (mm, either side of the edge) and gap `g` (mm). The
/// table holds its logarithm, which is nearly straight in both directions.
pub fn flux(y: f32, g: f32) -> f32 {
    let yi = (y.abs() / Y_STEP_MM).min((Y_N - 2) as f32 - 1e-3);
    let gi = ((g - GAP0_MM) / GAP_STEP_MM).clamp(0.0, (GAP_N - 1) as f32 - 1e-3);
    let (i, j) = (yi as usize, gi as usize);
    let (t, u) = (yi - i as f32, gi - j as f32);
    let before = if i == 0 { 1 } else { i - 1 };
    let after = (i + 2).min(Y_N - 1);
    let row = |r: usize| {
        let f = &LN_FLUX[r.min(GAP_N - 1)];
        cubic(f[before], f[i], f[i + 1], f[after], t)
    };
    let (a, b) = (row(j), row(j + 1));
    // Off the end of the table the curve goes on as it was.
    let p0 = if j == 0 { 2.0 * a - b } else { row(j - 1) };
    let p3 = if j + 2 >= GAP_N { 2.0 * b - a } else { row(j + 2) };
    cubic(p0, a, b, p3, u).exp()
}

#[inline]
fn cubic(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let a = -0.5 * p0 + 1.5 * p1 - 1.5 * p2 + 0.5 * p3;
    let b = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
    let c = -0.5 * p0 + 0.5 * p2;
    ((a * t + b) * t + c) * t + p1
}

/// Φ against the tip's displacement from rest, for one key's regulation:
/// its height over the edge, its gap, and the arc the tip describes (a
/// wide swing also draws it back from the pole).
#[derive(Clone)]
pub struct Slice {
    phi: [f32; SLICE],
}

impl Slice {
    pub fn new(km: &KeyModel) -> Self {
        let mut phi = [0.0; SLICE];
        for (k, p) in phi.iter_mut().enumerate() {
            let d = k as f32 * STEP - REACH;
            *p = flux(km.offset_mm + d, km.gap_mm + km.arc * d * d);
        }
        Self { phi }
    }

    /// Φ at displacement `d` (mm), cubic, so its time derivative has no
    /// steps.
    #[inline]
    pub fn eval(&self, d: f32) -> f32 {
        let x = ((d + REACH) * (1.0 / STEP)).clamp(1.0, (SLICE - 3) as f32 - 1e-3);
        let i = x as usize;
        let t = x - i as f32;
        cubic(self.phi[i - 1], self.phi[i], self.phi[i + 1], self.phi[i + 2], t)
    }
}
