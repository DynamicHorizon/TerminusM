import { animate, createTimeline, stagger } from "/vendor/anime.esm.min.js";

const reducedMotionQuery = window.matchMedia("(prefers-reduced-motion: reduce)");

export function prefersReducedMotion() {
  return reducedMotionQuery.matches;
}

export function playLaunchIntro() {
  const splash = document.getElementById("launch-splash");
  if (!splash) return Promise.resolve();

  const urlParams = new URLSearchParams(window.location.search);
  if (prefersReducedMotion() || urlParams.has("nosplash")) {
    splash.hidden = true;
    return Promise.resolve();
  }

  const bars = splash.querySelectorAll(".splash-bar");
  const chars = splash.querySelectorAll(".splash-char");
  const ring = document.getElementById("splash-ring");
  const sub = document.getElementById("splash-sub");
  const dock = document.getElementById("transport-dock");
  const rail = document.getElementById("nav-rail");

  let settled = false;
  let resolvePromise;
  const donePromise = new Promise((res) => {
    resolvePromise = res;
  });

  const finishSplash = () => {
    if (settled) return;
    settled = true;
    splash.hidden = true;
    splash.removeEventListener("click", skipSplash);
    window.removeEventListener("keydown", skipOnKey);
    if (dock) {
      dock.style.opacity = "";
      dock.style.transform = "";
    }
    if (rail) {
      rail.style.opacity = "";
    }
    resolvePromise();
  };

  const skipSplash = () => {
    tl.pause();
    animate(splash, {
      opacity: 0,
      duration: 160,
      ease: "outQuad",
      onComplete: finishSplash,
    });
  };

  const skipOnKey = (e) => {
    if (e.key === "Escape" || e.key === "Enter" || e.code === "Space") {
      skipSplash();
    }
  };

  splash.addEventListener("click", skipSplash);
  window.addEventListener("keydown", skipOnKey);

  const tl = createTimeline({
    defaults: { ease: "outExpo" },
    onComplete: finishSplash,
  });

  tl.add(
    bars,
    {
      scaleY: [0.15, 1.18, 1],
      opacity: [0, 1],
      delay: stagger(42, { from: "center" }),
      duration: 420,
    },
    0
  )
    .add(
      ring,
      {
        scale: [0.55, 1.45],
        opacity: [0.65, 0],
        duration: 620,
        ease: "outCubic",
      },
      60
    )
    .add(
      chars,
      {
        translateY: [16, 0],
        opacity: [0, 1],
        delay: stagger(24),
        duration: 360,
      },
      160
    )
    .add(
      sub,
      {
        opacity: [0, 1],
        translateY: [6, 0],
        duration: 280,
      },
      340
    )
    .add(
      splash,
      {
        opacity: [1, 0],
        scale: [1, 1.03],
        duration: 320,
        ease: "inOutCubic",
      },
      820
    );

  if (dock) {
    tl.add(
      dock,
      {
        translateY: [14, 0],
        opacity: [0.6, 1],
        duration: 340,
      },
      860
    );
  }

  return donePromise;
}

export function animateViewEnter(container) {
  if (!container) return;
  if (prefersReducedMotion()) {
    animate(container, {
      opacity: [0.85, 1],
      duration: 120,
      ease: "outQuad",
    });
    return;
  }
  animate(container, {
    opacity: [0.65, 1],
    translateY: [8, 0],
    duration: 210,
    ease: "outExpo",
  });
}

export function animateListRows(selectorOrNodes) {
  const nodes =
    typeof selectorOrNodes === "string"
      ? Array.from(document.querySelectorAll(selectorOrNodes))
      : Array.from(selectorOrNodes || []);
  const target = nodes.slice(0, 12);
  if (!target.length || prefersReducedMotion()) return;

  animate(target, {
    opacity: [0.7, 1],
    translateY: [6, 0],
    delay: stagger(16),
    duration: 190,
    ease: "outCubic",
  });
}

export function animateGridCards(selectorOrNodes) {
  const nodes =
    typeof selectorOrNodes === "string"
      ? Array.from(document.querySelectorAll(selectorOrNodes))
      : Array.from(selectorOrNodes || []);
  const target = nodes.slice(0, 10);
  if (!target.length || prefersReducedMotion()) return;

  animate(target, {
    opacity: [0.72, 1],
    translateY: [10, 0],
    delay: stagger(20),
    duration: 220,
    ease: "outExpo",
  });
}

export function animateNowPlayingSwap(coverWrap, metaEl) {
  if (prefersReducedMotion()) {
    if (metaEl) {
      animate(metaEl, { opacity: [0.7, 1], duration: 140, ease: "outQuad" });
    }
    return;
  }
  if (coverWrap) {
    animate(coverWrap, {
      scale: [0.92, 1],
      opacity: [0.6, 1],
      duration: 260,
      ease: "outExpo",
    });
  }
  if (metaEl) {
    animate(metaEl, {
      translateY: [5, 0],
      opacity: [0.55, 1],
      duration: 240,
      ease: "outExpo",
    });
  }
}

export function openDrawerAnimated(drawerEl) {
  if (!drawerEl) return;
  drawerEl.hidden = false;
  drawerEl.style.opacity = "1";
  if (prefersReducedMotion()) {
    drawerEl.style.transform = "";
    return;
  }
  animate(drawerEl, {
    translateX: [26, 0],
    duration: 180,
    ease: "outExpo",
  });
}

export function closeDrawerAnimated(drawerEl, onDone) {
  if (!drawerEl || drawerEl.hidden) {
    if (onDone) onDone();
    return;
  }
  if (prefersReducedMotion()) {
    drawerEl.hidden = true;
    drawerEl.style.opacity = "";
    drawerEl.style.transform = "";
    if (onDone) onDone();
    return;
  }
  animate(drawerEl, {
    opacity: [1, 0],
    translateX: [0, 18],
    duration: 160,
    ease: "inQuad",
    onComplete: () => {
      drawerEl.hidden = true;
      drawerEl.style.opacity = "";
      drawerEl.style.transform = "";
      if (onDone) onDone();
    },
  });
}

export function openStageAnimated(stageEl) {
  if (!stageEl) return;
  stageEl.hidden = false;
  stageEl.style.opacity = "1";
  if (prefersReducedMotion()) {
    stageEl.style.transform = "";
    return;
  }
  animate(stageEl, {
    opacity: [0, 1],
    translateY: [22, 0],
    duration: 260,
    ease: "outExpo",
  });
}

