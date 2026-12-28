use std::f64::consts::PI;

#[inline]
fn sanitize_f64(x: f64) -> f64 {
    if x.is_finite() && x.abs() >= 1e-20 {
        x
    } else {
        0.0
    }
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
struct SpBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl SpBiquad {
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

    fn set_normalized(&mut self, b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) {
        let inv = if a0.abs() > 1e-12 { 1.0 / a0 } else { 1.0 };
        self.b0 = b0 * inv;
        self.b1 = b1 * inv;
        self.b2 = b2 * inv;
        self.a1 = a1 * inv;
        self.a2 = a2 * inv;
    }

    fn set_lowpass(&mut self, sr: f64, freq: f64, q: f64) {
        let f = clamp_f64(freq, 40.0, sr * 0.45);
        let w0 = 2.0 * PI * f / sr;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        self.set_normalized(
            (1.0 - cos_w) * 0.5,
            1.0 - cos_w,
            (1.0 - cos_w) * 0.5,
            1.0 + alpha,
            -2.0 * cos_w,
            1.0 - alpha,
        );
    }

    fn set_highpass(&mut self, sr: f64, freq: f64, q: f64) {
        let f = clamp_f64(freq, 20.0, sr * 0.45);
        let w0 = 2.0 * PI * f / sr;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        self.set_normalized(
            (1.0 + cos_w) * 0.5,
            -(1.0 + cos_w),
            (1.0 + cos_w) * 0.5,
            1.0 + alpha,
            -2.0 * cos_w,
            1.0 - alpha,
        );
    }

    fn set_peaking(&mut self, sr: f64, freq: f64, q: f64, gain_db: f64) {
        if gain_db.abs() < 0.01 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let f = clamp_f64(freq, 40.0, sr * 0.45);
        let a = 10.0_f64.powf(clamp_f64(gain_db, -12.0, 12.0) / 40.0);
        let w0 = 2.0 * PI * f / sr;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.2));
        self.set_normalized(
            1.0 + alpha * a,
            -2.0 * cos_w,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cos_w,
            1.0 - alpha / a,
        );
    }

    fn set_highshelf(&mut self, sr: f64, freq: f64, slope: f64, gain_db: f64) {
        if gain_db.abs() < 0.01 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let f = clamp_f64(freq, 100.0, sr * 0.45);
        let a = 10.0_f64.powf(clamp_f64(gain_db, -12.0, 12.0) / 40.0);
        let w0 = 2.0 * PI * f / sr;
        let cos_w = w0.cos();
        let alpha = (w0.sin() * 0.5) * ((a + 1.0 / a) * (1.0 / slope.max(0.2) - 1.0) + 2.0).max(0.01).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        self.set_normalized(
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

struct FracDelayLine {
    buf: Vec<f64>,
    idx: usize,
}

impl FracDelayLine {
    fn new(max_samples: usize) -> Self {
        Self {
            buf: vec![0.0; max_samples.max(8)],
            idx: 0,
        }
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.idx = 0;
    }

    #[inline]
    fn push(&mut self, x: f64) {
        self.buf[self.idx] = sanitize_f64(x);
        self.idx = (self.idx + 1) % self.buf.len();
    }

    #[inline]
    fn read_frac(&self, delay_samples: f64) -> f64 {
        let len = self.buf.len();
        let d = clamp_f64(delay_samples, 1.0, (len - 2) as f64);
        let d0 = d.floor() as usize;
        let frac = d - d0 as f64;
        let i0 = (self.idx + len - d0) % len;
        let i1 = (i0 + len - 1) % len;
        self.buf[i0] * (1.0 - frac) + self.buf[i1] * frac
    }
}

struct HallComb {
    buf: Vec<f64>,
    idx: usize,
    damp: f64,
    feedback: f64,
    lp: f64,
}

impl HallComb {
    fn new(sr: f64, ms: f64, feedback: f64, damp: f64) -> Self {
        let len = ((sr * ms / 1000.0).round() as usize).max(32);
        Self {
            buf: vec![0.0; len],
            idx: 0,
            damp,
            feedback,
            lp: 0.0,
        }
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.idx = 0;
        self.lp = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let out = self.buf[self.idx];
        self.lp = sanitize_f64(out * (1.0 - self.damp) + self.lp * self.damp);
        self.buf[self.idx] = sanitize_f64(x + self.lp * self.feedback);
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RoomPreset {
    Nearfield,
    Cinema,
    Hall,
}

/// Woodworth-Schlosberg ITD + Spherical-Head Shadow + Diffuse-Field Pinna HRTF Engine
/// for headphones, with automatic speaker-safe Mid/Side stage expansion on speakers.
pub struct SpatialSoundEngine {
    sample_rate: f64,
    active_label: String,
    preset: RoomPreset,
    use_hrtf: bool,
    is_small_speaker: bool,
    wet_current: f64,
    wet_target: f64,
    smooth_coeff: f64,

    // Headphone HRTF fractional delays & head-shadow filters
    itd_l: FracDelayLine,
    itd_r: FracDelayLine,
    front_itd_samples: f64,
    surr_itd_samples: f64,
    shadow_cross_l: SpBiquad,
    shadow_cross_r: SpBiquad,
    baffle_ipsi_l: SpBiquad,
    baffle_ipsi_r: SpBiquad,
    concha_l: SpBiquad,
    concha_r: SpBiquad,
    surr_hpf_l: SpBiquad,
    surr_hpf_r: SpBiquad,
    surr_notch_l: SpBiquad,
    surr_notch_r: SpBiquad,

    // Binaural 6-tap Early Reflections + Hall diffuse tail
    refl_lpf_l: SpBiquad,
    refl_lpf_r: SpBiquad,
    refl_buf_l: FracDelayLine,
    refl_buf_r: FracDelayLine,
    tap_samples: [(f64, f64, f64); 6],
    hall_combs_l: [HallComb; 2],
    hall_combs_r: [HallComb; 2],

    // Speaker-safe Mid/Side stage + complementary decorrelation (never applies HRTF cross-bleed on speakers)
    spk_side_hpf: SpBiquad,
    spk_side_air: SpBiquad,
    spk_decor_hpf: SpBiquad,
    spk_decor_lpf: SpBiquad,
    spk_decor_buf: FracDelayLine,
    decor_tap_a: f64,
    decor_tap_b: f64,
}

impl SpatialSoundEngine {
    pub fn new(sample_rate: u32) -> Self {
        let sr = (sample_rate as f64).max(8000.0);
        let max_itd = ((sr * 0.0025).ceil() as usize).max(32);
        let max_refl = ((sr * 0.045).ceil() as usize).max(128);

        let mut surr_hpf_l = SpBiquad::identity();
        surr_hpf_l.set_highpass(sr, 180.0, 0.707);
        let mut surr_hpf_r = SpBiquad::identity();
        surr_hpf_r.set_highpass(sr, 180.0, 0.707);

        let mut surr_notch_l = SpBiquad::identity();
        surr_notch_l.set_peaking(sr, 7800.0, 2.2, -2.0);
        let mut surr_notch_r = SpBiquad::identity();
        surr_notch_r.set_peaking(sr, 7800.0, 2.2, -2.0);

        let mut concha_l = SpBiquad::identity();
        concha_l.set_peaking(sr, 3400.0, 1.4, 1.6);
        let mut concha_r = SpBiquad::identity();
        concha_r.set_peaking(sr, 3400.0, 1.4, 1.6);

        let mut refl_lpf_l = SpBiquad::identity();
        refl_lpf_l.set_lowpass(sr, 6500.0, 0.707);
        let mut refl_lpf_r = SpBiquad::identity();
        refl_lpf_r.set_lowpass(sr, 6500.0, 0.707);

        let mut spk_side_hpf = SpBiquad::identity();
        spk_side_hpf.set_highpass(sr, 150.0, 0.707);
        let mut spk_side_air = SpBiquad::identity();
        spk_side_air.set_highshelf(sr, 4000.0, 0.707, 1.2);
        let mut spk_decor_hpf = SpBiquad::identity();
        spk_decor_hpf.set_highpass(sr, 260.0, 0.707);
        let mut spk_decor_lpf = SpBiquad::identity();
        spk_decor_lpf.set_lowpass(sr, 6500.0, 0.707);
        let max_decor = ((sr * 0.020).ceil() as usize).max(64);

        let ms = |v: f64| sr * v / 1000.0;
        let mut eng = Self {
            sample_rate: sr,
            active_label: "off".to_string(),
            preset: RoomPreset::Nearfield,
            use_hrtf: true,
            is_small_speaker: false,
            wet_current: 0.0,
            wet_target: 0.0,
            smooth_coeff: 1.0 - (-1.0 / (sr * 0.045).max(1.0)).exp(),
            itd_l: FracDelayLine::new(max_itd),
            itd_r: FracDelayLine::new(max_itd),
            front_itd_samples: 0.25 * sr / 1000.0,
            surr_itd_samples: 0.65 * sr / 1000.0,
            shadow_cross_l: SpBiquad::identity(),
            shadow_cross_r: SpBiquad::identity(),
            baffle_ipsi_l: SpBiquad::identity(),
            baffle_ipsi_r: SpBiquad::identity(),
            concha_l,
            concha_r,
            surr_hpf_l,
            surr_hpf_r,
            surr_notch_l,
            surr_notch_r,
            refl_lpf_l,
            refl_lpf_r,
            refl_buf_l: FracDelayLine::new(max_refl),
            refl_buf_r: FracDelayLine::new(max_refl),
            tap_samples: [
                (ms(6.5), 0.22, 0.06),
                (ms(10.2), 0.05, 0.20),
                (ms(14.8), 0.16, -0.07),
                (ms(19.1), -0.06, 0.15),
                (ms(23.0), 0.12, 0.08),
                (ms(26.5), -0.08, 0.11),
            ],
            hall_combs_l: [
                HallComb::new(sr, 33.7, 0.54, 0.42),
                HallComb::new(sr, 45.1, 0.49, 0.46),
            ],
            hall_combs_r: [
                HallComb::new(sr, 35.9, 0.54, 0.42),
                HallComb::new(sr, 47.3, 0.49, 0.46),
            ],
            spk_side_hpf,
            spk_side_air,
            spk_decor_hpf,
            spk_decor_lpf,
            spk_decor_buf: FracDelayLine::new(max_decor),
            decor_tap_a: ms(8.5),
            decor_tap_b: ms(13.7),
        };
        eng.update_hrtf_filters(30.0);
        eng
    }

    pub fn reset(&mut self) {
        self.itd_l.clear();
        self.itd_r.clear();
        self.shadow_cross_l.reset();
        self.shadow_cross_r.reset();
        self.baffle_ipsi_l.reset();
        self.baffle_ipsi_r.reset();
        self.concha_l.reset();
        self.concha_r.reset();
        self.surr_hpf_l.reset();
        self.surr_hpf_r.reset();
        self.surr_notch_l.reset();
        self.surr_notch_r.reset();
        self.refl_lpf_l.reset();
        self.refl_lpf_r.reset();
        self.refl_buf_l.clear();
        self.refl_buf_r.clear();
        for c in &mut self.hall_combs_l {
            c.clear();
        }
        for c in &mut self.hall_combs_r {
            c.clear();
        }
        self.spk_side_hpf.reset();
        self.spk_side_air.reset();
        self.spk_decor_hpf.reset();
        self.spk_decor_lpf.reset();
        self.spk_decor_buf.clear();
    }

    fn update_hrtf_filters(&mut self, front_deg: f64) {
        let theta = front_deg.to_radians().abs();
        // Woodworth-Schlosberg formula: head radius a = 8.75 cm, speed of sound c = 343 m/s.
        let itd_sec = (0.0875 / 343.0) * (theta + theta.sin());
        self.front_itd_samples = (itd_sec * self.sample_rate).max(1.0);
        let surr_theta = 105.0_f64.to_radians();
        let surr_sec = (0.0875 / 343.0) * (PI - surr_theta + surr_theta.sin());
        self.surr_itd_samples = (surr_sec * self.sample_rate).max(2.0);

        let shadow_cut_db = -5.5 * theta.sin().clamp(0.35, 1.0);
        self.shadow_cross_l
            .set_highshelf(self.sample_rate, 1550.0, 0.707, shadow_cut_db);
        self.shadow_cross_r
            .set_highshelf(self.sample_rate, 1550.0, 0.707, shadow_cut_db);
        self.baffle_ipsi_l
            .set_highshelf(self.sample_rate, 1800.0, 0.707, 1.2);
        self.baffle_ipsi_r
            .set_highshelf(self.sample_rate, 1800.0, 0.707, 1.2);
    }

    pub fn configure(&mut self, mode: &str, depth: f64, output_resolved: &str) {
        let d = clamp_f64(depth, 0.0, 1.0);
        let norm = mode.trim().to_ascii_lowercase();
        if norm == "off" || d <= 0.001 {
            self.active_label = "off".to_string();
            self.wet_target = 0.0;
            return;
        }

        let is_hp = output_resolved == "headphones";
        self.use_hrtf = is_hp;
        self.is_small_speaker = output_resolved == "small_speakers";

        let (preset, front_deg, hp_label, spk_label) = match norm.as_str() {
            "cinema_wide" => (RoomPreset::Cinema, 45.0, "hrtf_cinema", "speaker_cinema"),
            "concert_hall" => (RoomPreset::Hall, 38.0, "hrtf_hall", "speaker_hall"),
            "studio_nearfield" => (RoomPreset::Nearfield, 30.0, "hrtf_nearfield", "speaker_nearfield"),
            _ => (
                RoomPreset::Nearfield,
                30.0,
                "hrtf_nearfield",
                "speaker_stage",
            ),
        };

        if preset != self.preset {
            self.preset = preset;
            self.update_hrtf_filters(front_deg);
        }
        self.active_label = if is_hp { hp_label } else { spk_label }.to_string();
        self.wet_target = d;
    }

    pub fn active_label(&self) -> &str {
        &self.active_label
    }

    #[inline]
    pub fn process(&mut self, l: f64, r: f64) -> (f64, f64) {
        self.wet_current += (self.wet_target - self.wet_current) * self.smooth_coeff;
        let wet = self.wet_current;
        if wet < 1e-5 {
            return (l, r);
        }

        let (sp_l, sp_r) = if self.use_hrtf {
            // Headphone HRTF binaural virtualization: front pair + HPF (>180Hz) surround pair + early reflections.
            self.itd_l.push(l);
            self.itd_r.push(r);

            let ipsi_l = self.concha_l.process(self.baffle_ipsi_l.process(l));
            let ipsi_r = self.concha_r.process(self.baffle_ipsi_r.process(r));
            let cross_from_l = self
                .shadow_cross_l
                .process(self.itd_l.read_frac(self.front_itd_samples));
            let cross_from_r = self
                .shadow_cross_r
                .process(self.itd_r.read_frac(self.front_itd_samples));

            let (front_cross_g, surr_g, refl_g, hall_g) = match self.preset {
                RoomPreset::Nearfield => (0.28, 0.08, 0.16, 0.0),
                RoomPreset::Cinema => (0.34, 0.18, 0.24, 0.06),
                RoomPreset::Hall => (0.30, 0.16, 0.28, 0.18),
            };

            let side_l = self.surr_notch_l.process(self.surr_hpf_l.process(l - r));
            let side_r = self.surr_notch_r.process(self.surr_hpf_r.process(r - l));
            let surr_del_l = self.itd_l.read_frac(self.surr_itd_samples);
            let surr_del_r = self.itd_r.read_frac(self.surr_itd_samples);

            let direct_g = 1.0 - front_cross_g * 0.36;
            let bin_l = ipsi_l * direct_g + cross_from_r * front_cross_g + (side_l * 0.55 - surr_del_r * 0.12) * surr_g;
            let bin_r = ipsi_r * direct_g + cross_from_l * front_cross_g + (side_r * 0.55 - surr_del_l * 0.12) * surr_g;

            let rl_in = self.refl_lpf_l.process(bin_l);
            let rr_in = self.refl_lpf_r.process(bin_r);
            self.refl_buf_l.push(rl_in);
            self.refl_buf_r.push(rr_in);
            let mut refl_l = 0.0;
            let mut refl_r = 0.0;
            for &(d_s, gl, gr) in &self.tap_samples {
                let s_l = self.refl_buf_l.read_frac(d_s);
                let s_r = self.refl_buf_r.read_frac(d_s + 7.0);
                refl_l += s_l * gl + s_r * gr * 0.35;
                refl_r += s_r * gr + s_l * gl * 0.35;
            }
            let (mut tail_l, mut tail_r) = (0.0, 0.0);
            if hall_g > 0.001 {
                for c in &mut self.hall_combs_l {
                    tail_l += c.process(rl_in);
                }
                for c in &mut self.hall_combs_r {
                    tail_r += c.process(rr_in);
                }
            }
            (
                bin_l + refl_l * refl_g + tail_l * (hall_g * 0.25),
                bin_r + refl_r * refl_g + tail_r * (hall_g * 0.25),
            )
        } else {
            // Speaker-safe phase-coherent Mid/Side stage + complementary decorrelation
            // (keeps <150 Hz bass locked mono and decor_l + decor_r == 0 identically).
            let mid = 0.5 * (l + r);
            let side = self.spk_side_air.process(self.spk_side_hpf.process(0.5 * (l - r)));
            let (stage_boost, refl_g, decor_g) = match (self.preset, self.is_small_speaker) {
                (_, true) => (1.18, 0.05, 0.05),
                (RoomPreset::Nearfield, false) => (1.24, 0.08, 0.075),
                (RoomPreset::Cinema, false) => (1.40, 0.14, 0.11),
                (RoomPreset::Hall, false) => (1.32, 0.20, 0.095),
            };
            let decor_in = self.spk_decor_lpf.process(self.spk_decor_hpf.process(mid));
            self.spk_decor_buf.push(decor_in);
            let decor = (self.spk_decor_buf.read_frac(self.decor_tap_a)
                - self.spk_decor_buf.read_frac(self.decor_tap_b))
                * decor_g;
            let st_l = mid + side * stage_boost + decor;
            let st_r = mid - side * stage_boost - decor;
            // Send only band-limited upper mids/highs (>260 Hz) to asymmetric speaker reflections
            // so <150 Hz sub-bass stays 100% phase-locked mono with zero low-end cancellation.
            let refl_send_l = decor_in + side * stage_boost + decor;
            let refl_send_r = decor_in - side * stage_boost - decor;
            self.refl_buf_l.push(refl_send_l);
            self.refl_buf_r.push(refl_send_r);
            let rl = self.refl_buf_l.read_frac(self.tap_samples[1].0) * refl_g;
            let rr = self.refl_buf_r.read_frac(self.tap_samples[2].0) * refl_g;
            (st_l + rl, st_r + rr)
        };

        let makeup = if self.use_hrtf {
            1.0 - wet * 0.023
        } else {
            1.0
        };
        let out_l = (l * (1.0 - wet) + sp_l * wet) * makeup;
        let out_r = (r * (1.0 - wet) + sp_r * wet) * makeup;
        (sanitize_f64(out_l), sanitize_f64(out_r))
    }
}

#[cfg(test)]
mod tests {
    use super::SpatialSoundEngine;
    use std::f64::consts::PI;

    #[test]
    fn hrtf_binaural_creates_itd_ild_on_headphones_and_protects_speakers() {
        let sr = 48_000.0;
        let mut off_eng = SpatialSoundEngine::new(sr as u32);
        off_eng.configure("off", 1.0, "headphones");
        for i in 0..512 {
            let x = (2.0 * PI * 440.0 * i as f64 / sr).sin() * 0.4;
            let (yl, yr) = off_eng.process(x, x);
            assert!((yl - x).abs() < 1e-12 && (yr - x).abs() < 1e-12);
        }

        let mut hp = SpatialSoundEngine::new(sr as u32);
        hp.configure("studio_nearfield", 1.0, "headphones");
        assert_eq!(hp.active_label(), "hrtf_nearfield");

        let mut max_r_bleed = 0.0_f64;
        for i in 0..4096 {
            let l = if (2000..2120).contains(&i) { 0.7 } else { 0.0 };
            let (yl, yr) = hp.process(l, 0.0);
            assert!(yl.is_finite() && yr.is_finite());
            if (2005..=2500).contains(&i) && yr.abs() > max_r_bleed {
                max_r_bleed = yr.abs();
            }
        }
        assert!(
            max_r_bleed > 0.05 && max_r_bleed < 0.85,
            "expected natural contralateral HRTF cue, got {max_r_bleed}"
        );

        let mut spk = SpatialSoundEngine::new(sr as u32);
        spk.configure("cinema_wide", 0.8, "speakers");
        assert_eq!(spk.active_label(), "speaker_cinema");

        // Mono upper-mid input should gain natural stereo decorrelation on desktop speakers
        // while staying finite and well-balanced.
        let mut max_side_mid = 0.0_f64;
        for i in 0..4096 {
            let x = (2.0 * PI * 1200.0 * i as f64 / sr).sin() * 0.4;
            let (yl, yr) = spk.process(x, x);
            assert!(yl.is_finite() && yr.is_finite());
            if i > 1500 {
                max_side_mid = max_side_mid.max((yl - yr).abs());
            }
        }
        assert!(max_side_mid > 0.015, "expected stereo decorrelation on mono mid, got {max_side_mid}");

        // Pure 60 Hz sub-bass stays phase-locked mono (virtually zero L-R energy).
        let mut spk_sub = SpatialSoundEngine::new(sr as u32);
        spk_sub.configure("cinema_wide", 0.8, "speakers");
        let mut max_side_sub = 0.0_f64;
        for i in 0..4096 {
            let x = (2.0 * PI * 60.0 * i as f64 / sr).sin() * 0.4;
            let (yl, yr) = spk_sub.process(x, x);
            assert!(yl.is_finite() && yr.is_finite());
            if i > 1500 {
                max_side_sub = max_side_sub.max((yl - yr).abs());
            }
        }
        assert!(
            max_side_sub < max_side_mid * 0.35,
            "expected sub-bass locked mono relative to mids: sub={max_side_sub} mid={max_side_mid}"
        );
    }
}
