const STORAGE_KEY = "terminusm_dsp_v5";
const DEVICE_PROFILES_KEY = "terminusm_device_profiles_v1";
const LEGACY_V4_KEY = "terminusm_dsp_v4";
const LEGACY_V3_KEY = "terminusm_dsp_v3";
const LEGACY_V2_KEY = "terminusm_dsp_v2";

export const EQ_FREQUENCIES = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
export const EQ_LABELS = ["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];

export const AUTO_INTENSITIES = [
  { id: "natural", label: "Subtle", desc: "Light, natural enhancement" },
  { id: "balanced", label: "Balanced", desc: "Recommended automatic shaping" },
  { id: "vivid", label: "Rich", desc: "Stronger punch and depth" },
];

export const OUTPUT_MODES = [
  { id: "auto", label: "Auto Detect" },
  { id: "headphones", label: "Headphones" },
  { id: "speakers", label: "Speakers" },
  { id: "small_speakers", label: "Laptop / Small Speakers" },
];

export const ENGINE_MODES = [
  { id: "rust_shared", label: "Studio Engine · Standard (Recommended)" },
  { id: "rust_exclusive", label: "Studio Engine · Direct Exclusive (Audiophile)" },
  { id: "webview", label: "Browser Audio (Compatibility)" },
];

export const CROSSFADE_OPTIONS = [
  { value: 0, label: "Seamless (No Fade)" },
  { value: 2, label: "2s · Quick" },
  { value: 3, label: "3s · Smooth (Default)" },
  { value: 5, label: "5s · DJ Blend" },
  { value: 8, label: "8s · Long" },
];

export const ENHANCEMENT_MODES = [
  { id: "auto", label: "Auto Adaptive (Recommended)", desc: "Balances virtual bass and dynamic EQ for your speaker or headphones" },
  { id: "bass_rich", label: "Bass Rich · Full Body", desc: "Stronger psychoacoustic bass harmonics for small speakers & earbuds" },
  { id: "vocal_clarity", label: "Vocal Clarity · Smooth", desc: "Lifts recessed vocals while taming harsh sibilance" },
  { id: "studio_master", label: "Studio Master", desc: "Balanced mastering Dynamic EQ with subtle low-end weight" },
  { id: "off", label: "Off", desc: "Bypass built-in Audio Enhancements" },
];

export const SPATIAL_ENGINE_MODES = [
  { id: "auto", label: "Auto (HRTF / Speaker Stage)", desc: "Uses binaural HRTF on headphones and phase-safe stage on speakers" },
  { id: "studio_nearfield", label: "Studio Nearfield", desc: "Natural monitor-speaker feel in an acoustic room" },
  { id: "cinema_wide", label: "Cinema 3D Wide", desc: "Expanded surround stage with controlled depth" },
  { id: "concert_hall", label: "Concert Hall", desc: "Spacious venue reflections with clear lead vocals" },
  { id: "off", label: "Off", desc: "Standard stereo output" },
];

export const DSP_ENGINE_STYLES = [
  { id: "studio", label: "Studio Adaptive" },
  { id: "reference", label: "Audiophile Reference" },
];

export const TASTE_PRESETS = [
  { id: "harman", label: "Harman Balanced", bassBiasDb: 0, vocalBiasDb: 0, trebleTiltDb: 0, stageBias: 0 },
  { id: "reference", label: "Reference Flat", bassBiasDb: -0.8, vocalBiasDb: 0.2, trebleTiltDb: 0.4, stageBias: -0.06 },
  { id: "warm", label: "Warm Analog", bassBiasDb: 0.9, vocalBiasDb: 0.3, trebleTiltDb: -0.9, stageBias: 0 },
  { id: "vivid", label: "Vivid Bass", bassBiasDb: 1.4, vocalBiasDb: 0.3, trebleTiltDb: 1.0, stageBias: 0.1 },
  { id: "custom", label: "Custom (Calibrated)", bassBiasDb: 0, vocalBiasDb: 0, trebleTiltDb: 0, stageBias: 0 },
];

export function parseAutoEqText(rawText, fileName = "AutoEQ Profile") {
  const lines = String(rawText || "").split(/\r?\n/);
  let preampDb = 0;
  const bands = [];
  for (const rawLine of lines) {
    const line = rawLine.trim();
    if (!line || line.startsWith("#")) continue;
    const preMatch = line.match(/^Preamp:\s*([+-]?\d+(?:\.\d+)?)\s*dB/i);
    if (preMatch) {
      preampDb = clamp(Number(preMatch[1]), -15, 0, 0);
      continue;
    }
    const fMatch = line.match(
      /^Filter\s+\d+:\s*ON\s+(?:PK|LSC|HSC|LP|HP)?\s*Fc\s+(\d+(?:\.\d+)?)\s*Hz\s+Gain\s+([+-]?\d+(?:\.\d+)?)\s*dB\s+Q\s+(\d+(?:\.\d+)?)/i
    );
    if (fMatch && bands.length < 10) {
      const freq = clamp(Number(fMatch[1]), 20, 20000, 1000);
      const gainDb = clamp(Number(fMatch[2]), -15, 15, 0);
      const q = clamp(Number(fMatch[3]), 0.25, 12, 1.0);
      if (Math.abs(gainDb) >= 0.05) {
        bands.push({ freq, gainDb, q });
      }
    }
  }
  const cleanName = String(fileName || "AutoEQ Profile")
    .replace(/\.txt$/i, "")
    .replace(/[_]+/g, " ")
    .trim()
    .slice(0, 48);
  return { name: cleanName || "AutoEQ Profile", preampDb, bands };
}

function defaultEngineMode() {
  return typeof window !== "undefined" && window.ipc ? "rust_shared" : "webview";
}

export const SPATIAL_PRESETS = {
  auto: {
    id: "auto",
    name: "Smart Studio (Auto)",
    shortLabel: "AUTO",
    desc: "Automatically adapts tone, bass, and spaciousness to every song and listening device.",
    width: 1.26,
    sideAirDb: 1.6,
    subPunch: 0.1,
    airSilk: 0.16,
    ambience: 0.12,
    preDelayMs: 16,
    irMs: 220,
    irDecay: 3.4,
    crossfeed: 0.14,
    eqPreset: "flat",
  },
  direct: {
    id: "direct",
    name: "Original (No Effects)",
    shortLabel: "ORIGINAL",
    desc: "Pure, unaltered playback with zero processing and flat EQ.",
    width: 1.0,
    sideAirDb: 0.0,
    subPunch: 0.0,
    airSilk: 0.0,
    ambience: 0.0,
    preDelayMs: 0,
    irMs: 110,
    irDecay: 4.5,
    crossfeed: 0.0,
    eqPreset: "flat",
  },
  spatial: {
    id: "spatial",
    name: "Cinema 3D",
    shortLabel: "CINEMA 3D",
    desc: "Immersive 3D soundstage with crisp vocals and deep, controlled bass.",
    width: 1.42,
    sideAirDb: 2.5,
    subPunch: 0.22,
    airSilk: 0.18,
    ambience: 0.26,
    preDelayMs: 14,
    irMs: 280,
    irDecay: 3.1,
    crossfeed: 0.14,
    eqPreset: "spatial_3d",
  },
  dts: {
    id: "dts",
    name: "Deep Bass & Wide",
    shortLabel: "DEEP WIDE",
    desc: "Wide stereo stage with punchy sub-bass and crisp high-frequency sparkle.",
    width: 1.62,
    sideAirDb: 3.0,
    subPunch: 0.38,
    airSilk: 0.22,
    ambience: 0.16,
    preDelayMs: 10,
    irMs: 185,
    irDecay: 3.5,
    crossfeed: 0.0,
    eqPreset: "wide_punch",
  },
  hall: {
    id: "hall",
    name: "Concert Hall",
    shortLabel: "CONCERT HALL",
    desc: "Spacious acoustic venue feel while keeping lead vocals clear and upfront.",
    width: 1.34,
    sideAirDb: 2.0,
    subPunch: 0.14,
    airSilk: 0.12,
    ambience: 0.4,
    preDelayMs: 28,
    irMs: 800,
    irDecay: 2.4,
    crossfeed: 0.18,
    eqPreset: "concert_hall",
  },
  studio: {
    id: "studio",
    name: "Studio Monitor",
    shortLabel: "STUDIO",
    desc: "Natural speaker-like crossfeed for fatigue-free headphone listening.",
    width: 1.06,
    sideAirDb: 0.5,
    subPunch: 0.0,
    airSilk: 0.06,
    ambience: 0.08,
    preDelayMs: 8,
    irMs: 110,
    irDecay: 4.5,
    crossfeed: 0.34,
    eqPreset: "studio_ref",
  },
  warm: {
    id: "warm",
    name: "Warm Analog",
    shortLabel: "WARM ANALOG",
    desc: "Smooth analog warmth with gentle highs and rich vocal body.",
    width: 1.2,
    sideAirDb: 1.2,
    subPunch: 0.3,
    airSilk: 0.1,
    ambience: 0.14,
    preDelayMs: 12,
    irMs: 170,
    irDecay: 3.8,
    crossfeed: 0.22,
    eqPreset: "tube_warm",
  },
};

export const EQ_PRESETS = {
  flat: { name: "Flat", gains: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
  spatial_3d: { name: "Cinema 3D", gains: [2.0, 1.5, 0.5, -1.0, 0.0, 0.5, 1.0, 2.0, 2.5, 2.0] },
  wide_punch: { name: "Deep Bass & Wide", gains: [3.5, 2.5, 0.5, -1.5, -0.5, 0.5, 1.5, 2.5, 3.0, 2.5] },
  concert_hall: { name: "Concert Hall", gains: [1.5, 1.0, 0.5, 0.0, 0.5, 1.0, 1.0, 1.0, 1.5, 2.0] },
  studio_ref: { name: "Studio Monitor", gains: [0.5, 0.5, 0.0, -0.5, 0.0, 0.5, 0.5, 0.5, 1.0, 0.5] },
  tube_warm: { name: "Warm Analog", gains: [2.5, 2.0, 1.5, 1.0, 0.5, 0.0, -0.5, -0.5, 0.5, 0.5] },
  vocal: { name: "Vocal Focus", gains: [-1.5, -1.0, -0.5, 0.5, 2.0, 3.0, 2.5, 1.5, 1.0, 0.5] },
  bass: { name: "Bass Boost", gains: [4.5, 3.5, 2.0, 0.0, -0.5, 0.0, 0.5, 1.0, 1.5, 1.0] },
};

function dbToLinear(db) {
  return Math.pow(10, db / 20);
}

function clamp(v, min, max, fallback) {
  const n = Number(v);
  return Number.isFinite(n) ? Math.max(min, Math.min(max, n)) : fallback;
}

function defaultConfig(modeId = "auto") {
  const s = SPATIAL_PRESETS[modeId] || SPATIAL_PRESETS.auto;
  return {
    engineMode: defaultEngineMode(),
    spatialMode: s.id,
    bypassed: false,
    preampDb: 0.0,
    width: s.width,
    sideAirDb: s.sideAirDb,
    subPunch: s.subPunch,
    airSilk: s.airSilk,
    ambience: s.ambience,
    crossfeed: s.crossfeed,
    normalizeLoudness: true,
    dynamicLoudness: true,
    rawStream: true,
    smartApoYield: true,
    enhancementMode: "auto",
    enhancementStrength: 0.65,
    spatialEngine: "auto",
    spatialDepth: 0.6,
    dspEngineStyle: "studio",
    taste: {
      preset: "harman",
      bassBiasDb: 0,
      vocalBiasDb: 0,
      trebleTiltDb: 0,
      stageBias: 0,
      calibrated: false,
    },
    autoeqEnabled: false,
    autoeqName: null,
    autoeqPreampDb: 0,
    autoeqBands: [],
    autoIntensity: "balanced",
    outputMode: "auto",
    crossfadeSec: 3,
    eqPreset: s.eqPreset,
    eqGains: [...EQ_PRESETS[s.eqPreset].gains],
  };
}

function blendAutoProfile(prev, next, alpha) {
  if (!prev) return next;
  const lerp = (a, b) =>
    Number.isFinite(a) && Number.isFinite(b) ? a + (b - a) * alpha : b;
  return {
    ...next,
    eqGains:
      Array.isArray(prev.eqGains) &&
      Array.isArray(next.eqGains) &&
      prev.eqGains.length === next.eqGains.length
        ? next.eqGains.map((v, i) => lerp(prev.eqGains[i], v))
        : next.eqGains,
    width: lerp(prev.width, next.width),
    sideAirDb: lerp(prev.sideAirDb, next.sideAirDb),
    subPunch: lerp(prev.subPunch, next.subPunch),
    airSilk: lerp(prev.airSilk, next.airSilk),
    ambience: lerp(prev.ambience, next.ambience),
    preDelayMs: lerp(prev.preDelayMs, next.preDelayMs),
    crossfeed: lerp(prev.crossfeed, next.crossfeed),
    eqCompensationDb: lerp(prev.eqCompensationDb, next.eqCompensationDb),
  };
}

function loadConfig() {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) {
      const v4Raw = localStorage.getItem(LEGACY_V4_KEY);
      if (v4Raw) {
        const legacy = JSON.parse(v4Raw);
        const mode = SPATIAL_PRESETS[legacy.spatialMode] ? legacy.spatialMode : "auto";
        const migrated = defaultConfig(mode);
        migrated.bypassed = Boolean(legacy.bypassed);
        const legacyPreamp = Number(legacy.preampDb);
        migrated.preampDb =
          Number.isFinite(legacyPreamp) && legacyPreamp < -2.0
            ? clamp(legacyPreamp, -12.0, 0.0, 0.0)
            : 0.0;
        if (typeof legacy.normalizeLoudness === "boolean") {
          migrated.normalizeLoudness = legacy.normalizeLoudness;
        }
        if (typeof legacy.dynamicLoudness === "boolean") {
          migrated.dynamicLoudness = legacy.dynamicLoudness;
        }
        if (["natural", "balanced", "vivid"].includes(legacy.autoIntensity)) {
          migrated.autoIntensity = legacy.autoIntensity;
        }
        if (["auto", "headphones", "speakers", "small_speakers"].includes(legacy.outputMode)) {
          migrated.outputMode = legacy.outputMode;
        }
        return migrated;
      }
      const v3Raw = localStorage.getItem(LEGACY_V3_KEY) || localStorage.getItem(LEGACY_V2_KEY);
      if (v3Raw) {
        const legacy = JSON.parse(v3Raw);
        const migrated = defaultConfig("auto");
        migrated.bypassed = Boolean(legacy.bypassed);
        const legacyPreamp = Number(legacy.preampDb);
        migrated.preampDb =
          Number.isFinite(legacyPreamp) && legacyPreamp < -2.0
            ? clamp(legacyPreamp, -12.0, 0.0, 0.0)
            : 0.0;
        return migrated;
      }
      return defaultConfig("auto");
    }
    const parsed = JSON.parse(raw);
    const mode = SPATIAL_PRESETS[parsed.spatialMode] ? parsed.spatialMode : "auto";
    const def = defaultConfig(mode);
    const intensity = ["natural", "balanced", "vivid"].includes(parsed.autoIntensity)
      ? parsed.autoIntensity
      : "balanced";
    const outputMode = ["auto", "headphones", "speakers", "small_speakers"].includes(parsed.outputMode)
      ? parsed.outputMode
      : "auto";
    const engineMode = ["rust_shared", "rust_exclusive", "webview"].includes(parsed.engineMode)
      ? parsed.engineMode
      : def.engineMode;
    const crossfadeSec = [0, 2, 3, 5, 8].includes(Number(parsed.crossfadeSec))
      ? Number(parsed.crossfadeSec)
      : def.crossfadeSec;
    const enhancementMode = ["auto", "bass_rich", "vocal_clarity", "studio_master", "off"].includes(
      parsed.enhancementMode
    )
      ? parsed.enhancementMode
      : "auto";
    const spatialEngine = ["auto", "studio_nearfield", "cinema_wide", "concert_hall", "off"].includes(
      parsed.spatialEngine
    )
      ? parsed.spatialEngine
      : "auto";
    const dspEngineStyle = ["studio", "reference"].includes(parsed.dspEngineStyle)
      ? parsed.dspEngineStyle
      : "studio";
    const rawTaste = parsed.taste || {};
    const tastePreset = ["harman", "reference", "warm", "vivid", "custom"].includes(rawTaste.preset)
      ? rawTaste.preset
      : "harman";
    const taste = {
      preset: tastePreset,
      bassBiasDb: clamp(rawTaste.bassBiasDb, -3, 3, 0),
      vocalBiasDb: clamp(rawTaste.vocalBiasDb, -2.5, 2.5, 0),
      trebleTiltDb: clamp(rawTaste.trebleTiltDb, -3, 3, 0),
      stageBias: clamp(rawTaste.stageBias, -0.25, 0.25, 0),
      calibrated: Boolean(rawTaste.calibrated),
    };
    const autoeqBands = Array.isArray(parsed.autoeqBands)
      ? parsed.autoeqBands
          .slice(0, 10)
          .filter((b) => Number.isFinite(Number(b?.freq)) && Number.isFinite(Number(b?.gainDb)))
          .map((b) => ({
            freq: clamp(b.freq, 20, 20000, 1000),
            gainDb: clamp(b.gainDb, -15, 15, 0),
            q: clamp(b.q, 0.25, 12, 1.0),
          }))
      : [];
    return {
      engineMode,
      spatialMode: mode,
      bypassed: Boolean(parsed.bypassed),
      preampDb: clamp(parsed.preampDb, -12.0, 0.0, def.preampDb),
      width: clamp(parsed.width, 0.8, 2.0, def.width),
      sideAirDb: clamp(parsed.sideAirDb, 0, 5.0, def.sideAirDb),
      subPunch: clamp(parsed.subPunch, 0, 1.0, def.subPunch),
      airSilk: clamp(parsed.airSilk, 0, 0.6, def.airSilk),
      ambience: clamp(parsed.ambience, 0, 0.65, def.ambience),
      crossfeed: clamp(parsed.crossfeed, 0, 0.6, def.crossfeed),
      normalizeLoudness:
        typeof parsed.normalizeLoudness === "boolean" ? parsed.normalizeLoudness : true,
      dynamicLoudness:
        typeof parsed.dynamicLoudness === "boolean" ? parsed.dynamicLoudness : true,
      rawStream:
        typeof parsed.rawStream === "boolean" ? parsed.rawStream : true,
      smartApoYield:
        typeof parsed.smartApoYield === "boolean" ? parsed.smartApoYield : true,
      enhancementMode,
      enhancementStrength: clamp(parsed.enhancementStrength, 0.0, 1.0, 0.65),
      spatialEngine,
      spatialDepth: clamp(parsed.spatialDepth, 0.0, 1.0, 0.6),
      dspEngineStyle,
      taste,
      autoeqEnabled: Boolean(parsed.autoeqEnabled) && autoeqBands.length > 0,
      autoeqName: typeof parsed.autoeqName === "string" ? parsed.autoeqName.slice(0, 48) : null,
      autoeqPreampDb: clamp(parsed.autoeqPreampDb, -15, 0, 0),
      autoeqBands,
      autoIntensity: intensity,
      outputMode,
      crossfadeSec,
      eqPreset:
        parsed.eqPreset === "atmos"
          ? "spatial_3d"
          : parsed.eqPreset === "dts_punch"
            ? "wide_punch"
            : parsed.eqPreset || def.eqPreset,
      eqGains:
        Array.isArray(parsed.eqGains) && parsed.eqGains.length === EQ_FREQUENCIES.length
          ? parsed.eqGains.map((v) => clamp(v, -12, 12, 0))
          : def.eqGains,
    };
  } catch {
    return defaultConfig("auto");
  }
}

