use crate::models::{AutoDspProfile, AutoProfileRequest, TrackSignature};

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

fn is_likely_instrumental_title(title: Option<&str>) -> bool {
    let Some(raw) = title else {
        return false;
    };
    let lower = raw.to_ascii_lowercase();
    const KEYWORDS: &[&str] = &[
        "instrumental",
        "karaoke",
        "off vocal",
        "no vocal",
        "soundtrack",
        " ost",
        "(ost",
        "[ost",
        "symphony",
        "concerto",
        "nocturne",
        "prelude",
        "sonata",
        "lofi",
        "lo-fi",
        "backing track",
        "piano ver",
        "guitar ver",
        "outer wilds",
    ];
    KEYWORDS.iter().any(|kw| lower.contains(kw))
}

#[allow(clippy::too_many_arguments)]
fn describe_acoustic_character(
    sub_bass: f64,
    vocal_focus: f64,
    dynamics: f64,
    energy: f64,
    density: f64,
    brightness: f64,
    darkness: f64,
    organic_mid: f64,
    stereo: f64,
) -> (&'static str, &'static str, &'static str) {
    if sub_bass >= 0.54 && energy >= 0.50 {
        ("high_energy_sub", "High-Energy · Deep Sub", "DEEP ENERGY")
    } else if sub_bass >= 0.54 && vocal_focus < 0.64 {
        ("sub_groove", "Deep Sub · Smooth Groove", "SUB GROOVE")
    } else if vocal_focus >= 0.64 && dynamics >= 0.46 {
        ("vocal_cinematic", "Vocal · Cinematic", "VOCAL OPEN")
    } else if vocal_focus >= 0.64 {
        ("vocal_forward", "Vocal · Crisp Focus", "VOCAL FOCUS")
    } else if vocal_focus < 0.56 && sub_bass < 0.42 && organic_mid >= 0.38 && stereo >= 0.42 {
        ("acoustic_instrumental", "Acoustic · Organic Stage", "ACOUSTIC")
    } else if energy >= 0.54 && density >= 0.48 {
        ("dense_drive", "Dense · Open Drive", "OPEN DRIVE")
    } else if energy >= 0.50 {
        ("punchy_wide", "Punchy · Wide Stage", "WIDE PUNCH")
    } else if brightness >= 0.58 && dynamics >= 0.38 {
        ("bright_crisp", "Bright · Crisp Air", "CRISP AIR")
    } else if dynamics >= 0.56 {
        ("dynamic_open", "Dynamic · Airy", "DYNAMIC AIR")
    } else if darkness >= 0.48 {
        ("warm_lush", "Warm · Lush Depth", "WARM LUSH")
    } else {
        ("balanced_open", "Balanced · Open Stage", "OPEN STAGE")
    }
}

