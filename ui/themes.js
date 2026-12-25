const THEME_CACHE_KEY = "terminusm_theme_cache_v1";
const MAX_CUSTOM_CSS_BYTES = 32_768;

export const FONT_STACKS = {
  default: {
    label: "Schibsted Grotesk (Studio Default)",
    value: '"Schibsted Grotesk", system-ui, -apple-system, sans-serif',
  },
  system: {
    label: "System Sans (Native Crisp)",
    value: 'system-ui, -apple-system, "Segoe UI", sans-serif',
  },
  geometric: {
    label: "Geometric Clean",
    value: '"Segoe UI Variable", "Schibsted Grotesk", system-ui, sans-serif',
  },
  editorial: {
    label: "Editorial Serif",
    value: 'Georgia, "Times New Roman", serif',
  },
  mono: {
    label: "Chivo Mono (Console)",
    value: '"Chivo Mono", ui-monospace, monospace',
  },
};

export const RADIUS_SCALES = {
  sharp: { label: "Sharp", sm: "3px", md: "6px", lg: "8px", pill: "6px" },
  balanced: { label: "Balanced", sm: "7px", md: "12px", lg: "16px", pill: "999px" },
  plush: { label: "Plush", sm: "10px", md: "16px", lg: "22px", pill: "999px" },
};

export const DENSITY_SCALES = {
  compact: { label: "Compact", rowPad: "5px", cardPad: "10px", sectionGap: "24px" },
  comfortable: { label: "Comfortable", rowPad: "8px", cardPad: "12px", sectionGap: "32px" },
  spacious: { label: "Spacious", rowPad: "11px", cardPad: "14px", sectionGap: "38px" },
};

