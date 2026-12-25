//! One tone generator: hammer, tine, tone bar, damper, pickup.
//!
//! The tine is a set of bending modes, each an exact damped rotation of
//! z = q − i·v/ω (tip-normalised coordinates, mm). Everything that touches
//! it is a contact with its own dynamics and is integrated in sub-steps
//! while it lasts:
//!
//! - the hammer, a mass behind a neoprene tip (Hunt–Crossley,
//!   F = K c^β (1 + λ ċ)), pushing at the striking line;
//! - the damper, a felt on a leaf spring, landing on the tine when the key
//!   comes back. It grips the wide swing at once, but a mode with a node
//!   under the felt keeps ringing: the little "tiing" of a Rhodes release
//!   comes out of the geometry, not of a sample.
//!
//! A wide swing loses more (air) and runs slightly flat; both follow the
//! amplitude. The pickup is a curve Φ(tip position) from the solved
//! magnet geometry; the coil voltage is its change from sample to sample.

use super::Rng;
use super::keys::{FUND, HF, KeyModel, M, TAIL};
use super::knock::Knock;
use super::pickup::Slice;

const SUBSTEPS: usize = 4;
/// Pickup emf scale (volts per unit table flux per second).
pub const EMF: f32 = 0.82e-3;
/// Roughness of the felt's grip.
const FELT_NOISE: f32 = 0.8;
/// Samples between updates of the amplitude-dependent pitch and loss.
const SLOW: u32 = 16;

pub struct Voice {
    pub km: KeyModel,
    slice: Slice,
    re: [f32; M],
    im: [f32; M],
    cr: [f32; M],
    ci: [f32; M],
    cr4: [f32; M],
    ci4: [f32; M],
    /// ω, and 1/(M ω) in mm per N·s, per mode.
    w: [f32; M],
    inv_mw: [f32; M],
    /// Mode shape at the hammer and at the damper.
    phi: [f32; M],
    dam: [f32; M],
    // Amplitude-dependent rotation of the fundamental.
    f_cr: f32,
    f_ci: f32,
    slow: u32,
    // Hammer (mm, mm/s).
    xh: f32,
    vh: f32,
    contact: bool,
    touched: bool,
    in_touch: bool,
    /// Separate hammer–tine touches in the last blow (analysis).
    pub touches: u32,
    contact_left: u32,
    // Damper felt (mm, mm/s) and the slow part of its force: the leaf's
    // steady push only bends the tine a little and is left out of the sound.
    xd: f32,
    vd: f32,
    bias: f32,
    /// Height the key has let it down to, mm, and whether it has landed.
    cam: f32,
    gripped: bool,
    down: bool,
    damping: bool,
    prev_phi: f32,
    pub active: bool,
    /// Modes being simulated: all `M` after a blow, the long ones once the
    /// high bending modes have died away.
    nm: usize,
    pub held: bool,
    /// Tip excursion, mm (for the editor), and the sleep check.
    pub level_mm: f32,
    quiet: u32,
    dt: f32,
    fs: f32,
    /// Slope of the pickup curve at rest × harp gain.
    rest: f32,
    /// The harp under this key.
    pub knock: Knock,
    /// A jump of the whole piano still arriving: mm per sample, samples.
    jump: f32,
    jump_left: u32,
    luck: Rng,
}

impl Voice {
    pub fn new(km: KeyModel, seed: u32, fs: f64) -> Self {
        let mut v = Self {
            km,
            slice: Slice::new(&km),
            re: [0.0; M],
            im: [0.0; M],
            cr: [0.0; M],
            ci: [0.0; M],
            cr4: [0.0; M],
            ci4: [0.0; M],
            w: [0.0; M],
            inv_mw: [0.0; M],
            phi: [0.0; M],
            dam: [0.0; M],
            f_cr: 1.0,
            f_ci: 0.0,
            slow: 0,
            xh: 0.0,
            vh: 0.0,
            contact: false,
            touched: false,
            in_touch: false,
            touches: 0,
            contact_left: 0,
            xd: 0.0,
            vd: 0.0,
            bias: 0.0,
            cam: 0.0,
            gripped: false,
            down: true,
            damping: false,
            prev_phi: 0.0,
            active: false,
            nm: HF,
            held: false,
            level_mm: 0.0,
            quiet: 0,
            dt: (1.0 / fs) as f32,
            fs: fs as f32,
            rest: 0.0,
            knock: Knock::new(seed, fs),
            jump: 0.0,
            jump_left: 0,
            luck: Rng::new(seed),
        };
        v.retune(km, fs);
        v.prev_phi = v.slice.eval(0.0);
        v
    }