function buildSubHarmonicCurve(samples = 1024) {
  const curve = new Float32Array(samples);
  const norm = Math.tanh(1.64);
  for (let i = 0; i < samples; i++) {
    const x = (i * 2) / (samples - 1) - 1;
    curve[i] = (Math.tanh(1.5 * x + 0.14 * x * x) / norm) * 0.9;
  }
  return curve;
}

function buildAirHarmonicCurve(samples = 1024) {
  const curve = new Float32Array(samples);
  for (let i = 0; i < samples; i++) {
    const x = (i * 2) / (samples - 1) - 1;
    curve[i] = Math.tanh(1.25 * x) * 0.78;
  }
  return curve;
}

function buildSoftCeilingCurve(samples = 2048) {
  const curve = new Float32Array(samples);
  const knee = 0.78;
  const ceiling = 0.86;
  const headroom = ceiling - knee;
  for (let i = 0; i < samples; i++) {
    const x = (i * 2) / (samples - 1) - 1;
    const abs = Math.abs(x);
    if (abs <= knee) {
      curve[i] = x;
    } else {
      const sign = x < 0 ? -1 : 1;
      curve[i] = sign * (knee + headroom * Math.tanh((abs - knee) / headroom));
    }
  }
  return curve;
}

function buildBinauralImpulse(ctx, durationMs, decay) {
  const sr = ctx.sampleRate || 48000;
  const len = Math.max(256, Math.floor((sr * durationMs) / 1000));
  const buffer = ctx.createBuffer(2, len, sr);
  const left = buffer.getChannelData(0);
  const right = buffer.getChannelData(1);

  let seed = 133742;
  const rand = () => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return (seed / 0xffffffff) * 2 - 1;
  };

  const earlyTaps = [
    { ms: 4.5, l: 0.28, r: 0.08 },
    { ms: 7.8, l: 0.07, r: 0.25 },
    { ms: 12.2, l: 0.21, r: -0.1 },
    { ms: 17.5, l: -0.09, r: 0.19 },
    { ms: 24.0, l: 0.16, r: 0.11 },
    { ms: 33.4, l: -0.11, r: 0.14 },
    { ms: 44.8, l: 0.11, r: -0.09 },
  ];
  for (const tap of earlyTaps) {
    const pos = Math.floor((tap.ms / 1000) * sr);
    if (pos < len) {
      left[pos] += tap.l;
      right[pos] += tap.r;
    }
  }

  let lpL = 0;
  let lpR = 0;
  const skipSamples = Math.floor(0.005 * sr);
  for (let i = skipSamples; i < len; i++) {
    const t = (i - skipSamples) / Math.max(1, len - skipSamples);
    const env = Math.pow(1 - t, decay) * 0.068;
    lpL = lpL * 0.58 + rand() * 0.42;
    lpR = lpR * 0.58 + rand() * 0.42;
    left[i] += lpL * env;
    right[i] += lpR * env;
  }

  let sumSq = 0;
  for (let i = 0; i < len; i++) {
    sumSq += left[i] * left[i] + right[i] * right[i];
  }
  const scale = 0.78 / Math.sqrt(Math.max(sumSq / 2, 1e-6));
  for (let i = 0; i < len; i++) {
    left[i] *= scale;
    right[i] *= scale;
  }

  return buffer;
}