export const BUILTIN_THEMES = [
  {
    id: "obsidian-amber",
    name: "Obsidian Amber",
    author: "TerminusM",
    description: "Signature dark listening room with warm studio amber accents.",
    schemaVersion: 1,
    mode: "dark",
    builtin: true,
    tokens: {
      bgGround: "#090A0E",
      bgRail: "#0E1016",
      bgSurface: "#151821",
      bgSurfaceHover: "#1C202C",
      bgInset: "#212634",
      inkPrimary: "#F4F2EC",
      inkSecondary: "#B2BAC9",
      inkMuted: "#8E97AA",
      accent: "#F0A43E",
      accentHover: "#F6B85E",
      accentContrast: "#0D0E12",
      ok: "#36D399",
      err: "#FF7B72",
    },
    style: {
      radius: "balanced",
      density: "comfortable",
      fontSans: "default",
      ambientStrength: 1.0,
      backdropGradient: "",
    },
    customCss: "",
  },
  {
    id: "emerald-night",
    name: "Emerald Night",
    author: "TerminusM",
    description: "Rich carbon dark canvas energized by crisp emerald playback controls.",
    schemaVersion: 1,
    mode: "dark",
    builtin: true,
    tokens: {
      bgGround: "#0A0C0B",
      bgRail: "#0F1210",
      bgSurface: "#161B18",
      bgSurfaceHover: "#1E2521",
      bgInset: "#252E29",
      inkPrimary: "#F2F6F3",
      inkSecondary: "#B0BCB4",
      inkMuted: "#87958C",
      accent: "#1ED760",
      accentHover: "#3BE477",
      accentContrast: "#06130A",
      ok: "#1ED760",
      err: "#FF7A7A",
    },
    style: {
      radius: "plush",
      density: "comfortable",
      fontSans: "default",
      ambientStrength: 1.1,
      backdropGradient: "",
    },
    customCss: "",
  },
  {
    id: "midnight-cobalt",
    name: "Midnight Cobalt",
    author: "TerminusM",
    description: "Deep oceanic navy with cool studio blue highlights for night sessions.",
    schemaVersion: 1,
    mode: "dark",
    builtin: true,
    tokens: {
      bgGround: "#070A12",
      bgRail: "#0C111E",
      bgSurface: "#121A2C",
      bgSurfaceHover: "#19233A",
      bgInset: "#202D48",
      inkPrimary: "#F0F4FA",
      inkSecondary: "#AAB7CE",
      inkMuted: "#8292B0",
      accent: "#4DA3FF",
      accentHover: "#73B8FF",
      accentContrast: "#06101E",
      ok: "#34D399",
      err: "#FF8080",
    },
    style: {
      radius: "balanced",
      density: "comfortable",
      fontSans: "default",
      ambientStrength: 1.05,
      backdropGradient: "radial-gradient(circle at 82% 8%, rgba(77,163,255,0.12), transparent 48%)",
    },
    customCss: "",
  },
  {
    id: "sakura-velvet",
    name: "Sakura Velvet",
    author: "TerminusM",
    description: "Warm plum-noir room paired with soft blossom pink luminous cues.",
    schemaVersion: 1,
    mode: "dark",
    builtin: true,
    tokens: {
      bgGround: "#0F0A0F",
      bgRail: "#150F16",
      bgSurface: "#1D1520",
      bgSurfaceHover: "#271C2B",
      bgInset: "#322437",
      inkPrimary: "#F8F1F6",
      inkSecondary: "#C8B6C5",
      inkMuted: "#9E8B9C",
      accent: "#F472B6",
      accentHover: "#F992C7",
      accentContrast: "#1A0812",
      ok: "#4ADE80",
      err: "#FB7185",
    },
    style: {
      radius: "plush",
      density: "comfortable",
      fontSans: "default",
      ambientStrength: 1.05,
      backdropGradient: "radial-gradient(circle at 85% 6%, rgba(244,114,182,0.12), transparent 46%)",
    },
    customCss: "",
  },
  {
    id: "crimson-vinyl",
    name: "Crimson Vinyl",
    author: "TerminusM",
    description: "Architectural sharp corners on dark espresso with analog crimson needles.",
    schemaVersion: 1,
    mode: "dark",
    builtin: true,
    tokens: {
      bgGround: "#0C090A",
      bgRail: "#130E10",
      bgSurface: "#1B1416",
      bgSurfaceHover: "#251C1F",
      bgInset: "#302428",
      inkPrimary: "#F7F1F2",
      inkSecondary: "#C4B3B6",
      inkMuted: "#9B888C",
      accent: "#F25C66",
      accentHover: "#F77B83",
      accentContrast: "#190709",
      ok: "#36D399",
      err: "#FF8585",
    },
    style: {
      radius: "sharp",
      density: "comfortable",
      fontSans: "default",
      ambientStrength: 0.95,
      backdropGradient: "",
    },
    customCss: "",
  },
  {
    id: "alabaster-studio",
    name: "Alabaster Studio",
    author: "TerminusM",
    description: "Daylight-calibrated warm paper workspace with crisp bronze controls.",
    schemaVersion: 1,
    mode: "light",
    builtin: true,
    tokens: {
      bgGround: "#F4F3EE",
      bgRail: "#ECEAE3",
      bgSurface: "#FFFFFF",
      bgSurfaceHover: "#F1EFE9",
      bgInset: "#E5E2D9",
      inkPrimary: "#15171E",
      inkSecondary: "#4A505E",
      inkMuted: "#646B7A",
      accent: "#C47010",
      accentHover: "#A85E0C",
      accentContrast: "#FFFFFF",
      ok: "#0F8A5F",
      err: "#C93632",
    },
    style: {
      radius: "balanced",
      density: "comfortable",
      fontSans: "default",
      ambientStrength: 0.65,
      backdropGradient: "",
    },
    customCss: "",
  },
];

export const DEFAULT_THEME_ID = "obsidian-amber";

