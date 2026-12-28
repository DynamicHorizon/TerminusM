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
struct EnhBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl EnhBiquad {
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
        let f = clamp_f64(freq, 20.0, sr * 0.45);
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
        let f = clamp_f64(freq, 15.0, sr * 0.45);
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

    fn set_bandpass(&mut self, sr: f64, freq: f64, q: f64) {
        let f = clamp_f64(freq, 20.0, sr * 0.45);
        let w0 = 2.0 * PI * f / sr;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.2));
        self.set_normalized(alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos_w, 1.0 - alpha);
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
        let f = clamp_f64(freq, 20.0, sr * 0.45);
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
        let alpha = (w0.sin() * 0.5)
            * ((a + 1.0 / a) * (1.0 / slope.max(0.2) - 1.0) + 2.0)
                .max(0.01)
                .sqrt();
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

#[derive(Clone, Copy)]
struct StereoEnhBiquad {
    l: EnhBiquad,
    r: EnhBiquad,
}

impl StereoEnhBiquad {
    fn identity() -> Self {
        Self {
            l: EnhBiquad::identity(),
            r: EnhBiquad::identity(),
        }
    }

    fn reset(&mut self) {
        self.l.reset();
        self.r.reset();
    }

    fn set_peaking(&mut self, sr: f64, freq: f64, q: f64, gain_db: f64) {
        self.l.set_peaking(sr, freq, q, gain_db);
        self.r.set_peaking(sr, freq, q, gain_db);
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

/// Psychoacoustic missing-fundamental Virtual Bass synthesizer (2nd + 3rd harmonics, 75-220 Hz).
struct VirtualBassEngine {
    lpf_sub: EnhBiquad,
    hpf_harm: EnhBiquad,
    lpf_harm: EnhBiquad,
    env_sq: f64,
    att_coeff: f64,
    rel_coeff: f64,
}

impl VirtualBassEngine {
    fn new(sr: f64) -> Self {
        let mut lpf_sub = EnhBiquad::identity();
        lpf_sub.set_lowpass(sr, 95.0, 0.707);
        let mut hpf_harm = EnhBiquad::identity();
        hpf_harm.set_highpass(sr, 82.0, 0.707);
        let mut lpf_harm = EnhBiquad::identity();
        lpf_harm.set_lowpass(sr, 210.0, 0.707);
        Self {
            lpf_sub,
            hpf_harm,
            lpf_harm,
            env_sq: 0.0,
            att_coeff: 1.0 - (-1.0 / (sr * 0.012).max(1.0)).exp(),
            rel_coeff: 1.0 - (-1.0 / (sr * 0.095).max(1.0)).exp(),
        }
    }

    fn reset(&mut self) {
        self.lpf_sub.reset();
        self.hpf_harm.reset();
        self.lpf_harm.reset();
        self.env_sq = 0.0;
    }

    #[inline]
    fn process_mono(&mut self, mono: f64, blend: f64) -> f64 {
        let sub = self.lpf_sub.process(mono);
        let sq = sub * sub;
        let coeff = if sq > self.env_sq {
            self.att_coeff
        } else {
            self.rel_coeff
        };
        self.env_sq = sanitize_f64(self.env_sq + (sq - self.env_sq) * coeff);
        let env = self.env_sq.sqrt();
        if blend <= 1e-4 || env < 1e-4 {
            return 0.0;
        }
        // Smooth polynomial 2f + 3f missing-fundamental synthesis, DC-free after 82 Hz HPF.
        let h2 = (sub * sub) / (env + 0.04) - 0.5 * env;
        let h3 = (1.6 * sub).tanh() - 1.25 * sub;
        let shaped = 0.62 * h2 + 0.38 * h3;
        let harm = self.lpf_harm.process(self.hpf_harm.process(shaped));
        // Gentle cap keeps harmonics rounder and punchier without upper-bass buzz.
        let g = blend.clamp(0.0, 0.34);
        sanitize_f64(harm * g)
    }
}

/// Level-independent 3-band real-time mastering Dynamic EQ + subtle air-sheen shelf:
/// 235 Hz mud control, centered 2.6 kHz vocal clarity lift, 7.2 kHz sibilance/glare tamer.
struct DynamicEq3Band {
    sample_rate: f64,
    det_mud: EnhBiquad,
    det_vocal: EnhBiquad,
    det_sib: EnhBiquad,
    eq_mud: StereoEnhBiquad,
    eq_vocal: StereoEnhBiquad,
    eq_sib: StereoEnhBiquad,
    eq_air: StereoEnhBiquad,
    env_ref_sq: f64,
    env_side_sq: f64,
    env_mud_sq: f64,
    env_vocal_sq: f64,
    env_sib_sq: f64,
    ref_att: f64,
    ref_rel: f64,
    band_att: f64,
    band_rel: f64,
    sib_att: f64,
    sib_rel: f64,
    mud_db: f64,
    vocal_db: f64,
    sib_db: f64,
    air_db: f64,
    update_countdown: usize,
}

impl DynamicEq3Band {
    fn new(sr: f64) -> Self {
        let mut det_mud = EnhBiquad::identity();
        det_mud.set_bandpass(sr, 235.0, 1.2);
        let mut det_vocal = EnhBiquad::identity();
        det_vocal.set_bandpass(sr, 2600.0, 1.0);
        let mut det_sib = EnhBiquad::identity();
        det_sib.set_bandpass(sr, 7200.0, 1.5);

        Self {
            sample_rate: sr,
            det_mud,
            det_vocal,
            det_sib,
            eq_mud: StereoEnhBiquad::identity(),
            eq_vocal: StereoEnhBiquad::identity(),
            eq_sib: StereoEnhBiquad::identity(),
            eq_air: StereoEnhBiquad::identity(),
            env_ref_sq: 0.0,
            env_side_sq: 0.0,
            env_mud_sq: 0.0,
            env_vocal_sq: 0.0,
            env_sib_sq: 0.0,
            ref_att: 1.0 - (-1.0 / (sr * 0.025).max(1.0)).exp(),
            ref_rel: 1.0 - (-1.0 / (sr * 0.180).max(1.0)).exp(),
            band_att: 1.0 - (-1.0 / (sr * 0.010).max(1.0)).exp(),
            band_rel: 1.0 - (-1.0 / (sr * 0.110).max(1.0)).exp(),
            sib_att: 1.0 - (-1.0 / (sr * 0.006).max(1.0)).exp(),
            sib_rel: 1.0 - (-1.0 / (sr * 0.090).max(1.0)).exp(),
            mud_db: 0.0,
            vocal_db: 0.0,
            sib_db: 0.0,
            air_db: 0.0,
            update_countdown: 0,
        }
    }

    fn reset(&mut self) {
        self.det_mud.reset();
        self.det_vocal.reset();
        self.det_sib.reset();
        self.eq_mud.reset();
        self.eq_vocal.reset();
        self.eq_sib.reset();
        self.eq_air.reset();
        self.env_ref_sq = 0.0;
        self.env_side_sq = 0.0;
        self.env_mud_sq = 0.0;
        self.env_vocal_sq = 0.0;
        self.env_sib_sq = 0.0;
        self.mud_db = 0.0;
        self.vocal_db = 0.0;
        self.sib_db = 0.0;
        self.air_db = 0.0;
        self.update_countdown = 0;
    }

    #[inline]
    fn track_env(state: &mut f64, sq: f64, att: f64, rel: f64) {
        let c = if sq > *state { att } else { rel };
        *state = sanitize_f64(*state + (sq - *state) * c);
    }

    #[inline]
    fn process(
        &mut self,
        l: f64,
        r: f64,
        mud_amt: f64,
        vocal_amt: f64,
        sib_amt: f64,
        air_amt: f64,
    ) -> (f64, f64) {
        let mono = 0.5 * (l + r);
        let side = 0.5 * (l - r);
        Self::track_env(&mut self.env_ref_sq, mono * mono, self.ref_att, self.ref_rel);
        Self::track_env(&mut self.env_side_sq, side * side, self.ref_att, self.ref_rel);
        let d_mud = self.det_mud.process(mono);
        let d_voc = self.det_vocal.process(mono);
        let d_sib = self.det_sib.process(mono);
        Self::track_env(&mut self.env_mud_sq, d_mud * d_mud, self.band_att, self.band_rel);
        Self::track_env(&mut self.env_vocal_sq, d_voc * d_voc, self.band_att, self.band_rel);
        Self::track_env(&mut self.env_sib_sq, d_sib * d_sib, self.sib_att, self.sib_rel);

        if self.update_countdown == 0 {
            self.update_countdown = 16;
            let ref_rms = self.env_ref_sq.sqrt();
            if ref_rms > 1e-4 {
                let rel_db = |sq: f64| 20.0 * (sq.sqrt() / ref_rms.max(1e-6)).max(1e-4).log10();
                let mud_rel = rel_db(self.env_mud_sq);
                let voc_rel = rel_db(self.env_vocal_sq);
                let sib_rel = rel_db(self.env_sib_sq);
                let center_ratio = self.env_ref_sq / (self.env_ref_sq + self.env_side_sq + 1e-12);

                let mud_tgt = if mud_rel > -4.8 {
                    -clamp_f64((mud_rel + 4.8) * 0.50, 0.0, 3.0) * mud_amt
                } else {
                    0.0
                };
                // Gate vocal lift on centered mid dominance & realistic presence energy
                // so instrumental/wide sections never show phantom +1.0 dB vocal boosts.
                let voc_tgt = if center_ratio >= 0.62 && voc_rel > -15.5 && voc_rel < -6.2 {
                    let center_gate = clamp_f64((center_ratio - 0.55) / 0.30, 0.0, 1.0);
                    let depth = clamp_f64((-6.2 - voc_rel) / 6.0, 0.0, 1.0);
                    1.65 * depth * center_gate * vocal_amt
                } else {
                    0.0
                };
                let sib_tgt = if sib_rel > -10.2 {
                    -clamp_f64((sib_rel + 10.2) * 0.46, 0.0, 3.4) * sib_amt
                } else {
                    0.0
                };
                let air_tgt = if self.sib_db > -0.3 && air_amt > 0.01 {
                    clamp_f64(1.1 * air_amt, 0.0, 1.1)
                } else {
                    0.0
                };

                self.mud_db += (mud_tgt - self.mud_db) * 0.22;
                self.vocal_db += (voc_tgt - self.vocal_db) * 0.14;
                self.sib_db += (sib_tgt - self.sib_db) * 0.34;
                self.air_db += (air_tgt - self.air_db) * 0.12;
            } else {
                self.mud_db *= 0.90;
                self.vocal_db *= 0.90;
                self.sib_db *= 0.90;
                self.air_db *= 0.90;
            }
            self.eq_mud.set_peaking(self.sample_rate, 235.0, 1.2, self.mud_db);
            self.eq_vocal.set_peaking(self.sample_rate, 2600.0, 1.0, self.vocal_db);
            self.eq_sib.set_peaking(self.sample_rate, 7200.0, 1.5, self.sib_db);
            self.eq_air.set_highshelf(self.sample_rate, 10_500.0, 0.707, self.air_db);
        } else {
            self.update_countdown -= 1;
        }

        let (mut yl, mut yr) = self.eq_mud.process(l, r);
        (yl, yr) = self.eq_vocal.process(yl, yr);
        (yl, yr) = self.eq_sib.process(yl, yr);
        self.eq_air.process(yl, yr)
    }
}

/// Stage 2 Built-in Audio Enhancements 2.1: Smooth Virtual Bass + 3-Band Mastering Dynamic EQ.
pub struct AudioEnhancementsEngine {
    virtual_bass: VirtualBassEngine,
    dyn_eq: DynamicEq3Band,
    active_label: String,
    vb_current: f64,
    vb_target: f64,
    mud_amt_current: f64,
    mud_amt_target: f64,
    voc_amt_current: f64,
    voc_amt_target: f64,
    sib_amt_current: f64,
    sib_amt_target: f64,
    air_amt_current: f64,
    air_amt_target: f64,
    smooth_coeff: f64,
    is_off: bool,
}

impl AudioEnhancementsEngine {
    pub fn new(sample_rate: u32) -> Self {
        let sr = (sample_rate as f64).max(8000.0);
        Self {
            virtual_bass: VirtualBassEngine::new(sr),
            dyn_eq: DynamicEq3Band::new(sr),
            active_label: "off".to_string(),
            vb_current: 0.0,
            vb_target: 0.0,
            mud_amt_current: 0.0,
            mud_amt_target: 0.0,
            voc_amt_current: 0.0,
            voc_amt_target: 0.0,
            sib_amt_current: 0.0,
            sib_amt_target: 0.0,
            air_amt_current: 0.0,
            air_amt_target: 0.0,
            smooth_coeff: 1.0 - (-1.0 / (sr * 0.045).max(1.0)).exp(),
            is_off: true,
        }
    }

    pub fn reset(&mut self) {
        self.virtual_bass.reset();
        self.dyn_eq.reset();
    }

    pub fn configure(
        &mut self,
        mode: &str,
        strength: f64,
        output_resolved: &str,
        sub_hint: f64,
        vocal_hint: f64,
    ) {
        let s = clamp_f64(strength, 0.0, 1.0);
        let hw_vb_scale = match output_resolved {
            "small_speakers" => 1.35,
            "headphones" => 0.70,
            _ => 1.0,
        };
        let norm = mode.trim().to_ascii_lowercase();
        if norm == "off" || s <= 0.001 {
            self.active_label = "off".to_string();
            self.vb_target = 0.0;
            self.mud_amt_target = 0.0;
            self.voc_amt_target = 0.0;
            self.sib_amt_target = 0.0;
            self.air_amt_target = 0.0;
            self.is_off = true;
            return;
        }
        self.is_off = false;
        let (label, vb_base, mud_b, voc_b, sib_b, air_b) = match norm.as_str() {
            "bass_rich" => ("bass_rich", 0.26, 0.92, 0.45, 0.65, 0.35),
            "vocal_clarity" => ("vocal_clarity", 0.05, 1.05, 1.0, 1.0, 0.50),
            "studio_master" => ("studio_master", 0.15, 0.88, 0.72, 0.88, 1.0),
            _ => {
                let sub = clamp_f64(sub_hint, 0.0, 1.0);
                let voc = clamp_f64(vocal_hint, 0.0, 1.0);
                let vb = 0.12 + (0.55 - sub).max(0.0) * 0.18;
                let mud = 0.80 + (1.0 - voc) * 0.18;
                let vocal = 0.58 + (1.0 - voc) * 0.36;
                let sib = 0.86;
                ("auto", vb, mud, vocal, sib, 0.75)
            }
        };
        self.active_label = label.to_string();
        self.vb_target = clamp_f64(vb_base * hw_vb_scale * s, 0.0, 0.34);
        self.mud_amt_target = clamp_f64(mud_b * s, 0.0, 1.15);
        self.voc_amt_target = clamp_f64(voc_b * s, 0.0, 1.1);
        self.sib_amt_target = clamp_f64(sib_b * s, 0.0, 1.1);
        self.air_amt_target = clamp_f64(air_b * s, 0.0, 1.0);
    }

    #[inline]
    pub fn process(&mut self, l: f64, r: f64) -> (f64, f64) {
        let c = self.smooth_coeff;
        self.vb_current += (self.vb_target - self.vb_current) * c;
        self.mud_amt_current += (self.mud_amt_target - self.mud_amt_current) * c;
        self.voc_amt_current += (self.voc_amt_target - self.voc_amt_current) * c;
        self.sib_amt_current += (self.sib_amt_target - self.sib_amt_current) * c;
        self.air_amt_current += (self.air_amt_target - self.air_amt_current) * c;

        if self.is_off
            && self.vb_current < 1e-5
            && self.mud_amt_current < 1e-4
            && self.voc_amt_current < 1e-4
            && self.sib_amt_current < 1e-4
            && self.air_amt_current < 1e-4
            && self.dyn_eq.mud_db.abs() < 0.01
            && self.dyn_eq.vocal_db.abs() < 0.01
            && self.dyn_eq.sib_db.abs() < 0.01
            && self.dyn_eq.air_db.abs() < 0.01
        {
            return (l, r);
        }

        let (mut yl, mut yr) = self.dyn_eq.process(
            l,
            r,
            self.mud_amt_current,
            self.voc_amt_current,
            self.sib_amt_current,
            self.air_amt_current,
        );
        if self.vb_current > 1e-4 {
            let harm = self.virtual_bass.process_mono(0.5 * (l + r), self.vb_current);
            yl += harm;
            yr += harm;
        }
        (sanitize_f64(yl), sanitize_f64(yr))
    }

    pub fn telemetry(&self) -> (String, f64, f64, f64) {
        let round2 = |v: f64| (v * 100.0).round() / 100.0;
        (
            self.active_label.clone(),
            round2(self.dyn_eq.mud_db),
            round2(self.dyn_eq.vocal_db),
            round2(self.dyn_eq.sib_db),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::AudioEnhancementsEngine;
    use std::f64::consts::PI;

    #[test]
    fn virtual_bass_synthesizes_upper_harmonics_from_50hz_sine() {
        let sr = 48_000.0;
        let mut eng = AudioEnhancementsEngine::new(sr as u32);
        eng.configure("bass_rich", 1.0, "small_speakers", 0.5, 0.4);

        // Run 24,000 samples (0.5s) total; measure exact 0.20s window (10 cycles of 50 Hz, 20 cycles of 100 Hz).
        let frames = 24_000usize;
        let eval_start = 14_400usize;
        let mut dry_re = 0.0_f64;
        let mut dry_im = 0.0_f64;
        let mut wet_re = 0.0_f64;
        let mut wet_im = 0.0_f64;
        let mut sum_dc = 0.0_f64;
        let mut count_eval = 0usize;

        for i in 0..frames {
            let t = i as f64 / sr;
            let x = (2.0 * PI * 50.0 * t).sin() * 0.45;
            let (yl, yr) = eng.process(x, x);
            assert!(yl.is_finite() && yr.is_finite());
            if i >= eval_start {
                let ang = 2.0 * PI * 100.0 * t;
                let (s, c) = ang.sin_cos();
                dry_re += x * c;
                dry_im -= x * s;
                wet_re += yl * c;
                wet_im -= yl * s;
                sum_dc += yl;
                count_eval += 1;
            }
        }

        let dry_100 = (dry_re * dry_re + dry_im * dry_im).sqrt();
        let wet_100 = (wet_re * wet_re + wet_im * wet_im).sqrt();
        let avg_dc = (sum_dc / count_eval as f64).abs();
        assert!(
            wet_100 > dry_100 + 25.0,
            "expected synthesized 100Hz harmonic, dry={dry_100} wet={wet_100}"
        );
        assert!(avg_dc < 0.01, "expected DC-free output, avg_dc={avg_dc}");
    }

    #[test]
    fn dynamic_eq_tames_sibilance_burst_and_stays_clean_in_off_mode() {
        let sr = 48_000.0;
        let mut eng = AudioEnhancementsEngine::new(sr as u32);
        eng.configure("off", 1.0, "headphones", 0.5, 0.5);
        for i in 0..2000 {
            let x = (2.0 * PI * 440.0 * i as f64 / sr).sin() * 0.4;
            let (yl, yr) = eng.process(x, x);
            assert!((yl - x).abs() < 1e-12 && (yr - x).abs() < 1e-12);
        }

        let mut active = AudioEnhancementsEngine::new(sr as u32);
        active.configure("vocal_clarity", 1.0, "headphones", 0.4, 0.5);
        for i in 0..16_000 {
            let x = (2.0 * PI * 7400.0 * i as f64 / sr).sin() * 0.5;
            let (yl, yr) = active.process(x, x);
            assert!(yl.is_finite() && yr.is_finite());
        }
        let (label, _mud, _voc, sib_db) = active.telemetry();
        assert_eq!(label, "vocal_clarity");
        assert!(sib_db < -0.5, "expected sibilance cut < -0.5 dB, got {sib_db}");

        // Wide anti-phase upper-mid signal must NOT trigger a phantom vocal boost.
        let mut wide = AudioEnhancementsEngine::new(sr as u32);
        wide.configure("auto", 1.0, "speakers", 0.3, 0.2);
        for i in 0..16_000 {
            let s = (2.0 * PI * 1200.0 * i as f64 / sr).sin() * 0.4;
            let (yl, yr) = wide.process(s, -s);
            assert!(yl.is_finite() && yr.is_finite());
        }
        let (_lbl, _m, wide_voc_db, _s) = wide.telemetry();
        assert!(
            wide_voc_db.abs() < 0.05,
            "expected no vocal boost on wide anti-phase non-vocal signal, got {wide_voc_db}"
        );
    }
}
