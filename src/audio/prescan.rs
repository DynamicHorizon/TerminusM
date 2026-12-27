use crate::audio::decoder::{AudioTrackDecoder, DecodeStep, HybridMediaSource};
use crate::audio::dsp::PreEqMirAnalyzer;
use crate::models::TrackAcousticFingerprint;
use chrono::Utc;
use std::f64::consts::PI;
use std::fs::File;
use std::path::Path;

pub const PRESCAN_SCHEMA_VERSION: u32 = 2;
const ABSOLUTE_GATE_LUFS: f64 = -70.0;
const RELATIVE_GATE_OFFSET_LU: f64 = -10.0;
const MAX_PRESCAN_SEC: f64 = 10.5;
const SLICE_LEN_SEC: f64 = 2.5;
const SLICE_FRACTIONS: [f64; 4] = [0.15, 0.38, 0.62, 0.82];

#[derive(Clone, Copy)]
struct KWeightBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl KWeightBiquad {
    fn high_shelf_stage1(sample_rate: f64) -> Self {
        // ITU-R BS.1770-4 Stage 1 acoustic head-model pre-filter (bilinear transform).
        let f0 = 1681.974450955533_f64;
        let db_gain = 3.999843853973347_f64;
        let q = 0.7071752369554196_f64;
        let k = (PI * f0 / sample_rate).tan();
        let vh = 10.0_f64.powf(db_gain / 20.0);
        let vb = vh.powf(0.4996667741545416);
        let a0 = 1.0 + k / q + k * k;
        Self {
            b0: (vh + vb * k / q + k * k) / a0,
            b1: 2.0 * (k * k - vh) / a0,
            b2: (vh - vb * k / q + k * k) / a0,
            a1: 2.0 * (k * k - 1.0) / a0,
            a2: (1.0 - k / q + k * k) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn rlb_highpass_stage2(sample_rate: f64) -> Self {
        // ITU-R BS.1770-4 Stage 2 RLB high-pass filter (bilinear transform).
        let f0 = 38.13547087602444_f64;
        let q = 0.5003270373238773_f64;
        let k = (PI * f0 / sample_rate).tan();
        let a0 = 1.0 + k / q + k * k;
        Self {
            b0: 1.0,
            b1: -2.0,
            b2: 1.0,
            a1: 2.0 * (k * k - 1.0) / a0,
            a2: (1.0 - k / q + k * k) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        let z1 = self.b1 * x - self.a1 * y + self.z2;
        let z2 = self.b2 * x - self.a2 * y;
        self.z1 = if z1.is_finite() { z1 } else { 0.0 };
        self.z2 = if z2.is_finite() { z2 } else { 0.0 };
        if y.is_finite() {
            y
        } else {
            0.0
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// Pure-Rust ITU-R BS.1770-4 K-weighted stereo loudness and range meter.
pub struct Bs1770Meter {
    s1_l: KWeightBiquad,
    s2_l: KWeightBiquad,
    s1_r: KWeightBiquad,
    s2_r: KWeightBiquad,
    hop_frames: usize,
    cur_sq_l: f64,
    cur_sq_r: f64,
    cur_count: usize,
    sub_blocks: [(f64, f64, usize); 4],
    sub_filled: usize,
    sub_idx: usize,
    block_powers: Vec<f64>,
    max_abs_peak: f64,
}

impl Bs1770Meter {
    pub fn new(sample_rate: u32) -> Self {
        let sr = (sample_rate as f64).max(8000.0);
        let hop_frames = ((sr * 0.1).round() as usize).max(160);
        Self {
            s1_l: KWeightBiquad::high_shelf_stage1(sr),
            s2_l: KWeightBiquad::rlb_highpass_stage2(sr),
            s1_r: KWeightBiquad::high_shelf_stage1(sr),
            s2_r: KWeightBiquad::rlb_highpass_stage2(sr),
            hop_frames,
            cur_sq_l: 0.0,
            cur_sq_r: 0.0,
            cur_count: 0,
            sub_blocks: [(0.0, 0.0, 0); 4],
            sub_filled: 0,
            sub_idx: 0,
            block_powers: Vec::with_capacity(128),
            max_abs_peak: 0.0,
        }
    }

    pub fn reset_filter_state(&mut self) {
        self.s1_l.reset();
        self.s2_l.reset();
        self.s1_r.reset();
        self.s2_r.reset();
        self.cur_sq_l = 0.0;
        self.cur_sq_r = 0.0;
        self.cur_count = 0;
        self.sub_blocks = [(0.0, 0.0, 0); 4];
        self.sub_filled = 0;
        self.sub_idx = 0;
    }

    pub fn push_interleaved(&mut self, samples: &[f32]) {
        for frame in samples.as_chunks::<2>().0 {
            let l = if frame[0].is_finite() { frame[0] as f64 } else { 0.0 };
            let r = if frame[1].is_finite() { frame[1] as f64 } else { 0.0 };
            let p = l.abs().max(r.abs());
            if p > self.max_abs_peak {
                self.max_abs_peak = p;
            }
            let wl = self.s2_l.process(self.s1_l.process(l));
            let wr = self.s2_r.process(self.s1_r.process(r));
            self.cur_sq_l += wl * wl;
            self.cur_sq_r += wr * wr;
            self.cur_count += 1;

            if self.cur_count >= self.hop_frames {
                self.sub_blocks[self.sub_idx] = (self.cur_sq_l, self.cur_sq_r, self.cur_count);
                self.sub_idx = (self.sub_idx + 1) % 4;
                if self.sub_filled < 4 {
                    self.sub_filled += 1;
                }
                self.cur_sq_l = 0.0;
                self.cur_sq_r = 0.0;
                self.cur_count = 0;

                if self.sub_filled == 4 {
                    let mut sum_l = 0.0;
                    let mut sum_r = 0.0;
                    let mut total_n = 0usize;
                    for &(sl, sr, n) in &self.sub_blocks {
                        sum_l += sl;
                        sum_r += sr;
                        total_n += n;
                    }
                    if total_n > 0 {
                        let z = sum_l / total_n as f64 + sum_r / total_n as f64;
                        if z.is_finite() && z > 1e-12 {
                            self.block_powers.push(z);
                        }
                    }
                }
            }
        }
    }

    pub fn finalize(&self) -> (f64, f64, f64) {
        let true_peak_db = if self.max_abs_peak > 1e-6 {
            (20.0 * self.max_abs_peak.log10()).clamp(-60.0, 6.0)
        } else {
            -60.0
        };

        let abs_powers: Vec<f64> = self
            .block_powers
            .iter()
            .copied()
            .filter(|&z| -0.691 + 10.0 * z.log10() > ABSOLUTE_GATE_LUFS)
            .collect();

        if abs_powers.is_empty() {
            return (-24.0, 6.0, true_peak_db);
        }

        let mean_abs = abs_powers.iter().sum::<f64>() / abs_powers.len() as f64;
        let gamma_r = -0.691 + 10.0 * mean_abs.max(1e-12).log10() + RELATIVE_GATE_OFFSET_LU;

        let mut rel_powers: Vec<f64> = abs_powers
            .into_iter()
            .filter(|&z| -0.691 + 10.0 * z.log10() >= gamma_r)
            .collect();

        if rel_powers.is_empty() {
            return (-24.0, 6.0, true_peak_db);
        }

        let mean_rel = rel_powers.iter().sum::<f64>() / rel_powers.len() as f64;
        let integrated_lufs = (-0.691 + 10.0 * mean_rel.max(1e-12).log10()).clamp(-40.0, -2.0);

        rel_powers.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let idx10 = ((rel_powers.len() - 1) as f64 * 0.10).round() as usize;
        let idx95 = ((rel_powers.len() - 1) as f64 * 0.95).round() as usize;
        let l10 = -0.691 + 10.0 * rel_powers[idx10].max(1e-12).log10();
        let l95 = -0.691 + 10.0 * rel_powers[idx95].max(1e-12).log10();
        let lra_lu = (l95 - l10).clamp(1.0, 24.0);

        (integrated_lufs, lra_lu, true_peak_db)
    }
}

/// Decodes up to 4 representative slices of a local audio file to compute an instant
/// acoustic fingerprint (MIR features + ITU-R BS.1770-4 integrated LUFS & LRA).
pub fn prescan_local_file(video_id: &str, path: &Path) -> Result<TrackAcousticFingerprint, String> {
    let file = File::open(path).map_err(|e| format!("prescan open failed: {e}"))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_string);
    let hybrid = HybridMediaSource::local(file).map_err(|e| format!("prescan source: {e}"))?;
    let mut dec = AudioTrackDecoder::open(Box::new(hybrid), ext.as_deref())?;
    let sr = dec.sample_rate().max(8000);
    let dur = dec.duration_sec();

    let mut mir = PreEqMirAnalyzer::new(sr as f64);
    let mut meter = Bs1770Meter::new(sr);
    let mut pcm = Vec::<f32>::with_capacity(8192);
    let max_total_frames = (sr as f64 * MAX_PRESCAN_SEC).round() as usize;
    let slice_frames = (sr as f64 * SLICE_LEN_SEC).round() as usize;
    let mut total_decoded = 0usize;

    let mut did_sliced = false;
    if dur >= 30.0 {
        for &frac in &SLICE_FRACTIONS {
            if total_decoded >= max_total_frames {
                break;
            }
            let target = (dur * frac).clamp(0.0, (dur - SLICE_LEN_SEC).max(0.0));
            if dec.seek(target).is_err() {
                if !did_sliced {
                    break;
                }
                continue;
            }
            did_sliced = true;
            meter.reset_filter_state();
            let mut slice_read = 0usize;
            while slice_read < slice_frames && total_decoded < max_total_frames {
                match dec.decode_next_stereo(&mut pcm) {
                    Ok(DecodeStep::Samples(n)) if n > 0 => {
                        let avail = n.min(slice_frames - slice_read).min(max_total_frames - total_decoded);
                        let view = &pcm[..avail * 2];
                        mir.analyze_slice_pcm(view);
                        meter.push_interleaved(view);
                        slice_read += avail;
                        total_decoded += avail;
                    }
                    Ok(DecodeStep::Samples(_)) => {}
                    Ok(DecodeStep::Eof) | Err(_) => break,
                }
            }
        }
    }

    if !did_sliced {
        let _ = dec.seek(0.0);
        while total_decoded < max_total_frames {
            match dec.decode_next_stereo(&mut pcm) {
                Ok(DecodeStep::Samples(n)) if n > 0 => {
                    let avail = n.min(max_total_frames - total_decoded);
                    let view = &pcm[..avail * 2];
                    mir.analyze_slice_pcm(view);
                    meter.push_interleaved(view);
                    total_decoded += avail;
                }
                Ok(DecodeStep::Samples(_)) => {}
                Ok(DecodeStep::Eof) | Err(_) => break,
            }
        }
    }

    let mut features = mir
        .current_features()
        .ok_or_else(|| "insufficient audio energy for prescan".to_string())?;
    features.sample_confidence = 0.92;
    let (integrated_lufs, lra_lu, true_peak_db) = meter.finalize();

    Ok(TrackAcousticFingerprint {
        video_id: video_id.to_string(),
        version: PRESCAN_SCHEMA_VERSION,
        features,
        integrated_lufs,
        lra_lu,
        true_peak_db,
        analyzed_at: Utc::now().to_rfc3339(),
    })
}

#[cfg(test)]
mod tests {
    use super::{prescan_local_file, Bs1770Meter, PRESCAN_SCHEMA_VERSION};
    use std::f64::consts::PI;

    fn sine_stereo(freq: f64, sr: u32, seconds: f64, peak_db: f64) -> Vec<f32> {
        let frames = (sr as f64 * seconds) as usize;
        let amp = 10.0_f64.powf(peak_db / 20.0);
        let mut out = vec![0.0f32; frames * 2];
        for i in 0..frames {
            let v = (2.0 * PI * freq * i as f64 / sr as f64).sin() * amp;
            out[i * 2] = v as f32;
            out[i * 2 + 1] = v as f32;
        }
        out
    }

    fn write_wav_pcm16(path: &std::path::Path, sr: u32, interleaved: &[f32]) {
        let num_channels: u16 = 2;
        let bits_per_sample: u16 = 16;
        let data_bytes = (interleaved.len() * 2) as u32;
        let byte_rate = sr * num_channels as u32 * (bits_per_sample / 8) as u32;
        let block_align = num_channels * (bits_per_sample / 8);

        let mut buf = Vec::with_capacity(44 + data_bytes as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        buf.extend_from_slice(b"WAVE");
        buf.extend_from_slice(b"fmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
        buf.extend_from_slice(&num_channels.to_le_bytes());
        buf.extend_from_slice(&sr.to_le_bytes());
        buf.extend_from_slice(&byte_rate.to_le_bytes());
        buf.extend_from_slice(&block_align.to_le_bytes());
        buf.extend_from_slice(&bits_per_sample.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());
        for &s in interleaved {
            let q = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            buf.extend_from_slice(&q.to_le_bytes());
        }
        std::fs::write(path, buf).unwrap();
    }

    #[test]
    fn bs1770_measures_calibrated_sine_loudness_accurately() {
        let sr = 48_000;
        let mut m14 = Bs1770Meter::new(sr);
        m14.push_interleaved(&sine_stereo(1000.0, sr, 2.0, -14.0));
        let (lufs14, _lra14, peak14) = m14.finalize();

        let mut m6 = Bs1770Meter::new(sr);
        m6.push_interleaved(&sine_stereo(1000.0, sr, 2.0, -6.0));
        let (lufs6, _lra6, peak6) = m6.finalize();

        assert!((lufs14 - (-14.0)).abs() < 0.8, "lufs14={lufs14}");
        assert!((lufs6 - (-6.0)).abs() < 0.8, "lufs6={lufs6}");
        assert!(((lufs6 - lufs14) - 8.0).abs() < 0.3, "delta={}", lufs6 - lufs14);
        assert!((peak14 - (-14.0)).abs() < 0.2, "peak14={peak14}");
        assert!((peak6 - (-6.0)).abs() < 0.2, "peak6={peak6}");
    }

    #[test]
    fn prescan_local_wav_returns_valid_fingerprint() {
        let tmp = std::env::temp_dir().join(format!("terminusm_prescan_{}.wav", std::process::id()));
        let pcm = sine_stereo(440.0, 48_000, 3.0, -12.0);
        write_wav_pcm16(&tmp, 48_000, &pcm);

        let fp = prescan_local_file("vid_test", &tmp).expect("prescan wav");
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(fp.video_id, "vid_test");
        assert_eq!(fp.version, PRESCAN_SCHEMA_VERSION);
        assert!(fp.integrated_lufs.is_finite());
        assert!(fp.lra_lu.is_finite());
        assert!(fp.true_peak_db.is_finite());
        assert!(fp.features.sample_confidence >= 0.90);
    }
}