function parseHexToRgb(hex, fallback = [240, 164, 62]) {
  if (typeof hex !== "string") return fallback;
  const clean = hex.trim().replace(/^#/, "");
  if (/^[0-9a-f]{3}$/i.test(clean)) {
    return [
      parseInt(clean[0] + clean[0], 16),
      parseInt(clean[1] + clean[1], 16),
      parseInt(clean[2] + clean[2], 16),
    ];
  }
  if (/^[0-9a-f]{6}$/i.test(clean)) {
    return [
      parseInt(clean.slice(0, 2), 16),
      parseInt(clean.slice(2, 4), 16),
      parseInt(clean.slice(4, 6), 16),
    ];
  }
  return fallback;
}

function rgbStr(rgb) {
  return `${rgb[0]}, ${rgb[1]}, ${rgb[2]}`;
}

function lightenHex(hex, amount = 0.14) {
  const [r, g, b] = parseHexToRgb(hex);
  const nr = Math.min(255, Math.round(r + (255 - r) * amount));
  const ng = Math.min(255, Math.round(g + (255 - g) * amount));
  const nb = Math.min(255, Math.round(b + (255 - b) * amount));
  return `#${[nr, ng, nb].map((v) => v.toString(16).padStart(2, "0")).join("")}`;
}

function darkenHex(hex, amount = 0.35) {
  const [r, g, b] = parseHexToRgb(hex);
  const nr = Math.max(0, Math.round(r * (1 - amount)));
  const ng = Math.max(0, Math.round(g * (1 - amount)));
  const nb = Math.max(0, Math.round(b * (1 - amount)));
  return `#${[nr, ng, nb].map((v) => v.toString(16).padStart(2, "0")).join("")}`;
}

function normalizeBackdropGradient(raw) {
  const s = String(raw || "").trim();
  if (!s) return "none";
  const lower = s.toLowerCase();
  if (lower.includes("url(") || lower.includes("javascript:") || lower.includes("@import") || lower.includes(";")) {
    return "none";
  }
  if (/^(linear-gradient|radial-gradient|conic-gradient)\(/i.test(s)) {
    return s;
  }
  return "none";
}

export function sanitizeCustomCss(raw) {
  const input = String(raw || "");
  const cleanLines = input.split(/\r?\n/).filter((line) => {
    const lower = line.toLowerCase();
    if (lower.includes("@import")) return false;
    if (lower.includes("javascript:")) return false;
    if (lower.includes("expression(")) return false;
    if (lower.includes("behavior:")) return false;
    if (/url\(\s*['"]?\s*(https?:|\/\/)/i.test(line)) return false;
    return true;
  });
  let out = cleanLines.join("\n");
  if (out.length > MAX_CUSTOM_CSS_BYTES) {
    out = out.slice(0, MAX_CUSTOM_CSS_BYTES);
  }
  return out;
}

export function cloneTheme(theme) {
  return JSON.parse(JSON.stringify(theme));
}

export function slugifyThemeId(name) {
  const base = String(name || "custom-theme")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 36);
  return base || `custom-${Date.now().toString(36).slice(-5)}`;
}

const SAFETY_GUARDRAILS_CSS = `
/* TerminusM safety guardrails: core layout remains usable regardless of theme CSS */
#app-shell, #nav-rail, .command-header, #transport-dock, #workspace, #view-root {
  pointer-events: auto !important;
}
#app-shell { display: grid !important; visibility: visible !important; }
#transport-dock, .command-header { visibility: visible !important; opacity: 1 !important; }
`;

export class ThemeManager {
  constructor() {
    this.customThemes = [];
    this.themesDir = "";
    this.activeThemeId = DEFAULT_THEME_ID;
    this.warnings = [];
    this.onChange = null;
  }

  getAllThemes() {
    return [...BUILTIN_THEMES, ...this.customThemes];
  }

  findTheme(id) {
    let target = String(id || DEFAULT_THEME_ID).toLowerCase();
    if (target === "spotify-emerald") target = "emerald-night";
    return this.getAllThemes().find((t) => t.id === target) || BUILTIN_THEMES[0];
  }

  getActiveTheme() {
    return this.findTheme(this.activeThemeId);
  }

  getActiveAccentRgb() {
    return parseHexToRgb(this.getActiveTheme().tokens.accent, [240, 164, 62]);
  }

  applyCachedThemeSync() {
    try {
      const raw = localStorage.getItem(THEME_CACHE_KEY);
      if (!raw) {
        this.applyTheme(BUILTIN_THEMES[0], { persistCache: false, notify: false });
        return;
      }
      const parsed = JSON.parse(raw);
      if (parsed?.tokens?.bgGround && parsed?.tokens?.accent) {
        this.activeThemeId =
          parsed.id === "spotify-emerald" ? "emerald-night" : parsed.id || DEFAULT_THEME_ID;
        this.applyTheme(parsed, { persistCache: false, notify: false });
        return;
      }
    } catch {
      // Fallback to default Obsidian Amber theme
    }
    this.applyTheme(BUILTIN_THEMES[0], { persistCache: false, notify: false });
  }

  applyTheme(themeInput, { persistCache = true, notify = true } = {}) {
    const fallback = BUILTIN_THEMES[0];
    const t = {
      ...fallback,
      ...themeInput,
      tokens: { ...fallback.tokens, ...(themeInput?.tokens || {}) },
      style: { ...fallback.style, ...(themeInput?.style || {}) },
      customCss: typeof themeInput?.customCss === "string" ? themeInput.customCss : "",
    };
    const isLight = t.mode === "light";
    const root = document.documentElement;
    const s = root.style;

    const groundRgb = parseHexToRgb(t.tokens.bgGround, [9, 10, 14]);
    const railRgb = parseHexToRgb(t.tokens.bgRail, [14, 16, 22]);
    const surfaceRgb = parseHexToRgb(t.tokens.bgSurface, [21, 24, 33]);
    const accentRgb = parseHexToRgb(t.tokens.accent, [240, 164, 62]);
    const okRgb = parseHexToRgb(t.tokens.ok, [54, 211, 153]);
    const errRgb = parseHexToRgb(t.tokens.err, [255, 123, 114]);

    const radius = RADIUS_SCALES[t.style.radius] || RADIUS_SCALES.balanced;
    const density = DENSITY_SCALES[t.style.density] || DENSITY_SCALES.comfortable;
    const fontEntry = FONT_STACKS[t.style.fontSans] || FONT_STACKS.default;
    const ambientStrength = Number.isFinite(Number(t.style.ambientStrength))
      ? Math.max(0, Math.min(2, Number(t.style.ambientStrength)))
      : 1;

    root.dataset.themeMode = isLight ? "light" : "dark";
    root.dataset.themeDensity = t.style.density in DENSITY_SCALES ? t.style.density : "comfortable";

    s.setProperty("--bg-frame", darkenHex(t.tokens.bgGround, isLight ? 0.07 : 0.35));
    s.setProperty("--bg-ground", t.tokens.bgGround);
    s.setProperty("--bg-rail", t.tokens.bgRail);
    s.setProperty("--bg-surface", t.tokens.bgSurface);
    s.setProperty("--bg-surface-hover", t.tokens.bgSurfaceHover);
    s.setProperty("--bg-inset", t.tokens.bgInset);
    s.setProperty("--bg-header", `rgba(${rgbStr(groundRgb)}, ${isLight ? 0.88 : 0.88})`);
    s.setProperty("--bg-dock", `rgba(${rgbStr(railRgb)}, ${isLight ? 0.96 : 0.98})`);
    s.setProperty("--bg-panel", `rgba(${rgbStr(surfaceRgb)}, ${isLight ? 0.88 : 0.80})`);
    s.setProperty("--ink-primary", t.tokens.inkPrimary);
    s.setProperty("--ink-secondary", t.tokens.inkSecondary);
    s.setProperty("--ink-muted", t.tokens.inkMuted);
    s.setProperty("--accent", t.tokens.accent);
    s.setProperty("--accent-hover", t.tokens.accentHover || lightenHex(t.tokens.accent, 0.14));
    s.setProperty("--accent-ink", isLight ? t.tokens.accent : lightenHex(t.tokens.accent, 0.18));
    s.setProperty("--accent-contrast", t.tokens.accentContrast);
    s.setProperty("--accent-tint", `rgba(${rgbStr(accentRgb)}, ${isLight ? 0.12 : 0.15})`);
    s.setProperty("--accent-border", `rgba(${rgbStr(accentRgb)}, ${isLight ? 0.36 : 0.34})`);
    s.setProperty("--ok", t.tokens.ok);
    s.setProperty("--ok-tint", `rgba(${rgbStr(okRgb)}, ${isLight ? 0.12 : 0.13})`);
    s.setProperty("--warn", t.tokens.accent);
    s.setProperty("--err", t.tokens.err);
    s.setProperty("--err-tint", `rgba(${rgbStr(errRgb)}, ${isLight ? 0.11 : 0.14})`);
    s.setProperty("--rule", isLight ? "rgba(15, 20, 30, 0.10)" : "rgba(255, 255, 255, 0.08)");
    s.setProperty("--rule-strong", isLight ? "rgba(15, 20, 30, 0.18)" : "rgba(255, 255, 255, 0.16)");
    s.setProperty("--hover-overlay", isLight ? "rgba(15, 20, 30, 0.055)" : "rgba(255, 255, 255, 0.06)");
    s.setProperty("--shadow-popover", isLight ? "0 18px 42px rgba(15, 20, 30, 0.14)" : "0 20px 48px rgba(0, 0, 0, 0.58)");
    s.setProperty("--font-sans", fontEntry.value);
    s.setProperty("--radius-sm", radius.sm);
    s.setProperty("--radius-md", radius.md);
    s.setProperty("--radius-lg", radius.lg);
    s.setProperty("--radius-pill", radius.pill);
    s.setProperty("--density-row-pad", density.rowPad);
    s.setProperty("--density-card-pad", density.cardPad);
    s.setProperty("--density-section-gap", density.sectionGap);
    s.setProperty("--ambient-strength", String(ambientStrength));
    s.setProperty("--theme-wallpaper", normalizeBackdropGradient(t.style.backdropGradient));

    const safeMode = new URLSearchParams(window.location.search).has("safe-theme");
    let styleTag = document.getElementById("terminusm-theme-custom-css");
    if (!styleTag) {
      styleTag = document.createElement("style");
      styleTag.id = "terminusm-theme-custom-css";
      document.head.appendChild(styleTag);
    }
    styleTag.textContent = safeMode
      ? SAFETY_GUARDRAILS_CSS
      : `${sanitizeCustomCss(t.customCss)}\n${SAFETY_GUARDRAILS_CSS}`;

    if (persistCache) {
      try {
        localStorage.setItem(THEME_CACHE_KEY, JSON.stringify(t));
      } catch {
        // Ignore storage quota errors
      }
    }

    if (notify && typeof this.onChange === "function") {
      this.onChange(t, accentRgb);
    }
    return accentRgb;
  }

  async loadFromServer() {
    try {
      const resp = await fetch("/api/themes");
      if (!resp.ok) return this.getActiveTheme();
      const snap = await resp.json();
      this.customThemes = Array.isArray(snap.customThemes) ? snap.customThemes : [];
      this.themesDir = snap.themesDir || "";
      this.warnings = Array.isArray(snap.warnings) ? snap.warnings : [];
      this.activeThemeId = snap.activeThemeId || DEFAULT_THEME_ID;
      const active = this.findTheme(this.activeThemeId);
      this.activeThemeId = active.id;
      this.applyTheme(active, { persistCache: true, notify: true });
      return active;
    } catch {
      return this.getActiveTheme();
    }
  }

  async selectTheme(id) {
    const target = this.findTheme(id);
    this.activeThemeId = target.id;
    this.applyTheme(target, { persistCache: true, notify: true });
    let persisted = false;
    try {
      const resp = await fetch("/api/themes/active", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ themeId: target.id }),
      });
      persisted = resp.ok;
    } catch (err) {
      console.warn("Could not persist active theme to backend:", err);
    }
    return { theme: target, persisted };
  }

  async saveCustomTheme(draft) {
    const payload = {
      ...cloneTheme(draft),
      id: draft.id?.trim() ? draft.id.trim().toLowerCase() : slugifyThemeId(draft.name),
      customCss: sanitizeCustomCss(draft.customCss || ""),
      builtin: false,
      schemaVersion: 1,
    };
    const resp = await fetch("/api/themes", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    const data = await resp.json().catch(() => ({}));
    if (!resp.ok) {
      throw new Error(data.error || `Failed to save theme (${resp.status})`);
    }
    const existingIdx = this.customThemes.findIndex((t) => t.id === data.id);
    if (existingIdx >= 0) this.customThemes[existingIdx] = data;
    else this.customThemes.push(data);
    this.customThemes.sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
    await this.selectTheme(data.id);
    return data;
  }

  async deleteCustomTheme(id) {
    const resp = await fetch(`/api/themes/${encodeURIComponent(id)}`, { method: "DELETE" });
    const data = await resp.json().catch(() => ({}));
    if (!resp.ok) {
      throw new Error(data.error || `Failed to delete theme (${resp.status})`);
    }
    this.customThemes = this.customThemes.filter((t) => t.id !== id);
    this.activeThemeId = data.activeThemeId || DEFAULT_THEME_ID;
    const active = this.findTheme(this.activeThemeId);
    this.applyTheme(active, { persistCache: true, notify: true });
    return active;
  }

  async resetToDefault() {
    return this.selectTheme(DEFAULT_THEME_ID);
  }

  exportThemeJson(theme) {
    const clean = {
      id: theme.builtin ? `${theme.id}-custom` : theme.id,
      name: theme.builtin ? `${theme.name} Copy` : theme.name,
      author: theme.author || "Custom",
      description: theme.description || "",
      schemaVersion: 1,
      mode: theme.mode === "light" ? "light" : "dark",
      tokens: { ...theme.tokens },
      style: { ...theme.style },
      customCss: theme.customCss || "",
    };
    return JSON.stringify(clean, null, 2);
  }

  parseImportedThemeJson(raw) {
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || !parsed.tokens || typeof parsed.tokens !== "object") {
      throw new Error("Theme JSON must contain a 'tokens' color object.");
    }
    const base = parsed.mode === "light" ? BUILTIN_THEMES[5] : BUILTIN_THEMES[0];
    const name = String(parsed.name || "Imported Theme").trim();
    const rawId = slugifyThemeId(parsed.id || name);
    const reserved = new Set(BUILTIN_THEMES.map((t) => t.id));
    const safeId = reserved.has(rawId) ? `${rawId}-custom` : rawId;
    return {
      id: safeId,
      name,
      author: parsed.author ? String(parsed.author) : "Imported",
      description: parsed.description ? String(parsed.description) : "",
      schemaVersion: 1,
      mode: parsed.mode === "light" ? "light" : "dark",
      tokens: { ...base.tokens, ...parsed.tokens },
      style: { ...base.style, ...(parsed.style || {}) },
      customCss: sanitizeCustomCss(parsed.customCss || ""),
    };
  }
}
