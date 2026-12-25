use crate::audio::profile::compute_auto_dsp_profile;
use crate::models::{AutoDspProfile, AutoProfileRequest, EngineDspConfig, MirFeatures};
use rustfft::{num_complex::Complex, Fft, FftPlanner};
use std::f64::consts::PI;
use std::sync::Arc;

pub const EQ_FREQUENCIES: [f64; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

const TRUE_PEAK_CEILING_DB: f64 = -1.2;
const TRUE_PEAK_RELEASE_SEC: f64 = 0.180;
const MIR_FFT_SIZE: usize = 2048;
const SPECTRUM_FFT_SIZE: usize = 1024;
const SPECTRUM_BANDS: usize = 64;
const FREQ_MIN_HZ: f64 = 24.0;
const FREQ_MAX_HZ: f64 = 18000.0;

#[inline]
fn sanitize_f64(x: f64) -> f64 {
    if x.is_finite() && x.abs() >= 1e-20 {
        x
    } else {
        0.0
    }
}

#[inline]
fn db_to_lin(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

#[inline]
fn clamp_f64(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        lo
    }
}

#[derive(Clone, Copy)]
struct SmoothedParam {
    current: f64,
    target: f64,
    coeff: f64,
}

impl SmoothedParam {
    fn new(val: f64, sample_rate: f64, tau_sec: f64) -> Self {
        Self {
            current: val,
            target: val,
            coeff: Self::calc_coeff(sample_rate, tau_sec),
        }
    }

    fn calc_coeff(sample_rate: f64, tau_sec: f64) -> f64 {
        let tau = tau_sec.max(0.0005);
        1.0 - (-1.0 / (sample_rate.max(8000.0) * tau)).exp()
    }

    fn set_target(&mut self, val: f64, sample_rate: f64, tau_sec: f64) {
        self.target = val;
        if tau_sec <= 0.0005 {
            self.current = val;
        } else {
            self.coeff = Self::calc_coeff(sample_rate, tau_sec);
        }
    }

    fn set_immediate(&mut self, val: f64) {
        self.current = val;
        self.target = val;
    }

    #[inline]
    fn next(&mut self) -> f64 {
        let diff = self.target - self.current;
        if diff.abs() < 1e-6 {
            self.current = self.target;
        } else {
            self.current += diff * self.coeff;
        }
        self.current
    }

    #[inline]
    fn is_settling(&self) -> bool {
        (self.target - self.current).abs() >= 1e-5
    }
}

#[derive(Clone, Copy)]
struct Biquad64 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad64 {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_coeffs(&mut self, b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) {
        let inv = if a0.abs() > 1e-12 { 1.0 / a0 } else { 1.0 };
        self.b0 = b0 * inv;
        self.b1 = b1 * inv;
        self.b2 = b2 * inv;
        self.a1 = a1 * inv;
        self.a2 = a2 * inv;
    }

    fn set_lowpass(&mut self, sr: f64, freq: f64, q: f64) {
        let fc = freq.clamp(10.0, sr * 0.46);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        self.set_coeffs(
            (1.0 - cos_w) * 0.5,
            1.0 - cos_w,
            (1.0 - cos_w) * 0.5,
            1.0 + alpha,
            -2.0 * cos_w,
            1.0 - alpha,
        );
    }

    fn set_highpass(&mut self, sr: f64, freq: f64, q: f64) {
        let fc = freq.clamp(10.0, sr * 0.46);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        self.set_coeffs(
            (1.0 + cos_w) * 0.5,
            -(1.0 + cos_w),
            (1.0 + cos_w) * 0.5,
            1.0 + alpha,
            -2.0 * cos_w,
            1.0 - alpha,
        );
    }

    fn set_peaking(&mut self, sr: f64, freq: f64, q: f64, gain_db: f64) {
        if gain_db.abs() < 0.001 {
            self.set_coeffs(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
            return;
        }
        let fc = freq.clamp(10.0, sr * 0.46);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        self.set_coeffs(
            1.0 + alpha * a,
            -2.0 * cos_w,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cos_w,
            1.0 - alpha / a,
        );
    }

    fn set_lowshelf(&mut self, sr: f64, freq: f64, slope: f64, gain_db: f64) {
        if gain_db.abs() < 0.001 {
            self.set_coeffs(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
            return;
        }
        let fc = freq.clamp(10.0, sr * 0.46);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w = w0.cos();
        let sin_w = w0.sin();
        let alpha = sin_w * 0.5 * ((a + 1.0 / a) * (1.0 / slope.max(0.2) - 1.0) + 2.0).max(0.0).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        self.set_coeffs(
            a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w),
            a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha),
            (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos_w),
            (a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha,
        );
    }

    fn set_highshelf(&mut self, sr: f64, freq: f64, slope: f64, gain_db: f64) {
        if gain_db.abs() < 0.001 {
            self.set_coeffs(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
            return;
        }
        let fc = freq.clamp(10.0, sr * 0.46);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w = w0.cos();
        let sin_w = w0.sin();
        let alpha = sin_w * 0.5 * ((a + 1.0 / a) * (1.0 / slope.max(0.2) - 1.0) + 2.0).max(0.0).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        self.set_coeffs(
            a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w),
            a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha),
            (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha,
            2.0 * ((a - 1.0) - (a + 1.0) * cos_w),
            (a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha,
        );
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = self.b0 * x + self.z1;
        let z1 = self.b1 * x - self.a1 * y + self.z2;
        let z2 = self.b2 * x - self.a2 * y;
        self.z1 = sanitize_f64(z1);
        self.z2 = sanitize_f64(z2);
        sanitize_f64(y)
    }
}

#[derive(Clone, Copy)]
struct StereoBiquad {
    l: Biquad64,
    r: Biquad64,
}

impl StereoBiquad {
    fn identity() -> Self {
        Self {
            l: Biquad64::identity(),
            r: Biquad64::identity(),
        }
    }

    fn reset(&mut self) {
        self.l.reset();
        self.r.reset();
    }

    fn set_lowpass(&mut self, sr: f64, freq: f64, q: f64) {
        self.l.set_lowpass(sr, freq, q);
        self.r.set_lowpass(sr, freq, q);
    }

    fn set_highpass(&mut self, sr: f64, freq: f64, q: f64) {
        self.l.set_highpass(sr, freq, q);
        self.r.set_highpass(sr, freq, q);
    }

    fn set_peaking(&mut self, sr: f64, freq: f64, q: f64, gain_db: f64) {
        self.l.set_peaking(sr, freq, q, gain_db);
        self.r.set_peaking(sr, freq, q, gain_db);
    }

    fn set_lowshelf(&mut self, sr: f64, freq: f64, slope: f64, gain_db: f64) {
        self.l.set_lowshelf(sr, freq, slope, gain_db);
        self.r.set_lowshelf(sr, freq, slope, gain_db);
    }

    fn set_highshelf(&mut self, sr: f64, freq: f64, slope: f64, gain_db: f64) {
        self.l.set_highshelf(sr, freq, slope, gain_db);
        self.r.set_highshelf(sr, freq, slope, gain_db);
    }

    #[inline]
    fn process(&mut self, l: f64, r: f64) -> (f64, f64) {
        (self.l.process(l), self.r.process(r))
    }
}

struct DelayLine {
    buf: Vec<f64>,
    idx: usize,
}

impl DelayLine {
    fn new(max_samples: usize) -> Self {
        Self {
            buf: vec![0.0; max_samples.max(4)],
            idx: 0,
        }
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.idx = 0;
    }

    #[inline]
    fn push_read(&mut self, x: f64, delay_samples: usize) -> f64 {
        let len = self.buf.len();
        let d = delay_samples.min(len - 1);
        let r_idx = (self.idx + len - d) % len;
        let out = self.buf[r_idx];
        self.buf[self.idx] = sanitize_f64(x);
        self.idx = (self.idx + 1) % len;
        out
    }

    #[inline]
    fn read_at(&self, delay_samples: usize) -> f64 {
        let len = self.buf.len();
        let d = delay_samples.min(len - 1);
        let r_idx = (self.idx + len - d) % len;
        self.buf[r_idx]
    }
}

/// 4x Catmull-Rom oversampled inter-sample True-Peak lookahead limiter in `f64`.
struct TruePeakLimiter64 {
    delay_l: Vec<f64>,
    delay_r: Vec<f64>,
    write_idx: usize,
    hist_l: [f64; 4],
    hist_r: [f64; 4],
    gain: f64,
    was_bypassed: bool,
    attack_coeff: f64,
    release_coeff: f64,
    ceiling_lin: f64,
    meter_peak: f64,
    meter_min_gain: f64,
    last_true_peak_db: f64,
    last_reduction_db: f64,
}

impl TruePeakLimiter64 {
    fn new(sample_rate: f64, ceiling_db: f64) -> Self {
        let sr = sample_rate.max(8000.0);
        let lookahead = ((sr * 0.003).ceil() as usize).max(16);
        Self {
            delay_l: vec![0.0; lookahead],
            delay_r: vec![0.0; lookahead],
            write_idx: 0,
            hist_l: [0.0; 4],
            hist_r: [0.0; 4],
            gain: 1.0,
            was_bypassed: false,
            attack_coeff: 1.0 - (-1.0 / (lookahead as f64 * 0.45).max(1.0)).exp(),
            release_coeff: 1.0 - (-1.0 / (sr * TRUE_PEAK_RELEASE_SEC).max(1.0)).exp(),
            ceiling_lin: db_to_lin(ceiling_db),
            meter_peak: 0.0,
            meter_min_gain: 1.0,
            last_true_peak_db: -60.0,
            last_reduction_db: 0.0,
        }
    }

    fn reset(&mut self) {
        self.delay_l.fill(0.0);
        self.delay_r.fill(0.0);
        self.write_idx = 0;
        self.hist_l = [0.0; 4];
        self.hist_r = [0.0; 4];
        self.gain = 1.0;
        self.meter_peak = 0.0;
        self.meter_min_gain = 1.0;
    }

    #[inline]
    fn estimate_true_peak(h: &mut [f64; 4], x: f64) -> f64 {
        let p0 = h[0];
        let p1 = h[1];
        let p2 = h[2];
        let p3 = h[3];
        h[0] = p1;
        h[1] = p2;
        h[2] = p3;
        h[3] = x;

        let mut max_abs = p1.abs().max(p2.abs());
        for t in [0.25_f64, 0.5_f64, 0.75_f64] {
            let t2 = t * t;
            let t3 = t2 * t;
            let y = 0.5
                * (2.0 * p1
                    + (-p0 + p2) * t
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                    + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3);
            let ay = y.abs();
            if ay > max_abs {
                max_abs = ay;
            }
        }
        if max_abs.is_finite() {
            max_abs
        } else {
            0.0
        }
    }

    #[inline]
    fn process(&mut self, in_l: f64, in_r: f64, bypass: bool) -> (f64, f64) {
        let x_l = sanitize_f64(in_l);
        let x_r = sanitize_f64(in_r);

        if bypass && !self.was_bypassed {
            self.reset();
        }
        self.was_bypassed = bypass;

        if bypass {
            let pk = x_l.abs().max(x_r.abs());
            if pk > self.meter_peak {
                self.meter_peak = pk;
            }
            return (x_l, x_r);
        }

        if !self.gain.is_finite() || self.gain <= 0.0 {
            self.gain = 1.0;
        }

        let len = self.delay_l.len();
        let delayed_l = self.delay_l[self.write_idx];
        let delayed_r = self.delay_r[self.write_idx];
        self.delay_l[self.write_idx] = x_l;
        self.delay_r[self.write_idx] = x_r;
        self.write_idx = (self.write_idx + 1) % len;

        let tp_l = Self::estimate_true_peak(&mut self.hist_l, x_l);
        let tp_r = Self::estimate_true_peak(&mut self.hist_r, x_r);
        let link_peak = tp_l.max(tp_r).max(delayed_l.abs()).max(delayed_r.abs());

        let target_gain = if link_peak > self.ceiling_lin {
            self.ceiling_lin / link_peak.max(1e-6)
        } else {
            1.0
        };
        if target_gain < self.gain {
            self.gain += (target_gain - self.gain) * self.attack_coeff;
        } else {
            self.gain += (target_gain - self.gain) * self.release_coeff;
        }

        let mut y_l = delayed_l * self.gain;
        let mut y_r = delayed_r * self.gain;
        let out_abs = y_l.abs().max(y_r.abs());
        if out_abs > self.ceiling_lin {
            let scale = self.ceiling_lin / out_abs;
            y_l *= scale;
            y_r *= scale;
        }

        let final_pk = y_l.abs().max(y_r.abs());
        if final_pk > self.meter_peak {
            self.meter_peak = final_pk;
        }
        if self.gain < self.meter_min_gain {
            self.meter_min_gain = self.gain;
        }
        (y_l, y_r)
    }

    fn take_meter(&mut self) -> (f64, f64) {
        if self.meter_peak > 0.0 || self.meter_min_gain < 1.0 {
            self.last_true_peak_db = if self.meter_peak > 1e-5 {
                (20.0 * self.meter_peak.log10()).max(-60.0)
            } else {
                -60.0
            };
            self.last_reduction_db = if self.meter_min_gain < 0.9999 {
                (20.0 * self.meter_min_gain.log10()).max(-24.0)
            } else {
                0.0
            };
            self.meter_peak = 0.0;
            self.meter_min_gain = 1.0;
        }
        (self.last_true_peak_db, self.last_reduction_db)
    }
}

/// Pre-EQ stereo MIR analyzer using 2048-point Hann-windowed FFT every ~120ms.
struct PreEqMirAnalyzer {
    sample_rate: f64,
    hop_samples: usize,
    since_hop: usize,
    ring_l: Vec<f64>,
    ring_r: Vec<f64>,
    write_idx: usize,
    window: Vec<f64>,
    fft: Arc<dyn Fft<f64>>,
    buf_l: Vec<Complex<f64>>,
    buf_r: Vec<Complex<f64>>,
    mir_frames: u32,
    smooth: Option<MirFeatures>,
    prev_ratios: [f64; 7],
    has_prev: bool,
}

impl PreEqMirAnalyzer {
    fn new(sample_rate: f64) -> Self {
        let mut planner = FftPlanner::<f64>::new();
        let fft = planner.plan_fft_forward(MIR_FFT_SIZE);
        let window: Vec<f64> = (0..MIR_FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f64 / (MIR_FFT_SIZE - 1) as f64).cos()))
            .collect();
        let hop_samples = ((sample_rate * 0.12).round() as usize).max(256);
        Self {
            sample_rate,
            hop_samples,
            since_hop: 0,
            ring_l: vec![0.0; MIR_FFT_SIZE],
            ring_r: vec![0.0; MIR_FFT_SIZE],
            write_idx: 0,
            window,
            fft,
            buf_l: vec![Complex::new(0.0, 0.0); MIR_FFT_SIZE],
            buf_r: vec![Complex::new(0.0, 0.0); MIR_FFT_SIZE],
            mir_frames: 0,
            smooth: None,
            prev_ratios: [0.0; 7],
            has_prev: false,
        }
    }

    fn reset_track(&mut self) {
        self.ring_l.fill(0.0);
        self.ring_r.fill(0.0);
        self.write_idx = 0;
        self.since_hop = 0;
        self.mir_frames = 0;
        self.smooth = None;
        self.has_prev = false;
    }

    fn reset_for_seek(&mut self) {
        self.since_hop = 0;
        self.mir_frames = 0;
        self.smooth = None;
        self.has_prev = false;
    }

    #[inline]
    fn push(&mut self, l: f64, r: f64) -> Option<(u32, MirFeatures)> {
        self.ring_l[self.write_idx] = l;
        self.ring_r[self.write_idx] = r;
        self.write_idx = (self.write_idx + 1) % MIR_FFT_SIZE;
        self.since_hop += 1;
        if self.since_hop < self.hop_samples {
            return None;
        }
        self.since_hop = 0;
        self.analyze_hop()
    }

    fn analyze_hop(&mut self) -> Option<(u32, MirFeatures)> {
        let mut sum_sq_m = 0.0_f64;
        let mut sum_sq_s = 0.0_f64;
        let mut total_sq = 0.0_f64;
        let mut peak = 0.0_f64;

        let win_norm = 2.0 / MIR_FFT_SIZE as f64;
        for i in 0..MIR_FFT_SIZE {
            let idx = (self.write_idx + i) % MIR_FFT_SIZE;
            let l = self.ring_l[idx];
            let r = self.ring_r[idx];
            let m = 0.5 * (l + r);
            let s = 0.5 * (l - r);
            sum_sq_m += m * m;
            sum_sq_s += s * s;
            total_sq += 0.5 * (l * l + r * r);
            let a = l.abs().max(r.abs());
            if a > peak {
                peak = a;
            }
            let w = self.window[i];
            self.buf_l[i] = Complex::new(l * w, 0.0);
            self.buf_r[i] = Complex::new(r * w, 0.0);
        }

        let rms = (total_sq / MIR_FFT_SIZE as f64).sqrt();
        if rms < 0.008 {
            return None;
        }

        let crest_db = clamp_f64(20.0 * (peak / rms.max(1e-6)).log10(), 0.0, 24.0);
        let stereo_width = clamp_f64(sum_sq_s / (sum_sq_m + sum_sq_s).max(1e-7) * 2.2, 0.0, 1.0);

        self.fft.process(&mut self.buf_l);
        self.fft.process(&mut self.buf_r);

        let bin_hz = self.sample_rate / MIR_FFT_SIZE as f64;
        let bounds = [20.0, 60.0, 180.0, 450.0, 2000.0, 5000.0, 10000.0, 18000.0];
        let mut band_e = [0.0_f64; 7];
        let mut band_total = 0.0_f64;
        let mut vocal_mid = 0.0_f64;
        let mut vocal_side = 0.0_f64;
        let half = MIR_FFT_SIZE / 2;

        for b in 0..7 {
            let i0 = ((bounds[b] / bin_hz).floor() as usize).max(1);
            let i1 = ((bounds[b + 1] / bin_hz).ceil() as usize).min(half - 1);
            let mut e = 0.0_f64;
            for i in i0..=i1 {
                let mag_l = self.buf_l[i].norm() * win_norm;
                let mag_r = self.buf_r[i].norm() * win_norm;
                let p_l = mag_l * mag_l;
                let p_r = mag_r * mag_r;
                let avg = 0.5 * (p_l + p_r);
                e += avg;
                let hz = i as f64 * bin_hz;
                if (300.0..=3500.0).contains(&hz) {
                    vocal_mid += avg;
                    vocal_side += (p_l - p_r).abs();
                }
            }
            band_e[b] = e;
            band_total += e;
        }

        if band_total <= 1e-12 {
            return None;
        }

        let mut ratios = [0.0_f64; 7];
        for b in 0..7 {
            ratios[b] = band_e[b] / band_total;
        }

        let mut flux = 0.0_f64;
        if self.has_prev {
            for b in 0..7 {
                let d = ratios[b] - self.prev_ratios[b];
                if d > 0.0 {
                    flux += d;
                }
            }
            flux = clamp_f64(flux * 3.8, 0.0, 1.0);
        }
        self.prev_ratios = ratios;
        self.has_prev = true;

        let low_log = 10.0 * (ratios[0] + ratios[1] + ratios[2]).max(1e-6).log10();
        let high_log = 10.0 * (ratios[4] + ratios[5] + ratios[6]).max(1e-6).log10();
        let spectral_tilt = clamp_f64((high_log - low_log) / 3.2, -12.0, 6.0);
        let vocal_mid_ratio = clamp_f64(
            1.0 - vocal_side / (vocal_mid + vocal_side).max(1e-6),
            0.0,
            1.0,
        );

        self.mir_frames += 1;
        let alpha = if self.mir_frames <= 24 { 0.2 } else { 0.045 };
        let keep = 1.0 - alpha;

        let updated = match &mut self.smooth {
            None => {
                let init = MirFeatures {
                    sub: ratios[0],
                    bass: ratios[1],
                    low_mid: ratios[2],
                    vocal: ratios[3],
                    presence: ratios[4],
                    brilliance: ratios[5],
                    air: ratios[6],
                    spectral_tilt,
                    crest_factor: crest_db,
                    transient_flux: flux,
                    vocal_mid_ratio,
                    stereo_width,
                    sample_confidence: clamp_f64(self.mir_frames as f64 / 30.0, 0.25, 0.98),
                };
                self.smooth = Some(init.clone());
                init
            }
            Some(s) => {
                s.sub = s.sub * keep + ratios[0] * alpha;
                s.bass = s.bass * keep + ratios[1] * alpha;
                s.low_mid = s.low_mid * keep + ratios[2] * alpha;
                s.vocal = s.vocal * keep + ratios[3] * alpha;
                s.presence = s.presence * keep + ratios[4] * alpha;
                s.brilliance = s.brilliance * keep + ratios[5] * alpha;
                s.air = s.air * keep + ratios[6] * alpha;
                s.spectral_tilt = s.spectral_tilt * keep + spectral_tilt * alpha;
                s.crest_factor = s.crest_factor * keep + crest_db * alpha;
                s.transient_flux = s.transient_flux * keep + flux * alpha;
                s.vocal_mid_ratio = s.vocal_mid_ratio * keep + vocal_mid_ratio * alpha;
                s.stereo_width = s.stereo_width * keep + stereo_width * alpha;
                s.sample_confidence = clamp_f64(self.mir_frames as f64 / 30.0, 0.25, 0.98);
                s.clone()
            }
        };

        Some((self.mir_frames, updated))
    }
}

/// Post-DSP 64-band log-spaced FFT spectrum analyzer outputting `u8` (0..=255).
struct PostDspSpectrumAnalyzer {
    ring: Vec<f64>,
    write_idx: usize,
    window: Vec<f64>,
    fft: Arc<dyn Fft<f64>>,
    buf: Vec<Complex<f64>>,
    bin_low: [usize; SPECTRUM_BANDS],
    bin_high: [usize; SPECTRUM_BANDS],
    latest: [u8; SPECTRUM_BANDS],
    hop_samples: usize,
    since_hop: usize,
}

impl PostDspSpectrumAnalyzer {
    fn new(sample_rate: f64) -> Self {
        let mut planner = FftPlanner::<f64>::new();
        let fft = planner.plan_fft_forward(SPECTRUM_FFT_SIZE);
        let window: Vec<f64> = (0..SPECTRUM_FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f64 / (SPECTRUM_FFT_SIZE - 1) as f64).cos()))
            .collect();
        let bin_hz = sample_rate / SPECTRUM_FFT_SIZE as f64;
        let max_bin = SPECTRUM_FFT_SIZE / 2 - 1;
        let ratio = FREQ_MAX_HZ / FREQ_MIN_HZ;
        let mut bin_low = [0usize; SPECTRUM_BANDS];
        let mut bin_high = [0usize; SPECTRUM_BANDS];
        for i in 0..SPECTRUM_BANDS {
            let f0 = FREQ_MIN_HZ * ratio.powf(i as f64 / SPECTRUM_BANDS as f64);
            let f1 = FREQ_MIN_HZ * ratio.powf((i + 1) as f64 / SPECTRUM_BANDS as f64);
            let b0 = ((f0 / bin_hz).floor() as usize).clamp(1, max_bin);
            let b1 = ((f1 / bin_hz).ceil() as usize).clamp(b0, max_bin);
            bin_low[i] = b0;
            bin_high[i] = b1;
        }
        let hop_samples = ((sample_rate / 30.0).round() as usize).max(256);
        Self {
            ring: vec![0.0; SPECTRUM_FFT_SIZE],
            write_idx: 0,
            window,
            fft,
            buf: vec![Complex::new(0.0, 0.0); SPECTRUM_FFT_SIZE],
            bin_low,
            bin_high,
            latest: [0u8; SPECTRUM_BANDS],
            hop_samples,
            since_hop: 0,
        }
    }

    fn reset(&mut self) {
        self.ring.fill(0.0);
        self.write_idx = 0;
        self.since_hop = 0;
        self.latest = [0u8; SPECTRUM_BANDS];
    }

    #[inline]
    fn push(&mut self, mono: f64) {
        self.ring[self.write_idx] = sanitize_f64(mono);
        self.write_idx = (self.write_idx + 1) % SPECTRUM_FFT_SIZE;
        self.since_hop += 1;
        if self.since_hop < self.hop_samples {
            return;
        }
        self.since_hop = 0;

        for i in 0..SPECTRUM_FFT_SIZE {
            let idx = (self.write_idx + i) % SPECTRUM_FFT_SIZE;
            self.buf[i] = Complex::new(self.ring[idx] * self.window[i], 0.0);
        }
        self.fft.process(&mut self.buf);

        let scale = 2.0 / SPECTRUM_FFT_SIZE as f64;
        for b in 0..SPECTRUM_BANDS {
            let lo = self.bin_low[b];
            let hi = self.bin_high[b];
            let mut sum = 0.0_f64;
            let mut count = 0usize;
            for val in self.buf.iter().take(hi + 1).skip(lo) {
                sum += val.norm() * scale;
                count += 1;
            }
            let mag = if count > 0 { sum / count as f64 } else { 0.0 };
            let db = if mag > 1e-6 { 20.0 * mag.log10() } else { -100.0 };
            let norm = ((db + 84.0) / 74.0).clamp(0.0, 1.0);
            let target = (norm * 255.0).round() as u8;
            let prev = self.latest[b] as f64;
            let cur = target as f64;
            let smooth = if cur > prev {
                prev * 0.25 + cur * 0.75
            } else {
                prev * 0.62 + cur * 0.38
            };
            self.latest[b] = smooth.round().clamp(0.0, 255.0) as u8;
        }
    }

    fn snapshot(&self) -> Vec<u8> {
        self.latest.to_vec()
    }
}