export function closeStageAnimated(stageEl, onDone) {
  if (!stageEl || stageEl.hidden) {
    if (onDone) onDone();
    return;
  }
  if (prefersReducedMotion()) {
    stageEl.hidden = true;
    stageEl.style.opacity = "";
    stageEl.style.transform = "";
    if (onDone) onDone();
    return;
  }
  animate(stageEl, {
    opacity: [1, 0],
    translateY: [0, 18],
    duration: 180,
    ease: "inQuad",
    onComplete: () => {
      stageEl.hidden = true;
      stageEl.style.opacity = "";
      stageEl.style.transform = "";
      if (onDone) onDone();
    },
  });
}

export function pulseLike(btn) {
  if (!btn || prefersReducedMotion()) return;
  animate(btn, {
    scale: [1, 1.24, 1],
    duration: 240,
    ease: "outBack",
  });
}

export function pulsePlayButton(btn) {
  if (!btn || prefersReducedMotion()) return;
  animate(btn, {
    scale: [0.88, 1.07, 1],
    duration: 220,
    ease: "outBack",
  });
}

export function animateTransportPulse(btn) {
  if (!btn || prefersReducedMotion()) return;
  animate(btn, {
    scale: [0.84, 1.14, 1],
    duration: 240,
    ease: "outBack",
  });
}

export function animateTransportNudge(btn, dx = 4) {
  if (!btn || prefersReducedMotion()) return;
  animate(btn, {
    translateX: [0, dx, 0],
    scale: [1, 0.9, 1],
    duration: 210,
    ease: "outExpo",
  });
}

export function animateHeadingReveal(el) {
  if (!el || prefersReducedMotion()) return;
  animate(el, {
    opacity: [0, 1],
    translateY: [14, 0],
    letterSpacing: ["0.015em", "-0.03em"],
    duration: 380,
    ease: "outExpo",
    onComplete: () => {
      el.style.letterSpacing = "";
    },
  });
}

export function animateSectionHeaders(nodes) {
  const target = Array.from(nodes || []).slice(0, 6);
  if (!target.length || prefersReducedMotion()) return;
  animate(target, {
    opacity: [0, 1],
    translateX: [-10, 0],
    delay: stagger(45),
    duration: 280,
    ease: "outExpo",
  });
}

export function animateStudioCoverSwap(coverEl, metaEls) {
  if (prefersReducedMotion()) return;
  if (coverEl) {
    animate(coverEl, {
      scale: [0.93, 1],
      opacity: [0.35, 1],
      duration: 320,
      ease: "outExpo",
    });
  }
  const metas = Array.isArray(metaEls)
    ? metaEls.filter(Boolean)
    : metaEls
      ? [metaEls]
      : [];
  if (metas.length) {
    animate(metas, {
      translateY: [8, 0],
      opacity: [0, 1],
      delay: stagger(35),
      duration: 260,
      ease: "outExpo",
    });
  }
}

export function animateThemeCardPop(cardEl) {
  if (!cardEl || prefersReducedMotion()) return;
  animate(cardEl, {
    scale: [0.97, 1.015, 1],
    duration: 280,
    ease: "outBack",
  });
}

const rowFlashTimers = new WeakMap();

export function animateTrackRowPress(rowEl) {
  if (!rowEl) return;
  const prevTimer = rowFlashTimers.get(rowEl);
  if (prevTimer) clearTimeout(prevTimer);
  rowEl.classList.remove("is-press-flash");
  void rowEl.offsetWidth;
  rowEl.classList.add("is-press-flash");
  const timer = setTimeout(() => {
    rowEl.classList.remove("is-press-flash");
    rowFlashTimers.delete(rowEl);
  }, 260);
  rowFlashTimers.set(rowEl, timer);

  if (prefersReducedMotion()) return;
  animate(rowEl, {
    scale: [0.988, 1.004, 1],
    duration: 240,
    ease: "outBack(1.8)",
    onComplete: () => {
      rowEl.style.transform = "";
    },
  });
  const thumb = rowEl.querySelector(".track-thumb-btn, .quick-pick-thumb");
  if (thumb) {
    animate(thumb, {
      scale: [0.92, 1.04, 1],
      duration: 260,
      ease: "outBack(2.2)",
      onComplete: () => {
        thumb.style.transform = "";
      },
    });
  }
}

export function syncMarqueeText(containerEl) {
  if (!containerEl) return;
  const inner = containerEl.querySelector(".marquee-inner");
  if (!inner) return;
  containerEl.classList.remove("is-marquee");
  containerEl.style.removeProperty("--marquee-shift");
  containerEl.style.removeProperty("--marquee-duration");
  const containerWidth = containerEl.clientWidth;
  const textWidth = inner.scrollWidth;
  if (containerWidth > 0 && textWidth > containerWidth + 4) {
    const delta = textWidth - containerWidth + 24;
    const duration = Math.max(6, (textWidth - containerWidth) / 28 + 3);
    containerEl.style.setProperty("--marquee-shift", `-${Math.round(delta)}px`);
    containerEl.style.setProperty("--marquee-duration", `${duration.toFixed(1)}s`);
    containerEl.classList.add("is-marquee");
  }
}

export function bindImageReveal(rootEl) {
  if (!rootEl) return;
  const imgs = rootEl.querySelectorAll(
    "img.card-art, img.quick-access-art, img.detail-cover, img.studio-cover, .quick-pick-thumb img, img.rail-lib-art"
  );
  imgs.forEach((img) => {
    img.classList.add("img-reveal");
    if (img.complete && img.naturalWidth > 0) {
      img.classList.add("is-loaded");
      return;
    }
    const mark = () => img.classList.add("is-loaded");
    img.addEventListener("load", mark, { once: true });
    img.addEventListener("error", mark, { once: true });
  });
}

export function animateToastIn(el) {
  if (!el) return;
  if (prefersReducedMotion()) {
    animate(el, { opacity: [0, 1], duration: 120, ease: "outQuad" });
    return;
  }
  animate(el, {
    opacity: [0, 1],
    translateY: [10, 0],
    duration: 200,
    ease: "outExpo",
  });
}

export function animateToastOut(el, onDone) {
  if (!el) return;
  if (prefersReducedMotion()) {
    if (onDone) onDone();
    return;
  }
  animate(el, {
    opacity: [1, 0],
    translateY: [0, 6],
    duration: 150,
    ease: "inQuad",
    onComplete: onDone,
  });
}

