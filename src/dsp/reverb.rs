//! The Twin's spring tank (Accutronics type 4, two springs, long decay):
//! driver 12AT7 through a 500 pF coupling (thin, bright send) and a
//! transformer that saturates when hit hard, two dispersive spring lines
//! (cascades of stretched all-passes in a feedback delay: the "drip" is
//! high frequencies arriving before low ones, again at every echo), and
//! the recovery stage. After Välimäki, Parker & Abel (2010), parameters
//! chosen by ear-free physics: transit time, decay, and the ~4 kHz
//! dispersion corner [DESIGN].
//!
//! Nothing in a tank lives above 5 kHz, so it turns at half the amplifier's
//! rate. And no spring hangs still: its length wanders by a thousandth with
//! every breath of the cabinet, which keeps the echoes from freezing into a
//! pitch.

use super::{HighPass, LowPass, Rng};

const N_AP: usize = 40;

/// One spring: `N_AP` stretched all-passes (a + z^-K)/(1 + a z^-K) sharing
/// one stride K (so one ring position serves them all), inside a lossy
/// feedback delay.
struct Spring {
    a: f32,
    k: usize,
    ap: Vec<f32>, // N_AP rows of K samples
    pos: usize,
    delay: Vec<f32>,
    dpos: usize,
    fb: f32,
    damp: LowPass,
    last: f32,
    /// Slack: samples the end of the line has wandered, where it is going,
    /// and its rate.
    slack: f32,
    aim: f32,
    ease: f32,
    luck: Rng,
    count: u32,
    every: u32,
}

impl Spring {
    fn new(fs: f64, transit_s: f64, t60: f64, a: f32) -> Self {
        let k = (fs / (2.0 * 4300.0)).round().max(1.0) as usize;
        let len = ((transit_s * fs) as usize).max(1);
        let ap_delay = N_AP as f64 * k as f64 * (1.0 - f64::from(a)) / (1.0 + f64::from(a));
        let loop_s = (len as f64 + ap_delay) / fs;
        Self {
            a,
            k,
            ap: vec![0.0; N_AP * k],
            pos: 0,
            delay: vec![0.0; len],
            dpos: 0,
            fb: 10f64.powf(-3.0 * loop_s / t60) as f32,
            damp: LowPass::new(4200.0, fs),
            last: 0.0,
            slack: 1.0,
            aim: 1.0,
            ease: (1.0 / (0.08 * fs)) as f32,
            luck: Rng::new(k as u32 ^ (len as u32) << 8),
            count: 0,
            every: (0.11 * fs) as u32,
        }
    }
    /// What goes into the cascade: the input and the last echo.
    #[inline]
    fn feed(&mut self, x: f32) -> f32 {
        x + self.fb * self.damp.run(self.last)
    }

    /// What comes out of it, into the line; returns the echo due now.
    #[inline]
    fn turn(&mut self, s: f32) -> f32 {
        self.pos = if self.pos + 1 == self.k { 0 } else { self.pos + 1 };
        // The oldest sample but for the slack (0..2 samples, a slow wander).
        self.count += 1;
        if self.count >= self.every {
            self.count = 0;
            self.aim = 2.0 * self.luck.uni();
        }
        self.slack += (self.aim - self.slack) * self.ease;
        let n = self.delay.len();
        let at = |i: usize| self.delay[if self.dpos + i >= n { self.dpos + i - n } else { self.dpos + i }];
        let i = self.slack as usize;
        let t = self.slack - i as f32;
        let out = at(i) + t * (at(i + 1) - at(i));
        self.delay[self.dpos] = s;
        self.dpos = if self.dpos + 1 == n { 0 } else { self.dpos + 1 };
        self.last = out;
        out
    }

    fn clear(&mut self) {
        self.ap.fill(0.0);
        self.delay.fill(0.0);
        self.damp.clear();
        self.last = 0.0;
        self.slack = 1.0;
        self.aim = 1.0;
        self.count = 0;
    }
}

pub struct Tank {
    send_hp: HighPass,
    xfmr_hp: HighPass,
    springs: [Spring; 2],
    ret_hp: HighPass,
    ret_lp: LowPass,
    pub energy: f32,
    /// Half rate: the sample held back, and the way from the last result
    /// to the next.
    held: Option<f32>,
    from: f32,
    to: f32,
}

impl Tank {
    pub fn new(fs: f64) -> Self {
        let fs = fs * 0.5;
        Self {
            // 500 pF into the driver's 1 MΩ grid leak.
            send_hp: HighPass::new(318.0, fs),
            xfmr_hp: HighPass::new(90.0, fs),
            springs: [Spring::new(fs, 0.0335, 2.8, 0.62), Spring::new(fs, 0.0411, 2.5, 0.58)],
            ret_hp: HighPass::new(120.0, fs),
            ret_lp: LowPass::new(5200.0, fs),
            energy: 0.0,
            held: None,
            from: 0.0,
            to: 0.0,
        }
    }

    /// `x`: the vibrato channel's second-stage plate signal (volts).
    /// Returns the recovered reverb, scaled to the same order of level.
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        if let Some(h) = self.held.take() {
            self.from = self.to;
            self.to = self.turn(0.5 * (h + x));
            0.5 * (self.from + self.to)
        } else {
            self.held = Some(x);
            self.to
        }
    }

    fn turn(&mut self, x: f32) -> f32 {
        // Driver: 12AT7 paralleled into the tank transformer; the iron and
        // the tube flatten loud sends (the famous splash).
        let s = self.send_hp.run(x) * (1.0 / 30.0);
        let s = s / (1.0 + s.abs()).sqrt();
        let s = self.xfmr_hp.run(s);
        // The two cascades side by side: each is one long dependency, and the
        // processor can follow both at once.
        let [p, q] = &mut self.springs;
        let (mut u, mut v) = (p.feed(s), q.feed(-s));
        let (cells_p, cells_q) = (p.ap[p.pos..].iter_mut().step_by(p.k), q.ap[q.pos..].iter_mut().step_by(q.k));
        for (c, d) in cells_p.zip(cells_q) {
            let (wk, zk) = (*c, *d);
            let (w, z) = (u - p.a * wk, v - q.a * zk);
            *c = w;
            *d = z;
            u = p.a * w + wk;
            v = q.a * z + zk;
        }
        let y = 0.55 * p.turn(u) + 0.45 * q.turn(v);
        let y = self.ret_lp.run(self.ret_hp.run(y));
        self.energy = 0.999 * self.energy + 0.001 * y.abs();
        y * 30.0
    }

    pub fn clear(&mut self) {
        self.send_hp.clear();
        self.xfmr_hp.clear();
        for s in &mut self.springs {
            s.clear();
        }
        self.ret_hp.clear();
        self.ret_lp.clear();
        self.energy = 0.0;
        self.held = None;
        self.from = 0.0;
        self.to = 0.0;
    }
}