struct CombFilter {
    delay: DelayLine,
    delay_samples: usize,
    feedback: f64,
    damp_state: f64,
    damp: f64,
}

impl CombFilter {
    fn new(sample_rate: f64, ms: f64, feedback: f64, damp: f64) -> Self {
        let len = ((sample_rate * ms / 1000.0).round() as usize).max(16);
        Self {
            delay: DelayLine::new(len + 4),
            delay_samples: len,
            feedback,
            damp_state: 0.0,
            damp,
        }
    }

    fn clear(&mut self) {
        self.delay.clear();
        self.damp_state = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let delayed = self.delay.read_at(self.delay_samples);
        self.damp_state = delayed * (1.0 - self.damp) + self.damp_state * self.damp;
        let _ = self.delay.push_read(input + self.damp_state * self.feedback, self.delay_samples);
        delayed
    }
}

struct BinauralRoom {
    sample_rate: f64,
    hpf: StereoBiquad,
    lpf: StereoBiquad,
    pre_delay_l: DelayLine,
    pre_delay_r: DelayLine,
    early_l: DelayLine,
    early_r: DelayLine,
    tap_samples: [(usize, f64, f64); 7],
    combs_l: [CombFilter; 4],
    combs_r: [CombFilter; 4],
}

impl BinauralRoom {
    fn new(sample_rate: f64) -> Self {
        let mut hpf = StereoBiquad::identity();
        hpf.set_highpass(sample_rate, 190.0, 0.707);
        let mut lpf = StereoBiquad::identity();
        lpf.set_lowpass(sample_rate, 9500.0, 0.707);

        let max_pre = ((sample_rate * 0.06).ceil() as usize).max(64);
        let max_early = ((sample_rate * 0.06).ceil() as usize).max(64);
        let ms_to_s = |ms: f64| ((sample_rate * ms / 1000.0).round() as usize).max(1);
        let tap_samples = [
            (ms_to_s(4.5), 0.28, 0.08),
            (ms_to_s(7.8), 0.07, 0.25),
            (ms_to_s(12.2), 0.21, -0.10),
            (ms_to_s(17.5), -0.09, 0.19),
            (ms_to_s(24.0), 0.16, 0.11),
            (ms_to_s(33.4), -0.11, 0.14),
            (ms_to_s(44.8), 0.11, -0.09),
        ];

        Self {
            sample_rate,
            hpf,
            lpf,
            pre_delay_l: DelayLine::new(max_pre),
            pre_delay_r: DelayLine::new(max_pre),
            early_l: DelayLine::new(max_early),
            early_r: DelayLine::new(max_early),
            tap_samples,
            combs_l: [
                CombFilter::new(sample_rate, 29.7, 0.56, 0.35),
                CombFilter::new(sample_rate, 37.1, 0.52, 0.38),
                CombFilter::new(sample_rate, 41.3, 0.48, 0.42),
                CombFilter::new(sample_rate, 47.9, 0.44, 0.45),
            ],
            combs_r: [
                CombFilter::new(sample_rate, 31.3, 0.56, 0.35),
                CombFilter::new(sample_rate, 38.9, 0.52, 0.38),
                CombFilter::new(sample_rate, 43.1, 0.48, 0.42),
                CombFilter::new(sample_rate, 50.3, 0.44, 0.45),
            ],
        }
    }