export function openDialogAnimated(dialogEl) {
  if (!dialogEl) return;
  if (!dialogEl.open && typeof dialogEl.showModal === "function") {
    dialogEl.showModal();
  }
  if (prefersReducedMotion()) {
    dialogEl.style.opacity = "";
    dialogEl.style.transform = "";
    return;
  }
  animate(dialogEl, {
    opacity: [0, 1],
    scale: [0.95, 1],
    translateY: [10, 0],
    duration: 210,
    ease: "outExpo",
    onComplete: () => {
      dialogEl.style.opacity = "";
      dialogEl.style.transform = "";
    },
  });
}

export function closeDialogAnimated(dialogEl, onDone) {
  if (!dialogEl || !dialogEl.open) {
    if (onDone) onDone();
    return;
  }
  if (prefersReducedMotion()) {
    dialogEl.close();
    dialogEl.style.opacity = "";
    dialogEl.style.transform = "";
    if (onDone) onDone();
    return;
  }
  animate(dialogEl, {
    opacity: [1, 0],
    scale: [1, 0.96],
    translateY: [0, 6],
    duration: 140,
    ease: "inQuad",
    onComplete: () => {
      if (dialogEl.open) dialogEl.close();
      dialogEl.style.opacity = "";
      dialogEl.style.transform = "";
      if (onDone) onDone();
    },
  });
}

export function animatePopoverIn(el) {
  if (!el || prefersReducedMotion()) return;
  animate(el, {
    opacity: [0, 1],
    translateY: [-6, 0],
    duration: 150,
    ease: "outExpo",
    onComplete: () => {
      el.style.opacity = "";
      el.style.transform = "";
    },
  });
}

export function animateSubpanelEnter(el) {
  if (!el) return;
  if (prefersReducedMotion()) {
    animate(el, { opacity: [0.85, 1], duration: 110, ease: "outQuad" });
    return;
  }
  animate(el, {
    opacity: [0.55, 1],
    translateY: [6, 0],
    duration: 170,
    ease: "outExpo",
    onComplete: () => {
      el.style.opacity = "";
      el.style.transform = "";
    },
  });
}

const FREQ_MIN_HZ = 32;
const FREQ_MAX_HZ = 16000;
const STUDIO_TICKS = [
  { hz: 60, label: "60Hz" },
  { hz: 250, label: "250Hz" },
  { hz: 1000, label: "1kHz" },
  { hz: 4000, label: "4kHz" },
  { hz: 16000, label: "16kHz" },
];

export class AcousticSpectrum {
  constructor(containerEl, options = {}) {
    const opts =
      typeof options === "number" ? { mode: "studio", barCount: options } : options || {};
    this.containerEl = containerEl;
    this.mode = ["studio", "aurora", "horizon-eq", "pulse-ticks", "ribbon"].includes(opts.mode)
      ? opts.mode
      : "ribbon";
    this.barCount = Math.max(16, opts.barCount || (this.mode === "studio" ? 64 : 48));

    this.canvas = null;
    this.ctx = null;
    this.width = 0;
    this.height = 0;
    this.dpr = 1;
    this.resizeObserver = null;

    this.rafId = null;
    this.lastTs = 0;
    this.analyser = null;
    this.freqData = null;
    this.externalSpectrum = new Float32Array(64);
    this.hasExternalSpectrum = false;
    this.isPlaying = false;
    this.active = true;

    this.accentRgb = [240, 164, 62];
    this.gradKey = "";
    this.cachedBarGrad = null;
    this.cachedEchoGrad = null;
    this.cachedWaveGrad = null;
    this.cachedCrestGrad = null;
    this.levels = new Float32Array(this.barCount);
    this.echoLevels = new Float32Array(this.barCount);
    this.peaks = new Float32Array(this.barCount);
    this.peakVel = new Float32Array(this.barCount);
    this.binCenters = new Float32Array(this.barCount);
    this.binLow = new Uint16Array(this.barCount);
    this.binHigh = new Uint16Array(this.barCount);
    this.edgeWindow = new Float32Array(this.barCount);
    this.splineX = new Float32Array(this.barCount * 2 - 1);
    this.splineY = new Float32Array(this.barCount * 2 - 1);

    for (let i = 0; i < this.barCount; i++) {
      const t = i / Math.max(1, this.barCount - 1);
      this.edgeWindow[i] = Math.pow(Math.cos((Math.PI * 0.5) * t), 0.78);
    }

    this.mountCanvas();
    this.rebuildFreqBins();

    document.addEventListener("visibilitychange", () => {
      if (document.hidden) {
        this.stopLoop();
      } else if (this.isPlaying && this.active && !prefersReducedMotion()) {
        this.startLoop();
      }
    });
  }

  mountCanvas() {
    if (!this.containerEl) return;
    this.containerEl.innerHTML = "";
    const canvas = document.createElement("canvas");
    canvas.className = "spectrum-canvas";
    canvas.setAttribute("aria-hidden", "true");
    this.containerEl.appendChild(canvas);
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");

    if (typeof ResizeObserver === "function") {
      this.resizeObserver = new ResizeObserver(() => this.resize());
      this.resizeObserver.observe(this.containerEl);
    }
    this.resize();
  }

  rebindContainer(el) {
    if (this.resizeObserver) {
      this.resizeObserver.disconnect();
      this.resizeObserver = null;
    }
    this.containerEl = el || null;
    this.canvas = null;
    this.ctx = null;
    this.width = 0;
    this.height = 0;
    if (this.containerEl) {
      this.mountCanvas();
      if (this.isPlaying && this.active && !document.hidden && !prefersReducedMotion()) {
        this.startLoop();
      }
    }
  }

  resize() {
    if (!this.containerEl || !this.canvas || !this.ctx) return;
    const rect = this.containerEl.getBoundingClientRect();
    const w = rect.width;
    const h = rect.height;
    if (w < 2 || h < 2) {
      this.width = 0;
      this.height = 0;
      return;
    }
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const pw = Math.round(w * dpr);
    const ph = Math.round(h * dpr);
    if (this.canvas.width !== pw || this.canvas.height !== ph || this.dpr !== dpr) {
      this.canvas.width = pw;
      this.canvas.height = ph;
      this.dpr = dpr;
    }
    this.width = w;
    this.height = h;
    this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    this.drawFrame();
  }