    /// New regulation (knobs moved). Keeps the vibration.
    pub fn retune(&mut self, km: KeyModel, fs: f64) {
        self.km = km;
        self.slice = Slice::new(&km);
        self.rest = km.harp_gain * EMF * fs as f32 * (self.slice.eval(0.05) - self.slice.eval(-0.05)) * 10.0;
        let t = 1.0 / fs;
        for i in 0..M {
            let m = km.modes[i];
            if !m.on {
                self.cr[i] = 0.0;
                self.ci[i] = 0.0;
                self.cr4[i] = 0.0;
                self.ci4[i] = 0.0;
                self.phi[i] = 0.0;
                self.dam[i] = 0.0;
                self.inv_mw[i] = 0.0;
                self.w[i] = 0.0;
                self.re[i] = 0.0;
                self.im[i] = 0.0;
                continue;
            }
            let w = 2.0 * std::f64::consts::PI * m.hz;
            let r = 10f64.powf(-m.decay * t / 20.0);
            let r4 = 10f64.powf(-m.decay * t / (20.0 * SUBSTEPS as f64));
            self.cr[i] = (r * (w * t).cos()) as f32;
            self.ci[i] = (r * (w * t).sin()) as f32;
            self.cr4[i] = (r4 * (w * t / SUBSTEPS as f64).cos()) as f32;
            self.ci4[i] = (r4 * (w * t / SUBSTEPS as f64).sin()) as f32;
            self.phi[i] = m.at_strike as f32;
            self.dam[i] = m.at_damper as f32;
            self.w[i] = w as f32;
            self.inv_mw[i] = (1000.0 / (m.mass * w)) as f32; // mm per N·s
        }
        self.slow = 0;
    }

    /// After a regulation change: the pickup's reference follows the tip
    /// where it is now (no step in the flux, no click).
    pub fn resync_pickup(&mut self) {
        self.prev_phi = self.slice.eval(self.tip() - self.knock.now());
    }

    /// Starts from the swing the tine had while ringing along with others.
    pub fn seed(&mut self, re: f32, im: f32) {
        self.re = [0.0; M];
        self.im = [0.0; M];
        self.re[FUND] = re;
        self.im[FUND] = im;
        self.resync_pickup();
    }

    /// The hammer arrives at `v0` m/s.
    ///
    /// It rises from below: on a ringing tine it starts under the lowest
    /// point the strike line can swing to, so the tine comes down to meet
    /// it near the bottom of its swing, as on the instrument.
    pub fn strike(&mut self, v0: f32) {
        let mut reach = 0.0;
        for i in 0..M {
            reach += self.phi[i].abs() * (self.re[i] * self.re[i] + self.im[i] * self.im[i]).sqrt();
        }
        self.xh = -reach;
        self.vh = 1000.0 * v0;
        self.contact = true;
        self.touched = false;
        self.in_touch = false;
        self.touches = 0;
        // Give up 20 ms after the hammer could have crossed the whole swing.
        self.contact_left = ((0.02 + 2.0 * reach / (1000.0 * v0).max(50.0)) * self.fs) as u32;
        self.active = true;
        self.nm = M;
        self.held = true;
        self.quiet = 0;
        self.slow = 0;
    }

    /// Another key landed: the jump leaves a swing of `mm` in this tine too,
    /// over `n` samples.
    pub fn bump(&mut self, mm: f32, n: u32) {
        self.jump = (self.jump * self.jump_left as f32 + mm) / n as f32;
        self.jump_left = n;
    }

    pub fn set_damper(&mut self, engaged: bool) {
        if engaged && !self.down && self.active {
            // The key lets the felt down on the tine from just below its
            // swing, no faster than the key itself comes back.
            let swing = |i: usize| self.dam[i].abs() * (self.re[i] * self.re[i] + self.im[i] * self.im[i]).sqrt();
            self.xd = -lanes(swing) - 0.3;
            self.cam = self.xd;
            self.vd = self.km.damper.speed;
            self.bias = 0.0;
            self.gripped = false;
        }
        self.down = engaged;
        self.damping = engaged && self.active;
        if self.damping {
            self.nm = M;
        }
    }

    pub fn damped(&self) -> bool {
        self.down
    }

    pub fn silence(&mut self) {
        self.re = [0.0; M];
        self.im = [0.0; M];
        self.contact = false;
        self.active = false;
        self.damping = false;
        self.nm = HF;
        self.level_mm = 0.0;
        self.jump_left = 0;
        self.knock.clear();
        self.prev_phi = self.slice.eval(0.0);
    }

