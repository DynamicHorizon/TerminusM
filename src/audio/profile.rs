use crate::models::{AutoDspProfile, AutoProfileRequest, PersonalTasteProfile, TrackSignature};

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if !v.is_finite() {
        return lo;
    }
    v.clamp(lo, hi)
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn resolve_output_mode(requested: &str, detected_form_factor: &str) -> String {
    match requested.trim().to_ascii_lowercase().as_str() {
        "headphones" => "headphones".to_string(),
        "speakers" => "speakers".to_string(),
        "small_speakers" => "small_speakers".to_string(),
        _ => match detected_form_factor {
            "headphones" => "headphones".to_string(),
            "small_speakers" => "small_speakers".to_string(),
            _ => "speakers".to_string(),
        },
    }
}

fn intensity_multiplier(intensity: &str) -> f64 {
    match intensity.trim().to_ascii_lowercase().as_str() {
        "natural" => 0.68,
        "vivid" => 1.26,
        _ => 1.0,
    }
}

fn resolve_taste_biases(taste: &PersonalTasteProfile) -> (f64, f64, f64, f64) {
    match taste.preset.trim().to_ascii_lowercase().as_str() {
        "reference" => (-0.8, 0.2, 0.4, -0.06),
        "warm" => (0.9, 0.3, -0.9, 0.0),
        "vivid" => (1.4, 0.3, 1.0, 0.10),
        "custom" => (
            clamp(taste.bass_bias_db, -3.0, 3.0),
            clamp(taste.vocal_bias_db, -2.5, 2.5),
            clamp(taste.treble_tilt_db, -3.0, 3.0),
            clamp(taste.stage_bias, -0.25, 0.25),
        ),
        _ => (0.0, 0.0, 0.0, 0.0), // harman balanced
    }
}