    fn clear(&mut self) {
        self.hpf.reset();
        self.lpf.reset();
        self.pre_delay_l.clear();
        self.pre_delay_r.clear();
        self.early_l.clear();
        self.early_r.clear();
        for c in &mut self.combs_l {
            c.clear();
        }
        for c in &mut self.combs_r {
            c.clear();
        }
    }

    #[inline]
    fn process(&mut self, l: f64, r: f64, pre_delay_ms: f64) -> (f64, f64) {
        let (bl, br) = self.hpf.process(l, r);
        let (bl, br) = self.lpf.process(bl, br);

        let pre_samples = ((self.sample_rate * pre_delay_ms.clamp(0.0, 50.0) / 1000.0).round() as usize)
            .max(1);
        let pl = self.pre_delay_l.push_read(bl, pre_samples);
        let pr = self.pre_delay_r.push_read(br, pre_samples);

        let _ = self.early_l.push_read(pl, 1);
        let _ = self.early_r.push_read(pr, 1);

        let mut wet_l = 0.0;
        let mut wet_r = 0.0;
        for &(d, gl, gr) in &self.tap_samples {
            wet_l += self.early_l.read_at(d) * gl;
            wet_r += self.early_r.read_at(d) * gr;
        }

        let mut tail_l = 0.0;
        let mut tail_r = 0.0;
        for i in 0..4 {
            tail_l += self.combs_l[i].process(pl);
            tail_r += self.combs_r[i].process(pr);
        }

        // Balanced RMS-normalized wet output
        ((wet_l * 0.65 + tail_l * 0.14), (wet_r * 0.65 + tail_r * 0.14))
    }
}