export class TerminusAudioDSP {
  constructor() {
    this.config = loadConfig();
    this.ctx = null;
    this.source = null;
    this.preAnalyserL = null;
    this.preAnalyserR = null;
    this.analyser = null;
    this.bypassGain = null;
    this.dspOutGain = null;
    this.inputTrim = null;
    this.subProtectHpf = null;
    this.eqNodes = [];
    this.isoLowShelf = null;
    this.isoHighShelf = null;
    this.sideAirFilter = null;
    this.sideGain = null;
    this.subExciterGain = null;
    this.airExciterGain = null;
    this.cfDirectL = null;
    this.cfDirectR = null;
    this.cfGainL = null;
    this.cfGainR = null;
    this.dryGain = null;
    this.wetGain = null;
    this.revPreDelay = null;
    this.convolver = null;
    this.loudnessGainNode = null;
    this.limiterBus = null;
    this.workletLimiter = null;
    this.workletReady = false;
    this.workletMeter = { truePeakDb: -60, reductionDb: 0 };
    this.safetyLimiter = null;
    this.softCeiling = null;
    this.outputPreamp = null;
    this.masterVolumeGain = null;

    this.masterVolume = 0.85;
    this.masterMuted = false;
    this.lastAutoHeadroomDb = this.computeAutoHeadroomDb();
    this.peakBuf = new Float32Array(1024);
    this.irCache = new Map();
    this.idleSuspendTimer = null;

    // Auto Adaptive Mastering state
    this.detectedDevice = {
      formFactor: "unknown",
      deviceName: "Detecting…",
      platform: "windows",
      endpointId: "",
      connectionType: "unknown",
      hardwareVendor: null,
      usbVidPid: null,
      apoVendors: [],
      hasEfxOemApo: false,
      sysfxEnabled: false,
    };
    this.activeDeviceKey = null;
    this.activeAutoProfile = null;
    this.currentTrackMeta = { videoId: null, title: null, artist: null, loudnessDb: null };
    this.mirTimer = null;
    this.mirFrames = 0;
    this.mirSmooth = null;
    this.hasPrevRatios = false;
    this.lastSolveAt = 0;
    this.solveInFlight = false;
    this.trackSeq = 0;
    this.onAutoProfileUpdate = null;
    this.onNativeSync = null;
    this.onDeviceProfileSwitch = null;

    // Reusable typed buffers for zero-GC MIR ticks
    this.mirMagL = new Float32Array(1024);
    this.mirMagR = new Float32Array(1024);
    this.mirTimeL = new Float32Array(2048);
    this.mirTimeR = new Float32Array(2048);
    this.mirBandBounds = [20, 60, 180, 450, 2000, 5000, 10000, 18000];
    this.mirBandE = new Float64Array(7);
    this.mirRatios = new Float64Array(7);
    this.mirPrevRatios = new Float64Array(7);

    // Phase 2 Native Pure-Rust WASAPI Engine telemetry
    this.nativeTelemetry = {
      available: false,
      wasapiModeActive: "idle",
      wasapiModeRequested: "shared",
      outputSampleRate: 48000,
      outputBitDepth: 32,
      outputIsFloat: true,
      deviceName: "Default Audio Output",
      statusNote: null,
      rawStreamActive: false,
      windowsEffectsActive: 0,
      endpointId: "",
      connectionType: "unknown",
      hardwareVendor: null,
      apoVendors: [],
      sysfxEnabled: false,
      windowsEffectTypes: [],
      apoYieldActive: false,
      apoYieldSpatial: false,
      apoYieldEq: false,
      apoYieldVendor: null,
      apoYieldReason: null,
      prescanSource: null,
      measuredLufs: null,
      enhancementActive: "off",
      spatialActive: "off",
      dynEqMudDb: 0,
      dynEqVocalDb: 0,
      dynEqSibilanceDb: 0,
      dspEngineStyle: "studio",
      autoeqActive: false,
      truePeakDb: -60,
      reductionDb: 0,
      autoHeadroomDb: 0,
      crossfadeSec: 3,
    };
    this.nativeSyncTimer = null;
  }