    /// Tip displacement, mm.
    #[inline]
    fn tip(&self) -> f32 {
        if self.nm == M { sum(&self.re) } else { (self.re[0] + self.re[1]) + (self.re[2] + self.re[3]) }
    }

    /// Displacement (mm) and speed (mm/s) of the tine at the hammer.
    #[inline]
    fn at_hammer(&self) -> (f32, f32) {
        at(&self.phi, &self.re, &self.im, &self.w)
    }

    /// The same at the damper.
    #[inline]
    fn at_damper(&self) -> (f32, f32) {
        at(&self.dam, &self.re, &self.im, &self.w)
    }

    #[inline]
    fn push(&mut self, j: f32, hammer: bool) {
        if hammer {
            for i in 0..M {
                self.im[i] -= j * self.phi[i] * self.inv_mw[i];
            }
        } else {
            for i in 0..M {
                self.im[i] -= j * self.dam[i] * self.inv_mw[i];
            }
        }
    }

    /// One sample with the hammer or the damper in play (sub-stepped).
    /// Returns the force on the frame, N (hammer and damper together).
    fn contact_step(&mut self) -> f32 {
        let h = self.dt / SUBSTEPS as f32;
        let k = self.km.k_contact as f32;
        let lam = self.km.lambda as f32 * 1e-3;
        let beta = self.km.beta as f32;
        let inv_mh = 1000.0 / self.km.hammer_mass as f32; // mm/s² per N
        let d = self.km.damper;
        // Felt is hair: it grips a moving wire unevenly.
        let hair = if self.damping { 1.0 + FELT_NOISE * (2.0 * self.luck.uni() - 1.0) } else { 1.0 };
        let mut force = 0.0;
        for _ in 0..SUBSTEPS {
            if self.contact {
                let (x, v) = self.at_hammer();
                let c = self.xh - x;
                let mut f = 0.0;
                if c > 0.0 && !self.in_touch {
                    self.touches += 1;
                }
                self.in_touch = c > 0.0;
                if c > 0.0 {
                    self.touched = true;
                    let cb = if beta == 1.5 { c * c.sqrt() } else { c.powf(beta) };
                    f = (k * cb * (1.0 + lam * (self.vh - v))).max(0.0);
                }
                self.vh -= f * inv_mh * h;
                self.xh += self.vh * h;
                if f > 0.0 {
                    self.push(f * h, true);
                    force += f;
                }
                if self.touched && c <= 0.0 && self.vh < v {
                    self.contact = false;
                }
            }
            if self.damping {
                // Felt on a leaf spring, from the same side as the hammer.
                let (x, v) = self.at_damper();
                let c = self.xd - x;
                let f = if c > 0.0 { (d.k * c * c.sqrt() * (1.0 + d.r * hair * (self.vd - v))).max(0.0) } else { 0.0 };
                self.vd += (d.preload - f - d.loss * self.vd) * d.inv_m * h;
                self.cam += d.speed * h;
                self.xd += self.vd * h;
                if self.xd > self.cam {
                    self.xd = self.cam;
                    self.vd = self.vd.min(d.speed);
                }
                if f > 0.5 * d.preload && !self.gripped {
                    // From here on the wire is held; the tone bar is not.
                    self.gripped = true;
                    let q = d.tail;
                    self.re[TAIL] += q * self.re[FUND];
                    self.im[TAIL] += q * self.im[FUND];
                    self.re[FUND] *= 1.0 - q;
                    self.im[FUND] *= 1.0 - q;
                }
                self.bias += (f - self.bias) * h * (1.0 / 0.03);
                self.push((f - self.bias) * h, false);
                force += 0.3 * (f - self.bias);
            }
            for i in 0..M {
                let (a, b) = (self.re[i], self.im[i]);
                self.re[i] = self.cr4[i] * a - self.ci4[i] * b;
                self.im[i] = self.ci4[i] * a + self.cr4[i] * b;
            }
        }
        if self.contact {
            self.contact_left = self.contact_left.saturating_sub(1);
            if self.contact_left == 0 {
                self.contact = false;
            }
        }
        force / SUBSTEPS as f32
    }

    /// Pitch and loss follow the swing (every `SLOW` samples).
    #[inline]
    fn slow_update(&mut self) {
        let a2 = self.re[FUND] * self.re[FUND] + self.im[FUND] * self.im[FUND];
        let a = a2.sqrt();
        let g = 1.0 - self.km.loss2 as f32 * a * self.dt * (1.0 / 8.686);
        let th = -self.km.soften as f32 * a2 * self.w[FUND] * self.dt;
        // cos ≈ 1, sin ≈ θ (θ < 1e-3).
        self.f_cr = g;
        self.f_ci = g * th;
    }