fn blend_auto_profile(prev: &AutoDspProfile, next: &AutoDspProfile, alpha: f64) -> AutoDspProfile {
    let lerp = |a: f64, b: f64| a + (b - a) * alpha;
    let mut eq_gains = next.eq_gains;
    for i in 0..10 {
        eq_gains[i] = lerp(prev.eq_gains[i], next.eq_gains[i]);
    }
    let mut out = next.clone();
    out.eq_gains = eq_gains;
    out.width = lerp(prev.width, next.width);
    out.side_air_db = lerp(prev.side_air_db, next.side_air_db);
    out.sub_punch = lerp(prev.sub_punch, next.sub_punch);
    out.air_silk = lerp(prev.air_silk, next.air_silk);
    out.ambience = lerp(prev.ambience, next.ambience);
    out.pre_delay_ms = lerp(prev.pre_delay_ms, next.pre_delay_ms);
    out.crossfeed = lerp(prev.crossfeed, next.crossfeed);
    out.eq_compensation_db = lerp(prev.eq_compensation_db, next.eq_compensation_db);
    out
}

/// Complete 10-stage Pure-Rust `f64` Audiophile DSP engine with Pre-EQ MIR & 64-band FFT.
pub struct RustAudioDsp {
    sample_rate: f64,
    config: EngineDspConfig,
    detected_form_factor: String,
    track_title: Option<String>,
    artist_name: Option<String>,
    loudness_db: Option<f64>,
    master_volume: f64,
    master_muted: bool,