  setCrossfadeSec(sec) {
    const allowed = [0, 2, 3, 5, 8];
    const v = allowed.includes(Number(sec)) ? Number(sec) : 3;
    this.config.crossfadeSec = v;
    this.save();
    fetch("/api/engine/crossfade", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ seconds: v }),
    }).catch(() => {});
  }

  isNativeEngine() {
    return this.config.engineMode !== "webview";
  }

  getNativeDspPayload() {
    const c = this.config;
    return {
      spatialMode: c.spatialMode,
      bypassed: Boolean(c.bypassed),
      preampDb: clamp(c.preampDb, -12.0, 0.0, 0.0),
      width: clamp(c.width, 0.8, 2.0, 1.26),
      sideAirDb: clamp(c.sideAirDb ?? 1.6, 0.0, 5.0, 1.6),
      subPunch: clamp(c.subPunch ?? 0.1, 0.0, 1.0, 0.1),
      airSilk: clamp(c.airSilk ?? 0.16, 0.0, 0.6, 0.16),
      ambience: clamp(c.ambience ?? 0.12, 0.0, 0.65, 0.12),
      crossfeed: clamp(c.crossfeed ?? 0.14, 0.0, 0.6, 0.14),
      normalizeLoudness: Boolean(c.normalizeLoudness),
      dynamicLoudness: Boolean(c.dynamicLoudness),
      rawStream: Boolean(c.rawStream ?? true),
      smartApoYield: Boolean(c.smartApoYield ?? true),
      enhancementMode: c.enhancementMode || "auto",
      enhancementStrength: clamp(c.enhancementStrength, 0.0, 1.0, 0.65),
      spatialEngine: c.spatialEngine || "auto",
      spatialDepth: clamp(c.spatialDepth, 0.0, 1.0, 0.6),
      dspEngineStyle: c.dspEngineStyle === "reference" ? "reference" : "studio",
      taste: {
        preset: c.taste?.preset || "harman",
        bassBiasDb: clamp(c.taste?.bassBiasDb, -3, 3, 0),
        vocalBiasDb: clamp(c.taste?.vocalBiasDb, -2.5, 2.5, 0),
        trebleTiltDb: clamp(c.taste?.trebleTiltDb, -3, 3, 0),
        stageBias: clamp(c.taste?.stageBias, -0.25, 0.25, 0),
        calibrated: Boolean(c.taste?.calibrated),
      },
      autoeqEnabled: Boolean(c.autoeqEnabled) && Array.isArray(c.autoeqBands) && c.autoeqBands.length > 0,
      autoeqName: c.autoeqName || null,
      autoeqPreampDb: clamp(c.autoeqPreampDb, -15, 0, 0),
      autoeqBands: Array.isArray(c.autoeqBands) ? c.autoeqBands.slice(0, 10) : [],
      autoIntensity: c.autoIntensity || "balanced",
      outputMode: c.outputMode || "auto",
      eqGains: Array.isArray(c.eqGains) && c.eqGains.length === 10
        ? c.eqGains.map((v) => clamp(v, -12, 12, 0))
        : [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    };
  }

  syncToNativeEngine(immediate = false) {
    if (!this.isNativeEngine()) return;
    if (this.nativeSyncTimer !== null) {
      clearTimeout(this.nativeSyncTimer);
      this.nativeSyncTimer = null;
    }
    const push = () => {
      fetch("/api/engine/dsp", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(this.getNativeDspPayload()),
      }).catch(() => {});
      this.onNativeSync?.();
    };
    if (immediate) {
      push();
    } else {
      this.nativeSyncTimer = setTimeout(() => {
        this.nativeSyncTimer = null;
        push();
      }, 25);
    }
  }

  setEngineMode(mode) {
    if (!["rust_shared", "rust_exclusive", "webview"].includes(mode)) return;
    this.config.engineMode = mode;
    this.save();
    if (mode !== "webview") {
      this.stopMirLoop();
      this.scheduleIdleSuspend(100);
      const wasapiMode = mode === "rust_exclusive" ? "exclusive" : "shared";
      fetch("/api/engine/wasapi-mode", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ mode: wasapiMode }),
      }).catch(() => {});
      this.syncToNativeEngine(true);
    }
  }

  applyNativeSnapshot(snap) {
    if (!snap) return;
    this.nativeTelemetry = {
      available: Boolean(snap.available),
      wasapiModeActive: snap.wasapiModeActive || "idle",
      wasapiModeRequested: snap.wasapiModeRequested || "shared",
      outputSampleRate: Number(snap.outputSampleRate) || 48000,
      outputBitDepth: Number(snap.outputBitDepth) || 32,
      outputIsFloat: Boolean(snap.outputIsFloat),
      deviceName: snap.deviceName || this.detectedDevice.deviceName,
      statusNote: snap.statusNote || null,
      rawStreamActive: Boolean(snap.rawStreamActive),
      windowsEffectsActive: Number(snap.windowsEffectsActive) || 0,
      endpointId: typeof snap.endpointId === "string" ? snap.endpointId : "",
      connectionType: typeof snap.connectionType === "string" ? snap.connectionType : "unknown",
      hardwareVendor: snap.hardwareVendor || null,
      apoVendors: Array.isArray(snap.apoVendors) ? snap.apoVendors : [],
      sysfxEnabled: Boolean(snap.sysfxEnabled),
      windowsEffectTypes: Array.isArray(snap.windowsEffectTypes) ? snap.windowsEffectTypes : [],
      apoYieldActive: Boolean(snap.apoYieldActive),
      apoYieldSpatial: Boolean(snap.apoYieldSpatial),
      apoYieldEq: Boolean(snap.apoYieldEq),
      apoYieldVendor: snap.apoYieldVendor || null,
      apoYieldReason: snap.apoYieldReason || null,
      prescanSource: snap.prescanSource || null,
      measuredLufs: Number.isFinite(snap.measuredLufs) ? Number(snap.measuredLufs) : null,
      enhancementActive: snap.enhancementActive || "off",
      spatialActive: snap.spatialActive || "off",
      dynEqMudDb: Number.isFinite(snap.dynEqMudDb) ? Number(snap.dynEqMudDb) : 0,
      dynEqVocalDb: Number.isFinite(snap.dynEqVocalDb) ? Number(snap.dynEqVocalDb) : 0,
      dynEqSibilanceDb: Number.isFinite(snap.dynEqSibilanceDb) ? Number(snap.dynEqSibilanceDb) : 0,
      dspEngineStyle: snap.dspEngineStyle || "studio",
      autoeqActive: Boolean(snap.autoeqActive),
      truePeakDb: Number.isFinite(snap.truePeakDb) ? snap.truePeakDb : -60,
      reductionDb: Number.isFinite(snap.reductionDb) ? snap.reductionDb : 0,
      autoHeadroomDb: Number.isFinite(snap.autoHeadroomDb) ? snap.autoHeadroomDb : 0,
      crossfadeSec: Number.isFinite(snap.crossfadeSec) ? snap.crossfadeSec : this.config.crossfadeSec,
    };
    if (snap.formFactor) {
      this.syncDetectedDevice({
        formFactor: snap.formFactor,
        deviceName: snap.deviceName || this.detectedDevice.deviceName,
        platform: this.detectedDevice.platform || "windows",
        endpointId: snap.endpointId ?? this.detectedDevice.endpointId,
        connectionType: snap.connectionType || this.detectedDevice.connectionType,
        hardwareVendor: snap.hardwareVendor ?? this.detectedDevice.hardwareVendor,
        apoVendors: Array.isArray(snap.apoVendors) ? snap.apoVendors : this.detectedDevice.apoVendors,
        sysfxEnabled: typeof snap.sysfxEnabled === "boolean" ? snap.sysfxEnabled : this.detectedDevice.sysfxEnabled,
      });
    }
    this.lastAutoHeadroomDb = this.nativeTelemetry.autoHeadroomDb;
    if (this.config.spatialMode === "auto") {
      this.activeAutoProfile = snap.autoProfile || null;
    }
  }

  getActiveEqGains() {
    if (this.config.spatialMode === "auto" && this.activeAutoProfile?.eqGains?.length === 10) {
      return this.activeAutoProfile.eqGains;
    }
    return this.config.eqGains || [];
  }

  computeAutoHeadroomDb() {
    if (this.config.spatialMode === "auto") {
      return 0.0;
    }
    const isDirect = this.config.spatialMode === "direct";
    const gains = this.config.eqGains || [];
    let maxEq = 0;
    let posEqSum = 0;
    for (const g of gains) {
      if (g > 0) {
        if (g > maxEq) maxEq = g;
        posEqSum += g;
      }
    }
    const posEqAvg = posEqSum / 10;
    const width = isDirect ? 1.0 : this.config.width;
    const sideAirDb = isDirect ? 0.0 : (this.config.sideAirDb ?? 0);
    const subPunch = isDirect ? 0.0 : (this.config.subPunch ?? 0);
    const airSilk = isDirect ? 0.0 : (this.config.airSilk ?? 0);
    const ambience = isDirect ? 0.0 : (this.config.ambience ?? 0);
    const stagePenalty = isDirect
      ? 0
      : Math.max(0, width - 1.0) * 1.5 +
        sideAirDb * 0.22 +
        subPunch * 2.4 +
        airSilk * 1.2 +
        ambience * 2.0;
    return clamp(-3.2 - maxEq * 0.52 - posEqAvg * 0.42 - stagePenalty, -16.0, -2.8, -3.2);
  }

  cancelIdleSuspend() {
    if (this.idleSuspendTimer !== null) {
      clearTimeout(this.idleSuspendTimer);
      this.idleSuspendTimer = null;
    }
  }

  resumeIfNeeded() {
    this.cancelIdleSuspend();
    if (this.ctx && this.ctx.state === "suspended") {
      this.ctx.resume().catch(() => {});
    }
    this.startMirLoop();
  }

  scheduleIdleSuspend(delayMs = 5000) {
    this.cancelIdleSuspend();
    this.stopMirLoop();
    if (!this.ctx || this.ctx.state !== "running") return;
    this.idleSuspendTimer = setTimeout(() => {
      this.idleSuspendTimer = null;
      if (this.ctx && this.ctx.state === "running") {
        this.ctx.suspend().catch(() => {});
      }
    }, delayMs);
  }

  getOutputSampleRate() {
    if (this.isNativeEngine()) {
      return this.nativeTelemetry.outputSampleRate || 48000;
    }
    return this.ctx?.sampleRate || 48000;
  }

  getDeviceProfileKey(dev) {
    if (!dev) return null;
    const ep = String(dev.endpointId || "").trim();
    if (ep) return ep.toLowerCase();
    const name = String(dev.deviceName || "").trim().toLowerCase();
    if (!name || name === "detecting…" || name === "default audio output") return null;
    return `name:${name}`;
  }

  extractDeviceProfile(cfg = this.config) {
    return {
      spatialMode: cfg.spatialMode,
      bypassed: Boolean(cfg.bypassed),
      preampDb: clamp(cfg.preampDb, -12.0, 0.0, 0.0),
      width: clamp(cfg.width, 0.8, 2.0, 1.26),
      sideAirDb: clamp(cfg.sideAirDb ?? 1.6, 0.0, 5.0, 1.6),
      subPunch: clamp(cfg.subPunch ?? 0.1, 0.0, 1.0, 0.1),
      airSilk: clamp(cfg.airSilk ?? 0.16, 0.0, 0.6, 0.16),
      ambience: clamp(cfg.ambience ?? 0.12, 0.0, 0.65, 0.12),
      crossfeed: clamp(cfg.crossfeed ?? 0.14, 0.0, 0.6, 0.14),
      normalizeLoudness: Boolean(cfg.normalizeLoudness),
      dynamicLoudness: Boolean(cfg.dynamicLoudness),
      rawStream: Boolean(cfg.rawStream ?? true),
      smartApoYield: Boolean(cfg.smartApoYield ?? true),
      enhancementMode: cfg.enhancementMode || "auto",
      enhancementStrength: clamp(cfg.enhancementStrength, 0.0, 1.0, 0.65),
      spatialEngine: cfg.spatialEngine || "auto",
      spatialDepth: clamp(cfg.spatialDepth, 0.0, 1.0, 0.6),
      dspEngineStyle: cfg.dspEngineStyle === "reference" ? "reference" : "studio",
      taste: {
        preset: cfg.taste?.preset || "harman",
        bassBiasDb: clamp(cfg.taste?.bassBiasDb, -3, 3, 0),
        vocalBiasDb: clamp(cfg.taste?.vocalBiasDb, -2.5, 2.5, 0),
        trebleTiltDb: clamp(cfg.taste?.trebleTiltDb, -3, 3, 0),
        stageBias: clamp(cfg.taste?.stageBias, -0.25, 0.25, 0),
        calibrated: Boolean(cfg.taste?.calibrated),
      },
      autoeqEnabled: Boolean(cfg.autoeqEnabled) && Array.isArray(cfg.autoeqBands) && cfg.autoeqBands.length > 0,
      autoeqName: cfg.autoeqName || null,
      autoeqPreampDb: clamp(cfg.autoeqPreampDb, -15, 0, 0),
      autoeqBands: Array.isArray(cfg.autoeqBands) ? cfg.autoeqBands.slice(0, 10) : [],
      autoIntensity: cfg.autoIntensity || "balanced",
      outputMode: cfg.outputMode || "auto",
      eqPreset: cfg.eqPreset || "flat",
      eqGains: Array.isArray(cfg.eqGains) && cfg.eqGains.length === EQ_FREQUENCIES.length
        ? cfg.eqGains.map((v) => clamp(v, -12, 12, 0))
        : [...EQ_PRESETS.flat.gains],
    };
  }

  readAllDeviceProfiles() {
    try {
      const raw = localStorage.getItem(DEVICE_PROFILES_KEY);
      if (!raw) return {};
      const parsed = JSON.parse(raw);
      return parsed && typeof parsed === "object" ? parsed : {};
    } catch {
      return {};
    }
  }

  saveDeviceProfile(key, cfg = this.config) {
    if (!key) return;
    try {
      const all = this.readAllDeviceProfiles();
      all[key] = this.extractDeviceProfile(cfg);
      localStorage.setItem(DEVICE_PROFILES_KEY, JSON.stringify(all));
    } catch {
      // Ignore storage quota errors
    }
  }

  applyStoredDeviceProfile(profile) {
    const keepEngine = this.config.engineMode;
    const keepCrossfade = this.config.crossfadeSec;
    const base = defaultConfig("auto");
    const merged = profile ? { ...base, ...profile } : base;
    merged.engineMode = keepEngine;
    merged.crossfadeSec = keepCrossfade;
    const mode = SPATIAL_PRESETS[merged.spatialMode] ? merged.spatialMode : "auto";
    merged.spatialMode = mode;
    merged.smartApoYield = typeof merged.smartApoYield === "boolean" ? merged.smartApoYield : true;
    merged.rawStream = typeof merged.rawStream === "boolean" ? merged.rawStream : true;
    merged.autoeqBands = Array.isArray(merged.autoeqBands) ? merged.autoeqBands.slice(0, 10) : [];
    merged.autoeqEnabled = Boolean(merged.autoeqEnabled) && merged.autoeqBands.length > 0;
    merged.eqGains = Array.isArray(merged.eqGains) && merged.eqGains.length === EQ_FREQUENCIES.length
      ? merged.eqGains.map((v) => clamp(v, -12, 12, 0))
      : [...EQ_PRESETS.flat.gains];
    this.config = merged;
  }

  syncDetectedDevice(info) {
    if (!info || !info.formFactor) return false;
    const prevKey = this.activeDeviceKey;
    const nextDev = {
      formFactor: info.formFactor,
      deviceName: info.deviceName || "Default Audio Output",
      platform: info.platform || "windows",
      endpointId: typeof info.endpointId === "string" ? info.endpointId : "",
      connectionType: typeof info.connectionType === "string" ? info.connectionType : "unknown",
      hardwareVendor: info.hardwareVendor || null,
      usbVidPid: info.usbVidPid || null,
      apoVendors: Array.isArray(info.apoVendors) ? info.apoVendors : [],
      hasEfxOemApo: Boolean(info.hasEfxOemApo),
      sysfxEnabled: Boolean(info.sysfxEnabled),
    };
    this.detectedDevice = nextDev;
    const nextKey = this.getDeviceProfileKey(nextDev);
    if (!nextKey) return false;

    if (!prevKey) {
      this.activeDeviceKey = nextKey;
      const saved = this.readAllDeviceProfiles()[nextKey];
      if (saved) {
        this.applyStoredDeviceProfile(saved);
        this.save();
        if (this.isNativeEngine()) this.syncToNativeEngine(true);
        else this.applyAll(false);
        return true;
      }
      this.saveDeviceProfile(nextKey, this.config);
      return false;
    }

    if (prevKey !== nextKey) {
      this.saveDeviceProfile(prevKey, this.config);
      this.activeDeviceKey = nextKey;
      const saved = this.readAllDeviceProfiles()[nextKey];
      this.applyStoredDeviceProfile(saved || null);
      this.save();
      if (this.isNativeEngine()) this.syncToNativeEngine(true);
      else this.applyAll(false);
      this.onDeviceProfileSwitch?.(nextDev, Boolean(saved));
      return true;
    }
    return false;
  }

  save() {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(this.config));
      if (this.activeDeviceKey) {
        this.saveDeviceProfile(this.activeDeviceKey, this.config);
      }
    } catch {
      // Ignore storage quota errors
    }
  }

  setDetectedOutputDevice(info) {
    if (!info || !info.formFactor) return;
    const prevFf = this.detectedDevice.formFactor;
    const switched = this.syncDetectedDevice(info);
    if (!switched && prevFf !== info.formFactor && this.config.spatialMode === "auto" && this.config.outputMode === "auto") {
      this.requestAutoProfileSolve(true);
    }
    this.onAutoProfileUpdate?.(this.activeAutoProfile);
  }

  notifyTrackChange(track, loudnessDb = null) {
    const vid = track?.videoId || null;
    const nextLoud = Number.isFinite(Number(loudnessDb)) ? Number(loudnessDb) : null;
    if (vid && vid === this.currentTrackMeta.videoId) {
      if (nextLoud !== null && nextLoud !== this.currentTrackMeta.loudnessDb) {
        this.currentTrackMeta.loudnessDb = nextLoud;
        if (this.config.normalizeLoudness) {
          this.applyLoudnessGainImmediate(nextLoud);
        }
        if (this.config.spatialMode === "auto") {
          this.requestAutoProfileSolve(true);
        }
      }
      return;
    }

    this.trackSeq++;
    this.currentTrackMeta = {
      videoId: vid,
      title: track?.title || null,
      artist: (track?.artists || []).map((a) => a.name).join(", ") || null,
      loudnessDb: nextLoud,
    };
    this.mirFrames = 0;
    this.mirSmooth = null;
    this.hasPrevRatios = false;
    this.lastSolveAt = 0;
    this.activeAutoProfile = null;
    if (this.config.normalizeLoudness) {
      this.applyLoudnessGainImmediate(nextLoud);
    }
    this.startMirLoop();
    this.onAutoProfileUpdate?.(null);
  }

  notifySeek() {
    if (this.config.spatialMode !== "auto" || this.config.bypassed) return;
    this.mirFrames = 0;
    this.mirSmooth = null;
    this.hasPrevRatios = false;
  }

  applyLoudnessGainImmediate(loudnessDb) {
    if (!this.ctx || !this.loudnessGainNode) return;
    const gainDb =
      this.config.normalizeLoudness && Number.isFinite(loudnessDb)
        ? clamp(-loudnessDb * 0.65, -6.0, 2.5, 0)
        : 0.0;
    this.loudnessGainNode.gain.setTargetAtTime(dbToLinear(gainDb), this.ctx.currentTime, 0.65);
  }

  attachMediaElement(audioEl) {
    this.cancelIdleSuspend();
    if (this.ctx) {
      if (this.ctx.state === "suspended") {
        this.ctx.resume().catch(() => {});
      }
      this.startMirLoop();
      return this.analyser;
    }

    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return null;

    const ctx = new Ctx({ latencyHint: "playback" });
    this.ctx = ctx;

    audioEl.volume = 1.0;
    const source = ctx.createMediaElementSource(audioEl);
    this.source = source;

    // 0. Pre-EQ Raw Stereo MIR Tap (untouched signal -> zero feedback loop!)
    const preSplit = ctx.createChannelSplitter(2);
    const preAnalyserL = ctx.createAnalyser();
    const preAnalyserR = ctx.createAnalyser();
    preAnalyserL.fftSize = 2048;
    preAnalyserR.fftSize = 2048;
    preAnalyserL.smoothingTimeConstant = 0.45;
    preAnalyserR.smoothingTimeConstant = 0.45;
    source.connect(preSplit);
    preSplit.connect(preAnalyserL, 0);
    preSplit.connect(preAnalyserR, 1);
    this.preAnalyserL = preAnalyserL;
    this.preAnalyserR = preAnalyserR;

    // 1. Clean A/B bypass + Auto-headroom trim + Sub-excursion protection HPF
    const bypassGain = ctx.createGain();
    const inputTrim = ctx.createGain();
    const initialHeadroomDb = this.computeAutoHeadroomDb();
    this.lastAutoHeadroomDb = initialHeadroomDb;
    inputTrim.gain.value = dbToLinear(initialHeadroomDb);

    const subProtectHpf = ctx.createBiquadFilter();
    subProtectHpf.type = "highpass";
    subProtectHpf.frequency.value = 20;
    subProtectHpf.Q.value = 0.707;

    const dspOutGain = ctx.createGain();
    this.bypassGain = bypassGain;
    this.inputTrim = inputTrim;
    this.subProtectHpf = subProtectHpf;
    this.dspOutGain = dspOutGain;

    // 2. 10-band Parametric Equalizer (musical Q = 1.15)
    this.eqNodes = EQ_FREQUENCIES.map((freq, idx) => {
      const f = ctx.createBiquadFilter();
      f.type = idx === 0 ? "lowshelf" : idx === EQ_FREQUENCIES.length - 1 ? "highshelf" : "peaking";
      f.frequency.value = freq;
      f.Q.value = 1.15;
      f.gain.value = this.getActiveEqGains()[idx] || 0;
      return f;
    });

    source.connect(inputTrim);
    inputTrim.connect(subProtectHpf);
    let eqOut = subProtectHpf;
    for (const eq of this.eqNodes) {
      eqOut.connect(eq);
      eqOut = eq;
    }

    // 2b. ISO 226:2023 Dynamic Equal-Loudness Compensation (linked to master volume)
    const isoLowShelf = ctx.createBiquadFilter();
    isoLowShelf.type = "lowshelf";
    isoLowShelf.frequency.value = 75;
    isoLowShelf.gain.value = 0;
    const isoHighShelf = ctx.createBiquadFilter();
    isoHighShelf.type = "highshelf";
    isoHighShelf.frequency.value = 10500;
    isoHighShelf.gain.value = 0;
    this.isoLowShelf = isoLowShelf;
    this.isoHighShelf = isoHighShelf;
    eqOut.connect(isoLowShelf);
    isoLowShelf.connect(isoHighShelf);
    eqOut = isoHighShelf;

    // 3. Phase-Coherent M/S Soundstage Matrix (Side high-passed >130 Hz)
    const stageSum = ctx.createGain();
    stageSum.gain.value = 1.0;

    const msSplit = ctx.createChannelSplitter(2);
    const msMerge = ctx.createChannelMerger(2);
    const midSum = ctx.createGain();
    midSum.gain.value = 0.5;
    const invR = ctx.createGain();
    invR.gain.value = -1;
    const sideSum = ctx.createGain();
    sideSum.gain.value = 0.5;

    const sideBassHpf = ctx.createBiquadFilter();
    sideBassHpf.type = "highpass";
    sideBassHpf.frequency.value = 130;
    sideBassHpf.Q.value = 0.707;

    const sideAirFilter = ctx.createBiquadFilter();
    sideAirFilter.type = "highshelf";
    sideAirFilter.frequency.value = 3500;
    const sideGain = ctx.createGain();
    const sideNeg = ctx.createGain();
    sideNeg.gain.value = -1;

    this.sideAirFilter = sideAirFilter;
    this.sideGain = sideGain;

    eqOut.connect(msSplit);
    msSplit.connect(midSum, 0);
    msSplit.connect(midSum, 1);

    msSplit.connect(sideSum, 0);
    msSplit.connect(invR, 1);
    invR.connect(sideSum);
    sideSum.connect(sideBassHpf);
    sideBassHpf.connect(sideAirFilter);
    sideAirFilter.connect(sideGain);
    sideGain.connect(sideNeg);

    midSum.connect(msMerge, 0, 0);
    sideGain.connect(msMerge, 0, 0);
    midSum.connect(msMerge, 0, 1);
    sideNeg.connect(msMerge, 0, 1);
    msMerge.connect(stageSum);

    // 4. Parallel Sub-Bass Harmonic Exciter (Missing-Fundamental)
    const subLpf = ctx.createBiquadFilter();
    subLpf.type = "lowpass";
    subLpf.frequency.value = 95;
    subLpf.Q.value = 0.707;
    const subShaper = ctx.createWaveShaper();
    subShaper.curve = buildSubHarmonicCurve();
    subShaper.oversample = "2x";
    const subHpf = ctx.createBiquadFilter();
    subHpf.type = "highpass";
    subHpf.frequency.value = 55;
    const subBandLpf = ctx.createBiquadFilter();
    subBandLpf.type = "lowpass";
    subBandLpf.frequency.value = 230;
    const subExciterGain = ctx.createGain();
    this.subExciterGain = subExciterGain;

    eqOut.connect(subLpf);
    subLpf.connect(subShaper);
    subShaper.connect(subHpf);
    subHpf.connect(subBandLpf);
    subBandLpf.connect(subExciterGain);
    subExciterGain.connect(stageSum);

    // 5. Parallel High-Frequency Air & Silk Harmonic Exciter
    const airHpf = ctx.createBiquadFilter();
    airHpf.type = "highpass";
    airHpf.frequency.value = 5500;
    airHpf.Q.value = 0.707;
    const airShaper = ctx.createWaveShaper();
    airShaper.curve = buildAirHarmonicCurve();
    airShaper.oversample = "2x";
    const airExciterGain = ctx.createGain();
    this.airExciterGain = airExciterGain;

    eqOut.connect(airHpf);
    airHpf.connect(airShaper);
    airShaper.connect(airExciterGain);
    airExciterGain.connect(stageSum);

    // 6. Energy-Conserving Bauer Headphone Crossfeed (ITD 0.3ms + ILD 700Hz; auto 0 on speakers)
    const cfSplit = ctx.createChannelSplitter(2);
    const cfMerge = ctx.createChannelMerger(2);
    const cfDirectL = ctx.createGain();
    const cfDirectR = ctx.createGain();
    const cfLpfL = ctx.createBiquadFilter();
    cfLpfL.type = "lowpass";
    cfLpfL.frequency.value = 700;
    const cfLpfR = ctx.createBiquadFilter();
    cfLpfR.type = "lowpass";
    cfLpfR.frequency.value = 700;
    const cfDelayL = ctx.createDelay(0.01);
    cfDelayL.delayTime.value = 0.0003;
    const cfDelayR = ctx.createDelay(0.01);
    cfDelayR.delayTime.value = 0.0003;
    const cfGainL = ctx.createGain();
    const cfGainR = ctx.createGain();

    this.cfDirectL = cfDirectL;
    this.cfDirectR = cfDirectR;
    this.cfGainL = cfGainL;
    this.cfGainR = cfGainR;

    stageSum.connect(cfSplit);
    cfSplit.connect(cfDirectL, 0);
    cfDirectL.connect(cfMerge, 0, 0);
    cfSplit.connect(cfDirectR, 1);
    cfDirectR.connect(cfMerge, 0, 1);

    cfSplit.connect(cfLpfL, 0);
    cfLpfL.connect(cfDelayL);
    cfDelayL.connect(cfGainL);
    cfGainL.connect(cfMerge, 0, 1);

    cfSplit.connect(cfLpfR, 1);
    cfLpfR.connect(cfDelayR);
    cfDelayR.connect(cfGainR);
    cfGainR.connect(cfMerge, 0, 0);

    // 7. Band-limited, Pre-delayed RMS-Normalized Binaural Spatial Convolver
    const dryGain = ctx.createGain();
    const wetGain = ctx.createGain();
    const revHpf = ctx.createBiquadFilter();
    revHpf.type = "highpass";
    revHpf.frequency.value = 190;
    const revLpf = ctx.createBiquadFilter();
    revLpf.type = "lowpass";
    revLpf.frequency.value = 9500;
    const revPreDelay = ctx.createDelay(0.15);
    const convolver = ctx.createConvolver();
    convolver.normalize = false;

    this.dryGain = dryGain;
    this.wetGain = wetGain;
    this.revPreDelay = revPreDelay;
    this.convolver = convolver;

    cfMerge.connect(dryGain);
    cfMerge.connect(revHpf);
    revHpf.connect(revLpf);
    revLpf.connect(revPreDelay);
    revPreDelay.connect(convolver);
    convolver.connect(wetGain);

    // 8. True Linear Adaptive Loudness Gain + True-Peak Limiter (-1.2 dBTP, AudioWorklet w/ fallback)
    const loudnessGainNode = ctx.createGain();
    loudnessGainNode.gain.value = 1.0;
    const limiterBus = ctx.createGain();
    limiterBus.gain.value = 1.0;

    const safetyLimiter = ctx.createDynamicsCompressor();
    safetyLimiter.threshold.value = -2.2;
    safetyLimiter.knee.value = 3.0;
    safetyLimiter.ratio.value = 20.0;
    safetyLimiter.attack.value = 0.001;
    safetyLimiter.release.value = 0.085;

    const softCeiling = ctx.createWaveShaper();
    softCeiling.curve = buildSoftCeilingCurve(2048);
    softCeiling.oversample = "2x";

    const mixBus = ctx.createGain();
    mixBus.gain.value = 1.0;
    const outputPreamp = ctx.createGain();
    outputPreamp.gain.value = dbToLinear(this.config.preampDb);

    const analyser = ctx.createAnalyser();
    analyser.fftSize = 1024;
    analyser.minDecibels = -84;
    analyser.maxDecibels = -10;
    analyser.smoothingTimeConstant = 0.72;

    const masterVolumeGain = ctx.createGain();

    this.loudnessGainNode = loudnessGainNode;
    this.limiterBus = limiterBus;
    this.safetyLimiter = safetyLimiter;
    this.softCeiling = softCeiling;
    this.outputPreamp = outputPreamp;
    this.analyser = analyser;
    this.masterVolumeGain = masterVolumeGain;

    dryGain.connect(loudnessGainNode);
    wetGain.connect(loudnessGainNode);
    loudnessGainNode.connect(limiterBus);

    // Connect fallback limiter initially; swap seamlessly once AudioWorklet loads
    limiterBus.connect(safetyLimiter);
    safetyLimiter.connect(softCeiling);
    softCeiling.connect(dspOutGain);
    dspOutGain.connect(mixBus);

    source.connect(bypassGain);
    bypassGain.connect(mixBus);

    mixBus.connect(outputPreamp);
    outputPreamp.connect(analyser);
    analyser.connect(masterVolumeGain);
    masterVolumeGain.connect(ctx.destination);

    this.loadTruePeakWorklet();
    this.applyAll(true);
    this.setMasterVolume(this.masterVolume, this.masterMuted, true);
    this.startMirLoop();
    return analyser;
  }

  async loadTruePeakWorklet() {
    if (!this.ctx?.audioWorklet || this.workletReady) return;
    try {
      await this.ctx.audioWorklet.addModule("/dsp-worklet.js");
      if (!this.ctx || !this.limiterBus || !this.dspOutGain) return;
      const node = new AudioWorkletNode(this.ctx, "terminus-true-peak-limiter", {
        numberOfInputs: 1,
        numberOfOutputs: 1,
        outputChannelCount: [2],
        parameterData: {
          ceilingDb: -1.2,
          bypass: this.config.bypassed ? 1 : 0,
        },
      });
      node.port.onmessage = (ev) => {
        if (ev.data) {
          this.workletMeter.truePeakDb = ev.data.truePeakDb ?? -60;
          this.workletMeter.reductionDb = ev.data.reductionDb ?? 0;
        }
      };

      // Seamless parallel swap: connect new worklet path before disconnecting fallback
      this.limiterBus.connect(node);
      node.connect(this.dspOutGain);
      try {
        this.limiterBus.disconnect(this.safetyLimiter);
        this.softCeiling.disconnect(this.dspOutGain);
      } catch {
        // Ignore if already disconnected
      }
      this.workletLimiter = node;
      this.workletReady = true;
      this.onAutoProfileUpdate?.(this.activeAutoProfile);
    } catch (err) {
      console.warn("AudioWorklet True-Peak limiter fallback active:", err);
    }
  }

  getImpulse(presetId) {
    if (!this.ctx) return null;
    const preset = SPATIAL_PRESETS[presetId] || SPATIAL_PRESETS.auto;
    const key = `${preset.id}_${this.ctx.sampleRate}`;
    if (!this.irCache.has(key)) {
      this.irCache.set(key, buildBinauralImpulse(this.ctx, preset.irMs, preset.irDecay));
    }
    return this.irCache.get(key);
  }

  applyIsoLoudness(immediate = false) {
    if (!this.ctx || !this.isoLowShelf || !this.isoHighShelf) return;
    const now = this.ctx.currentTime;
    const tc = immediate ? 0.001 : 0.05;
    if (!this.config.dynamicLoudness || this.config.bypassed || this.config.spatialMode === "direct") {
      this.isoLowShelf.gain.setTargetAtTime(0, now, tc);
      this.isoHighShelf.gain.setTargetAtTime(0, now, tc);
      return;
    }
    // ISO 226 perceptual compensation: flat at >= 85% reference level, gentle warm curve below.
    const att = clamp((0.85 - this.masterVolume) / 0.70, 0, 1, 0);
    const curve = Math.pow(att, 1.35);
    const lowDb = 4.2 * curve;
    const highDb = 2.1 * curve;
    this.isoLowShelf.gain.setTargetAtTime(lowDb, now, tc);
    this.isoHighShelf.gain.setTargetAtTime(highDb, now, tc);
  }

  applyAll(immediate = false, morphTc = 0.03) {
    this.lastAutoHeadroomDb = this.computeAutoHeadroomDb();
    if (!this.ctx) return;
    const now = this.ctx.currentTime;
    const setParam = (param, val, customTc = morphTc) => {
      if (!param) return;
      if (immediate) param.setValueAtTime(val, now);
      else param.setTargetAtTime(val, now, customTc);
    };

    const bypassed = Boolean(this.config.bypassed);
    const isAuto = this.config.spatialMode === "auto";
    const isDirect = this.config.spatialMode === "direct";
    setParam(this.bypassGain.gain, bypassed ? dbToLinear(isAuto ? 0.0 : -1.5) : 0.0, 0.025);
    setParam(this.dspOutGain.gain, bypassed ? 0.0 : 1.0, 0.025);
    setParam(this.inputTrim.gain, dbToLinear(this.lastAutoHeadroomDb));
    if (this.workletLimiter) {
      const bypassParam = this.workletLimiter.parameters.get("bypass");
      if (bypassParam) bypassParam.setValueAtTime(bypassed ? 1 : 0, now);
    }

    const autoP = isAuto ? this.activeAutoProfile : null;
    const preset = SPATIAL_PRESETS[this.config.spatialMode] || SPATIAL_PRESETS.auto;

    const eqGains = this.getActiveEqGains();
    this.eqNodes.forEach((f, idx) => {
      setParam(f.gain, eqGains[idx] || 0);
    });

    const width = isDirect ? 1.0 : autoP ? autoP.width : this.config.width;
    const sideAirDb = isDirect ? 0.0 : autoP ? autoP.sideAirDb : (this.config.sideAirDb ?? preset.sideAirDb ?? 0);
    const subPunch = isDirect ? 0.0 : autoP ? autoP.subPunch : this.config.subPunch;
    const airSilk = isDirect ? 0.0 : autoP ? autoP.airSilk : (this.config.airSilk ?? preset.airSilk ?? 0);
    const ambience = isDirect ? 0.0 : autoP ? autoP.ambience : this.config.ambience;
    const crossfeed = isDirect ? 0.0 : autoP ? autoP.crossfeed : this.config.crossfeed;
    const preDelayMs = autoP ? autoP.preDelayMs : (preset.preDelayMs || 0);
    const subHpfHz = autoP ? autoP.subHpfHz : (this.config.outputMode === "small_speakers" ? 62 : 20);

    setParam(this.subProtectHpf?.frequency, subHpfHz);
    setParam(this.sideAirFilter.gain, sideAirDb);
    setParam(this.sideGain.gain, width);
    setParam(this.subExciterGain.gain, subPunch * 0.34);
    setParam(this.airExciterGain.gain, airSilk * 0.18);

    const directCf = 1.0 - crossfeed * 0.3;
    const crossCf = crossfeed * 0.42;
    setParam(this.cfDirectL.gain, directCf);
    setParam(this.cfDirectR.gain, directCf);
    setParam(this.cfGainL.gain, crossCf);
    setParam(this.cfGainR.gain, crossCf);

    setParam(this.revPreDelay.delayTime, preDelayMs / 1000);
    setParam(this.dryGain.gain, 1.0 - ambience * 0.24);
    setParam(this.wetGain.gain, ambience * 0.5);

    const ir = this.getImpulse(this.config.spatialMode);
    if (ir && this.convolver.buffer !== ir) {
      this.convolver.buffer = ir;
    }

    // Linear adaptive loudness gain match + gentle Auto EQ gain match
    const lufsDb =
      this.config.normalizeLoudness && Number.isFinite(this.currentTrackMeta.loudnessDb)
        ? clamp(-this.currentTrackMeta.loudnessDb * 0.65, -6.0, 2.5, 0)
        : autoP && this.config.normalizeLoudness
          ? clamp(autoP.loudnessGainDb || 0, -6.0, 2.5, 0)
          : 0.0;
    const eqCompDb = autoP ? (autoP.eqCompensationDb || 0) : 0.0;
    setParam(this.loudnessGainNode?.gain, dbToLinear(lufsDb + eqCompDb), Math.max(morphTc, 0.65));

    setParam(this.outputPreamp.gain, dbToLinear(clamp(this.config.preampDb, -12.0, 0.0, 0.0)), 0.025);
    this.applyIsoLoudness(immediate);
  }

  startMirLoop() {
    if (this.mirTimer !== null || !this.preAnalyserL || !this.preAnalyserR) return;
    if (this.config.spatialMode !== "auto" || this.config.bypassed || this.ctx?.state !== "running") {
      return;
    }
    this.mirTimer = setInterval(() => this.sampleMirTick(), 120);
  }

  stopMirLoop() {
    if (this.mirTimer !== null) {
      clearInterval(this.mirTimer);
      this.mirTimer = null;
    }
  }

  sampleMirTick() {
    if (!this.ctx || this.ctx.state !== "running" || !this.preAnalyserL || !this.preAnalyserR) return;
    if (this.config.spatialMode !== "auto" || this.config.bypassed) return;

    this.preAnalyserL.getFloatFrequencyData(this.mirMagL);
    this.preAnalyserR.getFloatFrequencyData(this.mirMagR);
    this.preAnalyserL.getFloatTimeDomainData(this.mirTimeL);
    this.preAnalyserR.getFloatTimeDomainData(this.mirTimeR);

    // RMS, Peak & 4 sub-block onset punch -> Crest Factor (dB) and Mid/Side stereo width ratio
    let sumSqM = 0;
    let sumSqS = 0;
    let peak = 0;
    let totalSq = 0;
    let subSq0 = 0;
    let subSq1 = 0;
    let subSq2 = 0;
    let subSq3 = 0;
    const tLen = this.mirTimeL.length;
    const subLen = Math.max(1, tLen >> 2);
    for (let i = 0; i < tLen; i++) {
      const l = this.mirTimeL[i];
      const r = this.mirTimeR[i];
      const m = 0.5 * (l + r);
      const s = 0.5 * (l - r);
      const sq = 0.5 * (l * l + r * r);
      sumSqM += m * m;
      sumSqS += s * s;
      totalSq += sq;
      if (i < subLen) subSq0 += sq;
      else if (i < subLen * 2) subSq1 += sq;
      else if (i < subLen * 3) subSq2 += sq;
      else subSq3 += sq;
      const a = Math.max(Math.abs(l), Math.abs(r));
      if (a > peak) peak = a;
    }
    const rms = Math.sqrt(totalSq / tLen);
    if (rms < 0.008) return; // Ignore silence / intro fade-in

    const sRms0 = Math.sqrt(subSq0 / subLen);
    const sRms1 = Math.sqrt(subSq1 / subLen);
    const sRms2 = Math.sqrt(subSq2 / subLen);
    const sRms3 = Math.sqrt(subSq3 / subLen);
    const onsetRaw =
      Math.max(
        0,
        sRms1 - sRms0,
        sRms2 - sRms1,
        sRms3 - sRms2
      ) / Math.max(rms, 1e-6);
    const onsetPunch = clamp(onsetRaw * 0.72, 0, 1, 0);

    const crestDb = clamp(20 * Math.log10(peak / Math.max(rms, 1e-6)), 0, 24, 10);
    const stereoWidth = clamp(sumSqS / Math.max(sumSqM + sumSqS, 1e-7) * 2.2, 0, 1, 0.35);

    // 7-band energy ratios from Pre-EQ FFT (reused typed arrays -> zero GC per tick)
    const sr = this.ctx.sampleRate || 48000;
    const binHz = sr / this.preAnalyserL.fftSize;
    const bounds = this.mirBandBounds;
    const bandE = this.mirBandE;
    const ratios = this.mirRatios;
    const prevRatios = this.mirPrevRatios;
    const bandWeights = [0.68, 0.80, 0.92, 1.15, 1.35, 1.65, 2.05];
    let bandTotal = 0;
    let vocalMid = 0;
    let vocalSide = 0;

    bandE.fill(0);
    let bandIdx = 0;
    const maxBin = this.mirMagL.length;
    for (let i = 1; i < maxBin; i++) {
      const hz = i * binHz;
      if (hz < bounds[0]) continue;
      if (hz > bounds[7]) break;
      while (bandIdx < 6 && hz >= bounds[bandIdx + 1]) {
        bandIdx++;
      }
      const linL = Math.pow(10, Math.max(-100, this.mirMagL[i]) / 10);
      const linR = Math.pow(10, Math.max(-100, this.mirMagR[i]) / 10);
      const avg = 0.5 * (linL + linR);
      bandE[bandIdx] += avg;
      bandTotal += avg;
      if (hz >= 300 && hz <= 3500) {
        const diff = Math.abs(linL - linR);
        vocalMid += avg;
        vocalSide += diff;
      }
    }
    if (bandTotal <= 1e-9) return;

    // Spectral tilt keeps raw power shares to stay calibrated in dB/octave
    const rawLow = (bandE[0] + bandE[1] + bandE[2]) / bandTotal;
    const rawHigh = (bandE[4] + bandE[5] + bandE[6]) / bandTotal;
    const spectralTilt = clamp(
      (10 * Math.log10(Math.max(rawHigh, 1e-6)) - 10 * Math.log10(Math.max(rawLow, 1e-6))) / 3.2,
      -12,
      6,
      -4.5
    );

    // Pink-compensated perceptual RMS band shares
    let weightedTotal = 0;
    for (let b = 0; b < 7; b++) {
      const w = Math.sqrt(Math.max(0, bandE[b])) * bandWeights[b];
      ratios[b] = w;
      weightedTotal += w;
    }
    const wNorm = Math.max(weightedTotal, 1e-12);
    for (let b = 0; b < 7; b++) {
      ratios[b] /= wNorm;
    }

    // Positive spectral flux across weighted bands blended with sub-block onset punch
    let specFlux = 0;
    if (this.hasPrevRatios) {
      for (let b = 0; b < 7; b++) {
        const d = ratios[b] - prevRatios[b];
        if (d > 0) specFlux += d;
      }
      specFlux = clamp(specFlux * 3.8, 0, 1, 0.25);
    }
    for (let b = 0; b < 7; b++) {
      prevRatios[b] = ratios[b];
    }
    this.hasPrevRatios = true;
    const flux = clamp(specFlux * 0.65 + onsetPunch * 0.55, 0, 1, 0.25);

    const panCoherence = clamp(1.0 - vocalSide / Math.max(vocalMid + vocalSide, 1e-6), 0, 1, 0.55);
    const vocalMidRatio = clamp(panCoherence * (1.0 - stereoWidth * 0.55), 0, 1, 0.55);

    this.mirFrames++;
    const alpha = this.mirFrames <= 20 ? 0.24 : 0.055;
    if (!this.mirSmooth) {
      this.mirSmooth = {
        sub: ratios[0],
        bass: ratios[1],
        lowMid: ratios[2],
        vocal: ratios[3],
        presence: ratios[4],
        brilliance: ratios[5],
        air: ratios[6],
        spectralTilt,
        crestFactor: crestDb,
        transientFlux: flux,
        vocalMidRatio,
        stereoWidth,
      };
    } else {
      const s = this.mirSmooth;
      const keep = 1 - alpha;
      s.sub = s.sub * keep + ratios[0] * alpha;
      s.bass = s.bass * keep + ratios[1] * alpha;
      s.lowMid = s.lowMid * keep + ratios[2] * alpha;
      s.vocal = s.vocal * keep + ratios[3] * alpha;
      s.presence = s.presence * keep + ratios[4] * alpha;
      s.brilliance = s.brilliance * keep + ratios[5] * alpha;
      s.air = s.air * keep + ratios[6] * alpha;
      s.spectralTilt = s.spectralTilt * keep + spectralTilt * alpha;
      s.crestFactor = s.crestFactor * keep + crestDb * alpha;
      s.transientFlux = s.transientFlux * keep + flux * alpha;
      s.vocalMidRatio = s.vocalMidRatio * keep + vocalMidRatio * alpha;
      s.stereoWidth = s.stereoWidth * keep + stereoWidth * alpha;
    }

    const shouldEarly = this.mirFrames === 8;    // fast initial calibration
    const shouldPrimary = this.mirFrames === 24; // primary calibration as beat settles
    const shouldRefine = this.mirFrames === 56;  // refined steady-state calibration
    const shouldMacro = this.mirFrames > 56 && (this.mirFrames - 56) % 70 === 0; // gentle macro glide
    if (shouldEarly || shouldPrimary || shouldRefine) {
      this.requestAutoProfileSolve(false, false);
    } else if (shouldMacro) {
      this.requestAutoProfileSolve(false, true);
    }
  }

  async requestAutoProfileSolve(force = false, macroGlide = false) {
    if (this.config.spatialMode !== "auto" || this.solveInFlight) return;
    if (!this.mirSmooth && !force) return;
    const features = this.mirSmooth
      ? {
          ...this.mirSmooth,
          sampleConfidence: clamp(this.mirFrames / 30, 0.25, 0.98, 0.4),
        }
      : {
          sub: 0.14,
          bass: 0.18,
          lowMid: 0.16,
          vocal: 0.24,
          presence: 0.14,
          brilliance: 0.09,
          air: 0.05,
          spectralTilt: -4.5,
          crestFactor: 9.5,
          transientFlux: 0.32,
          vocalMidRatio: 0.62,
          stereoWidth: 0.38,
          sampleConfidence: 0.3,
        };

    const reqSeq = this.trackSeq;
    this.solveInFlight = true;
    this.lastSolveAt = performance.now();
    const controller = typeof AbortController === "function" ? new AbortController() : null;
    const timeoutId = controller ? setTimeout(() => controller.abort(), 3000) : null;
    try {
      const resp = await fetch("/api/audio/auto-profile", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        signal: controller ? controller.signal : undefined,
        body: JSON.stringify({
          features,
          loudnessDb: this.currentTrackMeta.loudnessDb,
          outputMode: this.config.outputMode,
          intensity: this.config.autoIntensity,
          trackTitle: this.currentTrackMeta.title,
          artistName: this.currentTrackMeta.artist,
        }),
      });
      if (!resp.ok) return;
      const profile = await resp.json();
      if (reqSeq !== this.trackSeq || this.config.spatialMode !== "auto") return;
      const nextProfile =
        macroGlide && this.activeAutoProfile
          ? blendAutoProfile(this.activeAutoProfile, profile, 0.35)
          : profile;
      this.activeAutoProfile = nextProfile;
      this.applyAll(false, macroGlide ? 1.6 : 0.95); // Imperceptible smooth glide, zero pumping or lurches
      this.onAutoProfileUpdate?.(nextProfile);
    } catch {
      // Ignore transient network errors or timeouts
    } finally {
      if (timeoutId !== null) clearTimeout(timeoutId);
      this.solveInFlight = false;
    }
  }

  setMasterVolume(vol, muted = this.masterMuted, immediate = false) {
    const v = clamp(vol, 0, 1, this.masterVolume);
    this.masterVolume = v;
    this.masterMuted = Boolean(muted);
    if (!this.ctx || !this.masterVolumeGain) return;
    const gain = this.masterMuted || v <= 0 ? 0 : Math.pow(v, 1.85);
    const now = this.ctx.currentTime;
    if (immediate) this.masterVolumeGain.gain.setValueAtTime(gain, now);
    else this.masterVolumeGain.gain.setTargetAtTime(gain, now, 0.015);
    this.applyIsoLoudness(immediate);
  }

  setPreampDb(db) {
    this.config.preampDb = clamp(db, -12.0, 0.0, this.config.preampDb);
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(false);
    else this.applyAll(false);
  }

  getMeterState() {
    if (this.isNativeEngine()) {
      const peakDb = this.nativeTelemetry.truePeakDb;
      return {
        peakDb,
        peakLinear: peakDb <= -59.5 ? 0 : dbToLinear(peakDb),
        limiterReductionDb: this.config.bypassed ? 0 : this.nativeTelemetry.reductionDb,
        autoHeadroomDb: this.nativeTelemetry.autoHeadroomDb,
        preampDb: this.config.preampDb,
        workletActive: true,
        nativeEngine: true,
      };
    }
    let peakDb = -60;
    let peakLinear = 0;
    let limiterReductionDb = 0;
    if (this.workletReady && !this.config.bypassed) {
      peakDb = this.workletMeter.truePeakDb;
      peakLinear = peakDb <= -59.5 ? 0 : dbToLinear(peakDb);
      limiterReductionDb = this.workletMeter.reductionDb;
    } else {
      if (this.analyser) {
        this.analyser.getFloatTimeDomainData(this.peakBuf);
        const count = Math.min(this.analyser.fftSize || 128, this.peakBuf.length);
        for (let i = 0; i < count; i++) {
          const a = Math.abs(this.peakBuf[i]);
          if (a > peakLinear) peakLinear = a;
        }
      }
      peakDb = peakLinear > 1e-5 ? Math.max(-60, 20 * Math.log10(peakLinear)) : -60;
      limiterReductionDb = this.config.bypassed ? 0 : (this.safetyLimiter?.reduction || 0);
    }
    return {
      peakDb,
      peakLinear,
      limiterReductionDb,
      autoHeadroomDb: this.lastAutoHeadroomDb,
      preampDb: this.config.preampDb,
      workletActive: this.workletReady,
    };
  }

  setBypassed(bypassed) {
    this.config.bypassed = Boolean(bypassed);
    this.save();
    if (this.isNativeEngine()) {
      this.syncToNativeEngine(true);
      return;
    }
    this.applyAll(false);
    if (this.config.bypassed) {
      this.stopMirLoop();
    } else if (this.config.spatialMode === "auto") {
      this.startMirLoop();
    }
  }

  setSpatialMode(modeId) {
    const preset = SPATIAL_PRESETS[modeId];
    if (!preset) return;
    this.config.bypassed = false;
    this.config.spatialMode = modeId;
    if (modeId !== "auto") {
      this.stopMirLoop();
      this.config.width = preset.width;
      this.config.sideAirDb = preset.sideAirDb;
      this.config.subPunch = preset.subPunch;
      this.config.airSilk = preset.airSilk;
      this.config.ambience = preset.ambience;
      this.config.crossfeed = preset.crossfeed;
      if (preset.eqPreset && EQ_PRESETS[preset.eqPreset]) {
        this.config.eqPreset = preset.eqPreset;
        this.config.eqGains = [...EQ_PRESETS[preset.eqPreset].gains];
      }
    } else if (!this.isNativeEngine()) {
      this.startMirLoop();
      this.requestAutoProfileSolve(true);
    }
    this.save();
    if (this.isNativeEngine()) {
      this.syncToNativeEngine(true);
    } else {
      this.applyAll(false);
    }
  }

  setAutoIntensity(intensity) {
    if (!["natural", "balanced", "vivid"].includes(intensity)) return;
    this.config.autoIntensity = intensity;
    this.save();
    if (this.isNativeEngine()) {
      this.syncToNativeEngine(true);
      return;
    }
    if (this.config.spatialMode === "auto") {
      this.requestAutoProfileSolve(true);
    }
  }

  setOutputMode(mode) {
    if (!["auto", "headphones", "speakers", "small_speakers"].includes(mode)) return;
    this.config.outputMode = mode;
    this.save();
    if (this.isNativeEngine()) {
      this.syncToNativeEngine(true);
      return;
    }
    if (this.config.spatialMode === "auto") {
      this.requestAutoProfileSolve(true);
    } else {
      this.applyAll(false);
    }
  }

  setDynamicLoudness(enabled) {
    this.config.dynamicLoudness = Boolean(enabled);
    this.save();
    if (this.isNativeEngine()) {
      this.syncToNativeEngine(true);
    } else {
      this.applyIsoLoudness(false);
    }
  }

  setRawStream(enabled) {
    this.config.rawStream = Boolean(enabled);
    this.save();
    if (this.isNativeEngine()) {
      this.syncToNativeEngine(true);
    }
  }

  setSmartApoYield(enabled) {
    this.config.smartApoYield = Boolean(enabled);
    this.save();
    if (this.isNativeEngine()) {
      this.syncToNativeEngine(true);
    }
  }

  setEnhancementMode(mode) {
    if (!["auto", "bass_rich", "vocal_clarity", "studio_master", "off"].includes(mode)) return;
    this.config.enhancementMode = mode;
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(true);
  }

  setEnhancementStrength(val) {
    this.config.enhancementStrength = clamp(val, 0.0, 1.0, 0.65);
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(false);
  }

  setSpatialEngine(mode) {
    if (!["auto", "studio_nearfield", "cinema_wide", "concert_hall", "off"].includes(mode)) return;
    this.config.spatialEngine = mode;
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(true);
  }

  setSpatialDepth(val) {
    this.config.spatialDepth = clamp(val, 0.0, 1.0, 0.6);
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(false);
  }

  setDspEngineStyle(style) {
    if (!["studio", "reference"].includes(style)) return;
    this.config.dspEngineStyle = style;
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(true);
  }

  setTastePreset(presetId) {
    const found = TASTE_PRESETS.find((t) => t.id === presetId);
    if (!found) return;
    this.config.taste = {
      preset: found.id,
      bassBiasDb: found.id === "custom" ? this.config.taste.bassBiasDb : found.bassBiasDb,
      vocalBiasDb: found.id === "custom" ? this.config.taste.vocalBiasDb : found.vocalBiasDb,
      trebleTiltDb: found.id === "custom" ? this.config.taste.trebleTiltDb : found.trebleTiltDb,
      stageBias: found.id === "custom" ? this.config.taste.stageBias : found.stageBias,
      calibrated: found.id === "custom" ? Boolean(this.config.taste.calibrated) : false,
    };
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(true);
  }

  setCustomTaste(tasteObj, { persist = true } = {}) {
    if (!tasteObj) return;
    this.config.taste = {
      preset: ["harman", "reference", "warm", "vivid", "custom"].includes(tasteObj.preset)
        ? tasteObj.preset
        : "custom",
      bassBiasDb: clamp(tasteObj.bassBiasDb, -3, 3, 0),
      vocalBiasDb: clamp(tasteObj.vocalBiasDb, -2.5, 2.5, 0),
      trebleTiltDb: clamp(tasteObj.trebleTiltDb, -3, 3, 0),
      stageBias: clamp(tasteObj.stageBias, -0.25, 0.25, 0),
      calibrated: Boolean(tasteObj.calibrated),
    };
    if (persist) this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(true);
  }

  setAutoEq(parsed, enabled = true) {
    if (!parsed || !Array.isArray(parsed.bands) || parsed.bands.length === 0) return;
    this.config.autoeqName = String(parsed.name || "AutoEQ Profile").slice(0, 48);
    this.config.autoeqPreampDb = clamp(parsed.preampDb, -15, 0, 0);
    this.config.autoeqBands = parsed.bands.slice(0, 10);
    this.config.autoeqEnabled = Boolean(enabled);
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(true);
  }

  toggleAutoEq(enabled) {
    if (!this.config.autoeqBands?.length) {
      this.config.autoeqEnabled = false;
    } else {
      this.config.autoeqEnabled = Boolean(enabled);
    }
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(true);
  }

  clearAutoEq() {
    this.config.autoeqEnabled = false;
    this.config.autoeqName = null;
    this.config.autoeqPreampDb = 0;
    this.config.autoeqBands = [];
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(true);
  }

  promoteAutoToManual() {
    if (this.config.spatialMode !== "auto") return;
    const p = this.activeAutoProfile;
    if (p) {
      if (Array.isArray(p.eqGains) && p.eqGains.length === EQ_FREQUENCIES.length) {
        this.config.eqGains = [...p.eqGains];
      }
      if (Number.isFinite(p.width)) this.config.width = p.width;
      if (Number.isFinite(p.sideAirDb)) this.config.sideAirDb = p.sideAirDb;
      if (Number.isFinite(p.subPunch)) this.config.subPunch = p.subPunch;
      if (Number.isFinite(p.airSilk)) this.config.airSilk = p.airSilk;
      if (Number.isFinite(p.ambience)) this.config.ambience = p.ambience;
      if (Number.isFinite(p.crossfeed)) this.config.crossfeed = p.crossfeed;
    }
    this.config.spatialMode = "studio";
    this.activeAutoProfile = null;
    this.stopMirLoop();
    this.onAutoProfileUpdate?.(null);
  }

  setWidth(val) {
    this.promoteAutoToManual();
    this.config.width = clamp(val, 0.8, 2.0, this.config.width);
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(false);
    else this.applyAll(false);
  }

  setSubPunch(val) {
    this.promoteAutoToManual();
    this.config.subPunch = clamp(val, 0, 1.0, this.config.subPunch);
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(false);
    else this.applyAll(false);
  }

  setAmbience(val) {
    this.promoteAutoToManual();
    this.config.ambience = clamp(val, 0, 0.65, this.config.ambience);
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(false);
    else this.applyAll(false);
  }

  setCrossfeed(val) {
    this.promoteAutoToManual();
    this.config.crossfeed = clamp(val, 0, 0.6, this.config.crossfeed);
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(false);
    else this.applyAll(false);
  }

  setNormalizeLoudness(enabled) {
    this.config.normalizeLoudness = Boolean(enabled);
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(true);
    else this.applyAll(false);
  }

  setEqPreset(presetKey) {
    const p = EQ_PRESETS[presetKey];
    if (!p) return;
    if (this.config.spatialMode === "auto") {
      this.config.spatialMode = "studio";
    }
    this.config.eqPreset = presetKey;
    this.config.eqGains = [...p.gains];
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(true);
    else this.applyAll(false);
  }

  flattenEq() {
    this.setEqPreset("flat");
  }

  setEqBand(idx, db) {
    if (idx < 0 || idx >= this.config.eqGains.length) return;
    if (this.config.spatialMode === "auto") {
      this.config.eqGains = [...this.getActiveEqGains()];
      this.config.spatialMode = "studio";
    }
    this.config.eqPreset = "custom";
    this.config.eqGains[idx] = clamp(db, -12, 12, 0);
    this.save();
    if (this.isNativeEngine()) this.syncToNativeEngine(false);
    else this.applyAll(false);
  }

  resetAll() {
    const keepEngine = this.config.engineMode;
    this.config = defaultConfig("auto");
    this.config.engineMode = keepEngine;
    this.activeAutoProfile = null;
    this.save();
    if (this.isNativeEngine()) {
      this.syncToNativeEngine(true);
    } else {
      this.applyAll(false);
      this.requestAutoProfileSolve(true);
    }
  }

  getSummaryBadge() {
    if (this.config.bypassed) return "BYPASS";
    const refPrefix = this.config.dspEngineStyle === "reference" ? "REF · " : "";
    if (this.config.spatialMode === "auto") {
      if (this.activeAutoProfile?.shortLabel) {
        return refPrefix
          ? `REF · ${this.activeAutoProfile.shortLabel}`
          : `AUTO · ${this.activeAutoProfile.shortLabel}`;
      }
      return this.currentTrackMeta.videoId
        ? `${refPrefix || "AUTO · "}TUNING`
        : refPrefix ? "REFERENCE" : "AUTO";
    }
    const preset = SPATIAL_PRESETS[this.config.spatialMode] || SPATIAL_PRESETS.auto;
    return `${refPrefix}${preset.shortLabel}`;
  }
}