/// Pure-Rust continuous acoustic-space mastering solver.
/// Designed to run identically in Phase 1 (HTTP API / AudioWorklet) and Phase 2 (native WASAPI DSP).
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

    // Orthogonal continuous acoustic axes (genre-free).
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
    // Dampen centered/mono instrumentals that lack center-vocal contrast & syllabic phrasing.
    if f.vocal_center_contrast < 0.03 && f.vocal_syllabic_mod > 0.0 && f.vocal_syllabic_mod < 0.24 {
        vocal_focus *= 0.76;
    }
    if is_likely_instrumental_title(req.track_title.as_deref()) && vocal_focus < 0.84 {
        vocal_focus *= 0.68;
    }
    let dynamics = clamp((crest - 4.0) / 14.0, 0.0, 1.0);
    let energy = clamp(flux * 0.58 + (1.0 - dynamics) * 0.42, 0.0, 1.0);
    let darkness = clamp((-tilt - 3.8) / 5.2, 0.0, 1.0);
    let brightness = clamp((brilliance + air * 1.4) * 3.5, 0.0, 1.0);
    let density = clamp((low_mid + vocal * 0.65 + presence * 0.75) * 1.05, 0.0, 1.0);
    let organic_mid = vocal + low_mid;

    let (arch_id, label, short_label) = describe_acoustic_character(
        sub_bass,
        vocal_focus,
        dynamics,
        energy,
        density,
        brightness,
        darkness,
        organic_mid,
        stereo,
    );

    // 10-band continuous EQ: [32, 64, 125, 250, 500, 1k, 2k, 4k, 8k, 16k]
    let mut eq = [
        clamp(0.35 + sub_bass * 1.55 + energy * 0.35 - vocal_focus * 0.55, -0.3, 2.2),
        clamp(0.45 + sub_bass * 1.15 + energy * 0.30 - vocal_focus * 0.25, 0.0, 1.9),
        clamp(
            0.30 + darkness * 0.45 + (1.0 - low_mid_excess) * 0.25 - low_mid_excess * 0.40,
            -0.4,
            0.9,
        ),
        clamp(-0.35 - low_mid_excess * 0.85 - density * 0.25, -1.25, -0.2),
        clamp(0.15 + vocal_focus * 0.35 - density * 0.35, -0.35, 0.55),
        clamp(0.25 + vocal_focus * 0.55 + energy * 0.15, 0.1, 0.95),
        clamp(0.55 + vocal_focus * 0.75 + energy * 0.35, 0.4, 1.65),
        clamp(
            0.65 + vocal_focus * 0.65 + energy * 0.45 - brightness * 0.35,
            0.35,
            1.65,
        ),
        clamp(
            0.85 + darkness * 0.85 + dynamics * 0.45 - (brightness * (1.0 - dynamics)) * 1.65,
            -0.75,
            1.95,
        ),
        clamp(1.10 + darkness * 0.75 + dynamics * 0.45 + energy * 0.25, 0.7, 2.2),
    ];

    // Continuous open soundstage & harmonic air/sub synthesis.
    let mut width = clamp(
        1.24 + energy * 0.14 + (1.0 - stereo) * 0.12 - vocal_focus * 0.04,
        1.20,
        1.46,
    );
    let mut side_air_db = clamp(1.45 + energy * 0.65 + darkness * 0.45, 1.2, 2.6);
    let mut sub_punch = clamp(0.06 + sub_bass * 0.18 + energy * 0.06, 0.04, 0.28);
    let mut air_silk = clamp(0.14 + (1.0 - brightness) * 0.08 + dynamics * 0.05, 0.10, 0.24);
    let mut ambience = clamp(0.10 + dynamics * 0.07 + (1.0 - density) * 0.04, 0.09, 0.20);
    let pre_delay_ms = clamp(14.0 + dynamics * 7.0 + vocal_focus * 3.0, 13.0, 24.0);
    let mut crossfeed = clamp(0.12 + dynamics * 0.06 + vocal_focus * 0.04, 0.10, 0.22);

    // Scale tonal and stage shaping by user intensity ("natural" | "balanced" | "vivid").
    let scale = intensity_multiplier(&req.intensity);
    for val in &mut eq {
        *val = clamp(*val * scale, -3.6, 4.0);
    }
    width = clamp(1.0 + (width - 1.0) * scale, 1.08, 1.50);
    side_air_db = clamp(side_air_db * scale, 0.8, 3.0);
    sub_punch = clamp(sub_punch * scale, 0.0, 0.36);
    air_silk = clamp(air_silk * scale, 0.06, 0.28);
    ambience = clamp(ambience * scale, 0.05, 0.26);
    crossfeed = clamp(crossfeed * scale, 0.0, 0.28);

    // Gentle guard only on already ultra-wide masters.
    if stereo > 0.68 {
        let trim = (1.0 - (stereo - 0.68) * 0.55).max(0.55);
        width = clamp(1.0 + (width - 1.0) * trim, 1.16, 1.46);
    }

    let output_resolved = resolve_output_mode(&req.output_mode, detected_form_factor);
    let mut notes = Vec::new();
    notes.push(format!("Character: {}", label));

    let sub_hpf_hz = match output_resolved.as_str() {
        "headphones" => {
            crossfeed = clamp(crossfeed, 0.10, 0.24);
            width = clamp(width, 1.18, 1.50);
            notes.push("Bauer crossfeed active for headphones".to_string());
            20.0
        }
        "small_speakers" => {
            crossfeed = 0.0;
            width = clamp(width, 1.12, 1.22);
            ambience = clamp(ambience * 0.50, 0.05, 0.10);
            eq[0] = clamp(eq[0] - 1.8, -3.5, 1.5);
            eq[6] = clamp(eq[6] + 0.6, -3.5, 4.0);
            sub_punch = clamp(sub_punch + 0.16, 0.12, 0.42);
            notes.push("62 Hz excursion guard + psychoacoustic bass harmonics".to_string());
            62.0
        }
        _ => {
            crossfeed = 0.0;
            width = clamp(width, 1.20, 1.36);
            side_air_db = clamp(side_air_db, 1.2, 2.5);
            ambience = clamp(ambience * 0.80, 0.08, 0.16);
            notes.push("Open stereo speaker stage (crossfeed off)".to_string());
            24.0
        }
    };

    // Adaptive loudness leveling: softer 0.65x slope keeps energetic masters vibrant and punchy.
    let loudness_gain_db = match req.loudness_db {
        Some(raw) if raw.is_finite() => clamp(-raw * 0.65, -6.0, 2.5),
        _ => 0.0,
    };
    if loudness_gain_db.abs() >= 0.4 {
        notes.push(format!("Loudness match: {:+.1} dB", loudness_gain_db));
    }

    // Ultra-gentle EQ compensation preserves openness without killing level.
    let mut pos_eq_sum = 0.0f64;
    for g in &eq {
        if *g > 0.0 {
            pos_eq_sum += *g;
        }
    }
    let eq_compensation_db = clamp(-(pos_eq_sum / 10.0) * 0.30, -0.8, 0.0);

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
    use crate::models::{AutoProfileRequest, MirFeatures};

    fn base_req(features: MirFeatures) -> AutoProfileRequest {
        AutoProfileRequest {
            features,
            loudness_db: None,
            output_mode: "auto".to_string(),
            intensity: "balanced".to_string(),
            track_title: None,
            artist_name: None,
        }
    }

    #[test]
    fn cinematic_vocal_lifts_clarity_and_air_without_sub_bloat() {
        let req = base_req(MirFeatures {
            sub: 0.06,
            bass: 0.11,
            low_mid: 0.17,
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
            stereo_width: 0.38,
            sample_confidence: 0.9,
        });
        let profile = compute_auto_dsp_profile(&req, "headphones");
        assert_eq!(profile.archetype, "vocal_cinematic");
        assert!(profile.eq_gains[6] > 1.0); // 2 kHz clarity
        assert!(profile.eq_gains[7] > 0.8); // 4 kHz presence
        assert!(profile.eq_gains[9] > 1.2); // 16 kHz airy openness
        assert!(profile.eq_gains[0] <= 0.35); // no sub-bass bloat
        assert_eq!(profile.headroom_db, 0.0);
    }

    #[test]
    fn heavy_electronic_rap_stays_open_and_spacious_on_desktop_speakers() {
        let req = base_req(MirFeatures {
            sub: 0.34,
            bass: 0.30,
            low_mid: 0.14,
            vocal: 0.13,
            presence: 0.10,
            brilliance: 0.08,
            air: 0.04,
            spectral_tilt: -4.6,
            crest_factor: 6.5,
            transient_flux: 0.78,
            vocal_mid_ratio: 0.32,
            vocal_center_contrast: 0.0,
            vocal_syllabic_mod: 0.0,
            stereo_width: 0.50,
            sample_confidence: 0.95,
        });
        let profile = compute_auto_dsp_profile(&req, "speakers");
        assert_eq!(profile.archetype, "high_energy_sub");
        assert_eq!(profile.output_resolved, "speakers");
        assert!(profile.eq_gains[0] > 1.2); // deep tight sub
        assert!(profile.eq_gains[9] > 1.0); // open top air
        assert!(profile.width >= 1.22); // open speaker stage
        assert!(profile.ambience >= 0.08); // not suffocated/dry
        assert_eq!(profile.crossfeed, 0.0);
        assert_eq!(profile.headroom_db, 0.0);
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
            stereo_width: 0.46,
            sample_confidence: 0.9,
        });
        let profile = compute_auto_dsp_profile(&req, "headphones");
        assert!(profile.eq_gains[8] < 0.0); // 8 kHz glare controlled
        assert!(profile.eq_gains[3] < -0.8); // 250 Hz mud cleaned
        assert!(profile.eq_gains[4] >= -0.35); // 500 Hz not hollowed
        assert!(profile.eq_gains[5] > 0.1); // 1 kHz body preserved
        assert_eq!(profile.headroom_db, 0.0);
    }

    #[test]
    fn speaker_and_small_speaker_adaptations_disable_crossfeed_and_guard_excursion() {
        let features = MirFeatures {
            sub: 0.25,
            bass: 0.24,
            low_mid: 0.14,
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
            stereo_width: 0.4,
            sample_confidence: 0.9,
        };
        let spk = compute_auto_dsp_profile(&base_req(features.clone()), "speakers");
        assert_eq!(spk.output_resolved, "speakers");
        assert_eq!(spk.crossfeed, 0.0);
        assert!(spk.width >= 1.20 && spk.width <= 1.36);

        let small = compute_auto_dsp_profile(&base_req(features), "small_speakers");
        assert_eq!(small.output_resolved, "small_speakers");
        assert_eq!(small.crossfeed, 0.0);
        assert!(small.sub_hpf_hz >= 55.0);
        assert!(small.sub_punch > spk.sub_punch);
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
    fn classifies_sub_groove_and_bright_crisp_characters() {
        let sub_groove = base_req(MirFeatures {
            sub: 0.30,
            bass: 0.24,
            low_mid: 0.15,
            vocal: 0.15,
            presence: 0.08,
            brilliance: 0.05,
            air: 0.03,
            spectral_tilt: -5.2,
            crest_factor: 11.5,
            transient_flux: 0.28,
            vocal_mid_ratio: 0.40,
            vocal_center_contrast: 0.0,
            vocal_syllabic_mod: 0.0,
            stereo_width: 0.42,
            sample_confidence: 0.9,
        });
        let p_sub = compute_auto_dsp_profile(&sub_groove, "headphones");
        assert_eq!(p_sub.archetype, "sub_groove");
        assert_eq!(p_sub.short_label, "SUB GROOVE");

        let bright_crisp = base_req(MirFeatures {
            sub: 0.09,
            bass: 0.12,
            low_mid: 0.14,
            vocal: 0.21,
            presence: 0.18,
            brilliance: 0.16,
            air: 0.10,
            spectral_tilt: -1.8,
            crest_factor: 11.0,
            transient_flux: 0.30,
            vocal_mid_ratio: 0.45,
            vocal_center_contrast: 0.0,
            vocal_syllabic_mod: 0.0,
            stereo_width: 0.48,
            sample_confidence: 0.9,
        });
        let p_bright = compute_auto_dsp_profile(&bright_crisp, "speakers");
        assert_eq!(p_bright.archetype, "bright_crisp");
        assert_eq!(p_bright.short_label, "CRISP AIR");

        let neutral = base_req(MirFeatures {
            sub: 0.12,
            bass: 0.14,
            low_mid: 0.18,
            vocal: 0.20,
            presence: 0.14,
            brilliance: 0.07,
            air: 0.03,
            spectral_tilt: -3.2,
            crest_factor: 10.2,
            transient_flux: 0.25,
            vocal_mid_ratio: 0.42,
            vocal_center_contrast: 0.0,
            vocal_syllabic_mod: 0.0,
            stereo_width: 0.38,
            sample_confidence: 0.9,
        });
        let p_neutral = compute_auto_dsp_profile(&neutral, "speakers");
        assert!(p_sub.confidence > p_neutral.confidence);
    }

    #[test]
    fn instrumental_acoustic_ost_is_not_misclassified_as_vocal() {
        // Simulates a pure acoustic guitar/banjo/strings OST (e.g. Outer Wilds).
        let req = base_req(MirFeatures {
            sub: 0.08,
            bass: 0.14,
            low_mid: 0.20,
            vocal: 0.24,
            presence: 0.14,
            brilliance: 0.12,
            air: 0.08,
            spectral_tilt: -3.8,
            crest_factor: 11.2,
            transient_flux: 0.34,
            vocal_mid_ratio: 0.58,
            vocal_center_contrast: 0.01,
            vocal_syllabic_mod: 0.16,
            stereo_width: 0.62,
            sample_confidence: 0.92,
        });
        let profile = compute_auto_dsp_profile(&req, "speakers");
        assert_ne!(profile.archetype, "vocal_forward");
        assert_ne!(profile.archetype, "vocal_cinematic");
        assert!(profile.signature.vocal < 0.45, "vocal={}", profile.signature.vocal);
        assert_eq!(profile.archetype, "acoustic_instrumental");
        assert_eq!(profile.short_label, "ACOUSTIC");

        // Even a narrow/mono-ish acoustic instrumental must not trigger Vocal Focus.
        let mut mono_inst = req;
        mono_inst.features.vocal_mid_ratio = 0.85;
        mono_inst.features.vocal = 0.28;
        let p_mono = compute_auto_dsp_profile(&mono_inst, "speakers");
        assert_ne!(p_mono.archetype, "vocal_forward");
        assert_ne!(p_mono.archetype, "vocal_cinematic");
        assert!(p_mono.signature.vocal < 0.45, "mono_vocal={}", p_mono.signature.vocal);
    }
}