    active_auto_profile: Option<AutoDspProfile>,
    last_mir_features: Option<MirFeatures>,
    last_auto_headroom_db: f64,

    // Smoothed parameters (zipper-free gliding)
    eq_params: [SmoothedParam; 10],
    sub_hpf_freq: SmoothedParam,
    iso_low_db: SmoothedParam,
    iso_high_db: SmoothedParam,
    side_air_db: SmoothedParam,
    width: SmoothedParam,
    sub_punch: SmoothedParam,
    air_silk: SmoothedParam,
    crossfeed: SmoothedParam,
    ambience: SmoothedParam,
    pre_delay_ms: SmoothedParam,
    input_trim_lin: SmoothedParam,
    loudness_lin: SmoothedParam,
    preamp_lin: SmoothedParam,
    bypass_gain: SmoothedParam,
    dsp_out_gain: SmoothedParam,
    master_lin: SmoothedParam,

    // DSP Filter banks & stages
    sub_protect_hpf: StereoBiquad,
    eq_filters: [StereoBiquad; 10],
    iso_low_shelf: StereoBiquad,
    iso_high_shelf: StereoBiquad,
    side_bass_hpf: Biquad64,
    side_air_shelf: Biquad64,
    sub_exc_lpf: StereoBiquad,
    sub_exc_hpf: StereoBiquad,
    sub_exc_band_lpf: StereoBiquad,
    air_exc_hpf: StereoBiquad,
    cf_lpf_l: Biquad64,
    cf_lpf_r: Biquad64,
    cf_delay_l: DelayLine,
    cf_delay_r: DelayLine,
    cf_delay_samples: usize,
    room: BinauralRoom,
    limiter: TruePeakLimiter64,

    // Analyzers
    mir: PreEqMirAnalyzer,
    spectrum: PostDspSpectrumAnalyzer,
    coeff_countdown: usize,
    sub_shaper_norm: f64,
}

impl RustAudioDsp {
    pub fn new(sample_rate: u32, detected_form_factor: &str) -> Self {
        let sr = (sample_rate as f64).max(8000.0);
        let config = EngineDspConfig::default();

        let mut sub_protect_hpf = StereoBiquad::identity();
        sub_protect_hpf.set_highpass(sr, 20.0, 0.707);

        let mut side_bass_hpf = Biquad64::identity();
        side_bass_hpf.set_highpass(sr, 130.0, 0.707);
        let mut side_air_shelf = Biquad64::identity();
        side_air_shelf.set_highshelf(sr, 3500.0, 0.707, config.side_air_db);

        let mut sub_exc_lpf = StereoBiquad::identity();
        sub_exc_lpf.set_lowpass(sr, 95.0, 0.707);
        let mut sub_exc_hpf = StereoBiquad::identity();
        sub_exc_hpf.set_highpass(sr, 55.0, 0.707);
        let mut sub_exc_band_lpf = StereoBiquad::identity();
        sub_exc_band_lpf.set_lowpass(sr, 230.0, 0.707);

        let mut air_exc_hpf = StereoBiquad::identity();
        air_exc_hpf.set_highpass(sr, 5500.0, 0.707);

        let mut cf_lpf_l = Biquad64::identity();
        cf_lpf_l.set_lowpass(sr, 700.0, 0.707);
        let mut cf_lpf_r = Biquad64::identity();
        cf_lpf_r.set_lowpass(sr, 700.0, 0.707);
        let cf_delay_samples = ((sr * 0.0003).round() as usize).max(1);

        let mut dsp = Self {
            sample_rate: sr,
            config: config.clone(),
            detected_form_factor: detected_form_factor.to_string(),
            track_title: None,
            artist_name: None,
            loudness_db: None,
            master_volume: 0.85,
            master_muted: false,
            active_auto_profile: None,
            last_mir_features: None,
            last_auto_headroom_db: 0.0,
            eq_params: [SmoothedParam::new(0.0, sr, 0.03); 10],
            sub_hpf_freq: SmoothedParam::new(20.0, sr, 0.03),
            iso_low_db: SmoothedParam::new(0.0, sr, 0.05),
            iso_high_db: SmoothedParam::new(0.0, sr, 0.05),
            side_air_db: SmoothedParam::new(config.side_air_db, sr, 0.03),
            width: SmoothedParam::new(config.width, sr, 0.03),
            sub_punch: SmoothedParam::new(config.sub_punch, sr, 0.03),
            air_silk: SmoothedParam::new(config.air_silk, sr, 0.03),
            crossfeed: SmoothedParam::new(config.crossfeed, sr, 0.03),
            ambience: SmoothedParam::new(config.ambience, sr, 0.03),
            pre_delay_ms: SmoothedParam::new(16.0, sr, 0.03),
            input_trim_lin: SmoothedParam::new(1.0, sr, 0.03),
            loudness_lin: SmoothedParam::new(1.0, sr, 0.65),
            preamp_lin: SmoothedParam::new(1.0, sr, 0.025),
            bypass_gain: SmoothedParam::new(0.0, sr, 0.025),
            dsp_out_gain: SmoothedParam::new(1.0, sr, 0.025),
            master_lin: SmoothedParam::new(0.85_f64.powf(1.85), sr, 0.015),
            sub_protect_hpf,
            eq_filters: [StereoBiquad::identity(); 10],
            iso_low_shelf: StereoBiquad::identity(),
            iso_high_shelf: StereoBiquad::identity(),
            side_bass_hpf,
            side_air_shelf,
            sub_exc_lpf,
            sub_exc_hpf,
            sub_exc_band_lpf,
            air_exc_hpf,
            cf_lpf_l,
            cf_lpf_r,
            cf_delay_l: DelayLine::new(cf_delay_samples + 4),
            cf_delay_r: DelayLine::new(cf_delay_samples + 4),
            cf_delay_samples,
            room: BinauralRoom::new(sr),
            limiter: TruePeakLimiter64::new(sr, TRUE_PEAK_CEILING_DB),
            mir: PreEqMirAnalyzer::new(sr),
            spectrum: PostDspSpectrumAnalyzer::new(sr),
            coeff_countdown: 0,
            sub_shaper_norm: 1.64_f64.tanh(),
        };
        dsp.apply_targets(true, 0.001);
        dsp.refresh_filter_coeffs();
        dsp
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        let sr = sample_rate.max(8000);
        if (self.sample_rate - sr as f64).abs() < 0.5 {
            return;
        }
        let cfg = self.config.clone();
        let ff = self.detected_form_factor.clone();
        let title = self.track_title.clone();
        let artist = self.artist_name.clone();
        let loud = self.loudness_db;
        let vol = self.master_volume;
        let muted = self.master_muted;
        let auto_p = self.active_auto_profile.clone();

        *self = Self::new(sr, &ff);
        self.config = cfg;
        self.track_title = title;
        self.artist_name = artist;
        self.loudness_db = loud;
        self.master_volume = vol;
        self.master_muted = muted;
        self.active_auto_profile = auto_p;
        self.apply_targets(true, 0.001);
        self.refresh_filter_coeffs();
    }