  setAccentRgb(r, g, b) {
    const cr = Math.max(0, Math.min(255, Math.round(r)));
    const cg = Math.max(0, Math.min(255, Math.round(g)));
    const cb = Math.max(0, Math.min(255, Math.round(b)));
    this.accentRgb = [cr, cg, cb];
    if (this.rafId === null) {
      this.drawFrame();
    }
  }

  rebuildFreqBins() {
    const sampleRate = this.analyser?.context?.sampleRate || 48000;
    const fftSize = this.analyser?.fftSize || 1024;
    const binCount = this.analyser?.frequencyBinCount || fftSize / 2;
    const binHz = sampleRate / fftSize;
    const maxBin = Math.max(1, binCount - 1);
    const ratio = FREQ_MAX_HZ / FREQ_MIN_HZ;

    for (let i = 0; i < this.barCount; i++) {
      const f0 = FREQ_MIN_HZ * Math.pow(ratio, i / this.barCount);
      const f1 = FREQ_MIN_HZ * Math.pow(ratio, (i + 1) / this.barCount);
      const b0 = Math.max(0, Math.min(maxBin, f0 / binHz));
      const b1 = Math.max(b0, Math.min(maxBin, f1 / binHz));
      this.binCenters[i] = (b0 + b1) * 0.5;
      this.binLow[i] = Math.floor(b0);
      this.binHigh[i] = Math.min(maxBin, Math.ceil(b1));
    }
  }

  attachAnalyser(analyser) {
    this.analyser = analyser;
    if (!analyser) {
      this.freqData = null;
      return;
    }
    this.hasExternalSpectrum = false;
    this.freqData = new Uint8Array(analyser.frequencyBinCount);
    this.rebuildFreqBins();
  }

  setExternalSpectrum(bands) {
    if (!Array.isArray(bands) || !bands.length) {
      this.hasExternalSpectrum = false;
      return;
    }
    const count = Math.min(bands.length, this.externalSpectrum.length);
    for (let i = 0; i < count; i++) {
      this.externalSpectrum[i] = Math.max(0, Math.min(1, (Number(bands[i]) || 0) / 255));
    }
    for (let i = count; i < this.externalSpectrum.length; i++) {
      this.externalSpectrum[i] = 0;
    }
    this.hasExternalSpectrum = true;
    if (this.isPlaying && this.active && !document.hidden && !prefersReducedMotion()) {
      this.startLoop();
    }
  }

  setActive(active) {
    this.active = Boolean(active);
    if (!this.active) {
      if (prefersReducedMotion()) {
        this.resetLevels();
        this.stopLoop();
        this.drawFrame();
      } else {
        this.startLoop();
      }
    } else {
      this.resize();
      if (this.isPlaying && !document.hidden && !prefersReducedMotion()) {
        this.startLoop();
      }
    }
  }

  setPlaying(playing) {
    this.isPlaying = Boolean(playing);
    if (this.isPlaying && this.active && !document.hidden && !prefersReducedMotion()) {
      this.startLoop();
    } else if (prefersReducedMotion()) {
      this.resetLevels();
      this.stopLoop();
      this.drawFrame();
    } else {
      this.startLoop();
    }
  }

  resetLevels() {
    this.levels.fill(0);
    this.echoLevels.fill(0);
    this.peaks.fill(0);
    this.peakVel.fill(0);
  }

  sampleBandEnergy(i, len) {
    if (!this.freqData) return 0;
    const low = this.binLow[i];
    const high = this.binHigh[i];
    const center = this.binCenters[i];
    let val = 0;

    if (high - low <= 1) {
      const i0 = Math.min(len - 1, Math.floor(center));
      const i1 = Math.min(len - 1, i0 + 1);
      const frac = center - i0;
      val = (this.freqData[i0] * (1 - frac) + this.freqData[i1] * frac) / 255;
    } else {
      let sum = 0;
      let count = 0;
      for (let b = low; b <= high && b < len; b++) {
        sum += this.freqData[b];
        count++;
      }
      val = count > 0 ? sum / (count * 255) : 0;
    }

    const weight = 0.85 + 0.45 * (i / Math.max(1, this.barCount - 1));
    const weighted = Math.min(1, val * weight);
    return Math.pow(weighted, 1.32);
  }

  startLoop() {
    if (this.rafId !== null || prefersReducedMotion() || document.hidden) return;
    this.lastTs = performance.now();
    const tick = (now) => {
      if (document.hidden || prefersReducedMotion()) {
        this.rafId = null;
        return;
      }
      const dt = Math.min(0.05, Math.max(0.001, (now - this.lastTs) / 1000));
      this.lastTs = now;
      const frameScale = dt * 60;
      const driving = this.isPlaying && this.active;

      if (driving && this.analyser && this.freqData) {
        this.analyser.getByteFrequencyData(this.freqData);
      }

      const len = this.freqData ? this.freqData.length : 0;
      const attackFactor = 1 - Math.pow(1 - 0.55, frameScale);
      const releaseFactor = 1 - Math.pow(1 - 0.18, frameScale);
      const echoAttack = 1 - Math.pow(1 - 0.36, frameScale);
      const echoRelease = 1 - Math.pow(1 - 0.08, frameScale);

      let maxEnergy = 0;
      for (let i = 0; i < this.barCount; i++) {
        let target = 0;
        if (driving) {
          if (this.analyser && len > 0) {
            target = this.sampleBandEnergy(i, len);
          } else if (this.hasExternalSpectrum) {
            const extLen = this.externalSpectrum.length;
            const pos = (i / Math.max(1, this.barCount - 1)) * (extLen - 1);
            const i0 = Math.floor(pos);
            const i1 = Math.min(extLen - 1, i0 + 1);
            const frac = pos - i0;
            const v = this.externalSpectrum[i0] * (1 - frac) + this.externalSpectrum[i1] * frac;
            const weight = 0.85 + 0.45 * (i / Math.max(1, this.barCount - 1));
            target = Math.pow(Math.min(1, v * weight), 1.32);
          } else {
            const t = now * 0.0032;
            const wave =
              0.24 +
              Math.sin(t + i * 0.28) * 0.14 +
              Math.cos(t * 0.65 - i * 0.17) * 0.09;
            target = Math.max(0.04, Math.min(0.75, wave));
          }
        }

        const cur = this.levels[i];
        const next = cur + (target - cur) * (target > cur ? attackFactor : releaseFactor);
        this.levels[i] = next < 0.0015 && target === 0 ? 0 : next;

        const echo = this.echoLevels[i];
        const nextEcho =
          echo + (this.levels[i] - echo) * (this.levels[i] > echo ? echoAttack : echoRelease);
        this.echoLevels[i] = nextEcho < 0.0015 && target === 0 ? 0 : nextEcho;

        if (this.levels[i] >= this.peaks[i]) {
          this.peaks[i] = this.levels[i];
          this.peakVel[i] = 0;
        } else {
          this.peakVel[i] += 0.55 * dt;
          const decayed = this.peaks[i] - this.peakVel[i] * dt;
          this.peaks[i] = decayed < 0.002 ? 0 : Math.max(this.levels[i], decayed);
        }

        if (this.levels[i] > maxEnergy) maxEnergy = this.levels[i];
        if (this.echoLevels[i] > maxEnergy) maxEnergy = this.echoLevels[i];
        if (this.peaks[i] > maxEnergy) maxEnergy = this.peaks[i];
      }

      if (this.width >= 2 && this.height >= 2) {
        this.drawFrame();
      }

      if (!driving && maxEnergy < 0.004) {
        this.resetLevels();
        this.drawFrame();
        this.rafId = null;
        return;
      }

      this.rafId = requestAnimationFrame(tick);
    };
    this.rafId = requestAnimationFrame(tick);
  }