/// Purely descriptive tonal-balance readout for UI telemetry.
/// Never drives discrete genre presets or step jumps in DSP processing.
/// Scores each axis by margin above its threshold so declaration order never biases the label.
fn describe_tonal_balance(
    sub_bass: f64,
    vocal_focus: f64,
    dynamics: f64,
    energy: f64,
    brightness: f64,
    darkness: f64,
    _stereo: f64,
) -> (&'static str, &'static str, &'static str) {
    let candidates = [
        ("tonal_deep", "Deep Bass · Rich", "DEEP RICH", sub_bass - 0.54),
        ("tonal_vocal", "Vocal · Clear", "VOCAL CLEAR", vocal_focus - 0.60),
        ("tonal_dynamic", "Open · Dynamic", "OPEN DYNAMIC", dynamics - 0.54),
        (
            "tonal_warm",
            "Warm · Smooth",
            "WARM SMOOTH",
            if brightness < 0.30 { darkness - 0.48 } else { -1.0 },
        ),
        ("tonal_bright", "Crisp · Detailed", "CRISP AIR", brightness - 0.54),
        (
            "tonal_punchy",
            "Punchy · Tight",
            "PUNCHY TIGHT",
            if dynamics < 0.46 { energy - 0.48 } else { -1.0 },
        ),
    ];

    let mut best: Option<(&'static str, &'static str, &'static str, f64)> = None;
    for cand in candidates {
        if cand.3 >= 0.0 && best.map(|b| cand.3 > b.3).unwrap_or(true) {
            best = Some(cand);
        }
    }
    match best {
        Some((id, label, short, _)) => (id, label, short),
        None => ("tonal_balanced", "Balanced · Natural", "BALANCED"),
    }
}

/// Continuous cut-first spectral stabilizer + hardware-aware Clean Mastering solver.
/// Uses zero brittle genre buckets and zero stacked legacy coloration stages.
pub fn compute_auto_dsp_profile(
    req: &AutoProfileRequest,
    detected_form_factor: &str,
) -> AutoDspProfile {
    let f = &req.features;
    let sub = clamp(f.sub, 0.0, 1.0);
    let bass = clamp(f.bass, 0.0, 1.0);
    let low_mid = clamp(f.low_mid, 0.0, 1.0);
    let vocal = clamp(f.vocal, 0.0, 1.0);
    let presence = clamp(f.presence, 0.0, 1.0);
    let brilliance = clamp(f.brilliance, 0.0, 1.0);
    let air = clamp(f.air, 0.0, 1.0);
    let tilt = clamp(f.spectral_tilt, -12.0, 6.0);
    let crest = clamp(f.crest_factor, 0.0, 24.0);
    let flux = clamp(f.transient_flux, 0.0, 1.0);
    let vocal_mid_ratio = clamp(f.vocal_mid_ratio, 0.0, 1.0);
    let stereo = clamp(f.stereo_width, 0.0, 1.0);
    let sample_conf = clamp(f.sample_confidence, 0.0, 1.0);

    // Continuous orthogonal acoustic axes (genre-free).
    let sub_bass = clamp((sub * 1.15 + bass * 0.95) * 1.1, 0.0, 1.0);
    let low_mid_excess = clamp((low_mid - 0.16) / 0.16, 0.0, 1.0);
    let mid_share = clamp((vocal + presence * 0.55 - 0.22) / 0.24, 0.0, 1.0);
    let center_gate = clamp((vocal_mid_ratio - 0.52) / 0.36, 0.0, 1.0);
    let contrast_term = clamp((f.vocal_center_contrast + 0.02) / 0.20, 0.0, 1.0);
    let mod_term = clamp((f.vocal_syllabic_mod - 0.18) / 0.35, 0.0, 1.0);
    let mut vocal_focus = clamp(
        mid_share * (0.35 + 0.65 * center_gate) * (0.78 + 0.22 * contrast_term + 0.16 * mod_term),
        0.0,
        1.0,
    );
    if f.vocal_center_contrast < 0.03 && f.vocal_syllabic_mod > 0.0 && f.vocal_syllabic_mod < 0.24 {
        vocal_focus *= 0.76;
    }
    let dynamics = clamp((crest - 4.0) / 14.0, 0.0, 1.0);
    let energy = clamp(flux * 0.58 + (1.0 - dynamics) * 0.42, 0.0, 1.0);
    let darkness = clamp((-tilt - 3.8) / 5.2, 0.0, 1.0);
    let brightness = clamp((brilliance + air * 1.4) * 3.5, 0.0, 1.0);
    let density = clamp((low_mid + vocal * 0.65 + presence * 0.75) * 1.05, 0.0, 1.0);
    let is_reference = req.dsp_engine_style.trim().eq_ignore_ascii_case("reference");

    let (arch_id, label, short_label) = describe_tonal_balance(
        sub_bass,
        vocal_focus,
        dynamics,
        energy,
        brightness,
        darkness,
        stereo,
    );

    // 10-band cut-first Continuous Spectral Stabilizer EQ:
    // [32, 64, 125, 250, 500, 1k, 2k, 4k, 8k, 16k] — centered near 0 dB to preserve transients.
    let mut eq = [
        clamp((0.36 - sub_bass) * 1.6 - (sub_bass - 0.65).max(0.0) * 1.5, -1.2, 1.1),
        clamp((0.38 - sub_bass) * 1.2 + energy * 0.25 - (sub_bass - 0.68).max(0.0) * 1.0, -1.0, 1.0),
        clamp(-low_mid_excess * 0.55 + darkness * 0.20, -0.9, 0.4),
        clamp(-0.35 - low_mid_excess * 1.15 - density * 0.35, -1.8, -0.15),
        clamp(-low_mid_excess * 0.35 + (0.35 - vocal_focus).max(0.0) * 0.25, -0.6, 0.35),
        clamp((0.40 - vocal_focus).max(0.0) * 0.45 - density * 0.20, -0.4, 0.55),
        clamp((0.45 - vocal_focus).max(0.0) * 0.70 + (1.0 - brightness) * 0.20, -0.3, 0.85),
        clamp(darkness * 0.45 - (brightness * (1.0 - dynamics)) * 1.35 - density * 0.25, -1.4, 0.65),
        clamp(darkness * 0.55 - brightness * 1.15, -1.3, 0.75),
        clamp((0.45 - brightness) * 1.15 + dynamics * 0.25, -0.4, 0.95),
    ];

    // Scale tonal curve by user intensity ("natural" | "balanced" | "vivid").
    let scale = intensity_multiplier(&req.intensity);
    for val in &mut eq {
        *val = clamp(*val * scale, -2.8, 2.6);
    }

    // Zero legacy duplicate coloration stages in Auto & Reference modes.
    let side_air_db = 0.0;
    let sub_punch = 0.0;
    let air_silk = 0.0;
    let ambience = 0.0;
    let pre_delay_ms = 0.0;
    let mut width = 1.0;
    let crossfeed;

    let (bass_bias, vocal_bias, treble_tilt, stage_bias) = resolve_taste_biases(&req.taste);
    if is_reference {
        // Audiophile Reference: ultra-gentle stabilization only.
        for g in &mut eq {
            *g = clamp(*g * 0.35, -1.2, 1.2);
        }
    }

    // Apply listener preference curve (Harman / Reference / Warm / Vivid / Calibrated Custom).
    eq[0] = clamp(eq[0] + bass_bias, -4.5, 4.5);
    eq[1] = clamp(eq[1] + bass_bias * 0.78, -4.5, 4.5);
    eq[2] = clamp(eq[2] + bass_bias * 0.35, -4.5, 4.5);
    eq[5] = clamp(eq[5] + vocal_bias * 0.65, -4.0, 4.0);
    eq[6] = clamp(eq[6] + vocal_bias, -4.0, 4.0);
    eq[7] = clamp(eq[7] + vocal_bias * 0.45 + treble_tilt * 0.40, -4.5, 4.5);
    eq[8] = clamp(eq[8] + treble_tilt * 0.78, -4.5, 4.5);
    eq[9] = clamp(eq[9] + treble_tilt, -4.5, 4.5);
    if is_reference {
        for g in &mut eq {
            *g = clamp(*g, -3.0, 3.0);
        }
    }

    let output_resolved = resolve_output_mode(&req.output_mode, detected_form_factor);
    let mut notes = Vec::new();
    notes.push(format!("Tonal balance: {}", label));
    if is_reference {
        notes.push("Audiophile Reference: minimal-coloration mastering".to_string());
    }
    if req.taste.preset != "harman" {
        notes.push(format!("Taste: {}", req.taste.preset));
    }

    let sub_hpf_hz = match output_resolved.as_str() {
        "headphones" => {
            if is_reference {
                crossfeed = 0.10;
                width = 1.0;
            } else {
                crossfeed = 0.16;
                width = clamp(1.0 + stage_bias, 0.94, 1.12);
                notes.push("Headphone natural crossfeed".to_string());
            }
            20.0
        }
        "small_speakers" => {
            crossfeed = 0.0;
            if !is_reference {
                eq[0] = clamp(eq[0] - 1.8, -4.5, 1.0);
                eq[3] = clamp(eq[3] - 0.45, -2.4, 0.5);
                width = 1.06;
                notes.push("62 Hz excursion guard · Clean vocal clarity".to_string());
            }
            62.0
        }
        _ => {
            crossfeed = 0.0;
            if !is_reference {
                // Desk acoustic clarity: gently trims 125-250 Hz desktop boundary buildup.
                eq[2] = clamp(eq[2] - 0.55, -2.2, 1.0);
                eq[3] = clamp(eq[3] - 0.45, -2.4, 0.5);
                width = clamp(1.06 + (1.0 - stereo).max(0.0) * 0.08 + stage_bias, 1.02, 1.18);
                notes.push("Desk acoustic clarity · Clean phase-coherent stage".to_string());
            }
            24.0
        }
    };

    // Adaptive loudness leveling: applied upstream before EQ/Enhancer/Limiter.
    let loudness_gain_db = match req.loudness_db {
        Some(raw) if raw.is_finite() => clamp(-raw * 0.65, -6.0, 2.5),
        _ => 0.0,
    };
    if loudness_gain_db.abs() >= 0.4 {
        notes.push(format!("Loudness match: {:+.1} dB", loudness_gain_db));
    }

    // Ultra-gentle EQ compensation keeps levels open with zero dynamic pumping.
    let mut pos_eq_sum = 0.0f64;
    for g in &eq {
        if *g > 0.0 {
            pos_eq_sum += *g;
        }
    }
    let eq_compensation_db = clamp(-(pos_eq_sum / 10.0) * 0.25, -0.6, 0.0);

    // Zero artificial internal attenuation: 32-bit float graph + output True-Peak Limiter handle peaks.
    let headroom_db = 0.0;

    let max_axis = sub_bass
        .max(vocal_focus)
        .max(energy)
        .max(dynamics)
        .max(brightness)
        .max(darkness);
    let distinctness = clamp((max_axis - 0.38) / 0.42, 0.0, 1.0);
    let confidence = clamp(sample_conf * (0.72 + 0.26 * distinctness) + 0.08, 0.22, 0.99);
    let signature = TrackSignature {
        bass: round2(sub_bass),
        vocal: round2(vocal_focus),
        dynamics: round2(dynamics),
        energy: round2(energy),
        width: round2(stereo),
    };

    AutoDspProfile {
        archetype: arch_id.to_string(),
        label: label.to_string(),
        short_label: short_label.to_string(),
        output_resolved,
        eq_gains: eq.map(round2),
        width: round2(width),
        side_air_db: round2(side_air_db),
        sub_punch: round2(sub_punch),
        air_silk: round2(air_silk),
        ambience: round2(ambience),
        pre_delay_ms: round2(pre_delay_ms),
        crossfeed: round2(crossfeed),
        sub_hpf_hz,
        loudness_gain_db: round2(loudness_gain_db),
        eq_compensation_db: round2(eq_compensation_db),
        headroom_db: round2(headroom_db),
        confidence: round2(confidence),
        signature,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::compute_auto_dsp_profile;
    use crate::models::{AutoProfileRequest, MirFeatures, PersonalTasteProfile};

    fn base_req(features: MirFeatures) -> AutoProfileRequest {
        AutoProfileRequest {
            features,
            loudness_db: None,
            output_mode: "auto".to_string(),
            intensity: "balanced".to_string(),
            dsp_engine_style: "studio".to_string(),
            taste: PersonalTasteProfile::default(),
            track_title: None,
            artist_name: None,
        }
    }

    #[test]
    fn continuous_stabilizer_zeroes_legacy_coloration_and_cuts_mud() {
        let vocal_req = base_req(MirFeatures {
            sub: 0.06,
            bass: 0.11,
            low_mid: 0.22,
            vocal: 0.36,
            presence: 0.20,
            brilliance: 0.06,
            air: 0.04,
            spectral_tilt: -4.2,
            crest_factor: 13.0,
            transient_flux: 0.18,
            vocal_mid_ratio: 0.86,
            vocal_center_contrast: 0.16,
            vocal_syllabic_mod: 0.38,
            spectral_flatness: 0.12,
            harmonic_ratio: 0.68,
            tempo_pulse: 0.32,
            stereo_width: 0.38,
            sample_confidence: 0.9,
        });
        let p_vox = compute_auto_dsp_profile(&vocal_req, "headphones");
        assert_eq!(p_vox.archetype, "tonal_vocal");
        assert_eq!(p_vox.side_air_db, 0.0);
        assert_eq!(p_vox.sub_punch, 0.0);
        assert_eq!(p_vox.air_silk, 0.0);
        assert_eq!(p_vox.ambience, 0.0);
        assert_eq!(p_vox.pre_delay_ms, 0.0);
        assert!(p_vox.eq_gains[3] < -0.5, "expected 250 Hz mud cut, got {}", p_vox.eq_gains[3]);
        assert!((p_vox.crossfeed - 0.16).abs() < 1e-3);
        assert!(p_vox.notes[0].starts_with("Tonal balance: "));
        assert_eq!(p_vox.headroom_db, 0.0);

        // No genre lock-in for modern compressed orchestral/electronic mixes.
        let orchestral_hot = base_req(MirFeatures {
            sub: 0.15,
            bass: 0.16,
            low_mid: 0.18,
            vocal: 0.19,
            presence: 0.12,
            brilliance: 0.08,
            air: 0.05,
            spectral_tilt: -4.0,
            crest_factor: 9.46,
            transient_flux: 0.44,
            vocal_mid_ratio: 0.52,
            vocal_center_contrast: 0.02,
            vocal_syllabic_mod: 0.18,
            spectral_flatness: 0.22,
            harmonic_ratio: 0.56,
            tempo_pulse: 0.58,
            stereo_width: 0.50,
            sample_confidence: 0.94,
        });
        let p_orch = compute_auto_dsp_profile(&orchestral_hot, "speakers");
        assert!(!p_orch.label.to_ascii_lowercase().contains("funk"));
        assert!(p_orch.eq_gains.iter().all(|&g| (-2.8..=2.6).contains(&g)));
        assert!(p_orch.width >= 1.02 && p_orch.width <= 1.18);
        assert_eq!(p_orch.crossfeed, 0.0);
        assert!(p_orch.notes.iter().any(|n| n.contains("Desk acoustic clarity")));
    }

    #[test]
    fn dense_compressed_bright_track_tames_glare_without_hollowing_mids() {
        let req = base_req(MirFeatures {
            sub: 0.08,
            bass: 0.15,
            low_mid: 0.27,
            vocal: 0.24,
            presence: 0.22,
            brilliance: 0.24,
            air: 0.08,
            spectral_tilt: -2.8,
            crest_factor: 5.5,
            transient_flux: 0.70,
            vocal_mid_ratio: 0.45,
            vocal_center_contrast: 0.0,
            vocal_syllabic_mod: 0.0,
            spectral_flatness: 0.26,
            harmonic_ratio: 0.42,
            tempo_pulse: 0.68,
            stereo_width: 0.46,
            sample_confidence: 0.9,
        });
        let profile = compute_auto_dsp_profile(&req, "headphones");
        assert!(profile.eq_gains[7] < -0.5, "4 kHz glare should be cut: {}", profile.eq_gains[7]);
        assert!(profile.eq_gains[8] < -0.4, "8 kHz glare should be cut: {}", profile.eq_gains[8]);
        assert!(profile.eq_gains[3] < -1.0, "250 Hz mud should be cut: {}", profile.eq_gains[3]);
        assert!(profile.eq_gains[4] >= -0.65);
        assert_eq!(profile.headroom_db, 0.0);
        let mean_eq: f64 = profile.eq_gains.iter().sum::<f64>() / 10.0;
        assert!(mean_eq < 0.2, "cut-first stabilizer mean EQ should stay <= 0.2 dB, got {mean_eq}");
    }

    #[test]
    fn speaker_and_small_speaker_adaptations_apply_clean_guards() {
        let features = MirFeatures {
            sub: 0.25,
            bass: 0.24,
            low_mid: 0.16,
            vocal: 0.18,
            presence: 0.11,
            brilliance: 0.05,
            air: 0.03,
            spectral_tilt: -4.5,
            crest_factor: 8.0,
            transient_flux: 0.55,
            vocal_mid_ratio: 0.5,
            vocal_center_contrast: 0.0,
            vocal_syllabic_mod: 0.0,
            spectral_flatness: 0.18,
            harmonic_ratio: 0.48,
            tempo_pulse: 0.50,
            stereo_width: 0.4,
            sample_confidence: 0.9,
        };
        let spk = compute_auto_dsp_profile(&base_req(features.clone()), "speakers");
        assert_eq!(spk.output_resolved, "speakers");
        assert_eq!(spk.crossfeed, 0.0);
        assert!(spk.width >= 1.02 && spk.width <= 1.18);
        assert_eq!(spk.side_air_db, 0.0);
        assert_eq!(spk.ambience, 0.0);

        let small = compute_auto_dsp_profile(&base_req(features), "small_speakers");
        assert_eq!(small.output_resolved, "small_speakers");
        assert_eq!(small.crossfeed, 0.0);
        assert!(small.sub_hpf_hz >= 55.0);
        assert!(small.eq_gains[0] < spk.eq_gains[0] - 1.5);
        assert_eq!(small.sub_punch, 0.0);
    }

    #[test]
    fn computes_softer_adaptive_loudness_leveling_and_zero_headroom_loss() {
        let features = MirFeatures {
            sub: 0.15,
            bass: 0.15,
            low_mid: 0.15,
            vocal: 0.25,
            presence: 0.15,
            brilliance: 0.10,
            air: 0.05,
            spectral_tilt: -4.5,
            crest_factor: 10.0,
            transient_flux: 0.3,
            vocal_mid_ratio: 0.6,
            vocal_center_contrast: 0.0,
            vocal_syllabic_mod: 0.0,
            spectral_flatness: 0.18,
            harmonic_ratio: 0.55,
            tempo_pulse: 0.40,
            stereo_width: 0.4,
            sample_confidence: 0.9,
        };
        let mut hot = base_req(features.clone());
        hot.loudness_db = Some(8.0);
        let p_hot = compute_auto_dsp_profile(&hot, "headphones");
        assert!((p_hot.loudness_gain_db - (-5.2)).abs() < 0.02);

        let mut extreme_hot = base_req(features.clone());
        extreme_hot.loudness_db = Some(12.0);
        let p_extreme = compute_auto_dsp_profile(&extreme_hot, "headphones");
        assert!((p_extreme.loudness_gain_db - (-6.0)).abs() < 0.02);

        let mut quiet = base_req(features);
        quiet.loudness_db = Some(-9.0);
        let p_quiet = compute_auto_dsp_profile(&quiet, "headphones");
        assert!((p_quiet.loudness_gain_db - 2.5).abs() < 0.02);
        assert_eq!(p_hot.headroom_db, 0.0);
        assert_eq!(p_quiet.headroom_db, 0.0);
    }

    #[test]
    fn continuous_stabilizer_responds_smoothly_and_respects_reference_and_taste() {
        let base_f = MirFeatures {
            sub: 0.09,
            bass: 0.15,
            low_mid: 0.20,
            vocal: 0.22,
            presence: 0.14,
            brilliance: 0.10,
            air: 0.06,
            spectral_tilt: -3.5,
            crest_factor: 7.0,
            transient_flux: 0.62,
            vocal_mid_ratio: 0.50,
            vocal_center_contrast: 0.02,
            vocal_syllabic_mod: 0.15,
            spectral_flatness: 0.42,
            harmonic_ratio: 0.36,
            tempo_pulse: 0.72,
            stereo_width: 0.50,
            sample_confidence: 0.92,
        };
        let p_a = compute_auto_dsp_profile(&base_req(base_f.clone()), "speakers");
        let mut nudged = base_f.clone();
        nudged.sub += 0.01;
        nudged.tempo_pulse += 0.05;
        let p_b = compute_auto_dsp_profile(&base_req(nudged), "speakers");
        for i in 0..10 {
            assert!(
                (p_a.eq_gains[i] - p_b.eq_gains[i]).abs() < 0.15,
                "band {i} jumped discontinuously: {} vs {}",
                p_a.eq_gains[i],
                p_b.eq_gains[i]
            );
        }

        // Audiophile Reference stays ultra-gentle and flat-staged.
        let mut ref_req = base_req(base_f.clone());
        ref_req.dsp_engine_style = "reference".to_string();
        let p_ref = compute_auto_dsp_profile(&ref_req, "headphones");
        assert_eq!(p_ref.sub_punch, 0.0);
        assert_eq!(p_ref.air_silk, 0.0);
        assert_eq!(p_ref.ambience, 0.0);
        assert_eq!(p_ref.side_air_db, 0.0);
        assert_eq!(p_ref.width, 1.0);
        assert!(p_ref.eq_gains.iter().all(|&g| g.abs() <= 1.21));

        // Personal Taste curves remain clearly audible.
        let mut warm_req = base_req(base_f.clone());
        warm_req.taste.preset = "warm".to_string();
        let mut vivid_req = base_req(base_f);
        vivid_req.taste.preset = "vivid".to_string();
        let p_warm = compute_auto_dsp_profile(&warm_req, "headphones");
        let p_vivid = compute_auto_dsp_profile(&vivid_req, "headphones");
        assert!(p_vivid.eq_gains[9] > p_warm.eq_gains[9] + 1.4);
    }

    #[test]
    fn tonal_label_picks_strongest_axis_regardless_of_order() {
        use super::describe_tonal_balance;
        // High vocal (+0.25 margin) beats barely-threshold bass (+0.01 margin).
        let (id_vox, lbl_vox, _) = describe_tonal_balance(0.55, 0.85, 0.40, 0.30, 0.25, 0.20, 0.30);
        assert_eq!((id_vox, lbl_vox), ("tonal_vocal", "Vocal · Clear"));
        // High punchy energy (+0.37 margin) beats barely-threshold brightness (+0.01 margin).
        let (id_p, lbl_p, _) = describe_tonal_balance(0.35, 0.30, 0.30, 0.85, 0.55, 0.15, 0.40);
        assert_eq!((id_p, lbl_p), ("tonal_punchy", "Punchy · Tight"));
        // Below all thresholds falls back to Balanced · Natural.
        let (id_b, lbl_b, _) = describe_tonal_balance(0.40, 0.40, 0.40, 0.40, 0.40, 0.30, 0.35);
        assert_eq!((id_b, lbl_b), ("tonal_balanced", "Balanced · Natural"));
    }
}