    pub fn set_detected_form_factor(&mut self, form_factor: &str) {
        if self.detected_form_factor == form_factor {
            return;
        }
        self.detected_form_factor = form_factor.to_string();
        if self.config.spatial_mode == "auto" && self.config.output_mode == "auto" {
            self.resolve_auto_profile(false, false);
        }
    }

    pub fn notify_track(&mut self, title: Option<String>, artist: Option<String>, loudness_db: Option<f64>) {
        self.track_title = title;
        self.artist_name = artist;
        self.loudness_db = loudness_db.filter(|v| v.is_finite());
        self.active_auto_profile = None;
        self.last_mir_features = None;
        self.mir.reset_track();
        self.spectrum.reset();
        self.limiter.reset();
        self.room.clear();
        self.apply_targets(false, 0.03);
    }

    pub fn notify_seamless_transition(
        &mut self,
        title: Option<String>,
        artist: Option<String>,
        loudness_db: Option<f64>,
    ) {
        self.track_title = title;
        self.artist_name = artist;
        self.loudness_db = loudness_db.filter(|v| v.is_finite());
        self.last_mir_features = None;
        self.mir.reset_track();
        // Keep limiter, room reverb tail, spectrum, and active profile intact so the handoff is pop-free.
        self.apply_targets(false, 0.85);
    }

    pub fn notify_loudness(&mut self, loudness_db: f64) {
        if !loudness_db.is_finite() {
            return;
        }
        self.loudness_db = Some(loudness_db);
        if self.config.spatial_mode == "auto" && self.last_mir_features.is_some() {
            self.resolve_auto_profile(false, false);
        } else {
            self.apply_targets(false, 0.65);
        }
    }

    pub fn notify_seek(&mut self) {
        self.mir.reset_for_seek();
        self.limiter.reset();
        self.room.clear();
        self.spectrum.reset();
    }

    pub fn set_config(&mut self, next: EngineDspConfig) {
        let mode_changed = next.spatial_mode != self.config.spatial_mode
            || next.auto_intensity != self.config.auto_intensity
            || next.output_mode != self.config.output_mode;
        self.config = next;
        if mode_changed && self.config.spatial_mode == "auto" {
            self.resolve_auto_profile(false, true);
        }
        self.apply_targets(false, 0.03);
    }

    pub fn set_master_volume(&mut self, volume: f64, muted: bool) {
        self.master_volume = clamp_f64(volume, 0.0, 1.0);
        self.master_muted = muted;
        let lin = if self.master_muted || self.master_volume <= 0.0 {
            0.0
        } else {
            self.master_volume.powf(1.85)
        };
        self.master_lin.set_target(lin, self.sample_rate, 0.015);
        self.apply_iso_targets(false);
    }

    pub fn active_auto_profile(&self) -> Option<&AutoDspProfile> {
        self.active_auto_profile.as_ref()
    }

    pub fn auto_headroom_db(&self) -> f64 {
        self.last_auto_headroom_db
    }

    pub fn take_meter(&mut self) -> (f64, f64) {
        self.limiter.take_meter()
    }

    pub fn spectrum_snapshot(&self) -> Vec<u8> {
        self.spectrum.snapshot()
    }

    fn compute_auto_headroom_db(&self) -> f64 {
        if self.config.spatial_mode == "auto" {
            return 0.0;
        }
        let is_direct = self.config.spatial_mode == "direct";
        let mut max_eq = 0.0_f64;
        let mut pos_eq_sum = 0.0_f64;
        for &g in &self.config.eq_gains {
            if g > 0.0 {
                if g > max_eq {
                    max_eq = g;
                }
                pos_eq_sum += g;
            }
        }
        let pos_eq_avg = pos_eq_sum / 10.0;
        let stage_penalty = if is_direct {
            0.0
        } else {
            (self.config.width - 1.0).max(0.0) * 1.5
                + self.config.side_air_db * 0.22
                + self.config.sub_punch * 2.4
                + self.config.air_silk * 1.2
                + self.config.ambience * 2.0
        };
        clamp_f64(
            -3.2 - max_eq * 0.52 - pos_eq_avg * 0.42 - stage_penalty,
            -16.0,
            -2.8,
        )
    }

    fn apply_iso_targets(&mut self, immediate: bool) {
        let tau = if immediate { 0.0005 } else { 0.05 };
        if !self.config.dynamic_loudness
            || self.config.bypassed
            || self.config.spatial_mode == "direct"
        {
            self.iso_low_db.set_target(0.0, self.sample_rate, tau);
            self.iso_high_db.set_target(0.0, self.sample_rate, tau);
            return;
        }
        let att = clamp_f64((0.85 - self.master_volume) / 0.70, 0.0, 1.0);
        let curve = att.powf(1.35);
        self.iso_low_db
            .set_target(4.2 * curve, self.sample_rate, tau);
        self.iso_high_db
            .set_target(2.1 * curve, self.sample_rate, tau);
    }

    fn resolve_auto_profile(&mut self, macro_glide: bool, allow_default_features: bool) {
        if self.config.spatial_mode != "auto" {
            return;
        }
        let features = match &self.last_mir_features {
            Some(f) => f.clone(),
            None if allow_default_features => MirFeatures {
                sub: 0.14,
                bass: 0.18,
                low_mid: 0.16,
                vocal: 0.24,
                presence: 0.14,
                brilliance: 0.09,
                air: 0.05,
                spectral_tilt: -4.5,
                crest_factor: 9.5,
                transient_flux: 0.32,
                vocal_mid_ratio: 0.62,
                stereo_width: 0.38,
                sample_confidence: 0.30,
            },
            None => return,
        };

        let req = AutoProfileRequest {
            features,
            loudness_db: self.loudness_db,
            output_mode: self.config.output_mode.clone(),
            intensity: self.config.auto_intensity.clone(),
            track_title: self.track_title.clone(),
            artist_name: self.artist_name.clone(),
        };
        let solved = compute_auto_dsp_profile(&req, &self.detected_form_factor);
        let next = if macro_glide {
            if let Some(ref prev) = self.active_auto_profile {
                blend_auto_profile(prev, &solved, 0.35)
            } else {
                solved
            }
        } else {
            solved
        };
        self.active_auto_profile = Some(next);
        self.apply_targets(false, if macro_glide { 1.6 } else { 0.95 });
    }