    /// Adds this tone generator's pickup voltage (before the harp's group
    /// division) into `out`.
    pub fn process(&mut self, out: &mut [f32]) {
        if !self.active {
            return;
        }
        let gain = self.km.harp_gain * EMF * self.fs;
        let into_frame = self.km.frame_gain;
        let mut peak = 0.0f32;
        for o in out.iter_mut() {
            if self.slow == 0 {
                self.slow_update();
                self.slow = SLOW;
            }
            self.slow -= 1;
            let mut force = 0.0;
            if self.contact || self.damping {
                force = into_frame * self.contact_step();
                self.knock.active |= force != 0.0;
            } else {
                rotate(&mut self.re, &mut self.im, &self.cr, &self.ci, self.nm);
            }
            if self.jump_left > 0 {
                self.jump_left -= 1;
                self.im[FUND] -= self.jump;
            }
            let (a, b) = (self.re[FUND], self.im[FUND]);
            self.re[FUND] = self.f_cr * a - self.f_ci * b;
            self.im[FUND] = self.f_ci * a + self.f_cr * b;
            let d = self.tip();
            let s = if self.knock.active { self.knock.run(force) } else { 0.0 };
            let p = self.slice.eval(d - s);
            *o += gain * (p - self.prev_phi);
            self.prev_phi = p;
            peak = peak.max(d.abs());
        }
        self.level_mm = peak;
        if self.knock.active && !self.contact {
            self.knock.rest();
        }
        // Sleep check; the high modes retire when inaudible.
        if !self.contact {
            if self.nm > HF && !self.damping {
                let mut hf = 0.0;
                for i in HF..M {
                    hf += self.w[i] * (self.re[i].abs() + self.im[i].abs());
                }
                if hf < 2e-5 * self.w[FUND] {
                    for i in HF..M {
                        self.re[i] = 0.0;
                        self.im[i] = 0.0;
                    }
                    self.nm = HF;
                    self.resync_pickup();
                }
            }
            let mut amp = 0.0;
            for i in 0..self.nm {
                amp += self.re[i].abs() + self.im[i].abs();
            }
            if amp < if self.damping { 1e-4 } else { 1e-5 } && !self.knock.active {
                self.quiet += out.len() as u32;
                if self.quiet as f32 > 0.05 * self.fs {
                    self.silence();
                }
            } else {
                self.quiet = 0;
            }
        }
    }

    pub fn mode_mm(&self) -> Vec<f32> {
        (0..M).map(|i| (self.re[i] * self.re[i] + self.im[i] * self.im[i]).sqrt()).collect()
    }

    pub fn tip_amplitude_mm(&self) -> f32 {
        (0..M).map(|i| (self.re[i] * self.re[i] + self.im[i] * self.im[i]).sqrt()).sum()
    }

    pub fn in_contact(&self) -> bool {
        self.contact
    }

    /// Volts per mm-per-sample of frame motion under a tine at rest.
    pub fn rest_gain(&self) -> f32 {
        self.rest
    }
}

/// Sums in four lanes (the compiler may not reorder float additions, so the
/// order that vectorises is written out).
#[inline]
fn lanes(f: impl Fn(usize) -> f32) -> f32 {
    let mut a = [0.0f32; 4];
    for g in 0..M / 4 {
        for (l, a) in a.iter_mut().enumerate() {
            *a += f(4 * g + l);
        }
    }
    (a[0] + a[1]) + (a[2] + a[3])
}

#[inline]
fn sum(x: &[f32; M]) -> f32 {
    lanes(|i| x[i])
}

/// Displacement and speed where the mode shapes are `s`.
#[inline]
fn at(s: &[f32; M], re: &[f32; M], im: &[f32; M], w: &[f32; M]) -> (f32, f32) {
    (lanes(|i| s[i] * re[i]), -lanes(|i| s[i] * w[i] * im[i]))
}

/// Free ringing of the first `n` modes: z ← r·e^{iωT}·z.
#[inline]
fn rotate(re: &mut [f32; M], im: &mut [f32; M], cr: &[f32; M], ci: &[f32; M], n: usize) {
    if n == M {
        for i in 0..M {
            let (a, b) = (re[i], im[i]);
            re[i] = cr[i] * a - ci[i] * b;
            im[i] = ci[i] * a + cr[i] * b;
        }
    } else {
        for i in 0..HF {
            let (a, b) = (re[i], im[i]);
            re[i] = cr[i] * a - ci[i] * b;
            im[i] = ci[i] * a + cr[i] * b;
        }
    }
}