  stopLoop() {
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
  }

  drawFrame() {
    if (!this.ctx || this.width < 2 || this.height < 2) return;
    if (this.mode === "studio") {
      this.drawStudio();
    } else if (this.mode === "aurora") {
      this.drawAurora();
    } else if (this.mode === "horizon-eq") {
      this.drawHorizonEq();
    } else if (this.mode === "pulse-ticks") {
      this.drawPulseTicks();
    } else {
      this.drawRibbon();
    }
  }

  ensureCachedGradients(w, h, pal) {
    const { r, g, b, hiR, hiG, hiB, loR, loG, loB } = pal;
    const key = `${this.mode}|${Math.round(w)}|${Math.round(h)}|${r},${g},${b}`;
    if (this.gradKey === key) return;
    this.gradKey = key;
    const ctx = this.ctx;
    if (this.mode === "horizon-eq") {
      const barGrad = ctx.createLinearGradient(0, h, 0, 1);
      barGrad.addColorStop(0, `rgba(${loR}, ${loG}, ${loB}, 0.58)`);
      barGrad.addColorStop(0.55, `rgba(${r}, ${g}, ${b}, 0.92)`);
      barGrad.addColorStop(1, `rgba(${hiR}, ${hiG}, ${hiB}, 0.98)`);
      this.cachedBarGrad = barGrad;
    } else if (this.mode === "aurora") {
      const maxAmp = Math.max(8, h - 5);
      const echoGrad = ctx.createLinearGradient(0, h - maxAmp, 0, h);
      echoGrad.addColorStop(0, `rgba(${hiR}, ${hiG}, ${hiB}, 0.28)`);
      echoGrad.addColorStop(0.55, `rgba(${r}, ${g}, ${b}, 0.26)`);
      echoGrad.addColorStop(1, `rgba(${loR}, ${loG}, ${loB}, 0.04)`);
      this.cachedEchoGrad = echoGrad;

      const waveGrad = ctx.createLinearGradient(0, h - maxAmp, 0, h);
      waveGrad.addColorStop(0, `rgba(${hiR}, ${hiG}, ${hiB}, 0.56)`);
      waveGrad.addColorStop(0.45, `rgba(${r}, ${g}, ${b}, 0.42)`);
      waveGrad.addColorStop(1, `rgba(${loR}, ${loG}, ${loB}, 0.06)`);
      this.cachedWaveGrad = waveGrad;

      const crestGrad = ctx.createLinearGradient(0, 0, w, 0);
      crestGrad.addColorStop(0, `rgba(${r}, ${g}, ${b}, 0.14)`);
      crestGrad.addColorStop(0.25, `rgba(${r}, ${g}, ${b}, 0.85)`);
      crestGrad.addColorStop(0.5, `rgba(${hiR}, ${hiG}, ${hiB}, 0.98)`);
      crestGrad.addColorStop(0.75, `rgba(${r}, ${g}, ${b}, 0.85)`);
      crestGrad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0.14)`);
      this.cachedCrestGrad = crestGrad;
    }
  }

  drawHorizonEq() {
    const ctx = this.ctx;
    const w = this.width;
    const h = this.height;
    const n = this.barCount;
    const usableH = Math.max(12, h - 4);
    const pal = this.getPalette();
    const { r, g, b, hiR, hiG, hiB } = pal;

    this.ensureCachedGradients(w, h, pal);
    ctx.clearRect(0, 0, w, h);

    // Subtle console baseline hairline
    ctx.fillStyle = `rgba(${r}, ${g}, ${b}, 0.22)`;
    ctx.fillRect(0, h - 1, w, 1);

    const step = w / n;
    const barW = Math.max(2, Math.min(8, step * 0.62));
    const rad = Math.min(1.8, barW * 0.45);
    const mid = (n - 1) * 0.5;

    // Soft ambient horizon glow rising off the seek-bar seam weighted by overall energy
    let maxE = 0;
    for (let i = 0; i < n; i++) {
      if (this.levels[i] > maxE) maxE = this.levels[i];
    }
    if (maxE > 0.015) {
      const glowH = Math.min(h, Math.max(8, usableH * (0.45 + maxE * 0.6)));
      const glowGrad = ctx.createLinearGradient(0, h, 0, h - glowH);
      glowGrad.addColorStop(0, `rgba(${r}, ${g}, ${b}, ${(0.18 + maxE * 0.18).toFixed(2)})`);
      glowGrad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0)`);
      ctx.fillStyle = glowGrad;
      ctx.fillRect(0, h - glowH, w, glowH);
    }

    const barGrad = this.cachedBarGrad;

    for (let i = 0; i < n; i++) {
      const distNorm = Math.abs(i - mid) / Math.max(1, mid);
      // Mirror energy symmetrically from bass center to airy edges with musical contrast
      const bandPos = Math.pow(distNorm, 0.92) * (n - 1);
      const b0 = Math.min(n - 1, Math.floor(bandPos));
      const b1 = Math.min(n - 1, b0 + 1);
      const frac = bandPos - b0;
      const rawL = this.levels[b0] * (1 - frac) + this.levels[b1] * frac;
      const rawP = this.peaks[b0] * (1 - frac) + this.peaks[b1] * frac;

      const env = 0.24 + 0.76 * Math.pow(Math.cos(distNorm * Math.PI * 0.48), 0.7);
      const contrast = Math.pow(Math.max(0, Math.min(1, rawL * env * 1.18)), 1.24);
      const peakC = Math.pow(Math.max(0, Math.min(1, rawP * env * 1.18)), 1.2);
      const x = (i + 0.5) * step - barW * 0.5;

      if (contrast < 0.015) {
        ctx.fillStyle = `rgba(${r}, ${g}, ${b}, 0.20)`;
        ctx.fillRect(x, h - 2, barW, 2);
      } else {
        const barH = Math.max(2, contrast * usableH);
        const y = h - barH;
        const capR = Math.min(rad, barH * 0.5);
        ctx.fillStyle = barGrad;
        ctx.beginPath();
        ctx.moveTo(x, h);
        ctx.lineTo(x, y + capR);
        ctx.quadraticCurveTo(x, y, x + capR, y);
        ctx.lineTo(x + barW - capR, y);
        ctx.quadraticCurveTo(x + barW, y, x + barW, y + capR);
        ctx.lineTo(x + barW, h);
        ctx.closePath();
        ctx.fill();
      }

      if (peakC > 0.06) {
        const py = Math.max(0.5, h - peakC * usableH - 2.5);
        ctx.fillStyle = `rgba(${hiR}, ${hiG}, ${hiB}, ${Math.min(0.95, 0.35 + peakC * 0.75).toFixed(2)})`;
        ctx.fillRect(x, py, barW, 1.5);
      }
    }
  }

  drawAurora() {
    const ctx = this.ctx;
    const w = this.width;
    const h = this.height;
    const n = this.barCount;
    const totalPts = n * 2 - 1;
    const center = n - 1;
    const maxAmp = Math.max(8, h - 5);
    const pal = this.getPalette();
    const { r, g, b, hiR, hiG, hiB, loR, loG, loB } = pal;

    this.ensureCachedGradients(w, h, pal);
    ctx.clearRect(0, 0, w, h);

    const xs = this.splineX;
    const ys = this.splineY;
    let maxVal = 0;
    for (let i = 0; i < totalPts; i++) {
      const dist = Math.abs(i - center);
      xs[i] = (i / (totalPts - 1)) * w;
      const e = this.echoLevels[dist] * (0.28 + 0.72 * this.edgeWindow[dist]);
      if (e > maxVal) maxVal = e;
      ys[i] = h - 1 - e * maxAmp;
    }

    if (maxVal < 0.006) {
      ctx.strokeStyle = `rgba(${r}, ${g}, ${b}, 0.28)`;
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.moveTo(w * 0.04, h - 1);
      ctx.lineTo(w * 0.96, h - 1);
      ctx.stroke();
      return;
    }

    // Soft rising mist veil behind the wave
    const mistGrad = ctx.createLinearGradient(0, h, 0, Math.max(0, h - maxAmp * (0.55 + maxVal * 0.75)));
    mistGrad.addColorStop(0, `rgba(${loR}, ${loG}, ${loB}, ${(0.20 + maxVal * 0.24).toFixed(2)})`);
    mistGrad.addColorStop(0.6, `rgba(${r}, ${g}, ${b}, ${(0.08 + maxVal * 0.12).toFixed(2)})`);
    mistGrad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0)`);
    ctx.fillStyle = mistGrad;
    ctx.fillRect(0, 0, w, h);

    // Back echo fluid wave
    this.traceSmoothPath(ctx, xs, ys, totalPts, h);
    ctx.fillStyle = this.cachedEchoGrad;
    ctx.fill();

    // Subtle harmonic peak rays rising off every 3rd band crest (allocation-free)
    ctx.lineWidth = 1;
    for (let i = 0; i < totalPts; i += 3) {
      const dist = Math.abs(i - center);
      const p = this.peaks[dist] * (0.28 + 0.72 * this.edgeWindow[dist]);
      if (p < 0.16) continue;
      const pyTop = Math.max(1, h - 1 - p * maxAmp * 1.04);
      const pyBot = h - 1 - this.levels[dist] * (0.28 + 0.72 * this.edgeWindow[dist]) * maxAmp;
      ctx.strokeStyle = `rgba(${hiR}, ${hiG}, ${hiB}, ${Math.min(0.42, p * 0.56).toFixed(2)})`;
      ctx.beginPath();
      ctx.moveTo(xs[i], Math.min(h - 1, pyBot));
      ctx.lineTo(xs[i], pyTop);
      ctx.stroke();
    }

    // Primary luminous aurora wave fill
    for (let i = 0; i < totalPts; i++) {
      const dist = Math.abs(i - center);
      const v = this.levels[dist] * (0.28 + 0.72 * this.edgeWindow[dist]);
      ys[i] = h - 1 - v * maxAmp;
    }
    this.traceSmoothPath(ctx, xs, ys, totalPts, h);
    ctx.fillStyle = this.cachedWaveGrad;
    ctx.fill();

    // Glowing crest hairline
    this.traceSmoothPath(ctx, xs, ys, totalPts, null);
    ctx.strokeStyle = this.cachedCrestGrad;
    ctx.lineWidth = 1.8;
    ctx.lineJoin = "round";
    ctx.stroke();
  }

  drawPulseTicks() {
    const ctx = this.ctx;
    const w = this.width;
    const h = this.height;
    const n = this.barCount;
    const usableH = Math.max(8, h - 3);
    const { r, g, b, hiR, hiG, hiB } = this.getPalette();

    ctx.clearRect(0, 0, w, h);

    // Symmetrical precision micro-pulse ticks anchored cleanly on the seek seam
    const step = w / n;
    const tickW = Math.max(1.5, Math.min(2.6, step * 0.24));
    const mid = (n - 1) * 0.5;
    const tickGrad = ctx.createLinearGradient(0, h, 0, 1);
    tickGrad.addColorStop(0, `rgba(${r}, ${g}, ${b}, 0.52)`);
    tickGrad.addColorStop(0.65, `rgba(${r}, ${g}, ${b}, 0.92)`);
    tickGrad.addColorStop(1, `rgba(${hiR}, ${hiG}, ${hiB}, 1)`);

    for (let i = 0; i < n; i++) {
      const distNorm = Math.abs(i - mid) / Math.max(1, mid);
      const bandIdx = Math.min(n - 1, Math.round(distNorm * (n - 1)));
      const env = Math.pow(Math.cos(distNorm * Math.PI * 0.48), 0.52);
      const level = this.levels[bandIdx] * env;
      const peak = this.peaks[bandIdx] * env;
      const x = (i + 0.5) * step - tickW * 0.5;

      if (level < 0.012) {
        ctx.fillStyle = `rgba(${r}, ${g}, ${b}, 0.18)`;
        ctx.fillRect(x, h - 2, tickW, 2);
      } else {
        const tickH = Math.max(2, level * usableH);
        const y = h - tickH;
        ctx.fillStyle = tickGrad;
        ctx.fillRect(x, y, tickW, tickH);
      }

      if (peak > 0.04) {
        const py = Math.max(0.5, h - peak * usableH - 2.5);
        ctx.fillStyle = `rgba(${hiR}, ${hiG}, ${hiB}, ${Math.min(0.95, peak * 1.4).toFixed(2)})`;
        ctx.fillRect(x, py, tickW, 1.5);
      }
    }
  }

  getPalette() {
    const [r, g, b] = this.accentRgb;
    const hiR = Math.min(255, Math.round(r * 0.42 + 255 * 0.58));
    const hiG = Math.min(255, Math.round(g * 0.42 + 240 * 0.58));
    const hiB = Math.min(255, Math.round(b * 0.42 + 210 * 0.58));
    const loR = Math.round(r * 0.66);
    const loG = Math.round(g * 0.62);
    const loB = Math.round(b * 0.56);
    return { r, g, b, hiR, hiG, hiB, loR, loG, loB };
  }

  traceSmoothPath(ctx, xs, ys, count, baselineY) {
    ctx.beginPath();
    ctx.moveTo(xs[0], ys[0]);
    for (let i = 1; i < count - 1; i++) {
      const mx = (xs[i] + xs[i + 1]) * 0.5;
      const my = (ys[i] + ys[i + 1]) * 0.5;
      ctx.quadraticCurveTo(xs[i], ys[i], mx, my);
    }
    ctx.lineTo(xs[count - 1], ys[count - 1]);
    if (baselineY !== null) {
      ctx.lineTo(xs[count - 1], baselineY);
      ctx.lineTo(xs[0], baselineY);
      ctx.closePath();
    }
  }

  drawStudio() {
    const ctx = this.ctx;
    const w = this.width;
    const h = this.height;
    const axisH = 18;
    const plotH = Math.max(24, h - axisH);
    const n = this.barCount;
    const { r, g, b, hiR, hiG, hiB, loR, loG, loB } = this.getPalette();

    ctx.clearRect(0, 0, w, h);

    // Subtle horizontal dB calibration hairlines
    ctx.strokeStyle = "rgba(255, 255, 255, 0.045)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let s = 1; s <= 4; s++) {
      const y = Math.round(plotH * (1 - s * 0.25)) + 0.5;
      const clampedY = Math.min(plotH - 0.5, Math.max(0.5, y));
      ctx.moveTo(0, clampedY);
      ctx.lineTo(w, clampedY);
    }
    ctx.stroke();

    // Subtle translucent smooth envelope glow behind bars
    const step = w / n;
    const xs = this.splineX;
    const ys = this.splineY;
    let activePeak = 0;
    for (let i = 0; i < n; i++) {
      xs[i] = (i + 0.5) * step;
      const e = Math.max(this.levels[i], this.echoLevels[i] * 0.85);
      if (e > activePeak) activePeak = e;
      ys[i] = plotH - e * (plotH - 6);
    }
    if (activePeak > 0.01) {
      this.traceSmoothPath(ctx, xs, ys, n, plotH);
      const glowGrad = ctx.createLinearGradient(0, 0, 0, plotH);
      glowGrad.addColorStop(0, `rgba(${r}, ${g}, ${b}, 0.16)`);
      glowGrad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0.0)`);
      ctx.fillStyle = glowGrad;
      ctx.fill();
    }

    // 64 slender precision bars with crisp top-only rounded caps
    const barW = Math.max(1.5, Math.min(6, step * 0.54));
    const rad = Math.min(1.5, barW * 0.5);
    const barGrad = ctx.createLinearGradient(0, plotH, 0, 0);
    barGrad.addColorStop(0, `rgba(${loR}, ${loG}, ${loB}, 0.72)`);
    barGrad.addColorStop(0.62, `rgba(${r}, ${g}, ${b}, 0.94)`);
    barGrad.addColorStop(1, `rgba(${hiR}, ${hiG}, ${hiB}, 0.98)`);

    for (let i = 0; i < n; i++) {
      const level = this.levels[i];
      const barH = Math.max(1.5, level * (plotH - 6));
      const x = (i + 0.5) * step - barW * 0.5;
      const y = plotH - barH;

      if (level < 0.01) {
        ctx.fillStyle = `rgba(${r}, ${g}, ${b}, 0.24)`;
        ctx.fillRect(x, plotH - 1.5, barW, 1.5);
      } else {
        ctx.fillStyle = barGrad;
        const capR = Math.min(rad, barH);
        ctx.beginPath();
        ctx.moveTo(x, plotH);
        ctx.lineTo(x, y + capR);
        ctx.quadraticCurveTo(x, y, x + capR, y);
        ctx.lineTo(x + barW - capR, y);
        ctx.quadraticCurveTo(x + barW, y, x + barW, y + capR);
        ctx.lineTo(x + barW, plotH);
        ctx.closePath();
        ctx.fill();
      }

      // Independent floating 2px peak-hold cap
      const p = this.peaks[i];
      if (p > 0.025) {
        const capY = Math.max(1, plotH - p * (plotH - 6) - 3);
        const alpha = Math.min(0.95, p * 1.45);
        ctx.fillStyle = `rgba(${hiR}, ${hiG}, ${hiB}, ${alpha.toFixed(2)})`;
        ctx.fillRect(x, capY, barW, 2);
      }
    }

    // Frequency axis baseline and ticks
    ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, plotH + 0.5);
    ctx.lineTo(w, plotH + 0.5);
    ctx.stroke();

    ctx.font = '10px "Chivo Mono", ui-monospace, monospace';
    ctx.fillStyle = "rgba(178, 186, 201, 0.55)";
    ctx.textBaseline = "bottom";
    const logSpan = Math.log(FREQ_MAX_HZ / FREQ_MIN_HZ);
    for (let t = 0; t < STUDIO_TICKS.length; t++) {
      const tick = STUDIO_TICKS[t];
      const frac = Math.max(0, Math.min(1, Math.log(tick.hz / FREQ_MIN_HZ) / logSpan));
      const tx = frac * w;
      if (frac < 0.05) ctx.textAlign = "left";
      else if (frac > 0.94) ctx.textAlign = "right";
      else ctx.textAlign = "center";
      ctx.fillText(tick.label, tx, h - 2);
    }
  }

  drawRibbon() {
    const ctx = this.ctx;
    const w = this.width;
    const h = this.height;
    const n = this.barCount;
    const totalPts = n * 2 - 1;
    const center = n - 1;
    const maxAmp = Math.max(6, h - 3);
    const { r, g, b, hiR, hiG, hiB } = this.getPalette();

    ctx.clearRect(0, 0, w, h);

    // Subtle resting hairline along the seek bar seam
    ctx.strokeStyle = `rgba(${r}, ${g}, ${b}, 0.22)`;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, h - 0.5);
    ctx.lineTo(w, h - 0.5);
    ctx.stroke();

    const xs = this.splineX;
    const ys = this.splineY;
    let maxVal = 0;
    for (let i = 0; i < totalPts; i++) {
      const dist = Math.abs(i - center);
      xs[i] = (i / (totalPts - 1)) * w;
      const e = this.echoLevels[dist] * this.edgeWindow[dist];
      if (e > maxVal) maxVal = e;
      ys[i] = h - 1 - e * maxAmp;
    }
    if (maxVal < 0.005) return;

    // Secondary soft echo ribbon fill
    this.traceSmoothPath(ctx, xs, ys, totalPts, h);
    const echoGrad = ctx.createLinearGradient(0, 0, 0, h);
    echoGrad.addColorStop(0, `rgba(${r}, ${g}, ${b}, 0.2)`);
    echoGrad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0.02)`);
    ctx.fillStyle = echoGrad;
    ctx.fill();

    // Primary luminous ribbon fill
    for (let i = 0; i < totalPts; i++) {
      const dist = Math.abs(i - center);
      const v = this.levels[dist] * this.edgeWindow[dist];
      ys[i] = h - 1 - v * maxAmp;
    }
    this.traceSmoothPath(ctx, xs, ys, totalPts, h);
    const fillGrad = ctx.createLinearGradient(0, 0, 0, h);
    fillGrad.addColorStop(0, `rgba(${r}, ${g}, ${b}, 0.36)`);
    fillGrad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0.03)`);
    ctx.fillStyle = fillGrad;
    ctx.fill();

    // Razor-sharp 1.5px primary spline highlight fading cleanly at outer edges
    this.traceSmoothPath(ctx, xs, ys, totalPts, null);
    const strokeGrad = ctx.createLinearGradient(0, 0, w, 0);
    strokeGrad.addColorStop(0, `rgba(${r}, ${g}, ${b}, 0.08)`);
    strokeGrad.addColorStop(0.28, `rgba(${r}, ${g}, ${b}, 0.78)`);
    strokeGrad.addColorStop(0.5, `rgba(${hiR}, ${hiG}, ${hiB}, 0.96)`);
    strokeGrad.addColorStop(0.72, `rgba(${r}, ${g}, ${b}, 0.78)`);
    strokeGrad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0.08)`);
    ctx.strokeStyle = strokeGrad;
    ctx.lineWidth = 1.5;
    ctx.lineJoin = "round";
    ctx.stroke();
  }
}

export function animateSelectMenuOpen(menuEl, chevronEl, flipUp = false) {
  if (!menuEl) return;
  menuEl.style.transformOrigin = flipUp ? "bottom center" : "top center";
  if (prefersReducedMotion()) {
    if (chevronEl) chevronEl.style.transform = "rotate(180deg)";
    animate(menuEl, { opacity: [0, 1], duration: 100, ease: "outQuad" });
    return;
  }
  animate(menuEl, {
    opacity: [0, 1],
    translateY: [flipUp ? 6 : -6, 0],
    scaleY: [0.94, 1],
    duration: 180,
    ease: "outExpo",
  });
  if (chevronEl) {
    animate(chevronEl, {
      rotate: 180,
      duration: 180,
      ease: "outExpo",
    });
  }
  const items = Array.from(menuEl.querySelectorAll(".tm-select-option")).slice(0, 8);
  if (items.length) {
    animate(items, {
      opacity: [0, 1],
      translateY: [flipUp ? 4 : -4, 0],
      delay: stagger(14),
      duration: 150,
      ease: "outCubic",
    });
  }
}

export function animateSelectMenuClose(menuEl, chevronEl, flipUp = false, onDone) {
  if (!menuEl) {
    if (chevronEl) chevronEl.style.transform = "";
    if (onDone) onDone();
    return;
  }
  if (prefersReducedMotion()) {
    if (chevronEl) chevronEl.style.transform = "";
    animate(menuEl, {
      opacity: [1, 0],
      duration: 80,
      ease: "outQuad",
      onComplete: () => {
        if (onDone) onDone();
      },
    });
    return;
  }
  if (chevronEl) {
    animate(chevronEl, {
      rotate: 0,
      duration: 140,
      ease: "outQuad",
    });
  }
  animate(menuEl, {
    opacity: [1, 0],
    translateY: [0, flipUp ? 4 : -4],
    scaleY: [1, 0.96],
    duration: 115,
    ease: "inQuad",
    onComplete: () => {
      if (onDone) onDone();
    },
  });
}

export function animateSelectConfirm(triggerEl) {
  if (!triggerEl || prefersReducedMotion()) return;
  animate(triggerEl, {
    scale: [0.985, 1],
    duration: 120,
    ease: "outCubic",
  });
}

export function animateDetailsReveal(bodyEl) {
  if (!bodyEl) return;
  if (prefersReducedMotion()) {
    animate(bodyEl, { opacity: [0, 1], duration: 90, ease: "outQuad" });
    return;
  }
  animate(bodyEl, {
    opacity: [0, 1],
    translateY: [-6, 0],
    duration: 175,
    ease: "outExpo",
  });
}