    fn apply_targets(&mut self, immediate: bool, morph_tau: f64) {
        let sr = self.sample_rate;
        let tau = if immediate { 0.0005 } else { morph_tau };
        let bypassed = self.config.bypassed;
        let is_auto = self.config.spatial_mode == "auto";
        let is_direct = self.config.spatial_mode == "direct";

        self.last_auto_headroom_db = self.compute_auto_headroom_db();
        self.input_trim_lin
            .set_target(db_to_lin(self.last_auto_headroom_db), sr, tau);

        let bypass_target = if bypassed {
            db_to_lin(if is_auto { 0.0 } else { -1.5 })
        } else {
            0.0
        };
        self.bypass_gain.set_target(bypass_target, sr, 0.025);
        self.dsp_out_gain
            .set_target(if bypassed { 0.0 } else { 1.0 }, sr, 0.025);

        let auto_p = if is_auto {
            self.active_auto_profile.as_ref()
        } else {
            None
        };

        let eq_gains = auto_p.map(|p| p.eq_gains).unwrap_or(self.config.eq_gains);
        for (i, &g) in eq_gains.iter().enumerate() {
            self.eq_params[i].set_target(clamp_f64(g, -12.0, 12.0), sr, tau);
        }

        let (width, side_air, sub_punch, air_silk, ambience, pre_delay, crossfeed, sub_hpf) =
            if is_direct {
                (1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 20.0)
            } else if let Some(p) = auto_p {
                (
                    p.width,
                    p.side_air_db,
                    p.sub_punch,
                    p.air_silk,
                    p.ambience,
                    p.pre_delay_ms,
                    p.crossfeed,
                    p.sub_hpf_hz,
                )
            } else {
                let hpf = if self.config.output_mode == "small_speakers" {
                    62.0
                } else {
                    20.0
                };
                (
                    self.config.width,
                    self.config.side_air_db,
                    self.config.sub_punch,
                    self.config.air_silk,
                    self.config.ambience,
                    16.0,
                    self.config.crossfeed,
                    hpf,
                )
            };

        self.width.set_target(clamp_f64(width, 0.8, 2.0), sr, tau);
        self.side_air_db
            .set_target(clamp_f64(side_air, 0.0, 5.0), sr, tau);
        self.sub_punch
            .set_target(clamp_f64(sub_punch, 0.0, 1.0), sr, tau);
        self.air_silk
            .set_target(clamp_f64(air_silk, 0.0, 0.6), sr, tau);
        self.ambience
            .set_target(clamp_f64(ambience, 0.0, 0.65), sr, tau);
        self.pre_delay_ms
            .set_target(clamp_f64(pre_delay, 0.0, 50.0), sr, tau);
        self.crossfeed
            .set_target(clamp_f64(crossfeed, 0.0, 0.6), sr, tau);
        self.sub_hpf_freq
            .set_target(clamp_f64(sub_hpf, 18.0, 120.0), sr, tau);

        let lufs_db = if self.config.normalize_loudness {
            if let Some(raw) = self.loudness_db {
                clamp_f64(-raw * 0.65, -6.0, 2.5)
            } else if let Some(p) = auto_p {
                clamp_f64(p.loudness_gain_db, -6.0, 2.5)
            } else {
                0.0
            }
        } else {
            0.0
        };
        let eq_comp_db = auto_p.map(|p| p.eq_compensation_db).unwrap_or(0.0);
        self.loudness_lin
            .set_target(db_to_lin(lufs_db + eq_comp_db), sr, tau.max(0.65));

        self.preamp_lin
            .set_target(db_to_lin(clamp_f64(self.config.preamp_db, -12.0, 0.0)), sr, 0.025);

        let master_target = if self.master_muted || self.master_volume <= 0.0 {
            0.0
        } else {
            self.master_volume.powf(1.85)
        };
        if immediate {
            self.master_lin.set_immediate(master_target);
        } else {
            self.master_lin.set_target(master_target, sr, 0.015);
        }
        self.apply_iso_targets(immediate);
    }

    fn refresh_filter_coeffs(&mut self) {
        let sr = self.sample_rate;
        self.sub_protect_hpf
            .set_highpass(sr, self.sub_hpf_freq.current, 0.707);
        for i in 0..10 {
            let g = self.eq_params[i].current;
            let f = EQ_FREQUENCIES[i];
            if i == 0 {
                self.eq_filters[i].set_lowshelf(sr, f, 0.85, g);
            } else if i == 9 {
                self.eq_filters[i].set_highshelf(sr, f, 0.85, g);
            } else {
                self.eq_filters[i].set_peaking(sr, f, 1.15, g);
            }
        }
        self.iso_low_shelf
            .set_lowshelf(sr, 75.0, 0.707, self.iso_low_db.current);
        self.iso_high_shelf
            .set_highshelf(sr, 10500.0, 0.707, self.iso_high_db.current);
        self.side_air_shelf
            .set_highshelf(sr, 3500.0, 0.707, self.side_air_db.current);
    }

    fn filters_settling(&self) -> bool {
        self.sub_hpf_freq.is_settling()
            || self.iso_low_db.is_settling()
            || self.iso_high_db.is_settling()
            || self.side_air_db.is_settling()
            || self.eq_params.iter().any(|p| p.is_settling())
    }

    /// Process interleaved stereo `f32` frames in-place through the full 10-stage `f64` pipeline.
    pub fn process_interleaved(&mut self, samples: &mut [f32]) {
        let frames = samples.len() / 2;
        let bypassed = self.config.bypassed;
        let is_auto = self.config.spatial_mode == "auto";

        for f in 0..frames {
            let raw_l = sanitize_f64(samples[f * 2] as f64);
            let raw_r = sanitize_f64(samples[f * 2 + 1] as f64);

            // 1. Pre-EQ raw stereo MIR tap (zero feedback loop)
            if is_auto && !bypassed {
                if let Some((frame_num, features)) = self.mir.push(raw_l, raw_r) {
                    self.last_mir_features = Some(features);
                    let initial = frame_num == 18;
                    let refine = frame_num == 46;
                    let macro_step = frame_num > 46 && (frame_num - 46) % 80 == 0;
                    if initial || refine {
                        self.resolve_auto_profile(false, false);
                    } else if macro_step {
                        self.resolve_auto_profile(true, false);
                    }
                }
            }

            // Advance smoothed parameters
            let input_trim = self.input_trim_lin.next();
            let width = self.width.next();
            let sub_punch = self.sub_punch.next();
            let air_silk = self.air_silk.next();
            let ambience = self.ambience.next();
            let pre_delay_ms = self.pre_delay_ms.next();
            let crossfeed = self.crossfeed.next();
            let loudness_lin = self.loudness_lin.next();
            let preamp_lin = self.preamp_lin.next();
            let bypass_g = self.bypass_gain.next();
            let dsp_out_g = self.dsp_out_gain.next();
            let master_lin = self.master_lin.next();
            self.sub_hpf_freq.next();
            self.iso_low_db.next();
            self.iso_high_db.next();
            self.side_air_db.next();
            for p in &mut self.eq_params {
                p.next();
            }

            // Periodically refresh biquad coefficients when morphing (every 32 frames)
            if self.coeff_countdown == 0 {
                if self.filters_settling() {
                    self.refresh_filter_coeffs();
                }
                self.coeff_countdown = 32;
            } else {
                self.coeff_countdown -= 1;
            }

            // 2. Input Trim + Sub-excursion Protection HPF
            let (mut l, mut r) = self
                .sub_protect_hpf
                .process(raw_l * input_trim, raw_r * input_trim);

            // 3. 10-band Parametric EQ
            for eq in &mut self.eq_filters {
                (l, r) = eq.process(l, r);
            }

            // 4. ISO 226 Dynamic Equal-Loudness Compensation
            (l, r) = self.iso_low_shelf.process(l, r);
            (l, r) = self.iso_high_shelf.process(l, r);

            // 5. Phase-coherent Mid/Side Soundstage Matrix (side > 130 Hz + 3.5 kHz air shelf)
            let mid = 0.5 * (l + r);
            let side_raw = 0.5 * (l - r);
            let side_hp = self.side_bass_hpf.process(side_raw);
            let side_shaped = self.side_air_shelf.process(side_hp) * width;
            let mut stage_l = mid + side_shaped;
            let mut stage_r = mid - side_shaped;

            // 6. Parallel Sub-Harmonic Exciter (asymmetric even+odd saturation)
            if sub_punch > 0.001 {
                let (sl, sr) = self.sub_exc_lpf.process(l, r);
                let sat = |x: f64| ((1.5 * x + 0.14 * x * x).tanh() / self.sub_shaper_norm) * 0.9;
                let (bl, br) = self.sub_exc_hpf.process(sat(sl), sat(sr));
                let (bl, br) = self.sub_exc_band_lpf.process(bl, br);
                let g = sub_punch * 0.34;
                stage_l += bl * g;
                stage_r += br * g;
            }

            // 7. Parallel High-Frequency Air & Silk Harmonic Exciter
            if air_silk > 0.001 {
                let (hl, hr) = self.air_exc_hpf.process(l, r);
                let g = air_silk * 0.18;
                stage_l += (1.25 * hl).tanh() * 0.78 * g;
                stage_r += (1.25 * hr).tanh() * 0.78 * g;
            }

            // 8. Energy-conserving Bauer Headphone Crossfeed (ITD 0.3ms + ILD 700 Hz)
            let direct_cf = 1.0 - crossfeed * 0.30;
            let cross_cf = crossfeed * 0.42;
            let cfl = self
                .cf_delay_l
                .push_read(self.cf_lpf_l.process(stage_l), self.cf_delay_samples);
            let cfr = self
                .cf_delay_r
                .push_read(self.cf_lpf_r.process(stage_r), self.cf_delay_samples);
            let cf_l = stage_l * direct_cf + cfr * cross_cf;
            let cf_r = stage_r * direct_cf + cfl * cross_cf;

            // 9. Pre-delayed band-limited Binaural Early Reflections + Room Tail
            let (wet_l, wet_r) = self.room.process(cf_l, cf_r, pre_delay_ms);
            let dry_g = 1.0 - ambience * 0.24;
            let wet_g = ambience * 0.50;
            let mix_l = (cf_l * dry_g + wet_l * wet_g) * loudness_lin;
            let mix_r = (cf_r * dry_g + wet_r * wet_g) * loudness_lin;

            // 10. 4x Oversampled True-Peak Limiter (-1.2 dBTP) -> Preamp -> Spectrum -> Master Vol
            let (lim_l, lim_r) = self.limiter.process(mix_l, mix_r, bypassed);
            let out_l = (lim_l * dsp_out_g + raw_l * bypass_g) * preamp_lin;
            let out_r = (lim_r * dsp_out_g + raw_r * bypass_g) * preamp_lin;

            self.spectrum.push(0.5 * (out_l + out_r));

            samples[f * 2] = sanitize_f64(out_l * master_lin) as f32;
            samples[f * 2 + 1] = sanitize_f64(out_r * master_lin) as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{db_to_lin, RustAudioDsp, TRUE_PEAK_CEILING_DB};
    use crate::models::EngineDspConfig;
    use std::f64::consts::PI;

    fn sine_stereo(freq: f64, sr: f64, frames: usize, amp: f32) -> Vec<f32> {
        let mut out = vec![0.0f32; frames * 2];
        for i in 0..frames {
            let v = (2.0 * PI * freq * i as f64 / sr).sin() as f32 * amp;
            out[i * 2] = v;
            out[i * 2 + 1] = v;
        }
        out
    }

    #[test]
    fn bypass_and_direct_modes_preserve_finite_signal() {
        let mut dsp = RustAudioDsp::new(48000, "speakers");
        let cfg = EngineDspConfig {
            bypassed: true,
            ..Default::default()
        };
        dsp.set_config(cfg);
        let mut buf = sine_stereo(440.0, 48000.0, 2048, 0.5);
        dsp.process_interleaved(&mut buf);
        assert!(buf.iter().all(|s| s.is_finite()));

        let direct_cfg = EngineDspConfig {
            spatial_mode: "direct".to_string(),
            bypassed: false,
            ..Default::default()
        };
        dsp.set_config(direct_cfg);
        let mut buf2 = sine_stereo(1000.0, 48000.0, 2048, 0.5);
        dsp.process_interleaved(&mut buf2);
        assert!(buf2.iter().all(|s| s.is_finite()));
        assert!(buf2.iter().any(|s| s.abs() > 0.05));
    }

    #[test]
    fn true_peak_limiter_caps_hot_burst_at_ceiling() {
        let mut dsp = RustAudioDsp::new(48000, "speakers");
        dsp.set_master_volume(1.0, false);
        let cfg = EngineDspConfig {
            spatial_mode: "direct".to_string(),
            preamp_db: 0.0,
            ..Default::default()
        };
        dsp.set_config(cfg);

        // Drive hot +6 dBFS sine burst through limiter
        let mut buf = sine_stereo(997.0, 48000.0, 4096, 2.0);
        dsp.process_interleaved(&mut buf);
        let ceiling_lin = db_to_lin(TRUE_PEAK_CEILING_DB) as f32 + 0.005;
        let max_sample = buf[512..]
            .iter()
            .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
        assert!(
            max_sample <= ceiling_lin,
            "expected <= {ceiling_lin}, got {max_sample}"
        );
        let (tp_db, red_db) = dsp.take_meter();
        assert!(tp_db <= TRUE_PEAK_CEILING_DB + 0.15);
        assert!(red_db < -1.0);
    }

    #[test]
    fn auto_dsp_pipeline_processes_48k_and_44k_cleanly() {
        for sr in [44100u32, 48000u32] {
            let mut dsp = RustAudioDsp::new(sr, "speakers");
            dsp.notify_track(Some("Test".to_string()), None, Some(4.0));
            // Feed ~2.5s of audio so MIR hits frame 18 and activates Auto profile
            let frames = sr as usize * 3;
            let mut buf = vec![0.0f32; frames * 2];
            for i in 0..frames {
                let t = i as f64 / sr as f64;
                let s = ((2.0 * PI * 55.0 * t).sin() * 0.45 + (2.0 * PI * 2400.0 * t).sin() * 0.18)
                    as f32;
                buf[i * 2] = s;
                buf[i * 2 + 1] = s * 0.92;
            }
            dsp.process_interleaved(&mut buf);
            assert!(buf.iter().all(|s| s.is_finite()));
            assert!(dsp.active_auto_profile().is_some());
            assert!(dsp.spectrum_snapshot().iter().any(|&v| v > 0));
        }
    }

    #[test]
    fn pre_eq_mir_distinguishes_sub_and_vocal_signals() {
        let mut dsp_sub = RustAudioDsp::new(48000, "speakers");
        dsp_sub.notify_track(None, None, None);
        let frames = 48000 * 3;
        let mut sub_buf = sine_stereo(52.0, 48000.0, frames, 0.55);
        dsp_sub.process_interleaved(&mut sub_buf);
        let p_sub = dsp_sub.active_auto_profile().expect("sub profile");

        let mut dsp_vox = RustAudioDsp::new(48000, "speakers");
        dsp_vox.notify_track(None, None, None);
        let mut vox_buf = sine_stereo(1200.0, 48000.0, frames, 0.45);
        dsp_vox.process_interleaved(&mut vox_buf);
        let p_vox = dsp_vox.active_auto_profile().expect("vocal profile");

        assert!(p_sub.signature.bass > p_vox.signature.bass + 0.3);
        assert!(p_vox.signature.vocal > p_sub.signature.vocal + 0.3);
    }
}
