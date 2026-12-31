import {
  AcousticSpectrum,
  animateDetailsReveal,
  animateGridCards,
  animateHeadingReveal,
  animateListRows,
  animateNowPlayingSwap,
  animatePopoverIn,
  animateSectionHeaders,
  animateSelectConfirm,
  animateSelectMenuClose,
  animateSelectMenuOpen,
  animateStudioCoverSwap,
  animateSubpanelEnter,
  animateThemeCardPop,
  animateToastIn,
  animateToastOut,
  animateTrackRowPress,
  animateTransportNudge,
  animateTransportPulse,
  animateViewEnter,
  bindImageReveal,
  closeDialogAnimated,
  closeDrawerAnimated,
  closeStageAnimated,
  openDialogAnimated,
  openDrawerAnimated,
  openStageAnimated,
  playLaunchIntro,
  pulseLike,
  pulsePlayButton,
  syncMarqueeText,
} from "/motion.js";
import {
  AUTO_INTENSITIES,
  CROSSFADE_OPTIONS,
  DSP_ENGINE_STYLES,
  ENGINE_MODES,
  ENHANCEMENT_MODES,
  EQ_FREQUENCIES,
  EQ_LABELS,
  EQ_PRESETS,
  OUTPUT_MODES,
  parseAutoEqText,
  SPATIAL_ENGINE_MODES,
  SPATIAL_PRESETS,
  TASTE_PRESETS,
  TerminusAudioDSP,
} from "/audio-dsp.js";
import {
  cloneTheme,
  DENSITY_SCALES,
  FONT_STACKS,
  RADIUS_SCALES,
  slugifyThemeId,
  ThemeManager,
} from "/themes.js";

const APP_VERSION_LABEL = "v1.1.0";
const SESSION_STORAGE_KEY = "terminusm_playback_session";
const MAX_CLIENT_SESSION_QUEUE = 50;
const themeManager = new ThemeManager();
themeManager.applyCachedThemeSync();

const state = {
  view: "explore", // explore | search | liked | albums | playlists | history | offline | settings | album | artist | playlist
  viewArg: null,
  exploreCategory: "all", // all | music | albums | playlists | artists
  settingsTab: "audio", // audio | themes | updates
  themeDraft: null,
  appInfo: null,
  updateCheckState: null, // { loading, result }
  updateInstallState: null,
  updatePollTimer: null,
  searchQuery: "",
  searchFilter: "all",
  homeShelves: null,
  searchResults: null,
  library: {
    likedSongs: [],
    savedAlbums: [],
    playlists: [],
    recentHistory: [],
    offlineTracks: [],
    offlineTotalBytes: 0,
    scrobbleEnabled: true,
    authStatus: {
      connected: false,
      mode: "none",
      accountName: null,
      accountHandle: null,
      accountAvatar: null,
      lastSyncedAt: null,
      likedCount: 0,
      albumsCount: 0,
      playlistsCount: 0,
      sessionExpired: false,
      oauthConfigured: false,
      oauthClientIdHint: null,
    },
  },
  browserOauthPollTimer: null,
  browserOauthUrl: null,
  browserOauthBusy: false,
  libraryFilter: "",
  albumFilter: "",
  downloadFormat: localStorage.getItem("terminusm_dl_fmt") || "best",
  downloadingIds: new Set(),
  likedIdSet: new Set(),
  offlineIdSet: new Set(),
  currentAudioMeta: null,
  reportedVideoKey: null,
  playSeq: 0,
  isBuffering: false,
  prefetchedIds: new Set(),
  syncInFlight: false,
  lastAutoSyncCheck: 0,
  queue: [],
  queueIndex: -1,
  nextShuffleIndex: -1,
  shuffle: false,
  repeat: "off", // off | all | one
  restoredSession: false,
  pendingResumeTime: 0,
  pendingResumeDuration: 0,
  lastSessionSaveAt: 0,
  lastSavedPos: -1,
  lastSavedVid: null,
  forceRefreshHome: false,
  drawerOpen: (() => {
    if (window.innerWidth < 1080) return false;
    try {
      const saved = localStorage.getItem("terminusm_studio_panel_open");
      if (saved !== null) return saved === "true";
    } catch {
      // ignore storage errors
    }
    return true;
  })(),
  drawerTab: "now", // now | queue | lyrics
  stageOpen: false,
  drawerBeforeStage: false,
  stageTab: "lyrics",
  viewHistory: [{ view: "explore", arg: null, query: "" }],
  historyIndex: 0,
  ambientCache: new Map(),
  lyricsCache: new Map(),
  currentLyricsId: null,
  soundMeterRaf: null,
  isSeeking: false,
  pendingSeekFraction: null,
  suggestionIndex: -1,
  suggestions: [],
};

const els = {
  navRail: document.getElementById("nav-rail"),
  navScrim: document.getElementById("nav-scrim"),
  openNavBtn: document.getElementById("open-nav-btn"),
  closeNavBtn: document.getElementById("close-nav-btn"),
  navBackBtn: document.getElementById("nav-back-btn"),
  navForwardBtn: document.getElementById("nav-forward-btn"),
  winMinBtn: document.getElementById("win-min-btn"),
  winMaxBtn: document.getElementById("win-max-btn"),
  winCloseBtn: document.getElementById("win-close-btn"),
  navItems: Array.from(document.querySelectorAll(".nav-item[data-nav]")),
  navLikedCount: document.getElementById("nav-liked-count"),
  navAlbumsCount: document.getElementById("nav-albums-count"),
  navPlaylistsCount: document.getElementById("nav-playlists-count"),
  navOfflineCount: document.getElementById("nav-offline-count"),
  navSettingsBadge: document.getElementById("nav-settings-badge"),
  railLibraryList: document.getElementById("rail-library-list"),
  headerSyncBtn: document.getElementById("header-sync-btn"),
  headerAvatarSlot: document.getElementById("header-avatar-slot"),
  headerStatusDot: document.getElementById("header-status-dot"),
  headerAccountBtn: document.getElementById("header-account-btn"),
  headerAccountLabel: document.getElementById("header-account-label"),
  searchForm: document.getElementById("search-form"),
  searchInput: document.getElementById("search-input"),
  suggestionsBox: document.getElementById("search-suggestions"),
  workspace: document.getElementById("workspace"),
  viewRoot: document.getElementById("view-root"),
  sideDrawer: document.getElementById("side-drawer"),
  studioRailSpectrum: document.getElementById("studio-rail-spectrum"),
  drawerBody: document.getElementById("drawer-body"),
  closeDrawerBtn: document.getElementById("close-drawer-btn"),
  drawerTabs: Array.from(document.querySelectorAll("[data-drawer-tab]")),
  transportDock: document.getElementById("transport-dock"),
  spectrumStrip: document.getElementById("spectrum-strip"),
  seekTrack: document.getElementById("seek-track"),
  seekFill: document.getElementById("seek-fill"),
  seekThumb: document.getElementById("seek-thumb"),
  npCoverWrap: document.getElementById("np-cover-wrap"),
  npCoverPlaceholder: document.getElementById("np-cover-placeholder"),
  npMeta: document.querySelector(".np-meta"),
  npTitleWrap: document.getElementById("np-title-wrap"),
  npTitle: document.getElementById("np-title"),
  npArtist: document.getElementById("np-artist"),
  npPlaysPill: document.getElementById("np-plays-pill"),
  npLikeBtn: document.getElementById("np-like-btn"),
  npDownloadBtn: document.getElementById("np-download-btn"),
  audioDspPill: document.getElementById("audio-dsp-pill"),
  audioDspLabel: document.getElementById("audio-dsp-label"),
  stageToggleBtn: document.getElementById("stage-toggle-btn"),
  stageOverlay: document.getElementById("stage-overlay"),
  closeStageBtn: document.getElementById("close-stage-btn"),
  stageArtFrame: document.getElementById("stage-art-frame"),
  stageArtPlaceholder: document.getElementById("stage-art-placeholder"),
  stageTitle: document.getElementById("stage-title"),
  stageArtist: document.getElementById("stage-artist"),
  stagePlaysPill: document.getElementById("stage-plays-pill"),
  stageQualityMeta: document.getElementById("stage-quality-meta"),
  stageLikeBtn: document.getElementById("stage-like-btn"),
  stageDownloadBtn: document.getElementById("stage-download-btn"),
  stageDspPills: document.getElementById("stage-dsp-pills"),
  stageSpectrum: document.getElementById("stage-spectrum"),
  stageTabs: Array.from(document.querySelectorAll("[data-stage-tab]")),
  stageNotesBody: document.getElementById("stage-notes-body"),
  shuffleBtn: document.getElementById("shuffle-btn"),
  prevBtn: document.getElementById("prev-btn"),
  playPauseBtn: document.getElementById("play-pause-btn"),
  nextBtn: document.getElementById("next-btn"),
  repeatBtn: document.getElementById("repeat-btn"),
  repeatBadge: document.getElementById("repeat-badge"),
  timeElapsed: document.getElementById("time-elapsed"),
  timeTotal: document.getElementById("time-total"),
  studioPanelBtn: document.getElementById("studio-panel-btn"),
  queueToggleBtn: document.getElementById("queue-toggle-btn"),
  queueCount: document.getElementById("queue-count"),
  muteBtn: document.getElementById("mute-btn"),
  volumeSlider: document.getElementById("volume-slider"),
  audio: document.getElementById("audio-engine"),
  authDialog: document.getElementById("auth-dialog"),
  closeAuthDialog: document.getElementById("close-auth-dialog"),
  dialogAccountSummary: document.getElementById("dialog-account-summary"),
  dialogAvatarSlot: document.getElementById("dialog-avatar-slot"),
  dialogAccName: document.getElementById("dialog-acc-name"),
  dialogAccMeta: document.getElementById("dialog-acc-meta"),
  dialogSyncNowBtn: document.getElementById("dialog-sync-now-btn"),
  dialogDisconnectBtn: document.getElementById("dialog-disconnect-btn"),
  browserOauthBtn: document.getElementById("browser-oauth-btn"),
  browserOauthLabel: document.getElementById("browser-oauth-label"),
  browserOauthActions: document.getElementById("browser-oauth-actions"),
  browserOauthReopenBtn: document.getElementById("browser-oauth-reopen-btn"),
  browserOauthCancelBtn: document.getElementById("browser-oauth-cancel-btn"),
  oauthClientSetup: document.getElementById("oauth-client-setup"),
  oauthClientSummary: document.getElementById("oauth-client-summary"),
  oauthClientIdInput: document.getElementById("oauth-client-id-input"),
  oauthClientSecretInput: document.getElementById("oauth-client-secret-input"),
  saveOauthConfigBtn: document.getElementById("save-oauth-config-btn"),
  googleSigninBtn: document.getElementById("google-signin-btn"),
  googleSigninLabel: document.getElementById("google-signin-label"),
  googleAuthStatus: document.getElementById("google-auth-status"),
  localDataPath: document.getElementById("local-data-path"),
  openDataDirBtn: document.getElementById("open-data-dir-btn"),
  advancedAuthDetails: document.getElementById("advanced-auth-details"),
  authTabs: Array.from(document.querySelectorAll("[data-auth-tab]")),
  browserOauthPanel: document.getElementById("browser-oauth-panel"),
  cookieAuthForm: document.getElementById("cookie-auth-form"),
  oauthAuthForm: document.getElementById("oauth-auth-form"),
  cookieInput: document.getElementById("cookie-input"),
  oauthInput: document.getElementById("oauth-input"),
  authError: document.getElementById("auth-error"),
  oauthError: document.getElementById("oauth-error"),
  submitCookieAuth: document.getElementById("submit-cookie-auth"),
  submitOauthAuth: document.getElementById("submit-oauth-auth"),
  cancelCookieAuth: document.getElementById("cancel-cookie-auth"),
  cancelOauthAuth: document.getElementById("cancel-oauth-auth"),
  toastStack: document.getElementById("toast-stack"),
};

const spectrum = new AcousticSpectrum(els.spectrumStrip, { mode: "horizon-eq", barCount: 96 });
const railSpectrum = new AcousticSpectrum(els.studioRailSpectrum, { mode: "aurora", barCount: 36 });
const stageSpectrum = new AcousticSpectrum(els.stageSpectrum, { mode: "studio", barCount: 64 });
stageSpectrum.setActive(false);
railSpectrum.setActive(state.drawerOpen);
const dsp = new TerminusAudioDSP();
const nativeState = {
  playing: false,
  buffering: false,
  positionSec: 0,
  durationSec: 0,
  endedSeq: 0,
  lastEndedSeqSeen: 0,
  autoTransitionSeqInitialized: false,
  lastAutoTransitionSeq: 0,
  expectedPlaySeq: 0,
  lastErrorSeen: null,
  videoId: null,
  timer: null,
  pollInFlight: false,
  muted: false,
  lastAutoKey: "",
  seekGuardUntil: 0,
  lastActivityTs: performance.now(),
};

function isNativeEngine() {
  return dsp.isNativeEngine();
}

function getPlaybackTime() {
  if (isNativeEngine()) {
    return Number.isFinite(nativeState.positionSec) ? nativeState.positionSec : 0;
  }
  return Number.isFinite(els.audio.currentTime) ? els.audio.currentTime : 0;
}

function getPlaybackDuration() {
  if (isNativeEngine()) {
    return Number.isFinite(nativeState.durationSec) ? nativeState.durationSec : 0;
  }
  return Number.isFinite(els.audio.duration) ? els.audio.duration : 0;
}

function isPlaybackPaused() {
  return isNativeEngine() ? !nativeState.playing : els.audio.paused;
}

function enginePost(path, body = null) {
  nativeState.lastActivityTs = performance.now();
  scheduleNativeEnginePoll();
  return fetch(path, {
    method: "POST",
    headers: body ? { "Content-Type": "application/json" } : undefined,
    body: body ? JSON.stringify(body) : undefined,
  }).catch(() => {});
}

function seekPlayback(sec) {
  const target = Math.max(0, Number(sec) || 0);
  if (isNativeEngine()) {
    nativeState.positionSec = target;
    nativeState.seekGuardUntil = performance.now() + 500;
    enginePost("/api/engine/seek", { positionSec: target });
    dsp.notifySeek();
    return;
  }
  els.audio.currentTime = target;
}

function maybeReportPlayProgress(cur, dur) {
  if (!Number.isFinite(dur) || dur <= 0) return;
  const curTrack = getCurrentTrack();
  const threshold = Math.min(15, dur * 0.45);
  if (curTrack && cur >= threshold) {
    const key = `${curTrack.videoId}_${state.queueIndex}`;
    if (state.reportedVideoKey !== key) {
      state.reportedVideoKey = key;
      apiFetch("/api/history/report", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ track: curTrack, watchSeconds: cur }),
      })
        .then((res) => {
          if (typeof res.playCount === "number") {
            curTrack.playCount = res.playCount;
          }
          refreshLibrary({ preserveView: true });
        })
        .catch(() => {});
    }
  }
}

async function pollNativeEngineOnce() {
  if (!isNativeEngine() || nativeState.pollInFlight) return;
  nativeState.pollInFlight = true;
  try {
    const resp = await fetch("/api/engine/state");
    if (!resp.ok) return;
    const snap = await resp.json();
    if (nativeState.expectedPlaySeq > 0 && Number(snap.playSeq || 0) < nativeState.expectedPlaySeq) {
      return; // Ignore stale snapshot from previous track
    }
    dsp.applyNativeSnapshot(snap);

    const prevPlaying = nativeState.playing;
    const prevBuffering = nativeState.buffering;
    nativeState.playing = Boolean(snap.playing);
    nativeState.buffering = Boolean(snap.buffering);
    nativeState.videoId = snap.videoId || null;
    nativeState.durationSec = Number(snap.durationSec) || 0;
    if (!state.isSeeking && !state.restoredSession && performance.now() >= nativeState.seekGuardUntil) {
      nativeState.positionSec = Number(snap.positionSec) || 0;
    }

    if (Array.isArray(snap.spectrum)) {
      spectrum.setExternalSpectrum(snap.spectrum);
      railSpectrum.setExternalSpectrum(snap.spectrum);
      stageSpectrum.setExternalSpectrum(snap.spectrum);
    }

    if (snap.error && snap.error !== nativeState.lastErrorSeen) {
      nativeState.lastErrorSeen = snap.error;
      toast(`Audio engine: ${snap.error}`, true);
    } else if (!snap.error) {
      nativeState.lastErrorSeen = null;
    }

    if (!state.restoredSession && nativeState.videoId) {
      if (nativeState.buffering !== prevBuffering) {
        setBufferingState(nativeState.buffering);
      }
      if (nativeState.playing !== prevPlaying && !nativeState.buffering) {
        setPlayingState(nativeState.playing);
      }
      if (!state.isSeeking) {
        const cur = nativeState.positionSec;
        const dur = nativeState.durationSec;
        els.timeElapsed.textContent = nativeState.buffering && cur <= 0.1 ? "Loading…" : formatTime(cur);
        if (dur > 0) {
          els.timeTotal.textContent = formatTime(dur);
          const pct = Math.max(0, Math.min(100, (cur / dur) * 100));
          els.seekFill.style.width = `${pct.toFixed(2)}%`;
          els.seekThumb.style.left = `${pct.toFixed(2)}%`;
          els.seekTrack.setAttribute("aria-valuenow", String(Math.round(pct)));
          if ("mediaSession" in navigator && typeof navigator.mediaSession.setPositionState === "function") {
            try {
              navigator.mediaSession.setPositionState({
                duration: dur,
                playbackRate: 1,
                position: Math.min(cur, dur),
              });
            } catch {
              // Ignore transient position-state updates
            }
          }
          if (nativeState.playing) {
            persistPlaybackSession({ force: false });
            maybeReportPlayProgress(cur, dur);
          }
        }
      }
    }

    const confKey = Number.isFinite(snap.autoProfile?.confidence)
      ? snap.autoProfile.confidence.toFixed(2)
      : "";
    const autoKey = `${snap.wasapiModeActive}|${snap.outputSampleRate}|${snap.outputBitDepth}|${snap.autoProfile?.label || ""}|${confKey}|${snap.statusNote || ""}`;
    if (autoKey !== nativeState.lastAutoKey) {
      nativeState.lastAutoKey = autoKey;
      refreshDspPill();
      updateAutoSoundSlots(dsp.activeAutoProfile);
    } else if (state.view === "settings" && state.settingsTab === "audio") {
      updateAutoSoundSlots(dsp.activeAutoProfile);
    }

    const nextAutoSeq = Number(snap.autoTransitionSeq) || 0;
    if (!nativeState.autoTransitionSeqInitialized) {
      nativeState.autoTransitionSeqInitialized = true;
      nativeState.lastAutoTransitionSeq = nextAutoSeq;
    } else if (nextAutoSeq !== nativeState.lastAutoTransitionSeq) {
      nativeState.lastAutoTransitionSeq = nextAutoSeq;
      if (snap.videoId && !state.restoredSession) {
        const upcoming = getUpcomingQueueIndices(1);
        let nextIdx = -1;
        if (upcoming.length && state.queue[upcoming[0]]?.videoId === snap.videoId) {
          nextIdx = upcoming[0];
        } else {
          nextIdx = state.queue.findIndex((t) => t.videoId === snap.videoId);
        }
        if (nextIdx >= 0) {
          state.queueIndex = nextIdx;
          state.nextShuffleIndex = -1;
          state.currentLyricsId = null;
          state.currentAudioMeta = null;
          state.reportedVideoKey = null;
          const nextTrack = state.queue[nextIdx];
          dsp.notifyTrackChange(nextTrack, null);
          fetchStreamMeta(nextTrack.videoId);
          updateNowPlayingUI(nextTrack);
          highlightPlayingRows();
          if (state.drawerOpen) renderDrawer();
          if (state.stageOpen) renderStageNotes();
          syncNextTrackPreload();
          prefetchUpcomingTracks();
          persistPlaybackSession({ force: true });
          apiFetch("/api/history", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify(nextTrack),
          })
            .then(() => refreshLibrary({ preserveView: true }))
            .catch(() => {});
        }
      }
    }

    const nextEnded = Number(snap.endedSeq) || 0;
    if (nextEnded !== nativeState.lastEndedSeqSeen) {
      const initialized = nativeState.endedSeq > 0 || nativeState.lastEndedSeqSeen > 0 || Boolean(nativeState.videoId);
      const curTrackId = getCurrentTrack()?.videoId || null;
      const matchesCurrent = Boolean(curTrackId && snap.videoId && snap.videoId === curTrackId);
      nativeState.endedSeq = nextEnded;
      nativeState.lastEndedSeqSeen = nextEnded;
      if (initialized && matchesCurrent && !state.restoredSession) {
        playNext();
      }
    }
  } catch {
    // Ignore transient poll errors
  } finally {
    nativeState.pollInFlight = false;
  }
}

function stopNativeEnginePoller() {
  if (nativeState.timer !== null) {
    clearTimeout(nativeState.timer);
    nativeState.timer = null;
  }
}

function wakeNativeEnginePoller(pollImmediately = false) {
  nativeState.lastActivityTs = performance.now();
  if (!isNativeEngine()) return;
  if (pollImmediately) {
    pollNativeEngineOnce().then(() => scheduleNativeEnginePoll());
  } else {
    scheduleNativeEnginePoll();
  }
}

function scheduleNativeEnginePoll() {
  stopNativeEnginePoller();
  if (!isNativeEngine()) return;
  const active = nativeState.playing || nativeState.buffering;
  let delay;
  if (document.hidden) {
    if (!active) return; // Zero background fetches when hidden & paused
    delay = 500;
  } else if (!active) {
    if (performance.now() - (nativeState.lastActivityTs || 0) >= 15_000) return;
    delay = 750;
  } else {
    delay = 33;
  }
  nativeState.timer = setTimeout(async () => {
    await pollNativeEngineOnce();
    scheduleNativeEnginePoll();
  }, delay);
}

dsp.onAutoProfileUpdate = (profile) => {
  refreshDspPill();
  updateAutoSoundSlots(profile);
};
dsp.onNativeSync = () => wakeNativeEnginePoller(true);
dsp.onDeviceProfileSwitch = (dev, loadedExisting) => {
  const name = dev?.deviceName || "Audio Output";
  toast(
    loadedExisting
      ? `Switched to ${name} · restored saved profile.`
      : `Switched to ${name} · using fresh default profile.`
  );
  if (document.getElementById("auto-driver-meta")) {
    renderSoundView({ animate: false });
  }
};

let deviceChangeTimer = null;
let lastFocusDeviceCheck = 0;

async function refreshDetectedOutputDevice() {
  try {
    const info = await apiFetch("/api/audio/output-device");
    if (info?.formFactor) {
      dsp.setDetectedOutputDevice(info);
    }
  } catch {
    // Non-fatal if endpoint unavailable
  }
}

navigator.mediaDevices?.addEventListener?.("devicechange", () => {
  if (deviceChangeTimer !== null) clearTimeout(deviceChangeTimer);
  deviceChangeTimer = setTimeout(() => {
    deviceChangeTimer = null;
    refreshDetectedOutputDevice();
  }, 500);
});

window.addEventListener("focus", () => {
  wakeNativeEnginePoller(false);
  const now = Date.now();
  if (now - lastFocusDeviceCheck < 10000) return;
  lastFocusDeviceCheck = now;
  refreshDetectedOutputDevice();
});

themeManager.onChange = (_theme, accentRgb) => {
  if (!getCurrentTrack() && Array.isArray(accentRgb)) {
    setAmbientRgb(accentRgb[0], accentRgb[1], accentRgb[2]);
  }
  if (state.view === "settings" && state.settingsTab === "themes" && !state.themeDraft) {
    const activeId = themeManager.activeThemeId;
    els.viewRoot.querySelectorAll("[data-theme-card]").forEach((card) => {
      const isAct = card.dataset.themeCard === activeId;
      card.classList.toggle("is-active", isAct);
      const btn = card.querySelector("[data-theme-apply]");
      if (btn) {
        btn.textContent = isAct ? "Active" : "Apply";
        btn.classList.toggle("btn-primary", isAct);
        btn.classList.toggle("btn-secondary", !isAct);
      }
    });
  }
};

// ---------- Desktop Window IPC & Dynamic Ambient Color ----------

function initDesktopWindowControls() {
  const isDesktop = typeof window.ipc?.postMessage === "function";
  if (!isDesktop) return;

  document.documentElement.classList.add("is-desktop");
  const sendIpc = (msg) => window.ipc.postMessage(msg);

  els.winMinBtn?.addEventListener("click", () => sendIpc("window:minimize"));
  els.winMaxBtn?.addEventListener("click", () => sendIpc("window:maximize"));
  els.winCloseBtn?.addEventListener("click", () => sendIpc("window:close"));

  document.addEventListener("mousedown", (e) => {
    if (e.button !== 0) return;
    const region = e.target.closest?.("[data-drag-region]");
    if (region && !e.target.closest("button, input, a, select, textarea, .search-box")) {
      sendIpc(e.detail === 2 ? "window:maximize" : "window:drag");
      return;
    }

    const x = Math.round(e.clientX);
    const y = Math.round(e.clientY);
    const edge = 6;
    if (x <= edge || x >= window.innerWidth - edge || y <= edge || y >= window.innerHeight - edge) {
      sendIpc(`resize:down:${x},${y}`);
    }
  });

  let wasOnEdge = false;
  let lastResizePing = 0;
  document.addEventListener("mousemove", (e) => {
    const x = Math.round(e.clientX);
    const y = Math.round(e.clientY);
    const edge = 6;
    const onEdge = x <= edge || x >= window.innerWidth - edge || y <= edge || y >= window.innerHeight - edge;
    if (!onEdge && !wasOnEdge) return;
    const now = performance.now();
    if (onEdge && now - lastResizePing < 35) return;
    lastResizePing = now;
    wasOnEdge = onEdge;
    sendIpc(`resize:move:${x},${y}`);
  });
}

function setAmbientRgb(r, g, b) {
  document.documentElement.style.setProperty("--ambient-rgb", `${r}, ${g}, ${b}`);
  spectrum.setAccentRgb(r, g, b);
  railSpectrum.setAccentRgb(r, g, b);
  stageSpectrum.setAccentRgb(r, g, b);
}

function extractAmbientColor(thumbUrl) {
  if (!thumbUrl) {
    setAmbientRgb(240, 164, 62);
    return;
  }
  const proxied = imgProxy(thumbUrl);
  if (state.ambientCache.has(proxied)) {
    const [r, g, b] = state.ambientCache.get(proxied);
    setAmbientRgb(r, g, b);
    return;
  }

  const probe = new Image();
  probe.crossOrigin = "anonymous";
  probe.onload = () => {
    try {
      const canvas = document.createElement("canvas");
      canvas.width = 24;
      canvas.height = 24;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      ctx.drawImage(probe, 0, 0, 24, 24);
      const data = ctx.getImageData(0, 0, 24, 24).data;
      let rSum = 0;
      let gSum = 0;
      let bSum = 0;
      let count = 0;

      for (let i = 0; i < data.length; i += 4) {
        const r = data[i];
        const g = data[i + 1];
        const b = data[i + 2];
        const max = Math.max(r, g, b);
        const min = Math.min(r, g, b);
        const lum = (r + g + b) / 3;
        if (lum < 26 || lum > 232) continue;
        const satWeight = 1 + ((max - min) / 255) * 2.5;
        rSum += r * satWeight;
        gSum += g * satWeight;
        bSum += b * satWeight;
        count += satWeight;
      }

      if (count > 0) {
        let r = Math.round(rSum / count);
        let g = Math.round(gSum / count);
        let b = Math.round(bSum / count);
        const peak = Math.max(r, g, b, 1);
        if (peak < 135) {
          const boost = 155 / peak;
          r = Math.min(245, Math.round(r * boost));
          g = Math.min(245, Math.round(g * boost));
          b = Math.min(245, Math.round(b * boost));
        }
        if (state.ambientCache.size >= 128) {
          const oldestKey = state.ambientCache.keys().next().value;
          if (oldestKey !== undefined) state.ambientCache.delete(oldestKey);
        }
        state.ambientCache.set(proxied, [r, g, b]);
        setAmbientRgb(r, g, b);
      }
    } catch {
      // Fallback gracefully if pixel read unavailable
    }
  };
  probe.src = proxied;
}

// ---------- Utilities ----------

function esc(str) {
  return String(str ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function imgProxy(url) {
  if (!url) return "";
  return `/api/image?url=${encodeURIComponent(url)}`;
}

function upgradeThumbnailUrl(url, size = 600) {
  if (!url) return "";
  let out = String(url);
  if (/\.googleusercontent\.com|yt3\.ggpht\.com/i.test(out)) {
    if (/=w\d+-h\d+/i.test(out)) {
      out = out.replace(/=w\d+-h\d+[^/?#]*/i, `=w${size}-h${size}-l90-rj`);
    } else if (/=s\d+/i.test(out)) {
      out = out.replace(/=s\d+[^/?#]*/i, `=s${size}-rj`);
    }
  } else if (/i\.ytimg\.com/i.test(out)) {
    out = out.replace(/\/(hqdefault|mqdefault|default)\.(jpg|webp)/i, "/sddefault.$2");
  }
  return out;
}

function imgProxyHd(url, size = 600) {
  if (!url) return "";
  return imgProxy(upgradeThumbnailUrl(url, size));
}

function bindHdImageFallback(img, fallbackUrl) {
  if (!img || !fallbackUrl) return;
  img.addEventListener(
    "error",
    () => {
      if (img.dataset.fallbackApplied) return;
      img.dataset.fallbackApplied = "1";
      img.src = fallbackUrl;
    },
    { once: true }
  );
}

function bindAllHdFallbacks(rootEl) {
  if (!rootEl) return;
  rootEl.querySelectorAll("img[data-fallback-src]").forEach((img) => {
    bindHdImageFallback(img, img.dataset.fallbackSrc);
  });
}

function formatTime(secs) {
  if (!Number.isFinite(secs) || secs < 0) return "0:00";
  const total = Math.floor(secs);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) {
    return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }
  return `${m}:${String(s).padStart(2, "0")}`;
}

function formatRelativeTime(iso) {
  if (!iso) return "Never synced";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "Synced";
  const diffMin = Math.round((Date.now() - d.getTime()) / 60000);
  if (diffMin < 1) return "Synced just now";
  if (diffMin < 60) return `Synced ${diffMin}m ago`;
  const diffHr = Math.round(diffMin / 60);
  if (diffHr < 24) return `Synced ${diffHr}h ago`;
  return `Synced ${d.toLocaleDateString()}`;
}

function toast(msg, isError = false) {
  const el = document.createElement("div");
  el.className = `toast${isError ? " is-error" : ""}`;
  el.textContent = msg;
  els.toastStack.appendChild(el);
  animateToastIn(el);
  setTimeout(() => {
    animateToastOut(el, () => el.remove());
  }, 3400);
}

async function apiFetch(path, opts = {}) {
  const resp = await fetch(path, opts);
  const data = await resp.json().catch(() => ({}));
  if (!resp.ok) {
    const err = new Error(data.error || `Request failed (${resp.status})`);
    err.status = resp.status;
    err.code = data.code || null;
    throw err;
  }
  return data;
}

// ---------- SVG Icons ----------

const ICONS = {
  play: `<svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><polygon points="6 4 20 12 6 20 6 4"/></svg>`,
  heart: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"/></svg>`,
  queueAdd: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg>`,
  back: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m15 18-6-6 6-6"/></svg>`,
  search: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>`,
  download: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3v12m0 0-4-4m4 4 4-4"/><path d="M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"/></svg>`,
  check: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5"/></svg>`,
  trash: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 6h18M8 6V4h8v2m-9 0 1 14h8l1-14"/></svg>`,
  chevronLeft: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m15 18-6-6 6-6"/></svg>`,
  chevronRight: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 18 6-6-6-6"/></svg>`,
  sliders: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="2" y1="14" x2="6" y2="14"/><line x1="10" y1="8" x2="14" y2="8"/><line x1="18" y1="16" x2="22" y2="16"/></svg>`,
  palette: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="13.5" cy="6.5" r=".5" fill="currentColor"/><circle cx="17.5" cy="10.5" r=".5" fill="currentColor"/><circle cx="8.5" cy="7.5" r=".5" fill="currentColor"/><circle cx="6.5" cy="12.5" r=".5" fill="currentColor"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z"/></svg>`,
  refresh: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16"/><path d="M16 16h5v5"/></svg>`,
  downloadCloud: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242"/><path d="M12 12v9"/><path d="m8 17 4 4 4-4"/></svg>`,
  plus: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>`,
  sparkles: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9Z"/><path d="M5 3v4M3 5h4M19 17v4M17 19h4"/></svg>`,
  spatial: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 10v3M6 6v11M10 3v18M14 8v7M18 5v13M22 10v3"/></svg>`,
  externalLink: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/></svg>`,
};

function formatBytes(bytes) {
  if (!bytes || bytes <= 0) return "0 MB";
  const mb = bytes / (1024 * 1024);
  return mb >= 100 ? `${mb.toFixed(0)} MB` : `${mb.toFixed(1)} MB`;
}

function isTrackOffline(track) {
  if (!track?.videoId) return false;
  return state.offlineIdSet.has(track.videoId);
}

function refreshDspPill() {
  const modeLabel = dsp.getSummaryBadge();
  const meta = state.currentAudioMeta;
  const dockBadge = meta
    ? `${modeLabel} · ${(meta.codec || "opus").toUpperCase()} ${meta.isOffline ? "OFFLINE" : `${meta.bitrateKbps || 135}k`}`
    : modeLabel;
  const fullBadge = meta
    ? `${(meta.codec || "opus").toUpperCase()} ${meta.sampleRate ? `${Math.round(meta.sampleRate / 1000)}k` : "48k"} · ${
        meta.isOffline ? "OFFLINE" : `${meta.bitrateKbps || 135}k`
      } · ${modeLabel}`
    : modeLabel;
  if (els.audioDspLabel) {
    els.audioDspLabel.textContent = dockBadge;
  }
  if (els.stageQualityMeta) {
    const engineTag = isNativeEngine() ? "RUST f64 DSP" : "32-BIT FLOAT DSP";
    els.stageQualityMeta.textContent = `${fullBadge.toUpperCase()} · ${engineTag}`;
  }
  if (els.audioDspPill) {
    els.audioDspPill.title = fullBadge;
    els.audioDspPill.classList.toggle("is-active", state.view === "settings" && state.settingsTab === "audio");
    const isCalibrating =
      dsp.config.spatialMode === "auto" &&
      !dsp.config.bypassed &&
      Boolean(dsp.currentTrackMeta.videoId || nativeState.videoId) &&
      (!dsp.activeAutoProfile || (dsp.activeAutoProfile.confidence || 0) < 0.62);
    els.audioDspPill.querySelector(".dsp-dot")?.classList.toggle("is-calibrating", isCalibrating);
  }
  renderStageDspPills();
}

// ---------- Library & Auth Sync ----------

function syncVisibleTrackStates() {
  const playCountByVid = new Map();
  const recordCount = (vid, count) => {
    if (!vid || !Number.isFinite(count) || count <= 0) return;
    const prev = playCountByVid.get(vid) || 0;
    if (count > prev) playCountByVid.set(vid, count);
  };
  for (const t of state.library.likedSongs || []) recordCount(t.videoId, t.playCount);
  for (const t of state.library.recentHistory || []) recordCount(t.videoId, t.playCount);
  for (const o of state.library.offlineTracks || []) {
    if (o?.track) recordCount(o.track.videoId, o.track.playCount);
  }
  document.querySelectorAll(".track-row[data-vid]").forEach((row) => {
    const vid = row.dataset.vid;
    const count = playCountByVid.get(vid) || 0;
    if (count <= 0) return;
    const titleBtn = row.querySelector(".track-title-btn");
    if (!titleBtn) return;
    let badge = titleBtn.querySelector(".play-count-tag");
    const label = `${count}×`;
    if (badge) {
      if (badge.textContent !== label) badge.textContent = label;
    } else {
      badge = document.createElement("span");
      badge.className = "play-count-tag";
      badge.title = "Local play count";
      badge.textContent = label;
      titleBtn.appendChild(badge);
    }
  });
  document.querySelectorAll(".like-btn[data-vid]").forEach((btn) => {
    const liked = state.likedIdSet.has(btn.dataset.vid);
    btn.classList.toggle("is-liked", liked);
    btn.setAttribute("aria-pressed", String(liked));
    const lbl = btn.querySelector("span");
    if (lbl) lbl.textContent = liked ? "Liked" : "Like";
  });
  document.querySelectorAll(".download-btn[data-vid]").forEach((btn) => {
    const vid = btn.dataset.vid;
    const offline = state.offlineIdSet.has(vid);
    const downloading = state.downloadingIds.has(vid);
    btn.classList.toggle("is-offline", offline);
    btn.classList.toggle("is-downloading", downloading);
    const lbl = btn.querySelector("span");
    if (lbl) {
      lbl.textContent = offline ? "Saved Offline" : "Save Offline";
    } else {
      btn.innerHTML = offline ? ICONS.check : ICONS.download;
    }
    btn.title = offline ? "Saved Offline (click to remove)" : "Download for Offline";
  });
  const cur = getCurrentTrack();
  if (cur) {
    const curLiked = state.likedIdSet.has(cur.videoId);
    const curOffline = state.offlineIdSet.has(cur.videoId);
    els.npLikeBtn.classList.toggle("is-liked", curLiked);
    els.npLikeBtn.setAttribute("aria-pressed", String(curLiked));
    els.npDownloadBtn.classList.toggle("is-offline", curOffline);
    els.npDownloadBtn.classList.toggle("is-downloading", state.downloadingIds.has(cur.videoId));
    els.npDownloadBtn.innerHTML = curOffline ? ICONS.check : ICONS.download;
    updateStageUI();
  }
}

async function refreshLibrary({ preserveView = false } = {}) {
  try {
    const snap = await apiFetch("/api/library");
    state.library = snap;
    state.likedIdSet = new Set((snap.likedSongs || []).map((t) => t.videoId));
    state.offlineIdSet = new Set((snap.offlineTracks || []).map((o) => o.track.videoId));
    updateAuthUI();
    renderRailLibrary();
    syncVisibleTrackStates();
    if (!preserveView && state.drawerOpen && state.drawerTab === "now") {
      renderDrawer();
    }
    if (preserveView) {
      if (state.view === "history") {
        const y = els.workspace.scrollTop;
        renderHistory({ animate: false });
        els.workspace.scrollTop = y;
      }
      return;
    }
    if (["liked", "albums", "playlists", "history", "offline"].includes(state.view)) {
      const y = els.workspace.scrollTop;
      await renderCurrentView({ animate: false });
      els.workspace.scrollTop = y;
    }
  } catch (err) {
    console.warn("Library fetch failed:", err);
  }
}

function formatCompactAccountName(authStatus) {
  const rawName = (authStatus?.accountName || "").trim();
  const rawHandle = (authStatus?.accountHandle || "").trim().replace(/^@+/, "");
  const preferred = rawName || rawHandle || "Account";
  if (preferred.length <= 14) return preferred;
  const firstToken = preferred.split(/\s+/)[0];
  if (firstToken && firstToken.length >= 2 && firstToken.length <= 14) {
    return firstToken;
  }
  return `${preferred.slice(0, 12)}…`;
}

function updateAuthUI() {
  const { authStatus, likedSongs, savedAlbums, playlists, offlineTracks } = state.library;
  els.navLikedCount.textContent = String(likedSongs.length);
  els.navAlbumsCount.textContent = String(savedAlbums.length);
  els.navPlaylistsCount.textContent = String(playlists.length);
  if (els.navOfflineCount) {
    els.navOfflineCount.textContent = String((offlineTracks || []).length);
  }

  if (els.localDataPath && authStatus.localDataDir) {
    els.localDataPath.textContent = authStatus.localDataDir;
  }

  if (els.oauthClientSummary) {
    els.oauthClientSummary.textContent = authStatus.oauthConfigured
      ? `Client ID saved (${authStatus.oauthClientIdHint || "configured"}) · Edit`
      : "One-time setup: Google Desktop Client ID";
  }

  if (authStatus.connected) {
    const fullName = authStatus.accountName || "Connected";
    const compactLabel = formatCompactAccountName(authStatus);
    const syncText = formatRelativeTime(authStatus.lastSyncedAt);
    const handleSuffix = authStatus.accountHandle ? ` (${authStatus.accountHandle})` : "";
    const expired = Boolean(authStatus.sessionExpired);
    const modeLabel = authStatus.mode === "oauth" ? "Google OAuth" : "Google Account";
    els.headerAccountBtn.classList.add("is-connected");
    els.headerAccountBtn.classList.toggle("is-expired", expired);
    els.headerAccountLabel.textContent = expired ? `Reconnect ${compactLabel}` : compactLabel;
    els.headerAccountBtn.title = expired
      ? `${fullName}${handleSuffix} · Session expired — click to reconnect`
      : `${fullName}${handleSuffix} · ${modeLabel} · ${syncText}`;
    if (els.headerSyncBtn) {
      els.headerSyncBtn.hidden = false;
      els.headerSyncBtn.title = expired
        ? "Session expired — reconnect account before syncing"
        : `Sync library (${syncText})`;
    }
    if (els.headerAvatarSlot) {
      if (authStatus.accountAvatar) {
        els.headerAvatarSlot.innerHTML = `<img class="account-avatar-mini" src="${imgProxy(authStatus.accountAvatar)}" alt="${esc(fullName)}" />`;
      } else {
        const initial = esc((compactLabel || "U").charAt(0).toUpperCase());
        els.headerAvatarSlot.innerHTML = `<span class="account-avatar-fallback">${initial}</span>`;
      }
    }
    if (els.googleSigninLabel && !els.googleSigninBtn?.disabled) {
      els.googleSigninLabel.textContent =
        authStatus.mode === "cookie"
          ? "Switch Google Account"
          : "Sign in via Google";
    }

    els.dialogAccountSummary.hidden = false;
    els.dialogAccName.textContent = fullName;
    els.dialogAccMeta.textContent = expired
      ? "Session expired — click Sign in via Google to reconnect"
      : `${modeLabel} · ${likedSongs.length} liked · ${savedAlbums.length} albums · ${syncText}`;
    if (authStatus.accountAvatar) {
      els.dialogAvatarSlot.innerHTML = `<img class="dialog-avatar" src="${imgProxy(authStatus.accountAvatar)}" alt="${esc(fullName)}" />`;
    } else {
      els.dialogAvatarSlot.innerHTML = "";
    }
  } else {
    els.headerAccountBtn.classList.remove("is-connected", "is-expired");
    els.headerAccountLabel.textContent = "Connect YouTube";
    els.headerAccountBtn.title = "Connect your Google / YouTube Music account";
    if (els.headerSyncBtn) {
      els.headerSyncBtn.hidden = true;
    }
    if (els.headerAvatarSlot) {
      els.headerAvatarSlot.innerHTML = `<span class="status-dot" id="header-status-dot"></span>`;
    }
    els.dialogAccountSummary.hidden = true;
    if (els.googleSigninLabel && !els.googleSigninBtn?.disabled) {
      els.googleSigninLabel.textContent = "Sign in via Google";
    }
  }
}

async function runSync({ silent = false } = {}) {
  if (state.syncInFlight) return;
  state.syncInFlight = true;
  const icons = document.querySelectorAll(".sync-icon");
  icons.forEach((i) => i.classList.add("is-spinning"));
  if (els.headerSyncBtn) els.headerSyncBtn.disabled = true;
  try {
    const report = await apiFetch("/api/sync", { method: "POST" });
    await refreshLibrary();
    if (!silent) {
      toast(
        `Synced ${report.likedSynced} liked songs, ${report.albumsSynced} albums, ${report.playlistsSynced} playlists${report.historySynced ? `, ${report.historySynced} history items` : ""}.`
      );
      if (report.warnings?.length) {
        toast(report.warnings[0]);
      }
    }
  } catch (err) {
    if (err?.code === "SESSION_EXPIRED" || err?.status === 401) {
      await refreshLibrary();
    }
    if (!silent) {
      toast(
        err?.code === "SESSION_EXPIRED"
          ? "YouTube session expired — click Reconnect in the top bar to sign in again."
          : err.message,
        true
      );
    } else {
      console.warn("Background auto-sync skipped:", err.message);
      updateAuthUI();
    }
  } finally {
    state.syncInFlight = false;
    icons.forEach((i) => i.classList.remove("is-spinning"));
    if (els.headerSyncBtn) els.headerSyncBtn.disabled = false;
  }
}

function maybeAutoSync(maxAgeMs = 180_000) {
  const auth = state.library.authStatus;
  if (!auth?.connected || auth.sessionExpired || state.syncInFlight) return;
  const now = Date.now();
  if (now - state.lastAutoSyncCheck < 20_000) return;
  state.lastAutoSyncCheck = now;

  let ageMs = Infinity;
  if (auth.lastSyncedAt) {
    const parsed = Date.parse(auth.lastSyncedAt);
    if (!Number.isNaN(parsed)) {
      ageMs = now - parsed;
    }
  }
  if (ageMs >= maxAgeMs) {
    runSync({ silent: true });
  }
}

// ---------- Audio Engine & Queue ----------

function renderRailLibrary() {
  if (!els.railLibraryList) return;
  const { likedSongs, playlists, savedAlbums, authStatus } = state.library;
  const rows = [];

  if ((likedSongs || []).length > 0) {
    rows.push(`
      <div class="rail-lib-row">
        <button type="button" class="rail-lib-main" data-rl-nav="liked">
          <span class="rail-lib-art-wrap is-liked">${ICONS.heart}</span>
          <span class="rail-lib-meta">
            <div class="rail-lib-title">Liked Songs</div>
            <div class="rail-lib-sub">${likedSongs.length} tracks</div>
          </span>
        </button>
        <button type="button" class="rail-lib-play" data-rl-play-liked="1" aria-label="Play Liked Songs">${ICONS.play}</button>
      </div>`);
  }

  for (const pl of (playlists || []).slice(0, 12)) {
    rows.push(`
      <div class="rail-lib-row">
        <button type="button" class="rail-lib-main" data-playlist="${esc(pl.browseId)}">
          <span class="rail-lib-art-wrap">
            ${pl.thumbnail ? `<img class="rail-lib-art" src="${imgProxy(pl.thumbnail)}" alt="" loading="lazy" />` : ICONS.play}
          </span>
          <span class="rail-lib-meta">
            <div class="rail-lib-title">${esc(pl.title)}</div>
            <div class="rail-lib-sub">${esc([pl.author, pl.trackCount].filter(Boolean).join(" · ") || "Playlist")}</div>
          </span>
        </button>
        <button type="button" class="rail-lib-play" data-playlist-play="${esc(pl.browseId)}" aria-label="Play ${esc(pl.title)}">${ICONS.play}</button>
      </div>`);
  }

  if ((playlists || []).length < 6) {
    for (const a of (savedAlbums || []).slice(0, 6)) {
      rows.push(`
        <div class="rail-lib-row">
          <button type="button" class="rail-lib-main" data-album="${esc(a.browseId)}">
            <span class="rail-lib-art-wrap">
              ${a.thumbnail ? `<img class="rail-lib-art" src="${imgProxy(a.thumbnail)}" alt="" loading="lazy" />` : ICONS.play}
            </span>
            <span class="rail-lib-meta">
              <div class="rail-lib-title">${esc(a.title)}</div>
              <div class="rail-lib-sub">${esc((a.artists || []).map((x) => x.name).join(", ") || "Album")}</div>
            </span>
          </button>
          <button type="button" class="rail-lib-play" data-album-play="${esc(a.browseId)}" aria-label="Play ${esc(a.title)}">${ICONS.play}</button>
        </div>`);
    }
  }

  if (!rows.length) {
    els.railLibraryList.innerHTML = authStatus.connected
      ? `<div class="rail-lib-empty">Your synced playlists and liked songs will appear here automatically.</div>`
      : `<div class="rail-lib-empty">Connect YouTube Music to pin Liked Songs &amp; Playlists here.<button type="button" class="btn btn-secondary btn-sm rail-lib-empty-btn" id="rail-lib-connect-btn">Connect</button></div>`;
    document.getElementById("rail-lib-connect-btn")?.addEventListener("click", openAuthDialog);
    return;
  }

  els.railLibraryList.innerHTML = rows.join("");
  els.railLibraryList.querySelectorAll("[data-rl-nav='liked']").forEach((b) => {
    b.addEventListener("click", () => navigate("liked"));
  });
  els.railLibraryList.querySelectorAll("[data-rl-play-liked]").forEach((b) => {
    b.addEventListener("click", (e) => {
      e.stopPropagation();
      if (state.library.likedSongs.length) playTrackList(state.library.likedSongs, 0);
    });
  });
  bindDynamicLinks(els.railLibraryList, []);
  bindCardActions(els.railLibraryList, new Map());
  bindImageReveal(els.railLibraryList);
}

function ensureAudioGraph() {
  if (isNativeEngine()) {
    spectrum.attachAnalyser(null);
    railSpectrum.attachAnalyser(null);
    stageSpectrum.attachAnalyser(null);
    scheduleNativeEnginePoll();
    return;
  }
  try {
    const analyser = dsp.attachMediaElement(els.audio);
    if (analyser) {
      spectrum.attachAnalyser(analyser);
      railSpectrum.attachAnalyser(analyser);
      stageSpectrum.attachAnalyser(analyser);
      applyMasterVolume(Number(els.volumeSlider.value), els.audio.muted, true);
    }
  } catch (err) {
    console.warn("WebAudio DSP graph unavailable:", err);
  }
}

function getCurrentTrack() {
  if (state.queueIndex < 0 || state.queueIndex >= state.queue.length) return null;
  return state.queue[state.queueIndex];
}

function syncSmtcMeta(track, durationOverride = null) {
  if (!window.ipc || !track) return;
  const dur =
    Number.isFinite(durationOverride) && durationOverride > 0
      ? durationOverride
      : Number(track.durationSeconds) > 0
        ? Number(track.durationSeconds)
        : 0;
  const payload = {
    title: track.title || "TerminusM",
    artist: (track.artists || []).map((a) => a.name).join(", ") || null,
    album: track.album?.title || null,
    coverUrl: track.thumbnail ? upgradeThumbnailUrl(track.thumbnail, 600) : null,
    durationSec: dur > 0 ? dur : null,
  };
  window.ipc.postMessage(`smtc:meta:${JSON.stringify(payload)}`);
}

function syncSmtcPlayback(playing) {
  if (!window.ipc) return;
  const track = getCurrentTrack();
  const payload = {
    state: !track ? "stopped" : playing ? "playing" : "paused",
    positionSec: Math.max(0, getPlaybackTime() || 0),
  };
  window.ipc.postMessage(`smtc:state:${JSON.stringify(payload)}`);
}

function syncTrayTooltip(playingOverride = null) {
  if (!window.ipc) return;
  const track = getCurrentTrack();
  if (!track) {
    window.ipc.postMessage("tray:tooltip:TerminusM");
    return;
  }
  const playing = playingOverride !== null ? playingOverride : !isPlaybackPaused();
  const artist = (track.artists || []).map((a) => a.name).join(", ");
  const status = playing ? "Playing" : "Paused";
  const label = artist
    ? `TerminusM · ${status}: ${track.title} — ${artist}`
    : `TerminusM · ${status}: ${track.title}`;
  window.ipc.postMessage(`tray:tooltip:${label}`);
}

function updateNowPlayingUI(track) {
  if (!track) {
    document.title = "TerminusM";
    syncTrayTooltip(false);
    els.npTitle.textContent = "No track selected";
    els.npTitle.disabled = true;
    els.npArtist.textContent = "Pick any song or search YouTube Music";
    if (els.npPlaysPill) {
      els.npPlaysPill.hidden = true;
      els.npPlaysPill.textContent = "";
    }
    els.npCoverWrap.querySelector("img.np-cover")?.remove();
    els.npCoverPlaceholder.hidden = false;
    els.npLikeBtn.disabled = true;
    els.npLikeBtn.classList.remove("is-liked");
    els.npDownloadBtn.disabled = true;
    els.npDownloadBtn.classList.remove("is-offline", "is-downloading");
    refreshDspPill();
    updateStageUI();
    return;
  }

  extractAmbientColor(track.thumbnail);
  els.npTitle.textContent = track.title;
  els.npTitle.disabled = !track.album?.browseId;
  els.npTitle.onclick = () => {
    if (track.album?.browseId) navigate("album", track.album.browseId);
  };

  els.npArtist.innerHTML = renderArtistLinks(track.artists);
  bindDynamicLinks(els.npArtist, []);
  if (els.npPlaysPill) {
    const gp = track.globalPlays || state.currentAudioMeta?.globalPlays || "";
    els.npPlaysPill.textContent = gp;
    els.npPlaysPill.hidden = !gp;
  }
  els.npCoverWrap.querySelector("img.np-cover")?.remove();
  if (track.thumbnail) {
    const img = document.createElement("img");
    img.className = "np-cover";
    img.src = imgProxy(track.thumbnail);
    img.alt = track.title;
    els.npCoverWrap.prepend(img);
    els.npCoverPlaceholder.hidden = true;
  } else {
    els.npCoverPlaceholder.hidden = false;
  }

  els.npLikeBtn.disabled = false;
  const isLiked = isTrackLiked(track);
  els.npLikeBtn.classList.toggle("is-liked", isLiked);
  els.npLikeBtn.setAttribute("aria-pressed", String(isLiked));

  els.npDownloadBtn.disabled = false;
  const off = isTrackOffline(track);
  els.npDownloadBtn.classList.toggle("is-offline", off);
  els.npDownloadBtn.classList.toggle("is-downloading", state.downloadingIds.has(track.videoId));
  els.npDownloadBtn.title = off ? "Saved Offline" : "Download for Offline";
  refreshDspPill();
  updateStageUI();

  animateNowPlayingSwap(els.npCoverWrap, els.npMeta);
  syncMarqueeText(els.npTitleWrap);
  if (state.drawerOpen && state.drawerTab === "now") {
    renderDrawer();
  }

  document.title = `${track.title} · TerminusM`;
  if ("mediaSession" in navigator) {
    const artwork = [];
    if (track.thumbnail) {
      artwork.push({ src: track.thumbnail, sizes: "512x512", type: "image/jpeg" });
      artwork.push({ src: imgProxy(track.thumbnail), sizes: "512x512", type: "image/jpeg" });
    }
    artwork.push({ src: "/favicon.svg", sizes: "any", type: "image/svg+xml" });
    navigator.mediaSession.metadata = new MediaMetadata({
      title: track.title,
      artist: (track.artists || []).map((a) => a.name).join(", ") || "TerminusM",
      album: track.album?.title || "TerminusM",
      artwork,
    });
  }
  syncTrayTooltip();
  syncSmtcMeta(track);
}

function isTrackLiked(track) {
  if (!track?.videoId) return false;
  return state.likedIdSet.has(track.videoId);
}

async function playTrackList(tracks, startIndex = 0, playlistId = null) {
  if (!tracks || !tracks.length) return;
  state.queue = tracks.map((t) => ({ ...t }));
  state.queueIndex = Math.max(0, Math.min(startIndex, state.queue.length - 1));
  state.nextShuffleIndex = -1;
  updateQueueBadge();
  await startQueueIndex(state.queueIndex);

  // If only 1 track was queued, auto-populate Up Next Radio from YouTube Music
  if (state.queue.length === 1) {
    fetchWatchRadio(state.queue[0].videoId, playlistId);
  }
}

async function fetchWatchRadio(videoId, playlistId = null) {
  try {
    const qs = playlistId ? `?playlist_id=${encodeURIComponent(playlistId)}` : "";
    const watch = await apiFetch(`/api/watch/${encodeURIComponent(videoId)}${qs}`);
    state.currentLyricsId = watch.lyricsBrowseId || null;
    if (watch.tracks?.length > 1) {
      const existingIds = new Set(state.queue.map((t) => t.videoId));
      const extras = watch.tracks.filter((t) => !existingIds.has(t.videoId));
      state.queue.push(...extras);
      updateQueueBadge();
      prefetchUpcomingTracks();
      syncNextTrackPreload();
      persistPlaybackSession({ force: true });
      if (state.drawerOpen && state.drawerTab === "queue") {
        renderDrawer();
      }
    }
    if (state.drawerOpen && state.drawerTab === "lyrics") {
      renderDrawer();
    }
    if (state.stageOpen) {
      renderStageNotes();
    }
  } catch (err) {
    console.warn("Radio queue fetch failed:", err);
  }
}

function isPlayAbortError(err) {
  if (!err) return false;
  return (
    err.name === "AbortError" ||
    /interrupted by a call to pause|interrupted by a new load/i.test(err.message || "")
  );
}

function pickNextShuffleIndex(excludeIdx) {
  const len = state.queue.length;
  if (len <= 1) return 0;
  let candidate;
  do {
    candidate = Math.floor(Math.random() * len);
  } while (candidate === excludeIdx);
  return candidate;
}

function getUpcomingQueueIndices(count = 2) {
  const len = state.queue.length;
  if (!len || state.repeat === "one") return [];
  if (state.shuffle && len > 1) {
    if (
      state.nextShuffleIndex < 0 ||
      state.nextShuffleIndex >= len ||
      state.nextShuffleIndex === state.queueIndex
    ) {
      state.nextShuffleIndex = pickNextShuffleIndex(state.queueIndex);
    }
    return [state.nextShuffleIndex];
  }

  const out = [];
  for (let offset = 1; offset <= count; offset++) {
    let idx = state.queueIndex + offset;
    if (idx >= len) {
      if (state.repeat === "all") {
        idx = idx % len;
      } else {
        break;
      }
    }
    if (!out.includes(idx) && idx !== state.queueIndex) {
      out.push(idx);
    }
  }
  return out;
}

function syncNextTrackPreload() {
  if (!isNativeEngine()) return;
  if (state.repeat === "one" || !state.queue.length) {
    enginePost("/api/engine/preload-next", null);
    return;
  }
  const upcoming = getUpcomingQueueIndices(1);
  const nextTrack = upcoming.length ? state.queue[upcoming[0]] : null;
  if (!nextTrack) {
    enginePost("/api/engine/preload-next", null);
    return;
  }
  enginePost("/api/engine/preload-next", {
    videoId: nextTrack.videoId,
    title: nextTrack.title || null,
    artist: (nextTrack.artists || []).map((a) => a.name).join(", ") || null,
    loudnessDb: null,
    resumeAt: 0,
    playSeq: state.playSeq,
    durationHintSec: Number(nextTrack.durationSeconds) > 0 ? Number(nextTrack.durationSeconds) : null,
  });
}

function prefetchUpcomingTracks() {
  for (const idx of getUpcomingQueueIndices(2)) {
    const t = state.queue[idx];
    if (t) prefetchTrack(t);
  }
}

function prefetchTrack(track) {
  const vid = track?.videoId;
  if (!vid || state.prefetchedIds.has(vid)) return;
  if (state.prefetchedIds.size >= 256) {
    const oldestKey = state.prefetchedIds.values().next().value;
    if (oldestKey !== undefined) state.prefetchedIds.delete(oldestKey);
  }
  state.prefetchedIds.add(vid);
  fetch(`/api/stream/${encodeURIComponent(vid)}/prefetch`, { method: "POST" }).catch(() => {});
}

function setSvgVisible(el, visible) {
  if (!el) return;
  el.toggleAttribute("hidden", !visible);
}

function setBufferingState(loading) {
  state.isBuffering = loading;
  els.playPauseBtn.classList.toggle("is-loading", loading);
  els.playPauseBtn.setAttribute("aria-busy", String(loading));
  const playSvg = els.playPauseBtn.querySelector(".icon-play");
  const pauseSvg = els.playPauseBtn.querySelector(".icon-pause");
  const spinSvg = els.playPauseBtn.querySelector(".icon-spinner");
  if (loading) {
    els.playPauseBtn.classList.remove("is-playing");
    setSvgVisible(playSvg, false);
    setSvgVisible(pauseSvg, false);
    setSvgVisible(spinSvg, true);
    els.playPauseBtn.setAttribute("aria-label", "Loading track...");
  } else {
    setSvgVisible(spinSvg, false);
  }
}

function compactTrackForSession(t) {
  return {
    videoId: String(t.videoId || ""),
    title: String(t.title || ""),
    artists: Array.isArray(t.artists)
      ? t.artists.map((a) => ({ name: String(a.name || ""), browseId: a.browseId || null }))
      : [],
    album: t.album ? { title: String(t.album.title || ""), browseId: t.album.browseId || null } : null,
    duration: t.duration || null,
    durationSeconds: Number.isFinite(Number(t.durationSeconds)) ? Number(t.durationSeconds) : null,
    thumbnail: t.thumbnail || null,
    isExplicit: Boolean(t.isExplicit),
    setVideoId: t.setVideoId || null,
    feedbackToken: t.feedbackToken || null,
    liked: Boolean(t.liked),
    playCount: Number(t.playCount) || 0,
    isOffline: Boolean(t.isOffline),
    globalPlays: t.globalPlays || null,
  };
}

function buildPlaybackSessionPayload() {
  const track = getCurrentTrack();
  if (!track || !state.queue.length) return null;
  const durRaw = state.restoredSession
    ? state.pendingResumeDuration
    : getPlaybackDuration() > 0
      ? getPlaybackDuration()
      : Number(track.durationSeconds) || 0;
  const posRaw = state.restoredSession
    ? state.pendingResumeTime
    : getPlaybackTime();
  const durationSeconds = durRaw > 0 ? durRaw : 0;
  const positionSeconds = durationSeconds > 0 ? Math.max(0, Math.min(posRaw, durationSeconds)) : Math.max(0, posRaw);

  let slice = state.queue;
  let relIndex = Math.max(0, Math.min(state.queueIndex, state.queue.length - 1));
  if (state.queue.length > MAX_CLIENT_SESSION_QUEUE) {
    const half = Math.floor(MAX_CLIENT_SESSION_QUEUE / 2);
    const start = Math.max(0, Math.min(relIndex - half, state.queue.length - MAX_CLIENT_SESSION_QUEUE));
    slice = state.queue.slice(start, start + MAX_CLIENT_SESSION_QUEUE);
    relIndex = relIndex - start;
  }

  return {
    queue: slice.map(compactTrackForSession),
    queueIndex: relIndex,
    positionSeconds,
    durationSeconds,
    shuffle: Boolean(state.shuffle),
    repeat: state.repeat || "off",
    savedAt: new Date().toISOString(),
  };
}

function persistPlaybackSession({ force = false, beacon = false } = {}) {
  const payload = buildPlaybackSessionPayload();
  if (!payload) return;
  const curVid = payload.queue[payload.queueIndex]?.videoId || null;
  const now = Date.now();
  if (
    !force &&
    curVid === state.lastSavedVid &&
    now - state.lastSessionSaveAt < 5000 &&
    Math.abs(payload.positionSeconds - state.lastSavedPos) < 2.5
  ) {
    return;
  }
  state.lastSessionSaveAt = now;
  state.lastSavedPos = payload.positionSeconds;
  state.lastSavedVid = curVid;

  const json = JSON.stringify(payload);
  try {
    localStorage.setItem(SESSION_STORAGE_KEY, json);
  } catch {
    // Ignore localStorage quota issues
  }

  if (typeof window.ipc?.postMessage === "function") {
    try {
      window.ipc.postMessage(`session:save:${json}`);
      return;
    } catch (err) {
      console.warn("IPC session save failed, falling back to HTTP:", err);
    }
  }

  if (beacon && typeof navigator.sendBeacon === "function" && json.length < 60000) {
    try {
      const ok = navigator.sendBeacon(
        "/api/playback/session",
        new Blob([json], { type: "application/json" })
      );
      if (ok) return;
    } catch {
      // Fallback to fetch below
    }
  }
  fetch("/api/playback/session", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: json,
  }).catch((err) => {
    console.warn("Playback session save failed:", err);
  });
}

async function restorePlaybackSession() {
  try {
    const res = await apiFetch("/api/playback/session");
    let s = res?.session;
    let restoredFromLocal = false;
    if (!s?.queue?.length) {
      try {
        const raw = localStorage.getItem(SESSION_STORAGE_KEY);
        if (raw) {
          const parsed = JSON.parse(raw);
          if (parsed?.queue?.length) {
            s = parsed;
            restoredFromLocal = true;
          }
        }
      } catch {
        // Ignore invalid localStorage mirror
      }
    }
    if (!s?.queue?.length) return;
    if (getCurrentTrack()) return; // Do not override if user already clicked Play

    state.queue = s.queue.map((t) => ({ ...t }));
    state.queueIndex = Math.max(0, Math.min(Number(s.queueIndex) || 0, state.queue.length - 1));
    state.shuffle = Boolean(s.shuffle);
    state.repeat = ["off", "all", "one"].includes(s.repeat) ? s.repeat : "off";
    state.nextShuffleIndex = -1;

    els.shuffleBtn.setAttribute("aria-pressed", String(state.shuffle));
    els.shuffleBtn.title = state.shuffle ? "Shuffle: On" : "Shuffle: Off";
    els.repeatBtn.setAttribute("aria-pressed", String(state.repeat !== "off"));
    els.repeatBtn.setAttribute("aria-label", `Repeat mode: ${state.repeat}`);
    els.repeatBtn.title = `Repeat: ${state.repeat === "off" ? "Off" : state.repeat === "all" ? "All" : "One"}`;
    els.repeatBadge.hidden = state.repeat !== "one";

    const track = getCurrentTrack();
    const dur = Number(s.durationSeconds) > 0 ? Number(s.durationSeconds) : Number(track?.durationSeconds) || 0;
    const pos = Math.max(0, Math.min(Number(s.positionSeconds) || 0, dur || Number.MAX_SAFE_INTEGER));
    state.restoredSession = true;
    state.pendingResumeTime = pos;
    state.pendingResumeDuration = dur;
    state.lastSavedVid = track?.videoId || null;
    state.lastSavedPos = pos;

    updateQueueBadge();
    updateNowPlayingUI(track);
    highlightPlayingRows();
    setPlayingState(false);

    els.timeElapsed.textContent = formatTime(pos);
    els.timeTotal.textContent = dur > 0 ? formatTime(dur) : track?.duration || "0:00";
    const pct = dur > 0 ? Math.max(0, Math.min(100, (pos / dur) * 100)) : 0;
    els.seekFill.style.width = `${pct.toFixed(2)}%`;
    els.seekThumb.style.left = `${pct.toFixed(2)}%`;
    els.seekTrack.setAttribute("aria-valuenow", String(Math.round(pct)));

    if (restoredFromLocal) {
      persistPlaybackSession({ force: true });
    }

    if (track?.videoId) {
      fetchStreamMeta(track.videoId);
      prefetchTrack(track);
    }
    if (state.drawerOpen) {
      renderDrawer();
    }
  } catch (err) {
    console.warn("Playback session restore skipped:", err);
  }
}

async function startQueueIndex(idx, { resumeAt = 0 } = {}) {
  if (idx < 0 || idx >= state.queue.length) return;
  const seq = ++state.playSeq;
  state.queueIndex = idx;
  state.restoredSession = false;
  state.pendingResumeTime = 0;
  state.pendingResumeDuration = 0;
  const track = state.queue[idx];
  ensureAudioGraph();
  updateNowPlayingUI(track);
  highlightPlayingRows();
  if (state.drawerOpen) renderDrawer();
  if (state.stageOpen) renderStageNotes();

  state.currentLyricsId = null;
  state.currentAudioMeta = null;
  state.reportedVideoKey = null;
  dsp.notifyTrackChange(track, null);
  refreshDspPill();
  setBufferingState(true);
  els.timeElapsed.textContent = resumeAt > 1 ? formatTime(resumeAt) : "Loading…";
  els.timeTotal.textContent = track.duration || "0:00";
  if (resumeAt <= 1) {
    els.seekFill.style.width = "0%";
    els.seekThumb.style.left = "0%";
  }

  fetchStreamMeta(track.videoId);

  if (isNativeEngine()) {
    els.audio.pause();
    nativeState.positionSec = Math.max(0, resumeAt || 0);
    nativeState.durationSec = Number(track.durationSeconds) || 0;
    nativeState.playing = false;
    nativeState.buffering = true;
    nativeState.videoId = track.videoId;
    nativeState.expectedPlaySeq = seq;
    dsp.syncToNativeEngine(true);
    enginePost("/api/engine/crossfade", { seconds: dsp.config.crossfadeSec });
    enginePost("/api/engine/volume", {
      volume: clampVolume(els.volumeSlider.value),
      muted: nativeState.muted,
    });
    enginePost("/api/engine/play", {
      videoId: track.videoId,
      title: track.title || null,
      artist: (track.artists || []).map((a) => a.name).join(", ") || null,
      loudnessDb: state.currentAudioMeta?.loudnessDb ?? null,
      resumeAt: Math.max(0, resumeAt || 0),
      playSeq: seq,
      durationHintSec: Number(track.durationSeconds) > 0 ? Number(track.durationSeconds) : null,
    });
    syncNextTrackPreload();
    scheduleNativeEnginePoll();
    prefetchUpcomingTracks();
    persistPlaybackSession({ force: true });
    apiFetch("/api/history", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(track),
    }).then(() => refreshLibrary({ preserveView: true })).catch(() => {});
    return;
  }

  els.audio.pause();
  els.audio.src = `/api/stream/${encodeURIComponent(track.videoId)}`;
  els.audio.load();
  if (resumeAt > 1) {
    let applied = false;
    const applyResumeSeek = () => {
      if (applied || seq !== state.playSeq) return;
      if (Number.isFinite(els.audio.duration) && els.audio.duration > 0) {
        applied = true;
        els.audio.currentTime = Math.min(resumeAt, Math.max(0, els.audio.duration - 1));
      }
    };
    els.audio.addEventListener("loadedmetadata", applyResumeSeek, { once: true });
    els.audio.addEventListener("canplay", applyResumeSeek, { once: true });
  }
  prefetchUpcomingTracks();
  persistPlaybackSession({ force: true });
  try {
    await els.audio.play();
    if (seq !== state.playSeq) return;
    setBufferingState(false);
    setPlayingState(true);
    els.timeElapsed.textContent = formatTime(els.audio.currentTime);
    prefetchUpcomingTracks();
    apiFetch("/api/history", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(track),
    }).then(() => refreshLibrary({ preserveView: true })).catch(() => {});
  } catch (err) {
    if (seq !== state.playSeq || isPlayAbortError(err)) {
      return;
    }
    setBufferingState(false);
    setPlayingState(false);
    els.timeElapsed.textContent = "0:00";
    toast(`Could not start "${track.title}": ${err.message}`, true);
  }
}

async function fetchStreamMeta(videoId) {
  try {
    const meta = await apiFetch(`/api/stream/${encodeURIComponent(videoId)}/meta`);
    const cur = getCurrentTrack();
    if (cur?.videoId === videoId) {
      state.currentAudioMeta = meta;
      if (meta.globalPlays && !cur.globalPlays) {
        cur.globalPlays = meta.globalPlays;
      }
      if (els.npPlaysPill) {
        const gp = cur.globalPlays || meta.globalPlays || "";
        els.npPlaysPill.textContent = gp;
        els.npPlaysPill.hidden = !gp;
      }
      if (meta.loudnessDb !== undefined && meta.loudnessDb !== null) {
        dsp.notifyTrackChange(cur, meta.loudnessDb);
        if (isNativeEngine()) {
          enginePost("/api/engine/loudness", {
            videoId: cur.videoId,
            loudnessDb: Number(meta.loudnessDb),
          });
        }
      }
      refreshDspPill();
      updateStageUI();
      if (state.view === "settings" && state.settingsTab === "audio") {
        updateAutoSoundSlots(dsp.activeAutoProfile);
        const codecCell = document.getElementById("sound-codec-val");
        const bitrateCell = document.getElementById("sound-bitrate-val");
        const rateCell = document.getElementById("sound-rate-val");
        if (codecCell) codecCell.textContent = `${(meta.codec || "opus").toUpperCase()} / ${(meta.container || "webm").toUpperCase()}`;
        if (bitrateCell) bitrateCell.textContent = `${meta.bitrateKbps} kbps`;
        if (rateCell) rateCell.textContent = `${formatKhz(meta.sampleRate)} kHz · ${meta.channels}ch`;
      }
    }
  } catch {
    // Metadata may not exist yet
  }
}

async function downloadTrackOffline(track, btnEl = null) {
  if (!track) return;
  if (isTrackOffline(track)) {
    try {
      await apiFetch(`/api/offline/${encodeURIComponent(track.videoId)}`, { method: "DELETE" });
      track.isOffline = false;
      await refreshLibrary();
      updateTrackOfflineButtons(track.videoId, false, false);
      toast(`Removed "${track.title}" from Offline library`);
    } catch (err) {
      toast(err.message, true);
    }
    return;
  }

  if (state.downloadingIds.has(track.videoId)) return;
  state.downloadingIds.add(track.videoId);
  updateTrackOfflineButtons(track.videoId, false, true);
  if (btnEl) btnEl.classList.add("is-downloading");
  try {
    const res = await apiFetch("/api/offline/download", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ track, format: state.downloadFormat }),
    });
    track.isOffline = true;
    await refreshLibrary();
    updateTrackOfflineButtons(track.videoId, true, false);
    if (getCurrentTrack()?.videoId === track.videoId) {
      state.currentAudioMeta = res.meta;
      refreshDspPill();
    }
    toast(
      `Saved Offline: "${track.title}" (${(res.meta.codec || "").toUpperCase()} ${formatBytes(res.meta.fileSize)})`
    );
  } catch (err) {
    updateTrackOfflineButtons(track.videoId, false, false);
    toast(`Offline download failed: ${err.message}`, true);
  } finally {
    state.downloadingIds.delete(track.videoId);
  }
}

function updateTrackOfflineButtons(videoId, isOffline, isDownloading) {
  document.querySelectorAll(`.download-btn[data-vid="${CSS.escape(videoId)}"]`).forEach((b) => {
    b.classList.toggle("is-offline", isOffline);
    b.classList.toggle("is-downloading", isDownloading);
    b.innerHTML = isOffline ? ICONS.check : ICONS.download;
    b.title = isOffline ? "Saved Offline (click to remove)" : "Download for Offline";
  });
  if (getCurrentTrack()?.videoId === videoId) {
    els.npDownloadBtn.classList.toggle("is-offline", isOffline);
    els.npDownloadBtn.classList.toggle("is-downloading", isDownloading);
    els.npDownloadBtn.innerHTML = isOffline ? ICONS.check : ICONS.download;
  }
}

async function batchDownloadTracks(tracks, label) {
  if (!tracks?.length) return;
  const pending = tracks.filter((t) => !isTrackOffline(t));
  if (!pending.length) {
    toast(`All ${tracks.length} tracks in ${label} are already saved offline.`);
    return;
  }
  toast(`Downloading ${pending.length} tracks from ${label} (${state.downloadFormat.toUpperCase()})...`);
  let okCount = 0;
  for (const t of pending) {
    try {
      await apiFetch("/api/offline/download", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ track: t, format: state.downloadFormat }),
      });
      t.isOffline = true;
      okCount++;
      updateTrackOfflineButtons(t.videoId, true, false);
    } catch {
      // Continue remaining tracks
    }
  }
  await refreshLibrary();
  toast(`Saved ${okCount}/${pending.length} tracks offline.`);
}

function enqueueTrack(track) {
  if (!state.queue.length) {
    playTrackList([track], 0);
    return;
  }
  state.queue.push({ ...track });
  updateQueueBadge();
  prefetchUpcomingTracks();
  persistPlaybackSession({ force: true });
  if (state.drawerOpen && state.drawerTab === "queue") {
    renderDrawer();
  }
  toast(`Added "${track.title}" to Up Next`);
}

function setPlayingState(playing) {
  if (playing) {
    setBufferingState(false);
  }
  els.transportDock.classList.toggle("is-playing", playing);
  els.playPauseBtn.classList.toggle("is-playing", playing);
  const playSvg = els.playPauseBtn.querySelector(".icon-play");
  const pauseSvg = els.playPauseBtn.querySelector(".icon-pause");
  const spinSvg = els.playPauseBtn.querySelector(".icon-spinner");
  if (!state.isBuffering) {
    setSvgVisible(playSvg, !playing);
    setSvgVisible(pauseSvg, playing);
    setSvgVisible(spinSvg, false);
    els.playPauseBtn.setAttribute("aria-label", playing ? "Pause" : "Play");
  }
  spectrum.setPlaying(playing);
  railSpectrum.setPlaying(playing);
  stageSpectrum.setPlaying(playing);
  document.querySelectorAll(".eq-mini-bars").forEach((el) => {
    el.classList.toggle("is-paused", !playing);
  });
  if ("mediaSession" in navigator) {
    navigator.mediaSession.playbackState = playing ? "playing" : "paused";
  }
  if (playing) {
    wakeNativeEnginePoller(false);
    if (state.view === "settings" && state.settingsTab === "audio" && !document.hidden) {
      startSoundMeterLoop();
    }
  } else {
    nativeState.lastActivityTs = performance.now();
  }
  syncTrayTooltip(playing);
  syncSmtcPlayback(playing);
}

function togglePlayPause() {
  const track = getCurrentTrack();
  if (!track) {
    if (state.library.likedSongs.length) {
      playTrackList(state.library.likedSongs, 0);
    }
    return;
  }
  ensureAudioGraph();
  pulsePlayButton(els.playPauseBtn);

  if (state.isBuffering) {
    state.playSeq++;
    if (isNativeEngine()) {
      enginePost("/api/engine/stop");
      nativeState.playing = false;
      nativeState.buffering = false;
    } else {
      els.audio.pause();
    }
    setBufferingState(false);
    setPlayingState(false);
    els.timeElapsed.textContent = formatTime(getPlaybackTime());
    return;
  }

  if (state.restoredSession && track) {
    startQueueIndex(state.queueIndex, { resumeAt: state.pendingResumeTime });
    return;
  }

  if (isNativeEngine()) {
    if (nativeState.playing) {
      enginePost("/api/engine/pause");
      nativeState.playing = false;
      setPlayingState(false);
      persistPlaybackSession({ force: true });
    } else {
      enginePost("/api/engine/resume");
      nativeState.playing = true;
      setPlayingState(true);
      scheduleNativeEnginePoll();
    }
    return;
  }

  if (els.audio.paused) {
    els.audio
      .play()
      .then(() => setPlayingState(true))
      .catch((e) => {
        if (!isPlayAbortError(e)) toast(e.message, true);
      });
  } else {
    els.audio.pause();
    setPlayingState(false);
    persistPlaybackSession({ force: true });
  }
}

function playNext() {
  if (!state.queue.length) return;
  if (state.repeat === "one") {
    if (isNativeEngine()) {
      if (!nativeState.videoId) {
        startQueueIndex(state.queueIndex, { resumeAt: 0 });
        return;
      }
      seekPlayback(0);
      enginePost("/api/engine/resume");
      nativeState.playing = true;
      setPlayingState(true);
      scheduleNativeEnginePoll();
    } else {
      seekPlayback(0);
      els.audio.play().catch(() => {});
    }
    return;
  }
  let nextIdx = state.queueIndex + 1;
  if (state.shuffle && state.queue.length > 1) {
    if (
      state.nextShuffleIndex >= 0 &&
      state.nextShuffleIndex < state.queue.length &&
      state.nextShuffleIndex !== state.queueIndex
    ) {
      nextIdx = state.nextShuffleIndex;
    } else {
      nextIdx = pickNextShuffleIndex(state.queueIndex);
    }
    state.nextShuffleIndex = -1;
  } else if (nextIdx >= state.queue.length) {
    if (state.repeat === "all") {
      nextIdx = 0;
    } else {
      setPlayingState(false);
      return;
    }
  }
  startQueueIndex(nextIdx);
}

function playPrev() {
  if (!state.queue.length) return;
  if (getPlaybackTime() > 3) {
    seekPlayback(0);
    return;
  }
  const prevIdx = state.queueIndex > 0 ? state.queueIndex - 1 : state.queue.length - 1;
  startQueueIndex(prevIdx);
}

async function toggleLikeTrack(track, btnEl = null) {
  if (!track) return;
  const nextLiked = !isTrackLiked(track);
  try {
    const res = await apiFetch("/api/library/like", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ track, liked: nextLiked }),
    });
    if (btnEl) pulseLike(btnEl);
    if (nextLiked) state.likedIdSet.add(track.videoId);
    else state.likedIdSet.delete(track.videoId);
    track.liked = nextLiked;
    for (const q of state.queue) {
      if (q.videoId === track.videoId) q.liked = nextLiked;
    }
    syncVisibleTrackStates();
    await refreshLibrary();
    if (state.library.authStatus.connected && res.remoteSynced === false) {
      toast("Saved locally — YouTube sync failed; try reconnecting your account.", true);
    }
  } catch (err) {
    toast(err.message, true);
  }
}

async function toggleSaveAlbum(album, btnEl = null) {
  if (!album) return;
  const nextSaved = !album.saved;
  try {
    const res = await apiFetch("/api/library/save-album", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        album,
        saved: nextSaved,
        playlistId: album.playlistId || null,
      }),
    });
    album.saved = nextSaved;
    if (btnEl) {
      btnEl.textContent = nextSaved ? "Saved to Library" : "Save Album";
      btnEl.classList.toggle("btn-primary", !nextSaved);
      btnEl.classList.toggle("btn-secondary", nextSaved);
    }
    await refreshLibrary();
    if (state.library.authStatus.connected && res.remoteSynced === false) {
      toast("Saved locally — YouTube sync failed; try reconnecting your account.", true);
    } else {
      toast(nextSaved ? `Saved "${album.title}"` : `Removed "${album.title}"`);
    }
  } catch (err) {
    toast(err.message, true);
  }
}

function updateQueueBadge() {
  els.queueCount.textContent = String(state.queue.length);
}

const QUEUE_GRIP_SVG = `<svg width="12" height="12" viewBox="0 0 12 12" fill="currentColor" aria-hidden="true"><circle cx="3.5" cy="2.5" r="1"/><circle cx="8.5" cy="2.5" r="1"/><circle cx="3.5" cy="6" r="1"/><circle cx="8.5" cy="6" r="1"/><circle cx="3.5" cy="9.5" r="1"/><circle cx="8.5" cy="9.5" r="1"/></svg>`;

function reorderQueue(fromIdx, toIdx) {
  if (
    !Number.isInteger(fromIdx) ||
    !Number.isInteger(toIdx) ||
    fromIdx < 0 ||
    toIdx < 0 ||
    fromIdx >= state.queue.length ||
    toIdx >= state.queue.length ||
    fromIdx === toIdx
  ) {
    return;
  }
  const [moved] = state.queue.splice(fromIdx, 1);
  state.queue.splice(toIdx, 0, moved);

  if (state.queueIndex === fromIdx) {
    state.queueIndex = toIdx;
  } else if (fromIdx < state.queueIndex && toIdx >= state.queueIndex) {
    state.queueIndex -= 1;
  } else if (fromIdx > state.queueIndex && toIdx <= state.queueIndex) {
    state.queueIndex += 1;
  }

  state.nextShuffleIndex = -1;
  updateQueueBadge();
  persistPlaybackSession({ force: true });
  prefetchUpcomingTracks();
  syncNextTrackPreload();
  if (state.drawerOpen && (state.drawerTab === "queue" || state.drawerTab === "now")) renderDrawer();
  if (state.stageOpen && state.stageTab === "queue") renderStageNotes();
}

function renderQueueItemsHtml(items, { draggable = true, currentIdx = -1, attrName = "data-q-idx" } = {}) {
  return items
    .map(
      (t, idx) => `
      <div class="queue-item ${idx === currentIdx ? "is-current" : ""}" ${attrName}="${idx}"${draggable ? ' draggable="true"' : ""}>
        ${draggable ? `<span class="queue-drag-handle" title="Drag to reorder" aria-hidden="true">${QUEUE_GRIP_SVG}</span>` : ""}
        <img class="queue-item-art" src="${t.thumbnail ? imgProxy(t.thumbnail) : ""}" alt="" draggable="false" />
        <button type="button" class="card-link-btn queue-item-meta" data-q-play="${idx}">
          <div class="queue-item-title">${esc(t.title)}</div>
          <div class="queue-item-sub">${esc((t.artists || []).map((a) => a.name).join(", ") || "Unknown Artist")}</div>
        </button>
        ${idx === currentIdx && currentIdx >= 0 ? renderEqMiniBars() : `<span class="track-duration">${esc(t.duration || "")}</span>`}
      </div>`
    )
    .join("");
}

function bindQueueInteractions(containerEl, onPlayIndex, { draggable = true, attrName = "data-q-idx" } = {}) {
  if (!containerEl) return;
  let dragFromIdx = -1;
  let justDragged = false;

  const clearDropMarks = () => {
    containerEl.querySelectorAll(".is-drop-before, .is-drop-after").forEach((el) => {
      el.classList.remove("is-drop-before", "is-drop-after");
    });
  };

  containerEl.querySelectorAll(`.queue-item[${attrName}]`).forEach((row) => {
    const idx = Number(row.getAttribute(attrName));
    row.addEventListener("click", (e) => {
      if (justDragged) return;
      if (e.target.closest?.(".queue-drag-handle")) return;
      onPlayIndex(idx);
    });

    if (!draggable) return;

    row.addEventListener("dragstart", (e) => {
      dragFromIdx = idx;
      justDragged = true;
      row.classList.add("is-dragging");
      if (e.dataTransfer) {
        e.dataTransfer.effectAllowed = "move";
        try {
          e.dataTransfer.setData("text/plain", String(idx));
        } catch {
          // Ignore browsers blocking custom drag payload
        }
      }
    });

    row.addEventListener("dragover", (e) => {
      if (dragFromIdx < 0 || dragFromIdx === idx) return;
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
      const rect = row.getBoundingClientRect();
      const dropAfter = e.clientY - rect.top > rect.height * 0.5;
      clearDropMarks();
      row.classList.add(dropAfter ? "is-drop-after" : "is-drop-before");
    });

    row.addEventListener("dragleave", (e) => {
      if (!row.contains(e.relatedTarget)) {
        row.classList.remove("is-drop-before", "is-drop-after");
      }
    });

    row.addEventListener("drop", (e) => {
      if (dragFromIdx < 0) return;
      e.preventDefault();
      const rect = row.getBoundingClientRect();
      const dropAfter = e.clientY - rect.top > rect.height * 0.5;
      const fromIdx = dragFromIdx;
      dragFromIdx = -1;
      clearDropMarks();
      row.classList.remove("is-dragging");
      let targetIdx = idx + (dropAfter ? 1 : 0);
      if (fromIdx < targetIdx) targetIdx -= 1;
      if (fromIdx !== targetIdx) {
        reorderQueue(fromIdx, targetIdx);
      }
    });

    row.addEventListener("dragend", () => {
      dragFromIdx = -1;
      row.classList.remove("is-dragging");
      clearDropMarks();
      setTimeout(() => {
        justDragged = false;
      }, 60);
    });
  });
}

function highlightPlayingRows() {
  const current = getCurrentTrack()?.videoId;
  document.querySelectorAll(".track-row[data-vid]").forEach((row) => {
    row.classList.toggle("is-playing", Boolean(current && row.dataset.vid === current));
  });
}

function renderEqMiniBars() {
  const pausedClass = isPlaybackPaused() ? " is-paused" : "";
  return `<span class="eq-mini-bars${pausedClass}" aria-hidden="true"><span class="eq-mini-bar"></span><span class="eq-mini-bar"></span><span class="eq-mini-bar"></span></span>`;
}

// ---------- Docked Right Studio Monitor (Now Playing / Queue / Lyrics) ----------

function syncStudioDockButtons() {
  const nowActive = !state.stageOpen && state.drawerOpen && state.drawerTab !== "queue";
  const queueActive = !state.stageOpen && state.drawerOpen && state.drawerTab === "queue";
  if (els.stageToggleBtn) {
    els.stageToggleBtn.setAttribute("aria-expanded", String(state.stageOpen));
    els.stageToggleBtn.classList.toggle("is-active", state.stageOpen);
  }
  if (els.studioPanelBtn) {
    els.studioPanelBtn.setAttribute("aria-expanded", String(nowActive));
    els.studioPanelBtn.classList.toggle("is-active", nowActive);
  }
  if (els.queueToggleBtn) {
    els.queueToggleBtn.setAttribute("aria-expanded", String(queueActive));
    els.queueToggleBtn.classList.toggle("is-active", queueActive);
  }
}

function toggleDrawer(forceState = null, targetTab = null, { persist = true } = {}) {
  let next;
  if (state.stageOpen && forceState !== false) {
    // Switching from Stage to Side Panel / Up Next always closes Stage first so they never overlap.
    state.drawerBeforeStage = false;
    toggleStage(false);
    next = true;
    if (targetTab !== null) {
      state.drawerTab = targetTab;
    }
  } else if (targetTab !== null && forceState === null) {
    if (state.drawerOpen && state.drawerTab === targetTab) {
      next = false;
    } else {
      next = true;
      state.drawerTab = targetTab;
    }
  } else {
    next = forceState !== null ? forceState : !state.drawerOpen;
    if (next && targetTab !== null) {
      state.drawerTab = targetTab;
    }
  }
  state.drawerOpen = next;
  if (persist) {
    try {
      if (window.innerWidth >= 1080) {
        localStorage.setItem("terminusm_studio_panel_open", String(next));
      }
    } catch {
      // ignore storage quota errors
    }
  }
  syncStudioDockButtons();
  railSpectrum.setActive(next);
  if (next) {
    renderDrawer();
    openDrawerAnimated(els.sideDrawer);
    requestAnimationFrame(() => railSpectrum.resize());
  } else {
    closeDrawerAnimated(els.sideDrawer);
  }
}

function syncDrawerTabsUI() {
  els.drawerTabs.forEach((t) => {
    const active = t.dataset.drawerTab === state.drawerTab;
    t.classList.toggle("is-active", active);
    t.setAttribute("aria-selected", String(active));
  });
  syncStudioDockButtons();
}

async function renderDrawer() {
  if (!state.drawerOpen && !els.sideDrawer) return;
  if (state.drawerTab === "sound") {
    state.drawerTab = "now";
  }
  syncDrawerTabsUI();

  if (state.drawerTab === "now") {
    const track = getCurrentTrack();
    if (!track) {
      const quickList = (state.library.recentHistory || []).slice(0, 5);
      const likedFallback = quickList.length ? quickList : (state.library.likedSongs || []).slice(0, 5);
      const quickHtml = likedFallback.length
        ? `<div class="studio-mini-card" id="studio-quick-card">
             <h3 class="studio-mini-title">${quickList.length ? "Jump Back In" : "From Your Likes"}</h3>
             ${renderQueueItemsHtml(likedFallback, { draggable: false, currentIdx: -1, attrName: "data-studio-pick" })}
           </div>`
        : "";
      els.drawerBody.innerHTML = `
        <div class="studio-hero-card">
          <div class="studio-cover-stage">
            <div class="studio-cover-placeholder" aria-hidden="true">
              <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4"><circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2.5"/></svg>
            </div>
          </div>
          <div>
            <div class="studio-title-btn">Studio Ready</div>
            <div class="studio-artist-row"><span>Pick any song to light up the live monitor</span></div>
          </div>
          <div class="studio-action-row">
            <button type="button" class="btn btn-secondary btn-sm" id="studio-open-audio-btn">Open Audio Settings</button>
          </div>
        </div>
        ${quickHtml}`;
      bindQueueInteractions(
        document.getElementById("studio-quick-card"),
        (idx) => playTrackList(likedFallback, idx),
        { draggable: false, attrName: "data-studio-pick" }
      );
      document.getElementById("studio-open-audio-btn")?.addEventListener("click", () => {
        state.settingsTab = "audio";
        navigate("settings", "audio");
      });
      return;
    }

    const liked = isTrackLiked(track);
    const offline = isTrackOffline(track);
    const gp = track.globalPlays || state.currentAudioMeta?.globalPlays || "";
    const meta = state.currentAudioMeta;
    const streamBadge = meta
      ? `${(meta.codec || "opus").toUpperCase()} · ${meta.isOffline ? "OFFLINE" : `${meta.bitrateKbps || 135}k`} · ${Math.round((meta.sampleRate || 48000) / 1000)}kHz`
      : "32-BIT DSP";
    const cachedLyrics = state.lyricsCache.get(track.videoId);
    const upcomingIndices = getUpcomingQueueIndices(1);
    const nextTrack = upcomingIndices.length ? state.queue[upcomingIndices[0]] : null;
    const nextIdx = upcomingIndices.length ? upcomingIndices[0] : -1;

    els.drawerBody.innerHTML = `
      <div class="studio-hero-card">
        <div class="studio-cover-stage">
          ${
            track.thumbnail
              ? `<img class="studio-cover" id="studio-cover-img" src="${imgProxyHd(track.thumbnail, 600)}" data-fallback-src="${esc(imgProxy(track.thumbnail))}" alt="${esc(track.title)}" />`
              : `<div class="studio-cover-placeholder">${ICONS.play}</div>`
          }
          <span class="studio-cover-quality">${esc(streamBadge)}</span>
          <button type="button" class="studio-cover-expand" id="studio-expand-cover" aria-label="Expand full stage" title="Expand Full Stage (F)">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"/></svg>
          </button>
        </div>
        <div>
          <div class="marquee-wrap" id="studio-title-wrap">
            <button type="button" class="studio-title-btn marquee-inner" id="studio-title-btn">${esc(track.title)}</button>
          </div>
          <div class="studio-artist-row">
            <span>${renderArtistLinks(track.artists)}</span>
            ${gp ? `<span class="global-plays-pill">${esc(gp)}</span>` : ""}
          </div>
        </div>
        <div class="studio-action-row">
          <button type="button" class="btn btn-secondary btn-sm like-btn ${liked ? "is-liked" : ""}" id="studio-like-btn" data-vid="${esc(track.videoId)}">${ICONS.heart}<span>${liked ? "Liked" : "Like"}</span></button>
          <button type="button" class="btn btn-secondary btn-sm download-btn ${offline ? "is-offline" : ""}" id="studio-dl-btn" data-vid="${esc(track.videoId)}">${offline ? ICONS.check : ICONS.download}<span>${offline ? "Saved" : "Offline"}</span></button>
          <button type="button" class="btn btn-ghost btn-sm" id="studio-stage-btn" title="Open Full Stage (F)">Stage</button>
          <button type="button" class="icon-btn" id="studio-audio-dsp-btn" aria-label="Sound Settings" title="Sound Settings (S)" style="margin-left:auto">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/></svg>
          </button>
        </div>
      </div>

      ${
        nextTrack
          ? `<div class="studio-mini-card" id="studio-next-card-wrap">
               <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;margin-bottom:8px">
                 <h3 class="studio-mini-title" style="margin:0">Next Up</h3>
                 <button type="button" class="btn btn-ghost btn-sm" id="studio-see-queue-btn" style="height:24px;padding:0 8px;font-size:0.75rem">See Queue</button>
               </div>
               <button type="button" class="studio-next-card" id="studio-next-play-btn" data-next-idx="${nextIdx}">
                 <img class="studio-next-art" src="${nextTrack.thumbnail ? imgProxy(nextTrack.thumbnail) : ""}" alt="" />
                 <span class="studio-next-meta">
                   <span class="studio-next-title" style="display:block">${esc(nextTrack.title)}</span>
                   <span class="studio-next-sub" style="display:block">${esc((nextTrack.artists || []).map((a) => a.name).join(", ") || "Unknown Artist")}</span>
                 </span>
                 <span class="track-duration">${esc(nextTrack.duration || "")}</span>
               </button>
             </div>`
          : ""
      }

      <div class="studio-mini-card" id="studio-lyrics-card">
        <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;margin-bottom:8px">
          <h3 class="studio-mini-title" style="margin:0">Lyrics Preview</h3>
          <button type="button" class="btn btn-ghost btn-sm" id="studio-full-lyrics-btn" style="height:24px;padding:0 8px;font-size:0.75rem">Expand</button>
        </div>
        <div id="studio-lyrics-slot">${
          cachedLyrics?.lyrics
            ? `<pre class="studio-lyrics-snippet">${esc(cachedLyrics.lyrics)}</pre>`
            : `<p class="sound-helper-note" style="margin:0">${cachedLyrics ? "No lyrics returned for this track." : "Click Expand to fetch lyrics from YouTube Music."}</p>`
        }</div>
      </div>`;

    bindDynamicLinks(els.drawerBody, []);
    bindImageReveal(els.drawerBody);
    bindAllHdFallbacks(els.drawerBody);
    const titleWrap = document.getElementById("studio-title-wrap");
    syncMarqueeText(titleWrap);
    animateStudioCoverSwap(document.getElementById("studio-cover-img"), [
      titleWrap,
      els.drawerBody.querySelector(".studio-artist-row"),
    ]);

    document.getElementById("studio-cover-img")?.addEventListener("click", () => toggleStage(true));
    document.getElementById("studio-expand-cover")?.addEventListener("click", () => toggleStage(true));
    document.getElementById("studio-stage-btn")?.addEventListener("click", () => toggleStage(true));
    document.getElementById("studio-audio-dsp-btn")?.addEventListener("click", () => {
      state.settingsTab = "audio";
      navigate("settings", "audio");
    });
    document.getElementById("studio-title-btn")?.addEventListener("click", () => {
      if (track.album?.browseId) navigate("album", track.album.browseId);
      else toggleStage(true);
    });
    document.getElementById("studio-like-btn")?.addEventListener("click", (e) => {
      toggleLikeTrack(track, e.currentTarget);
    });
    document.getElementById("studio-dl-btn")?.addEventListener("click", (e) => {
      downloadTrackOffline(track, e.currentTarget);
    });
    document.getElementById("studio-see-queue-btn")?.addEventListener("click", () => {
      state.drawerTab = "queue";
      syncDrawerTabsUI();
      renderDrawer();
    });
    document.getElementById("studio-next-play-btn")?.addEventListener("click", (e) => {
      const idx = Number(e.currentTarget.dataset.nextIdx);
      if (Number.isInteger(idx) && idx >= 0) startQueueIndex(idx);
    });
    document.getElementById("studio-full-lyrics-btn")?.addEventListener("click", () => {
      state.drawerTab = "lyrics";
      syncDrawerTabsUI();
      renderDrawer();
    });
    return;
  }

  if (state.drawerTab === "queue") {
    if (!state.queue.length) {
      els.drawerBody.innerHTML = `
        <div class="empty-state">
          <h2>Queue is empty</h2>
          <p>Play any song, album, or playlist to populate Up Next and automatic YouTube Music Radio.</p>
        </div>`;
      return;
    }
    els.drawerBody.innerHTML = renderQueueItemsHtml(state.queue, {
      draggable: true,
      currentIdx: state.queueIndex,
      attrName: "data-q-idx",
    });
    bindQueueInteractions(els.drawerBody, (idx) => startQueueIndex(idx), {
      draggable: true,
      attrName: "data-q-idx",
    });
    return;
  }

  // Lyrics tab
  const track = getCurrentTrack();
  if (!track) {
    els.drawerBody.innerHTML = `
      <div class="empty-state">
        <h2>No active track</h2>
        <p>Start playing a song to fetch synchronized lyrics from YouTube Music.</p>
      </div>`;
    return;
  }

  if (state.lyricsCache.has(track.videoId)) {
    const cached = state.lyricsCache.get(track.videoId);
    renderLyricsContent(cached);
    return;
  }

  els.drawerBody.innerHTML = `
    <div class="skeleton-row"></div>
    <div class="skeleton-row"></div>
    <div class="skeleton-row"></div>`;

  try {
    let browseId = state.currentLyricsId;
    if (!browseId) {
      const watch = await apiFetch(`/api/watch/${encodeURIComponent(track.videoId)}`);
      browseId = watch.lyricsBrowseId;
      state.currentLyricsId = browseId;
    }
    if (!browseId) {
      renderLyricsContent({ lyrics: null, source: null });
      return;
    }
    const res = await apiFetch(`/api/lyrics/${encodeURIComponent(browseId)}`);
    state.lyricsCache.set(track.videoId, res);
    if (state.drawerOpen && state.drawerTab === "lyrics") {
      renderLyricsContent(res);
    }
  } catch {
    renderLyricsContent({ lyrics: null, source: null });
  }
}

function renderLyricsContent(res) {
  if (!res?.lyrics) {
    els.drawerBody.innerHTML = `
      <div class="empty-state">
        <h2>Lyrics unavailable</h2>
        <p>YouTube Music did not return lyrics for this recording.</p>
      </div>`;
    return;
  }
  els.drawerBody.innerHTML = `
    <pre class="lyrics-text">${esc(res.lyrics)}</pre>
    ${res.source ? `<div class="lyrics-source">${esc(res.source)}</div>` : ""}`;
}

function stopSoundMeterLoop() {
  if (state.soundMeterRaf !== null) {
    cancelAnimationFrame(state.soundMeterRaf);
    state.soundMeterRaf = null;
  }
}

function formatOutputLabel(code) {
  switch (code) {
    case "headphones":
      return "Headphones";
    case "small_speakers":
      return "Laptop / Small";
    case "speakers":
      return "Desktop Speakers";
    default:
      return "Detecting…";
  }
}

function resolveCurrentOutputLabel() {
  if (dsp.config.outputMode !== "auto") return formatOutputLabel(dsp.config.outputMode);
  if (dsp.activeAutoProfile?.outputResolved) return formatOutputLabel(dsp.activeAutoProfile.outputResolved);
  return formatOutputLabel(dsp.detectedDevice?.formFactor || "unknown");
}

function formatAutoHeadroomLabel() {
  if (dsp.config.bypassed) return "Bypass 0.0 dB";
  if (dsp.config.spatialMode === "auto" && Math.abs(dsp.lastAutoHeadroomDb) < 0.05) {
    return isNativeEngine() ? "0.0 dB · f64" : "0.0 dB · 32f";
  }
  return `${dsp.lastAutoHeadroomDb.toFixed(1)} dB`;
}

function formatPipelineLabel() {
  if (isNativeEngine()) {
    const active = dsp.nativeTelemetry.wasapiModeActive;
    if (active === "exclusive") return "Studio Direct";
    if (active === "shared") return "Studio Standard";
    return dsp.config.engineMode === "rust_exclusive" ? "Studio Direct" : "Studio Standard";
  }
  return dsp.workletReady ? "Protected" : "Browser Audio";
}

function formatKhz(hz) {
  const v = Number(hz || 48000) / 1000;
  return Number.isInteger(v) ? String(v) : v.toFixed(1).replace(/\.0$/, "");
}

function formatRateLabel(meta) {
  if (isNativeEngine()) {
    const khz = formatKhz(dsp.nativeTelemetry.outputSampleRate || 48000);
    const bitStr = dsp.nativeTelemetry.outputIsFloat
      ? `${dsp.nativeTelemetry.outputBitDepth || 32}f`
      : `${dsp.nativeTelemetry.outputBitDepth || 24}-bit`;
    return `${khz} kHz · ${bitStr}`;
  }
  const hwKhz = formatKhz(dsp.getOutputSampleRate());
  return meta ? `${formatKhz(meta.sampleRate)} kHz · ${meta.channels}ch` : `${hwKhz} kHz · 2ch`;
}

function updateSoundHeadroomCell() {
  const el = document.getElementById("sound-auto-headroom-val");
  if (el) el.textContent = formatAutoHeadroomLabel();
}

function renderAutoSigBarsHtml(sig) {
  const s = sig || { bass: 0, vocal: 0, dynamics: 0, energy: 0, width: 0 };
  const rows = [
    ["Bass", s.bass],
    ["Vocal", s.vocal],
    ["Dynamics", s.dynamics],
    ["Energy", s.energy],
    ["Width", s.width],
  ];
  return rows
    .map(([label, val]) => {
      const pct = Math.max(4, Math.min(100, Math.round((Number(val) || 0) * 100)));
      return `
        <div class="auto-sig-item">
          <div class="auto-sig-head">
            <span>${label}</span>
            <span class="dsp-mono-val">${sig ? `${pct}%` : "—"}</span>
          </div>
          <div class="auto-sig-track"><div class="auto-sig-fill" style="width:${sig ? pct : 0}%"></div></div>
        </div>`;
    })
    .join("");
}

function resolveAnalysisBadgeInfo(profile) {
  const conf = Number(profile?.confidence || 0);
  if (conf < 0.62) {
    return {
      locked: false,
      text: "CALIBRATING…",
      title: "Measuring real-time loudness and spectral balance…",
    };
  }
  const src = dsp.nativeTelemetry?.prescanSource;
  if (src === "cache") {
    return {
      locked: true,
      text: "CACHED",
      title: "BS.1770-4 loudness & acoustic profile loaded from local SQLite cache.",
    };
  }
  if (src === "prescan") {
    return {
      locked: true,
      text: "PRE-SCANNED",
      title: "Track pre-scanned with BS.1770-4 loudness & spectral analysis.",
    };
  }
  return {
    locked: true,
    text: "LIVE",
    title: "Continuous real-time spectral adaptation active.",
  };
}

function formatAutoNotesLine(profile, isAuto) {
  const parts = [];
  if (dsp.nativeTelemetry?.statusNote && isNativeEngine()) {
    parts.push(dsp.nativeTelemetry.statusNote);
  }
  if (isNativeEngine() && dsp.nativeTelemetry?.apoYieldActive) {
    if (dsp.nativeTelemetry.apoYieldReason) {
      parts.push(dsp.nativeTelemetry.apoYieldReason);
    }
    const loudNote = profile?.notes?.find((n) => n.startsWith("Loudness match:"));
    if (loudNote) parts.push(loudNote);
    return parts.join(" · ");
  }
  if (profile?.notes?.length) {
    parts.push(...profile.notes);
  }
  return parts.length
    ? parts.join(" · ")
    : isAuto
      ? "Play any track for continuous spectral, stage, and hardware adaptation."
      : "Switch back to Smart Studio (Auto) for automatic per-track tuning.";
}

function resolvePathBadgeInfo() {
  if (!isNativeEngine()) return null;
  const t = dsp.nativeTelemetry || {};
  const mode = t.wasapiModeActive;
  if (mode === "exclusive") {
    return { cls: "is-clean", text: "BIT-PERFECT", title: "Direct Exclusive WASAPI output bypasses the Windows mixer and all OS effects." };
  }
  if (t.apoYieldActive) {
    const vendor = String(t.apoYieldVendor || "PC AUDIO").toUpperCase();
    return {
      cls: "is-yield",
      text: `${vendor} · AUTO-YIELD`,
      title: t.apoYieldReason || "Overlapping Windows APO detected; TerminusM automatically yielded duplicate processing.",
    };
  }
  if (mode === "shared") {
    if (t.rawStreamActive) {
      return { cls: "is-clean", text: "CLEAN PATH · RAW", title: "WASAPI RAW stream is active to bypass Windows Audio Enhancements." };
    }
    if ((t.windowsEffectsActive || 0) > 0 || (t.sysfxEnabled && Array.isArray(t.apoVendors) && t.apoVendors.some((v) => v !== "Realtek"))) {
      const oem = Array.isArray(t.apoVendors) ? t.apoVendors.find((v) => v !== "Realtek") : null;
      const n = t.windowsEffectsActive || 0;
      return {
        cls: "is-warn",
        text: oem ? `${oem.toUpperCase()} · ACTIVE` : `WINDOWS FX (${n})`,
        title: "Windows Audio Enhancements are active on this endpoint. Enable Clean Path or Auto-Coexist to avoid double-processing.",
      };
    }
  }
  return null;
}

function formatDriverSummary() {
  const dev = dsp.detectedDevice || {};
  const t = dsp.nativeTelemetry || {};
  const connMap = {
    usb: "USB",
    bluetooth: "Bluetooth",
    hdmi: "HDMI / DP",
    analog: "Analog",
    virtual: "Virtual",
  };
  const parts = [];
  const conn = t.connectionType && t.connectionType !== "unknown" ? t.connectionType : dev.connectionType;
  if (connMap[conn]) parts.push(connMap[conn]);
  const hw = t.hardwareVendor || dev.hardwareVendor;
  if (hw && !String(dev.deviceName || "").toLowerCase().includes(String(hw).toLowerCase())) {
    parts.push(hw);
  }
  const vendors = Array.isArray(t.apoVendors) && t.apoVendors.length
    ? t.apoVendors
    : Array.isArray(dev.apoVendors)
      ? dev.apoVendors
      : [];
  const sysfx = typeof t.sysfxEnabled === "boolean" && t.endpointId ? t.sysfxEnabled : Boolean(dev.sysfxEnabled);
  if (vendors.length) {
    const label = vendors.join(" + ");
    if (t.apoYieldActive) {
      const yielded = t.apoYieldSpatial && t.apoYieldEq
        ? "Spatial & EQ Yielded"
        : t.apoYieldSpatial
          ? "Spatial Yielded"
          : "EQ Yielded";
      parts.push(`Driver: ${label} Active · ${yielded}`);
    } else if (!sysfx && !(t.windowsEffectsActive > 0)) {
      parts.push(`Driver: ${label} (Inactive)`);
    } else if (t.rawStreamActive && !dev.hasEfxOemApo) {
      parts.push(`Driver: ${label} (Bypassed by RAW)`);
    } else if (t.rawStreamActive && dev.hasEfxOemApo) {
      parts.push(`Driver: ${label} (EFX Active)`);
    } else {
      parts.push(`Driver: ${label} Active`);
    }
  }
  parts.push("Per-device profile");
  return parts.join(" · ");
}

function formatSpatialActiveLabel() {
  const t = dsp.nativeTelemetry || {};
  if (t.apoYieldActive && t.apoYieldSpatial) {
    return `YIELDED TO ${String(t.apoYieldVendor || "DRIVER").toUpperCase()}`;
  }
  const act = t.spatialActive || "off";
  const map = {
    hrtf_nearfield: "HRTF NEARFIELD",
    hrtf_cinema: "HRTF CINEMA 3D",
    hrtf_hall: "HRTF HALL",
    speaker_stage: "SPEAKER STAGE",
    speaker_nearfield: "SPEAKER STAGE",
    speaker_cinema: "SPEAKER WIDE",
    speaker_hall: "SPEAKER HALL",
    off: "OFF",
  };
  return map[act] || act.toUpperCase().replace(/_/g, " ");
}

function formatDynEqReadout() {
  const t = dsp.nativeTelemetry || {};
  const mud = Number(t.dynEqMudDb || 0);
  const voc = Number(t.dynEqVocalDb || 0);
  const sib = Number(t.dynEqSibilanceDb || 0);
  const fmt = (v) => `${v > 0 ? "+" : ""}${v.toFixed(1)}`;
  return `Mud ${fmt(mud)} · Vocal ${fmt(voc)} · Sibilance ${fmt(sib)} dB`;
}

function formatMeasuredLufsLabel() {
  const lufs = dsp.nativeTelemetry?.measuredLufs;
  if (!Number.isFinite(lufs)) return "";
  const src = dsp.nativeTelemetry?.prescanSource;
  const tag = src === "cache" ? "Cached" : src === "prescan" ? "Pre-Scanned" : "";
  return tag ? `${lufs.toFixed(1)} LUFS (${tag})` : `${lufs.toFixed(1)} LUFS`;
}

function formatTasteSummary(taste) {
  if (!taste) return "Harman Balanced target";
  if (taste.preset === "harman") return "Harman Balanced · Neutral baseline";
  const fmt = (v, u = "dB") => `${v > 0 ? "+" : ""}${Number(v || 0).toFixed(1)} ${u}`;
  const stPct = Math.round(Number(taste.stageBias || 0) * 100);
  const st = `${stPct > 0 ? "+" : ""}${stPct}%`;
  const tag = taste.calibrated ? "Calibrated · " : "";
  return `${tag}Bass ${fmt(taste.bassBiasDb)} · Vocal ${fmt(taste.vocalBiasDb)} · Tilt ${fmt(taste.trebleTiltDb)} · Stage ${st}`;
}

function openEarCalibrationModal() {
  const prevTaste = { ...(dsp.config.taste || { preset: "harman", bassBiasDb: 0, vocalBiasDb: 0, trebleTiltDb: 0, stageBias: 0, calibrated: false }) };
  const rounds = [
    {
      title: "Low-End Weight",
      prompt: "Listen while your track plays — which bass feel sounds more natural to your ears?",
      a: { bassBiasDb: -0.9, vocalBiasDb: 0, trebleTiltDb: 0, stageBias: 0 },
      b: { bassBiasDb: 1.5, vocalBiasDb: 0, trebleTiltDb: 0, stageBias: 0 },
      apply: (choice) => {
        if (choice === "a") return { bass: -0.8 };
        if (choice === "b") return { bass: 1.3 };
        return { bass: 0.0 };
      },
    },
    {
      title: "Treble & Air",
      prompt: "Focus on cymbals, acoustics, and brightness — which top end feels right for long listening?",
      a: { bassBiasDb: 0, vocalBiasDb: 0, trebleTiltDb: -1.2, stageBias: 0 },
      b: { bassBiasDb: 0, vocalBiasDb: 0, trebleTiltDb: 1.3, stageBias: 0 },
      apply: (choice) => {
        if (choice === "a") return { treble: -1.0 };
        if (choice === "b") return { treble: 1.1 };
        return { treble: 0.0 };
      },
    },
    {
      title: "Vocal Presence",
      prompt: "Notice lead voices and melody instruments — closer forward or relaxed inside the mix?",
      a: { bassBiasDb: 0, vocalBiasDb: -0.5, trebleTiltDb: 0, stageBias: 0 },
      b: { bassBiasDb: 0, vocalBiasDb: 1.1, trebleTiltDb: 0, stageBias: 0 },
      apply: (choice) => {
        if (choice === "a") return { vocal: -0.5 };
        if (choice === "b") return { vocal: 1.0 };
        return { vocal: 0.0 };
      },
    },
    {
      title: "Soundstage Width",
      prompt: "Notice stereo openness — tightly focused center or wider surrounding space?",
      a: { bassBiasDb: 0, vocalBiasDb: 0, trebleTiltDb: 0, stageBias: -0.08 },
      b: { bassBiasDb: 0, vocalBiasDb: 0, trebleTiltDb: 0, stageBias: 0.14 },
      apply: (choice) => {
        if (choice === "a") return { stage: -0.07 };
        if (choice === "b") return { stage: 0.12 };
        return { stage: 0.0 };
      },
    },
    {
      title: "Final Tilt Polish",
      prompt: "One last blind comparison — smoother warm tilt or crisp lively sparkle?",
      a: { bassBiasDb: 0.7, vocalBiasDb: 0.2, trebleTiltDb: -0.7, stageBias: 0 },
      b: { bassBiasDb: 0.5, vocalBiasDb: 0.1, trebleTiltDb: 0.8, stageBias: 0.04 },
      apply: (choice) => {
        if (choice === "a") return { bass: 0.4, treble: -0.5 };
        if (choice === "b") return { bass: 0.2, treble: 0.5, stage: 0.03 };
        return {};
      },
    },
  ];

  let step = 0;
  let activeSide = "a";
  let acc = { bass: 0, vocal: 0, treble: 0, stage: 0 };
  let committed = false;

  let dlg = document.getElementById("ear-cal-dialog");
  if (!dlg) {
    dlg = document.createElement("dialog");
    dlg.id = "ear-cal-dialog";
    dlg.className = "auth-dialog ear-cal-dialog";
    dlg.setAttribute("aria-labelledby", "ear-cal-title");
    document.body.appendChild(dlg);
  }

  const previewSide = (side) => {
    activeSide = side;
    const r = rounds[step];
    const delta = side === "a" ? r.a : r.b;
    dsp.setCustomTaste(
      {
        preset: "custom",
        bassBiasDb: acc.bass + delta.bassBiasDb,
        vocalBiasDb: acc.vocal + delta.vocalBiasDb,
        trebleTiltDb: acc.treble + delta.trebleTiltDb,
        stageBias: acc.stage + delta.stageBias,
        calibrated: false,
      },
      { persist: false }
    );
    dlg.querySelectorAll("[data-cal-side]").forEach((btn) => {
      btn.classList.toggle("is-active", btn.dataset.calSide === side);
    });
  };

  const restoreAndClose = () => {
    if (!committed) {
      dsp.setCustomTaste(prevTaste, { persist: false });
    }
    closeDialogAnimated(dlg);
  };

  const renderStep = () => {
    const r = rounds[step];
    const pct = Math.round(((step + 1) / rounds.length) * 100);
    dlg.innerHTML = `
      <div class="auth-header">
        <div>
          <h2 id="ear-cal-title">Calibrate to My Ears</h2>
          <p class="auth-sub">${esc(r.title)} · Round ${step + 1} of ${rounds.length}</p>
        </div>
        <button type="button" class="icon-btn" id="close-ear-cal-btn" aria-label="Cancel calibration">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M18 6 6 18M6 6l12 12"/></svg>
        </button>
      </div>
      <div class="ear-cal-progress">
        <div class="ear-cal-bar"><div class="ear-cal-bar-fill" style="width:${pct}%"></div></div>
        <span>${pct}%</span>
      </div>
      <p class="auth-note" style="margin:0">${esc(r.prompt)}</p>
      <div class="ear-cal-ab-grid">
        <button type="button" class="ear-cal-audition-btn ${activeSide === "a" ? "is-active" : ""}" data-cal-side="a">
          <span class="ear-cal-audition-tag">A</span>
          <span class="ear-cal-audition-sub">Tap to audition live</span>
        </button>
        <button type="button" class="ear-cal-audition-btn ${activeSide === "b" ? "is-active" : ""}" data-cal-side="b">
          <span class="ear-cal-audition-tag">B</span>
          <span class="ear-cal-audition-sub">Tap to audition live</span>
        </button>
      </div>
      <div class="ear-cal-vote-row">
        <button type="button" class="btn btn-secondary btn-sm" data-cal-vote="a">Prefer A</button>
        <button type="button" class="btn btn-ghost btn-sm" data-cal-vote="neutral">Neutral</button>
        <button type="button" class="btn btn-secondary btn-sm" data-cal-vote="b">Prefer B</button>
      </div>
      <p class="sound-helper-note" style="margin-top:12px">Play any song you know well during calibration. Changes apply live and are saved strictly on your PC.</p>
    `;

    dlg.querySelector("#close-ear-cal-btn")?.addEventListener("click", restoreAndClose);
    dlg.querySelectorAll("[data-cal-side]").forEach((btn) => {
      btn.addEventListener("click", () => previewSide(btn.dataset.calSide));
    });
    dlg.querySelectorAll("[data-cal-vote]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const delta = r.apply(btn.dataset.calVote);
        acc.bass += delta.bass || 0;
        acc.vocal += delta.vocal || 0;
        acc.treble += delta.treble || 0;
        acc.stage += delta.stage || 0;
        if (step + 1 < rounds.length) {
          step += 1;
          activeSide = "a";
          renderStep();
          previewSide("a");
        } else {
          committed = true;
          const finalTaste = {
            preset: "custom",
            bassBiasDb: Math.max(-3, Math.min(3, Number(acc.bass.toFixed(1)))),
            vocalBiasDb: Math.max(-2.5, Math.min(2.5, Number(acc.vocal.toFixed(1)))),
            trebleTiltDb: Math.max(-3, Math.min(3, Number(acc.treble.toFixed(1)))),
            stageBias: Math.max(-0.25, Math.min(0.25, Number(acc.stage.toFixed(2)))),
            calibrated: true,
          };
          dsp.setCustomTaste(finalTaste, { persist: true });
          closeDialogAnimated(dlg);
          refreshDspPill();
          if (state.view === "settings" && state.settingsTab === "audio") {
            renderSoundView({ animate: false });
          }
          toast(`Saved ear profile: ${formatTasteSummary(finalTaste)}`);
        }
      });
    });
  };

  dlg.onclick = (e) => {
    if (e.target === dlg) restoreAndClose();
  };
  dlg.oncancel = (e) => {
    e.preventDefault();
    restoreAndClose();
  };

  renderStep();
  previewSide("a");
  openDialogAnimated(dlg);
}

function updateAutoSoundSlots(profile) {
  if (state.view !== "settings" || state.settingsTab !== "audio") return;
  const pillEl = document.getElementById("auto-mode-pill");
  const engSel = document.getElementById("dsp-engine-select");
  const modeSel = document.getElementById("dsp-mode-select");
  const intensitySel = document.getElementById("dsp-intensity-select");
  const archEl = document.getElementById("auto-arch-badge");
  const confEl = document.getElementById("auto-conf-badge");
  const outEl = document.getElementById("auto-output-badge");
  const pathEl = document.getElementById("auto-path-badge");
  const devEl = document.getElementById("auto-device-name");
  const lufsEl = document.getElementById("auto-lufs-val");
  const trackLufsWrap = document.getElementById("auto-track-lufs-wrap");
  const trackLufsEl = document.getElementById("auto-track-lufs-val");
  const rateEl = document.getElementById("sound-rate-val");
  const pipeEl = document.getElementById("sound-pipeline-val");
  const sigEl = document.getElementById("auto-sig-grid");
  const notesEl = document.getElementById("auto-notes-line");

  const isAuto = dsp.config.spatialMode === "auto" && !dsp.config.bypassed;
  const isRef = dsp.config.dspEngineStyle === "reference" && !dsp.config.bypassed;
  if (pillEl) {
    pillEl.classList.toggle("is-active", isAuto || isRef);
    pillEl.textContent = isRef ? "REFERENCE" : isAuto ? "SMART AUTO" : "MANUAL";
  }
  if (engSel && engSel.value !== dsp.config.engineMode) {
    engSel.value = dsp.config.engineMode;
    syncEnhancedSelect(engSel);
  }
  if (modeSel && modeSel.value !== dsp.config.spatialMode) {
    modeSel.value = dsp.config.spatialMode;
    syncEnhancedSelect(modeSel);
  }
  if (intensitySel) {
    intensitySel.disabled = !isAuto;
    syncEnhancedSelect(intensitySel);
  }
  if (archEl) {
    archEl.textContent = !isAuto
      ? dsp.config.bypassed
        ? "Original Audio"
        : `Manual · ${SPATIAL_PRESETS[dsp.config.spatialMode]?.shortLabel || "CUSTOM"}`
      : profile?.label || (dsp.currentTrackMeta.videoId || nativeState.videoId ? "Analyzing track…" : "Waiting for playback");
  }
  if (confEl) {
    const hasActiveTrack = Boolean(dsp.currentTrackMeta.videoId || nativeState.videoId);
    const showConf = isAuto && hasActiveTrack;
    confEl.hidden = !showConf;
    if (showConf) {
      const badge = resolveAnalysisBadgeInfo(profile);
      confEl.classList.toggle("is-locked", badge.locked);
      confEl.textContent = badge.text;
      confEl.title = badge.title;
    }
  }
  if (outEl) outEl.textContent = resolveCurrentOutputLabel();
  if (pathEl) {
    const pb = resolvePathBadgeInfo();
    pathEl.hidden = !pb;
    if (pb) {
      pathEl.className = `auto-path-badge ${pb.cls}`;
      pathEl.textContent = pb.text;
      pathEl.title = pb.title;
    }
  }
  if (devEl) devEl.textContent = dsp.detectedDevice?.deviceName || "Default Audio Output";
  if (lufsEl) {
    const rawLoud = dsp.currentTrackMeta.loudnessDb;
    const measured = dsp.nativeTelemetry?.measuredLufs;
    const gainDb = Number.isFinite(measured)
      ? Math.max(-6.0, Math.min(3.0, (-14.0 - measured) * 0.85))
      : (profile?.loudnessGainDb ??
        (Number.isFinite(rawLoud) ? Math.max(-6.0, Math.min(2.5, -rawLoud * 0.65)) : 0));
    lufsEl.textContent = dsp.config.normalizeLoudness ? `${gainDb >= 0 ? "+" : ""}${gainDb.toFixed(1)} dB` : "Off";
  }
  if (trackLufsWrap && trackLufsEl) {
    const measuredLbl = formatMeasuredLufsLabel();
    trackLufsWrap.hidden = !measuredLbl;
    if (measuredLbl) trackLufsEl.textContent = measuredLbl;
  }
  const dynEqEl = document.getElementById("dsp-dyneq-readout");
  if (dynEqEl) dynEqEl.textContent = formatDynEqReadout();
  const driverEl = document.getElementById("auto-driver-meta");
  if (driverEl) driverEl.textContent = formatDriverSummary();
  const enhYieldEl = document.getElementById("dsp-enh-yield-badge");
  if (enhYieldEl) {
    const t = dsp.nativeTelemetry || {};
    const yielded = Boolean(t.apoYieldActive && t.apoYieldEq);
    enhYieldEl.hidden = !yielded;
    enhYieldEl.classList.toggle("is-yield", yielded);
    if (yielded) {
      enhYieldEl.textContent = `YIELDED TO ${String(t.apoYieldVendor || "DRIVER").toUpperCase()}`;
    }
  }
  const spActEl = document.getElementById("dsp-spatial-active-badge");
  if (spActEl) {
    const t = dsp.nativeTelemetry || {};
    const act = t.spatialActive || "off";
    const yielded = Boolean(t.apoYieldActive && t.apoYieldSpatial);
    spActEl.textContent = formatSpatialActiveLabel();
    spActEl.classList.toggle("is-active", !yielded && act !== "off");
    spActEl.classList.toggle("is-yield", yielded);
  }
  if (rateEl) {
    rateEl.textContent = formatRateLabel(state.currentAudioMeta);
  }
  if (pipeEl) {
    pipeEl.textContent = formatPipelineLabel();
  }
  const hwSumEl = document.getElementById("sound-hw-summary");
  if (hwSumEl) {
    const pv = Number.isFinite(dsp.config.preampDb) ? dsp.config.preampDb : 0.0;
    hwSumEl.textContent = `${formatPipelineLabel()} · ${pv.toFixed(1)} dB`;
  }
  if (sigEl) {
    sigEl.innerHTML = renderAutoSigBarsHtml(profile?.signature || null);
  }
  if (notesEl) {
    notesEl.textContent = formatAutoNotesLine(profile, isAuto);
  }
  updateSoundHeadroomCell();
  if (isAuto && profile) {
    const wSlider = document.getElementById("dsp-width-slider");
    const wVal = document.getElementById("dsp-width-val");
    if (wSlider) wSlider.value = String(profile.width);
    if (wVal) wVal.textContent = `${Math.round(profile.width * 100)}%`;

    const sSlider = document.getElementById("dsp-sub-slider");
    const sVal = document.getElementById("dsp-sub-val");
    if (sSlider) sSlider.value = String(profile.subPunch);
    if (sVal) sVal.textContent = `${Math.round((profile.subPunch || 0) * 100)}%`;

    const aSlider = document.getElementById("dsp-ambience-slider");
    const aVal = document.getElementById("dsp-ambience-val");
    if (aSlider) aSlider.value = String(profile.ambience);
    if (aVal) aVal.textContent = `${Math.round(profile.ambience * 100)}%`;

    const cSlider = document.getElementById("dsp-crossfeed-slider");
    const cVal = document.getElementById("dsp-crossfeed-val");
    if (cSlider) cSlider.value = String(profile.crossfeed);
    if (cVal) cVal.textContent = `${Math.round((profile.crossfeed || 0) * 100)}%`;

    if (profile.eqGains?.length === 10) {
      profile.eqGains.forEach((g, idx) => {
        const slider = els.viewRoot.querySelector(`[data-eq-idx="${idx}"]`);
        const ro = els.viewRoot.querySelector(`[data-eq-readout="${idx}"]`);
        if (slider) slider.value = String(g);
        if (ro) ro.textContent = `${g > 0 ? "+" : ""}${g.toFixed(1)}`;
      });
    }
  }
}

function startSoundMeterLoop() {
  stopSoundMeterLoop();
  const tick = () => {
    if (document.hidden || state.view !== "settings" || state.settingsTab !== "audio") {
      state.soundMeterRaf = null;
      return;
    }
    const meter = dsp.getMeterState();
    const fill = document.getElementById("sound-meter-fill");
    const peak = document.getElementById("sound-meter-peak");
    const status = document.getElementById("sound-meter-status");
    const pct = Math.max(0, Math.min(100, ((meter.peakDb + 60) / 60) * 100));
    if (fill) {
      fill.style.width = `${pct.toFixed(1)}%`;
      fill.classList.toggle("is-hot", meter.peakDb > -2.5);
    }
    if (peak) {
      const unit = meter.workletActive ? "dBTP" : "dBFS";
      peak.textContent = meter.peakDb <= -59.5 ? `−∞ ${unit}` : `${meter.peakDb.toFixed(1)} ${unit}`;
    }
    if (status) {
      const limiting = meter.limiterReductionDb < -0.2;
      status.classList.toggle("is-limiting", limiting);
      status.textContent = limiting
        ? `LIMITER ${meter.limiterReductionDb.toFixed(1)} dB`
        : meter.workletActive
          ? "TRUE-PEAK SAFE"
          : "SAFE";
    }
    if (!isPlaybackPaused() || nativeState.buffering || meter.peakDb > -58.5) {
      state.soundMeterRaf = requestAnimationFrame(tick);
    } else {
      state.soundMeterRaf = null;
    }
  };
  tick();
}

function renderSettingsShellHeader() {
  const tabs = [
    ["audio", "Sound", ICONS.sliders],
    ["themes", "Themes", ICONS.palette],
    ["updates", "Updates & About", ICONS.downloadCloud],
  ];
  return `
    <section class="page-head">
      <div>
        <h1>Settings <span class="version-pill">${APP_VERSION_LABEL}</span></h1>
        <p class="page-sub">Adaptive studio sound, custom themes, and local app updates</p>
      </div>
    </section>
    <div class="settings-tabs" role="tablist" aria-label="Settings sections">
      ${tabs
        .map(
          ([id, label, icon]) => `
        <button type="button" class="settings-tab ${state.settingsTab === id ? "is-active" : ""}" role="tab" aria-selected="${state.settingsTab === id}" data-settings-tab="${id}">
          ${icon}<span>${label}</span>
        </button>`
        )
        .join("")}
    </div>`;
}

function bindSettingsTabButtons() {
  els.viewRoot.querySelectorAll("[data-settings-tab]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const nextTab = btn.dataset.settingsTab;
      if (state.settingsTab === nextTab) return;
      if (state.settingsTab === "audio") stopSoundMeterLoop();
      if (state.settingsTab === "themes" && state.themeDraft) {
        state.themeDraft = null;
        themeManager.applyTheme(themeManager.getActiveTheme(), { persistCache: false, notify: true });
      }
      state.settingsTab = nextTab;
      state.viewArg = nextTab;
      els.audioDspPill?.classList.toggle("is-active", state.view === "settings" && nextTab === "audio");
      renderSettingsView({ isTabSwitch: true });
    });
  });
}

function animateSettingsEnter(isTabSwitch) {
  if (isTabSwitch) {
    animateSubpanelEnter(
      els.viewRoot.querySelector(".sound-studio, .theme-studio, .update-panel")
    );
  } else {
    animateViewEnter(els.viewRoot);
  }
}

function renderSettingsView({ isTabSwitch = false } = {}) {
  if (state.settingsTab === "themes") {
    renderThemesTab({ isTabSwitch });
    return;
  }
  if (state.settingsTab === "updates") {
    renderUpdatesTab({ isTabSwitch });
    return;
  }
  renderSoundView({ isTabSwitch });
}

let activeSelectMenu = null;
const TM_CHEVRON_SVG = `<svg class="tm-select-chevron" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg>`;
const TM_CHECK_SVG = `<svg class="tm-select-check" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5"/></svg>`;

function closeActiveSelectMenu(immediate = false) {
  const cur = activeSelectMenu;
  if (!cur) return;
  activeSelectMenu = null;
  cur.cleanup();
  cur.trigger.setAttribute("aria-expanded", "false");
  cur.trigger.classList.remove("is-open");
  if (immediate) {
    cur.chevron.style.transform = "";
    cur.menu.remove();
    document.querySelectorAll(".tm-select-menu").forEach((el) => el.remove());
    return;
  }
  const menuRef = cur.menu;
  animateSelectMenuClose(menuRef, cur.chevron, cur.flipUp, () => {
    menuRef.remove();
  });
}

function syncEnhancedSelect(selectEl) {
  if (!selectEl) return;
  const wrap = selectEl.closest(".tm-select");
  if (!wrap) return;
  const trigger = wrap.querySelector(".tm-select-trigger");
  const valueEl = wrap.querySelector(".tm-select-value");
  if (valueEl) {
    const opt = selectEl.selectedOptions?.[0] || selectEl.options?.[selectEl.selectedIndex];
    valueEl.textContent = opt ? opt.textContent : "";
  }
  if (trigger) {
    trigger.disabled = Boolean(selectEl.disabled);
    trigger.classList.toggle("is-disabled", Boolean(selectEl.disabled));
  }
}

function openAnimatedSelect(selectEl, trigger, chevron, initialMove = 0) {
  if (selectEl.disabled) return;
  if (activeSelectMenu?.select === selectEl) {
    closeActiveSelectMenu(false);
    return;
  }
  closeActiveSelectMenu(true);

  const options = Array.from(selectEl.options || []);
  if (!options.length) return;

  const menu = document.createElement("div");
  menu.className = "tm-select-menu";
  menu.setAttribute("role", "listbox");
  const ariaLbl = selectEl.getAttribute("aria-label");
  if (ariaLbl) menu.setAttribute("aria-label", ariaLbl);

  const rect = trigger.getBoundingClientRect();
  const estHeight = Math.min(296, options.length * 34 + 12);
  const flipUp = rect.bottom + estHeight > window.innerHeight - 16 && rect.top > estHeight;
  const menuWidth = Math.min(Math.max(rect.width, 168), window.innerWidth - 16);
  const left = Math.max(8, Math.min(rect.left, window.innerWidth - menuWidth - 8));

  menu.style.width = `${menuWidth}px`;
  menu.style.left = `${left}px`;
  if (flipUp) {
    menu.style.bottom = `${Math.max(8, window.innerHeight - rect.top + 6)}px`;
  } else {
    menu.style.top = `${Math.max(8, rect.bottom + 6)}px`;
  }

  let focusedIdx = Math.max(0, selectEl.selectedIndex);
  if (options[focusedIdx]?.disabled) {
    focusedIdx = options.findIndex((o) => !o.disabled);
    if (focusedIdx < 0) focusedIdx = 0;
  }

  const moveFocus = (delta) => {
    let idx = focusedIdx;
    for (let step = 0; step < options.length; step++) {
      idx = (idx + delta + options.length) % options.length;
      if (!options[idx].disabled) {
        focusedIdx = idx;
        updateFocused();
        return;
      }
    }
  };

  const optionBtns = options.map((opt, idx) => {
    const selected = opt.value === selectEl.value;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `tm-select-option${selected ? " is-selected" : ""}`;
    btn.setAttribute("role", "option");
    btn.setAttribute("aria-selected", selected ? "true" : "false");
    btn.dataset.val = opt.value;
    btn.disabled = Boolean(opt.disabled);
    btn.innerHTML = `<span class="tm-select-option-label">${esc(opt.textContent)}</span>${selected ? TM_CHECK_SVG : ""}`;
    btn.addEventListener("pointerenter", () => {
      if (!btn.disabled) {
        focusedIdx = idx;
        updateFocused(false);
      }
    });
    btn.addEventListener("click", (e) => {
      e.preventDefault();
      e.stopPropagation();
      commitIndex(idx);
    });
    menu.appendChild(btn);
    return btn;
  });

  const updateFocused = (scroll = true) => {
    optionBtns.forEach((btn, idx) => {
      btn.classList.toggle("is-focused", idx === focusedIdx);
    });
    if (scroll && optionBtns[focusedIdx]) {
      optionBtns[focusedIdx].scrollIntoView({ block: "nearest" });
    }
  };

  const commitIndex = (idx) => {
    const opt = options[idx];
    if (!opt || opt.disabled) return;
    const changed = selectEl.value !== opt.value;
    selectEl.value = opt.value;
    syncEnhancedSelect(selectEl);
    animateSelectConfirm(trigger);
    closeActiveSelectMenu(false);
    trigger.focus();
    if (changed) {
      selectEl.dispatchEvent(new Event("change", { bubbles: true }));
    }
  };

  if (initialMove !== 0) moveFocus(initialMove);
  updateFocused(false);

  document.body.appendChild(menu);
  trigger.setAttribute("aria-expanded", "true");
  trigger.classList.add("is-open");

  const onDocPointerDown = (e) => {
    if (!menu.contains(e.target) && !trigger.contains(e.target)) {
      closeActiveSelectMenu(false);
    }
  };
  const onDocKeyDown = (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeActiveSelectMenu(false);
      trigger.focus();
    } else if (e.key === "Tab") {
      closeActiveSelectMenu(true);
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      e.stopPropagation();
      moveFocus(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      e.stopPropagation();
      moveFocus(-1);
    } else if (e.key === "Home") {
      e.preventDefault();
      e.stopPropagation();
      const first = options.findIndex((o) => !o.disabled);
      if (first >= 0) {
        focusedIdx = first;
        updateFocused();
      }
    } else if (e.key === "End") {
      e.preventDefault();
      e.stopPropagation();
      for (let i = options.length - 1; i >= 0; i--) {
        if (!options[i].disabled) {
          focusedIdx = i;
          updateFocused();
          break;
        }
      }
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      e.stopPropagation();
      commitIndex(focusedIdx);
    }
  };
  const onWinResize = () => closeActiveSelectMenu(true);
  const onDocScroll = (e) => {
    if (!menu.contains(e.target)) {
      closeActiveSelectMenu(true);
    }
  };

  document.addEventListener("pointerdown", onDocPointerDown, true);
  document.addEventListener("keydown", onDocKeyDown, true);
  window.addEventListener("resize", onWinResize);
  document.addEventListener("scroll", onDocScroll, true);

  activeSelectMenu = {
    select: selectEl,
    trigger,
    chevron,
    menu,
    flipUp,
    cleanup: () => {
      document.removeEventListener("pointerdown", onDocPointerDown, true);
      document.removeEventListener("keydown", onDocKeyDown, true);
      window.removeEventListener("resize", onWinResize);
      document.removeEventListener("scroll", onDocScroll, true);
    },
  };

  animateSelectMenuOpen(menu, chevron, flipUp);
}

function enhanceAnimatedSelects(root) {
  if (!root) return;
  root.querySelectorAll("select.settings-select, select.eq-select, select.format-select").forEach((selectEl) => {
    if (selectEl.dataset.tmEnhanced === "1") {
      syncEnhancedSelect(selectEl);
      return;
    }
    selectEl.dataset.tmEnhanced = "1";

    const wrap = document.createElement("div");
    wrap.className = "tm-select";
    if (selectEl.classList.contains("eq-select")) wrap.classList.add("tm-select--compact");
    if (selectEl.classList.contains("format-select")) wrap.classList.add("tm-select--pill");
    if (selectEl.closest(".sound-setting-controls")) wrap.classList.add("tm-select--row");

    const trigger = document.createElement("button");
    trigger.type = "button";
    trigger.className = "tm-select-trigger";
    trigger.setAttribute("role", "combobox");
    trigger.setAttribute("aria-haspopup", "listbox");
    trigger.setAttribute("aria-expanded", "false");
    const ariaLbl = selectEl.getAttribute("aria-label");
    if (ariaLbl) trigger.setAttribute("aria-label", ariaLbl);
    trigger.innerHTML = `<span class="tm-select-value"></span>${TM_CHEVRON_SVG}`;
    const chevron = trigger.querySelector(".tm-select-chevron");

    selectEl.parentNode.insertBefore(wrap, selectEl);
    wrap.appendChild(trigger);
    wrap.appendChild(selectEl);

    selectEl.classList.add("tm-select-native");
    selectEl.setAttribute("tabindex", "-1");
    selectEl.setAttribute("aria-hidden", "true");

    syncEnhancedSelect(selectEl);

    trigger.addEventListener("click", (e) => {
      e.preventDefault();
      e.stopPropagation();
      openAnimatedSelect(selectEl, trigger, chevron, 0);
    });
    trigger.addEventListener("keydown", (e) => {
      if (activeSelectMenu?.select === selectEl) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        openAnimatedSelect(selectEl, trigger, chevron, 1);
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        openAnimatedSelect(selectEl, trigger, chevron, -1);
      } else if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        openAnimatedSelect(selectEl, trigger, chevron, 0);
      }
    });
    selectEl.addEventListener("change", () => syncEnhancedSelect(selectEl));
  });
}

function renderSoundView({ isTabSwitch = false, animate = true } = {}) {
  closeActiveSelectMenu(true);
  const cfg = dsp.config;
  const meta = state.currentAudioMeta;
  const codecStr = meta ? `${(meta.codec || "opus").toUpperCase()} / ${(meta.container || "webm").toUpperCase()}` : "Auto Opus";
  const bitrateStr = meta ? `${meta.bitrateKbps} kbps` : "Adaptive";
  const rateStr = formatRateLabel(meta);
  const sourceStr = formatPipelineLabel();
  const isAuto = cfg.spatialMode === "auto" && !cfg.bypassed;
  const autoP = dsp.activeAutoProfile;
  const hasActiveTrack = Boolean(dsp.currentTrackMeta.videoId || nativeState.videoId);
  const autoBadge = resolveAnalysisBadgeInfo(autoP);
  const showConf = isAuto && hasActiveTrack;
  const confLocked = autoBadge.locked;
  const confText = autoBadge.text;
  const confTitle = autoBadge.title;
  const activeGains = dsp.getActiveEqGains();
  const activeWidth = isAuto && autoP ? autoP.width : cfg.width;
  const activeSub = isAuto && autoP ? autoP.subPunch : (cfg.subPunch || 0);
  const activeAmb = isAuto && autoP ? autoP.ambience : cfg.ambience;
  const activeCf = isAuto && autoP ? autoP.crossfeed : (cfg.crossfeed || 0);
  const archText = !isAuto
    ? cfg.bypassed
      ? "Original Audio"
      : `Manual · ${SPATIAL_PRESETS[cfg.spatialMode]?.shortLabel || "CUSTOM"}`
    : autoP?.label || (dsp.currentTrackMeta.videoId || nativeState.videoId ? "Analyzing track…" : "Waiting for playback");
  const rawLoud = dsp.currentTrackMeta.loudnessDb;
  const measuredLufs = dsp.nativeTelemetry?.measuredLufs;
  const lufsGainVal = Number.isFinite(measuredLufs)
    ? Math.max(-6.0, Math.min(3.0, (-14.0 - measuredLufs) * 0.85))
    : (autoP?.loudnessGainDb ??
      (Number.isFinite(rawLoud) ? Math.max(-6.0, Math.min(2.5, -rawLoud * 0.65)) : 0));
  const lufsText = cfg.normalizeLoudness ? `${lufsGainVal >= 0 ? "+" : ""}${lufsGainVal.toFixed(1)} dB` : "Off";
  const measuredLbl = formatMeasuredLufsLabel();
  const pathBadge = resolvePathBadgeInfo();

  const engineOpts = ENGINE_MODES.map(
    (item) =>
      `<option value="${item.id}" ${cfg.engineMode === item.id ? "selected" : ""}>${esc(item.label)}</option>`
  ).join("");

  const modeOpts = Object.values(SPATIAL_PRESETS)
    .map(
      (p) =>
        `<option value="${p.id}" ${cfg.spatialMode === p.id ? "selected" : ""}>${esc(p.id === "auto" ? "Smart Studio (Auto)" : p.name)}</option>`
    )
    .join("");

  const intensityOpts = AUTO_INTENSITIES.map(
    (item) =>
      `<option value="${item.id}" ${cfg.autoIntensity === item.id ? "selected" : ""}>${esc(item.label)}${item.id === "balanced" ? " (Default)" : ""}</option>`
  ).join("");

  const outputOpts = OUTPUT_MODES.map(
    (item) =>
      `<option value="${item.id}" ${cfg.outputMode === item.id ? "selected" : ""}>${esc(item.label)}</option>`
  ).join("");

  const enhOpts = ENHANCEMENT_MODES.map(
    (item) =>
      `<option value="${item.id}" ${(cfg.enhancementMode || "auto") === item.id ? "selected" : ""}>${esc(item.label)}</option>`
  ).join("");
  const spatialEngOpts = SPATIAL_ENGINE_MODES.map(
    (item) =>
      `<option value="${item.id}" ${(cfg.spatialEngine || "auto") === item.id ? "selected" : ""}>${esc(item.label)}</option>`
  ).join("");
  const styleOpts = DSP_ENGINE_STYLES.map(
    (item) =>
      `<option value="${item.id}" ${(cfg.dspEngineStyle || "studio") === item.id ? "selected" : ""}>${esc(item.label)}</option>`
  ).join("");
  const tasteOpts = TASTE_PRESETS.map(
    (item) =>
      `<option value="${item.id}" ${(cfg.taste?.preset || "harman") === item.id ? "selected" : ""}>${esc(item.label)}</option>`
  ).join("");
  const hasAutoEq = Array.isArray(cfg.autoeqBands) && cfg.autoeqBands.length > 0;
  const isRefStyle = (cfg.dspEngineStyle || "studio") === "reference";
  const enhStrengthPct = Math.round((cfg.enhancementStrength ?? 0.65) * 100);
  const spatialDepthPct = Math.round((cfg.spatialDepth ?? 0.6) * 100);
  const spatialAct = dsp.nativeTelemetry?.spatialActive || "off";

  const eqOpts = Object.entries(EQ_PRESETS)
    .map(([k, p]) => `<option value="${k}" ${cfg.eqPreset === k ? "selected" : ""}>${esc(p.name)}</option>`)
    .join("");

  const eqRows = EQ_FREQUENCIES.map((_, idx) => {
    const val = activeGains[idx] || 0;
    const sign = val > 0 ? "+" : "";
    return `
      <div class="eq-band-row">
        <span class="eq-band-freq">${EQ_LABELS[idx]}</span>
        <input type="range" class="dsp-range" min="-12" max="12" step="0.5" value="${val}" data-eq-idx="${idx}" aria-label="EQ ${EQ_LABELS[idx]} Hz" />
        <span class="eq-band-db" data-eq-readout="${idx}">${sign}${val.toFixed(1)}</span>
      </div>`;
  }).join("");

  const preampVal = Number.isFinite(cfg.preampDb) ? cfg.preampDb : 0.0;

  els.viewRoot.innerHTML = `
    <div class="settings-shell">
      ${renderSettingsShellHeader()}
      <div class="sound-studio">
        <section class="auto-studio-card" aria-label="Smart Studio Sound">
          <div class="auto-studio-top">
            <div class="auto-badge-row">
              <span class="auto-mode-pill ${isAuto || isRefStyle ? "is-active" : ""}" id="auto-mode-pill">${isRefStyle && !cfg.bypassed ? "REFERENCE" : isAuto ? "SMART AUTO" : "MANUAL"}</span>
              <span class="auto-arch-badge" id="auto-arch-badge">${esc(archText)}</span>
              <span class="auto-conf-badge ${confLocked ? "is-locked" : ""}" id="auto-conf-badge"${showConf ? ` title="${esc(confTitle)}"` : " hidden"}>${esc(confText)}</span>
              <span class="auto-output-badge" id="auto-output-badge">${esc(resolveCurrentOutputLabel())}</span>
              <span class="auto-path-badge ${pathBadge ? pathBadge.cls : ""}" id="auto-path-badge"${pathBadge ? ` title="${esc(pathBadge.title)}"` : " hidden"}>${pathBadge ? esc(pathBadge.text) : ""}</span>
            </div>
            <div class="auto-hero-actions">
              <button type="button" class="dsp-bypass-btn ${cfg.bypassed ? "is-bypassed" : ""}" id="dsp-bypass-btn" aria-pressed="${cfg.bypassed ? "true" : "false"}">${cfg.bypassed ? "Original Audio" : "Sound Effects On"}</button>
              <button type="button" class="btn btn-secondary btn-sm" id="dsp-reset-btn">Reset</button>
            </div>
          </div>
          <div class="auto-device-meta">
            <span>Output: <strong id="auto-device-name">${esc(dsp.detectedDevice?.deviceName || "Default Audio Output")}</strong></span>
            <span>· Volume Match: <strong class="dsp-mono-val" id="auto-lufs-val">${esc(lufsText)}</strong></span>
            <span id="auto-track-lufs-wrap"${measuredLbl ? "" : " hidden"}>· Track: <strong class="dsp-mono-val" id="auto-track-lufs-val">${esc(measuredLbl)}</strong></span>
          </div>
          <p class="auto-driver-meta" id="auto-driver-meta">${esc(formatDriverSummary())}</p>

          <div class="auto-select-grid">
            <label class="auto-select-field">
              <span class="telemetry-label">Sound Style</span>
              <select class="settings-select" id="dsp-philosophy-select" aria-label="Sound Style">${styleOpts}</select>
            </label>
            <label class="auto-select-field">
              <span class="telemetry-label">Sound Mode</span>
              <select class="settings-select" id="dsp-mode-select" aria-label="Sound Mode">${modeOpts}</select>
            </label>
            <label class="auto-select-field">
              <span class="telemetry-label">Personal Taste</span>
              <select class="settings-select" id="dsp-taste-select" aria-label="Personal Taste Curve">${tasteOpts}</select>
            </label>
          </div>

          <div class="auto-live-signal" aria-label="Live signal and audio diagnostics">
            <div class="auto-sig-grid" id="auto-sig-grid">
              ${renderAutoSigBarsHtml(autoP?.signature || null)}
            </div>
            <div class="sound-diag-notes">
              <p class="sound-helper-note" id="auto-notes-line" style="margin:0">${esc(formatAutoNotesLine(autoP, isAuto))}</p>
              <span class="dsp-mono-val sound-diag-dyneq" id="dsp-dyneq-readout">${esc(formatDynEqReadout())}</span>
            </div>
            <div class="signal-telemetry-bar" aria-label="Live audio telemetry">
              <div class="signal-telemetry-cell">
                <div class="signal-telemetry-label">Stream Codec</div>
                <div class="signal-telemetry-val" id="sound-codec-val">${esc(codecStr)}</div>
              </div>
              <div class="signal-telemetry-cell">
                <div class="signal-telemetry-label">Bitrate</div>
                <div class="signal-telemetry-val" id="sound-bitrate-val">${esc(bitrateStr)}</div>
              </div>
              <div class="signal-telemetry-cell">
                <div class="signal-telemetry-label">Sample Rate</div>
                <div class="signal-telemetry-val" id="sound-rate-val">${esc(rateStr)}</div>
              </div>
              <div class="signal-telemetry-cell">
                <div class="signal-telemetry-label">Audio Path</div>
                <div class="signal-telemetry-val" id="sound-pipeline-val">${esc(sourceStr)}</div>
              </div>
              <div class="signal-telemetry-cell">
                <div class="signal-telemetry-label">Safety Margin</div>
                <div class="signal-telemetry-val" id="sound-auto-headroom-val">${esc(formatAutoHeadroomLabel())}</div>
              </div>
            </div>
          </div>

          <div class="auto-hero-foot">
            <span class="auto-hero-taste-summary" id="dsp-taste-summary">${esc(formatTasteSummary(cfg.taste))}</span>
            <button type="button" class="btn btn-primary btn-sm" id="dsp-ear-calibrate-btn">Calibrate to My Ears (30s)</button>
          </div>
        </section>

        <section class="sound-card sound-list-card" aria-label="Listening and Spatial">
          <h2 class="sound-card-title">Listening &amp; Spatial</h2>
          <div class="sound-setting-list">
            <div class="sound-setting-row">
              <div class="sound-setting-icon" aria-hidden="true">${ICONS.sparkles}</div>
              <div class="sound-setting-meta">
                <div class="sound-setting-title">Audio Enhancements <span class="studio-spatial-pill ${dsp.nativeTelemetry?.apoYieldActive && dsp.nativeTelemetry?.apoYieldEq ? "is-yield" : ""}" id="dsp-enh-yield-badge"${dsp.nativeTelemetry?.apoYieldActive && dsp.nativeTelemetry?.apoYieldEq ? "" : " hidden"}>${dsp.nativeTelemetry?.apoYieldActive && dsp.nativeTelemetry?.apoYieldEq ? esc(`YIELDED TO ${String(dsp.nativeTelemetry?.apoYieldVendor || "DRIVER").toUpperCase()}`) : ""}</span></div>
                <div class="sound-setting-desc">Virtual bass &amp; 3-band Dynamic EQ for speakers and earbuds.</div>
              </div>
              <div class="sound-setting-controls">
                <select class="settings-select" id="dsp-enhancement-select" aria-label="Audio Enhancements">${enhOpts}</select>
                <label class="sound-setting-inline-slider">
                  <span>Strength</span>
                  <input type="range" class="dsp-range" id="dsp-enhancement-strength" min="0" max="1" step="0.01" value="${cfg.enhancementStrength ?? 0.65}" ${(cfg.enhancementMode || "auto") === "off" ? "disabled" : ""} aria-label="Audio Enhancement Strength" />
                  <span class="dsp-mono-val" id="dsp-enhancement-strength-val">${enhStrengthPct}%</span>
                </label>
              </div>
            </div>

            <div class="sound-setting-row">
              <div class="sound-setting-icon" aria-hidden="true">${ICONS.spatial}</div>
              <div class="sound-setting-meta">
                <div class="sound-setting-title">Spatial Sound <span class="studio-spatial-pill ${dsp.nativeTelemetry?.apoYieldActive && dsp.nativeTelemetry?.apoYieldSpatial ? "is-yield" : spatialAct !== "off" ? "is-active" : ""}" id="dsp-spatial-active-badge">${esc(formatSpatialActiveLabel())}</span></div>
                <div class="sound-setting-desc">3D HRTF for headphones with automatic speaker-safe protection.</div>
              </div>
              <div class="sound-setting-controls">
                <select class="settings-select" id="dsp-spatial-engine-select" aria-label="Spatial Sound">${spatialEngOpts}</select>
                <label class="sound-setting-inline-slider">
                  <span>Depth</span>
                  <input type="range" class="dsp-range" id="dsp-spatial-depth" min="0" max="1" step="0.01" value="${cfg.spatialDepth ?? 0.6}" ${(cfg.spatialEngine || "auto") === "off" ? "disabled" : ""} aria-label="Spatial Sound Depth" />
                  <span class="dsp-mono-val" id="dsp-spatial-depth-val">${spatialDepthPct}%</span>
                </label>
              </div>
            </div>

            <div class="sound-setting-row">
              <div class="sound-setting-icon" aria-hidden="true">${ICONS.sliders}</div>
              <div class="sound-setting-meta">
                <div class="sound-setting-title">Headphone AutoEQ ${hasAutoEq ? `<span class="studio-spatial-pill ${cfg.autoeqEnabled ? "is-active" : ""}">${esc(cfg.autoeqName || "AutoEQ")} · ${cfg.autoeqBands.length} bands</span>` : ""}</div>
                <div class="sound-setting-desc">${hasAutoEq ? `Preamp ${Number(cfg.autoeqPreampDb || 0).toFixed(1)} dB · ${cfg.autoeqBands.length} peaking filters loaded locally.` : `Import a free Parametric EQ <code>.txt</code> profile from <strong>autoeq.app</strong>.`}</div>
              </div>
              <div class="sound-setting-controls sound-setting-actions">
                <input type="file" id="dsp-autoeq-file" accept=".txt,text/plain" hidden />
                <button type="button" class="btn btn-secondary btn-sm" id="dsp-autoeq-import-btn">Import AutoEQ .txt</button>
                ${hasAutoEq ? `<button type="button" class="btn btn-ghost btn-sm" id="dsp-autoeq-clear-btn">Remove</button>` : ""}
                ${hasAutoEq ? `
                  <label class="sound-inline-toggle">
                    <span>Active</span>
                    <input type="checkbox" id="dsp-autoeq-toggle" ${cfg.autoeqEnabled ? "checked" : ""} />
                  </label>` : ""}
              </div>
            </div>

            <div class="sound-setting-row">
              <div class="sound-setting-icon" aria-hidden="true">${ICONS.refresh}</div>
              <div class="sound-setting-meta">
                <div class="sound-setting-title">Track Transitions</div>
                <div class="sound-setting-desc">Gapless playback or smooth equal-power crossfade between tracks.</div>
              </div>
              <div class="sound-setting-controls">
                <select class="settings-select" id="dsp-crossfade-select" aria-label="Track Transitions">
                  ${CROSSFADE_OPTIONS.map(
                    (opt) =>
                      `<option value="${opt.value}" ${Number(cfg.crossfadeSec) === opt.value ? "selected" : ""}>${esc(opt.label)}</option>`
                  ).join("")}
                </select>
              </div>
            </div>
          </div>
        </section>

        <details class="advanced-dsp-box" id="hardware-dsp-box">
          <summary class="advanced-dsp-summary">
            <span>Hardware, Volume &amp; Protection</span>
            <span class="advanced-dsp-meta" id="sound-hw-summary">${esc(sourceStr)} · ${preampVal.toFixed(1)} dB</span>
          </summary>
          <div class="advanced-dsp-body">
            <div class="auto-select-grid">
              <label class="auto-select-field">
                <span class="telemetry-label">Audio Engine</span>
                <select class="settings-select" id="dsp-engine-select" aria-label="Audio Engine">${engineOpts}</select>
              </label>
              <label class="auto-select-field">
                <span class="telemetry-label">Listening Device</span>
                <select class="settings-select" id="dsp-output-select" aria-label="Listening Device">${outputOpts}</select>
              </label>
              <label class="auto-select-field">
                <span class="telemetry-label">Effect Strength</span>
                <select class="settings-select" id="dsp-intensity-select" aria-label="Effect Strength" ${isAuto ? "" : "disabled"}>${intensityOpts}</select>
              </label>
            </div>

            <div class="sound-protection-grid" style="margin-top:18px">
              <div class="dsp-slider-group">
                <div class="dsp-slider-row">
                  <div class="dsp-slider-head">
                    <span>Output Level Limit</span>
                    <span class="dsp-mono-val" id="dsp-preamp-val">${preampVal.toFixed(1)} dB</span>
                  </div>
                  <input type="range" class="dsp-range" id="dsp-preamp-slider" min="-12" max="0" step="0.5" value="${preampVal}" aria-label="Output Level Limit" />
                  <p class="sound-helper-note">Built-in limiter prevents harsh clipping and speaker distortion even at 100% volume.</p>
                </div>

                <div class="headroom-meter" aria-label="Live output peak and limiter meter">
                  <div class="headroom-meter-track">
                    <div class="headroom-meter-fill" id="sound-meter-fill"></div>
                    <span class="headroom-meter-mark" aria-hidden="true"></span>
                  </div>
                  <div class="headroom-meter-foot">
                    <span class="dsp-mono-val" id="sound-meter-peak">−∞ dBTP</span>
                    <span class="meter-status-pill" id="sound-meter-status">${dsp.workletReady ? "TRUE-PEAK SAFE" : "SAFE"}</span>
                  </div>
                </div>
              </div>

              <div class="dsp-slider-group">
                <label class="switch-row">
                  <span>Low-Volume Clarity Boost</span>
                  <input type="checkbox" id="dsp-iso-toggle" ${cfg.dynamicLoudness ? "checked" : ""} />
                </label>
                <label class="switch-row">
                  <span>Auto Volume Leveling</span>
                  <input type="checkbox" id="dsp-norm-toggle" ${cfg.normalizeLoudness ? "checked" : ""} />
                </label>
                <label class="switch-row" title="Requests WASAPI RAW stream to bypass Realtek/Nahimic/Windows enhancements and prevent double-processing.">
                  <span>Bypass Windows Audio Effects (Clean Path)</span>
                  <input type="checkbox" id="dsp-raw-stream-toggle" ${cfg.rawStream !== false ? "checked" : ""} />
                </label>
                <label class="switch-row" title="Automatically yields duplicate Spatial or EQ processing when DTS, Dolby, Harman, or other Windows APOs are active, keeping BS.1770-4 Loudness + True-Peak Limiter active.">
                  <span>Auto-Coexist with PC Audio Drivers (DTS / Dolby / OEM)</span>
                  <input type="checkbox" id="dsp-smart-yield-toggle" ${cfg.smartApoYield !== false ? "checked" : ""} />
                </label>
                <label class="switch-row">
                  <span>Sync plays to YouTube Music</span>
                  <input type="checkbox" id="yt-scrobble-toggle" ${state.library.scrobbleEnabled ? "checked" : ""} />
                </label>
              </div>
            </div>
          </div>
        </details>

        <details class="advanced-dsp-box" id="advanced-dsp-box" ${isAuto ? "" : "open"}>
          <summary class="advanced-dsp-summary">
            <span>Custom Equalizer &amp; Soundstage</span>
          </summary>
          <div class="sound-studio-grid advanced-dsp-grid">
            <section class="sound-card">
              <h2 class="sound-card-title">Soundstage &amp; Tone</h2>
              <div class="dsp-slider-group">
                <div class="dsp-slider-row">
                  <div class="dsp-slider-head">
                    <span>Stereo Width</span>
                    <span class="dsp-mono-val" id="dsp-width-val">${Math.round(activeWidth * 100)}%</span>
                  </div>
                  <input type="range" class="dsp-range" id="dsp-width-slider" min="0.8" max="2.0" step="0.02" value="${activeWidth}" aria-label="Stereo Width" />
                </div>
                <div class="dsp-slider-row">
                  <div class="dsp-slider-head">
                    <span>Bass Punch</span>
                    <span class="dsp-mono-val" id="dsp-sub-val">${Math.round(activeSub * 100)}%</span>
                  </div>
                  <input type="range" class="dsp-range" id="dsp-sub-slider" min="0" max="1" step="0.02" value="${activeSub}" aria-label="Bass Punch" />
                </div>
                <div class="dsp-slider-row">
                  <div class="dsp-slider-head">
                    <span>Room Depth</span>
                    <span class="dsp-mono-val" id="dsp-ambience-val">${Math.round(activeAmb * 100)}%</span>
                  </div>
                  <input type="range" class="dsp-range" id="dsp-ambience-slider" min="0" max="0.65" step="0.02" value="${activeAmb}" aria-label="Room Depth" />
                </div>
                <div class="dsp-slider-row">
                  <div class="dsp-slider-head">
                    <span>Headphone Crossfeed</span>
                    <span class="dsp-mono-val" id="dsp-crossfeed-val">${Math.round(activeCf * 100)}%</span>
                  </div>
                  <input type="range" class="dsp-range" id="dsp-crossfeed-slider" min="0" max="0.6" step="0.02" value="${activeCf}" aria-label="Headphone Crossfeed" />
                </div>
              </div>
            </section>

            <section class="sound-card">
              <div class="eq-header">
                <h2 class="sound-card-title" style="margin:0;white-space:nowrap">10-Band Equalizer</h2>
                <div style="display:flex;gap:6px;align-items:center">
                  <select class="eq-select" id="dsp-eq-preset" aria-label="EQ Preset">
                    ${eqOpts}
                    <option value="custom" ${cfg.eqPreset === "custom" ? "selected" : ""}>Custom</option>
                  </select>
                  <button type="button" class="btn btn-ghost btn-sm" id="dsp-eq-flat-btn">Flat</button>
                </div>
              </div>
              <div class="eq-bands">${eqRows}</div>
            </section>
          </div>
        </details>
      </div>
    </div>`;

  bindSettingsTabButtons();

  document.getElementById("dsp-engine-select")?.addEventListener("change", (e) => {
    const nextMode = e.target.value;
    const prevNative = isNativeEngine();
    const curTrack = getCurrentTrack();
    const wasPlaying = !isPlaybackPaused() && !state.restoredSession;
    const pos = state.restoredSession ? state.pendingResumeTime : getPlaybackTime();

    dsp.setEngineMode(nextMode);
    const nextNative = isNativeEngine();
    refreshDspPill();
    updateAutoSoundSlots(dsp.activeAutoProfile);

    if (prevNative !== nextNative) {
      if (prevNative) {
        enginePost("/api/engine/stop");
        stopNativeEnginePoller();
        nativeState.playing = false;
        nativeState.buffering = false;
      } else {
        els.audio.pause();
      }
      ensureAudioGraph();
      applyMasterVolume(Number(els.volumeSlider.value), nextNative ? nativeState.muted : els.audio.muted, true);
      if (curTrack && wasPlaying) {
        startQueueIndex(state.queueIndex, { resumeAt: pos });
      }
    } else if (nextNative) {
      scheduleNativeEnginePoll();
    }
    toast(
      nextMode === "rust_exclusive"
        ? "Switched to Studio Engine (Direct Exclusive)."
        : nextMode === "rust_shared"
          ? "Switched to Studio Engine (Standard)."
          : "Switched to Browser Audio (Compatibility)."
    );
  });

  document.getElementById("dsp-bypass-btn")?.addEventListener("click", () => {
    dsp.setBypassed(!dsp.config.bypassed);
    refreshDspPill();
    renderSoundView({ animate: false });
  });

  document.getElementById("dsp-mode-select")?.addEventListener("change", (e) => {
    dsp.setSpatialMode(e.target.value);
    refreshDspPill();
    renderSoundView({ animate: false });
  });

  document.getElementById("dsp-intensity-select")?.addEventListener("change", (e) => {
    dsp.setAutoIntensity(e.target.value);
  });

  document.getElementById("dsp-output-select")?.addEventListener("change", (e) => {
    dsp.setOutputMode(e.target.value);
    const outEl = document.getElementById("auto-output-badge");
    if (outEl) outEl.textContent = resolveCurrentOutputLabel();
  });

  document.getElementById("dsp-philosophy-select")?.addEventListener("change", (e) => {
    dsp.setDspEngineStyle(e.target.value);
    refreshDspPill();
    renderSoundView({ animate: false });
    toast(
      e.target.value === "reference"
        ? "Audiophile Reference Engine: minimal-coloration mastering active."
        : "Studio Adaptive Engine: expressive mastering active."
    );
  });

  document.getElementById("dsp-taste-select")?.addEventListener("change", (e) => {
    dsp.setTastePreset(e.target.value);
    const sumEl = document.getElementById("dsp-taste-summary");
    if (sumEl) sumEl.textContent = formatTasteSummary(dsp.config.taste);
    toast(`Taste curve: ${e.target.selectedOptions?.[0]?.textContent || e.target.value}`);
  });

  document.getElementById("dsp-ear-calibrate-btn")?.addEventListener("click", () => {
    openEarCalibrationModal();
  });

  document.getElementById("dsp-autoeq-import-btn")?.addEventListener("click", () => {
    document.getElementById("dsp-autoeq-file")?.click();
  });

  document.getElementById("dsp-autoeq-file")?.addEventListener("change", async (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      const parsed = parseAutoEqText(text, file.name);
      if (!parsed.bands.length) {
        toast("No Parametric EQ filters found in that .txt file.", true);
        return;
      }
      dsp.setAutoEq(parsed, true);
      toast(`Loaded AutoEQ "${parsed.name}" (${parsed.bands.length} bands).`);
      renderSoundView({ animate: false });
    } catch (err) {
      toast(err.message || "Failed to read AutoEQ file.", true);
    } finally {
      e.target.value = "";
    }
  });

  document.getElementById("dsp-autoeq-toggle")?.addEventListener("change", (e) => {
    dsp.toggleAutoEq(e.target.checked);
    renderSoundView({ animate: false });
  });

  document.getElementById("dsp-autoeq-clear-btn")?.addEventListener("click", () => {
    dsp.clearAutoEq();
    toast("Removed AutoEQ profile.");
    renderSoundView({ animate: false });
  });

  document.getElementById("dsp-enhancement-select")?.addEventListener("change", (e) => {
    dsp.setEnhancementMode(e.target.value);
    const sl = document.getElementById("dsp-enhancement-strength");
    if (sl) sl.disabled = e.target.value === "off";
    toast(`Audio Enhancements: ${e.target.selectedOptions?.[0]?.textContent || e.target.value}`);
  });

  document.getElementById("dsp-enhancement-strength")?.addEventListener("input", (e) => {
    const val = Number(e.target.value);
    dsp.setEnhancementStrength(val);
    const lbl = document.getElementById("dsp-enhancement-strength-val");
    if (lbl) lbl.textContent = `${Math.round(val * 100)}%`;
  });

  document.getElementById("dsp-spatial-engine-select")?.addEventListener("change", (e) => {
    dsp.setSpatialEngine(e.target.value);
    const sl = document.getElementById("dsp-spatial-depth");
    if (sl) sl.disabled = e.target.value === "off";
    toast(`Spatial Sound: ${e.target.selectedOptions?.[0]?.textContent || e.target.value}`);
  });

  document.getElementById("dsp-spatial-depth")?.addEventListener("input", (e) => {
    const val = Number(e.target.value);
    dsp.setSpatialDepth(val);
    const lbl = document.getElementById("dsp-spatial-depth-val");
    if (lbl) lbl.textContent = `${Math.round(val * 100)}%`;
  });

  document.getElementById("dsp-iso-toggle")?.addEventListener("change", (e) => {
    dsp.setDynamicLoudness(e.target.checked);
  });

  document.getElementById("dsp-crossfade-select")?.addEventListener("change", (e) => {
    const secs = Number(e.target.value);
    dsp.setCrossfadeSec(secs);
    syncNextTrackPreload();
    toast(secs === 0 ? "Gapless transition enabled (0s crossfade)." : `Crossfade set to ${secs}s equal-power blend.`);
  });

  document.getElementById("dsp-preamp-slider")?.addEventListener("input", (e) => {
    const val = Number(e.target.value);
    dsp.setPreampDb(val);
    const lbl = document.getElementById("dsp-preamp-val");
    if (lbl) lbl.textContent = `${val.toFixed(1)} dB`;
    const hwSum = document.getElementById("sound-hw-summary");
    if (hwSum) hwSum.textContent = `${formatPipelineLabel()} · ${val.toFixed(1)} dB`;
  });

  document.getElementById("dsp-width-slider")?.addEventListener("input", (e) => {
    dsp.setWidth(e.target.value);
    const lbl = document.getElementById("dsp-width-val");
    if (lbl) lbl.textContent = `${Math.round(Number(e.target.value) * 100)}%`;
    updateSoundHeadroomCell();
  });

  document.getElementById("dsp-sub-slider")?.addEventListener("input", (e) => {
    dsp.setSubPunch(e.target.value);
    const lbl = document.getElementById("dsp-sub-val");
    if (lbl) lbl.textContent = `${Math.round(Number(e.target.value) * 100)}%`;
    updateSoundHeadroomCell();
  });

  document.getElementById("dsp-ambience-slider")?.addEventListener("input", (e) => {
    dsp.setAmbience(e.target.value);
    const lbl = document.getElementById("dsp-ambience-val");
    if (lbl) lbl.textContent = `${Math.round(Number(e.target.value) * 100)}%`;
    updateSoundHeadroomCell();
  });

  document.getElementById("dsp-crossfeed-slider")?.addEventListener("input", (e) => {
    dsp.setCrossfeed(e.target.value);
    const lbl = document.getElementById("dsp-crossfeed-val");
    if (lbl) lbl.textContent = `${Math.round(Number(e.target.value) * 100)}%`;
    updateSoundHeadroomCell();
  });

  document.getElementById("dsp-norm-toggle")?.addEventListener("change", (e) => {
    dsp.setNormalizeLoudness(e.target.checked);
  });

  document.getElementById("dsp-raw-stream-toggle")?.addEventListener("change", (e) => {
    dsp.setRawStream(e.target.checked);
    toast(
      e.target.checked
        ? "Clean Path enabled (requests WASAPI RAW bypass)."
        : "Clean Path disabled (allows Windows Audio Enhancements)."
    );
  });

  document.getElementById("dsp-smart-yield-toggle")?.addEventListener("change", (e) => {
    dsp.setSmartApoYield(e.target.checked);
    updateAutoSoundSlots(dsp.activeAutoProfile);
    toast(
      e.target.checked
        ? "Auto-Coexist enabled (yields duplicate filters to active PC drivers)."
        : "Auto-Coexist disabled (TerminusM runs full DSP even when OS APOs are active)."
    );
  });

  document.getElementById("yt-scrobble-toggle")?.addEventListener("change", async (e) => {
    const enabled = e.target.checked;
    state.library.scrobbleEnabled = enabled;
    await apiFetch("/api/settings/scrobble", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ enabled }),
    }).catch(() => {});
  });

  document.getElementById("dsp-eq-preset")?.addEventListener("change", (e) => {
    if (e.target.value !== "custom") {
      dsp.setEqPreset(e.target.value);
      renderSoundView({ animate: false });
    }
  });

  document.getElementById("dsp-eq-flat-btn")?.addEventListener("click", () => {
    dsp.flattenEq();
    renderSoundView({ animate: false });
  });

  els.viewRoot.querySelectorAll("[data-eq-idx]").forEach((slider) => {
    slider.addEventListener("input", (e) => {
      const idx = Number(slider.dataset.eqIdx);
      const val = Number(e.target.value);
      dsp.setEqBand(idx, val);
      const ro = els.viewRoot.querySelector(`[data-eq-readout="${idx}"]`);
      if (ro) ro.textContent = `${val > 0 ? "+" : ""}${val.toFixed(1)}`;
      const sel = document.getElementById("dsp-eq-preset");
      if (sel) {
        sel.value = "custom";
        syncEnhancedSelect(sel);
      }
      updateSoundHeadroomCell();
    });
  });

  document.getElementById("dsp-reset-btn")?.addEventListener("click", () => {
    dsp.resetAll();
    refreshDspPill();
    renderSoundView({ animate: false });
  });

  els.viewRoot.querySelectorAll(".advanced-dsp-box").forEach((box) => {
    box.addEventListener("toggle", () => {
      if (box.open) {
        animateDetailsReveal(box.querySelector(".advanced-dsp-body, .advanced-dsp-grid"));
      } else {
        closeActiveSelectMenu(true);
      }
    });
  });

  enhanceAnimatedSelects(els.viewRoot);

  if (animate) animateSettingsEnter(isTabSwitch);
  wakeNativeEnginePoller(true);
  startSoundMeterLoop();
}

const THEME_COLOR_FIELDS = [
  ["bgGround", "Ground"],
  ["bgRail", "Side Rail"],
  ["bgSurface", "Surface"],
  ["bgSurfaceHover", "Hover Surface"],
  ["bgInset", "Inset"],
  ["inkPrimary", "Primary Text"],
  ["inkSecondary", "Secondary Text"],
  ["inkMuted", "Muted Text"],
  ["accent", "Accent"],
  ["accentHover", "Accent Hover"],
  ["accentContrast", "Accent Ink"],
  ["ok", "Synced / OK"],
  ["err", "Error"],
];

function downloadJsonFile(filename, content) {
  const blob = new Blob([content], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function renderThemeSwatchCard(t, isActive) {
  const tk = t.tokens;
  return `
    <article class="theme-card ${isActive ? "is-active" : ""}" data-theme-card="${esc(t.id)}">
      <div class="theme-swatch-canvas" style="background:${esc(tk.bgGround)}">
        <div class="theme-swatch-rail" style="background:${esc(tk.bgRail)}">
          <span class="theme-swatch-pill" style="background:${esc(tk.accent)};width:26px;opacity:1"></span>
          <span class="theme-swatch-pill" style="background:${esc(tk.inkMuted)};width:30px"></span>
          <span class="theme-swatch-pill" style="background:${esc(tk.inkMuted)};width:22px"></span>
          <span class="theme-swatch-pill" style="background:${esc(tk.inkMuted)};width:28px"></span>
        </div>
        <div class="theme-swatch-body">
          <div style="display:flex;align-items:center;justify-content:space-between">
            <span style="height:6px;width:62px;border-radius:99px;background:${esc(tk.inkPrimary)};opacity:0.9"></span>
            <span style="height:5px;width:24px;border-radius:99px;background:${esc(tk.ok)}"></span>
          </div>
          <div class="theme-swatch-surface" style="background:${esc(tk.bgSurface)}">
            <div class="theme-swatch-bars">
              <span class="theme-swatch-bar" style="height:6px;background:${esc(tk.inkMuted)}"></span>
              <span class="theme-swatch-bar" style="height:12px;background:${esc(tk.accent)}"></span>
              <span class="theme-swatch-bar" style="height:9px;background:${esc(tk.accent)}"></span>
              <span class="theme-swatch-bar" style="height:5px;background:${esc(tk.inkMuted)}"></span>
            </div>
            <span class="theme-swatch-dot" style="background:${esc(tk.accent)}"></span>
          </div>
        </div>
      </div>
      <div class="theme-card-head">
        <h3 class="theme-card-title">${esc(t.name)}</h3>
        <span class="theme-mode-tag">${esc(t.mode || "dark")}</span>
      </div>
      <p class="theme-card-desc">${esc(t.description || (t.builtin ? "Built-in studio palette." : `Custom theme by ${t.author || "You"}.`))}</p>
      <div class="theme-card-actions">
        <button type="button" class="btn ${isActive ? "btn-primary" : "btn-secondary"} btn-sm" data-theme-apply="${esc(t.id)}">${isActive ? "Active" : "Apply"}</button>
        <button type="button" class="btn btn-ghost btn-sm" data-theme-dup="${esc(t.id)}">Customize</button>
        <button type="button" class="btn btn-ghost btn-sm" data-theme-export="${esc(t.id)}">Export</button>
        ${!t.builtin ? `<button type="button" class="btn btn-danger btn-sm" data-theme-del="${esc(t.id)}">Delete</button>` : ""}
      </div>
    </article>`;
}

function renderThemeEditorHtml(draft) {
  const colorsHtml = THEME_COLOR_FIELDS.map(
    ([key, label]) => `
    <div class="color-field">
      <span class="color-field-label">${label}</span>
      <span class="color-field-controls">
        <input type="color" data-draft-color="${key}" value="${esc(/^#[0-9a-f]{6}$/i.test(draft.tokens[key]) ? draft.tokens[key] : "#090a0e")}" aria-label="${label} color picker" />
        <input type="text" class="color-hex-input" data-draft-hex="${key}" value="${esc(draft.tokens[key] || "")}" aria-label="${label} hex code" />
      </span>
    </div>`
  ).join("");

  const fontOptions = Object.entries(FONT_STACKS)
    .map(([k, v]) => `<option value="${k}" ${draft.style.fontSans === k ? "selected" : ""}>${esc(v.label)}</option>`)
    .join("");
  const radiusOptions = Object.entries(RADIUS_SCALES)
    .map(([k, v]) => `<option value="${k}" ${draft.style.radius === k ? "selected" : ""}>${esc(v.label)}</option>`)
    .join("");
  const densityOptions = Object.entries(DENSITY_SCALES)
    .map(([k, v]) => `<option value="${k}" ${draft.style.density === k ? "selected" : ""}>${esc(v.label)}</option>`)
    .join("");

  return `
    <section class="theme-editor" id="theme-editor-panel" aria-label="Custom Theme Studio">
      <div class="theme-editor-head">
        <h3>Theme Studio · Live Preview Active</h3>
        <button type="button" class="btn btn-ghost btn-sm" id="theme-draft-cancel">Close Editor</button>
      </div>
      <div class="theme-editor-grid">
        <div>
          <div class="theme-meta-row">
            <div class="settings-field">
              <label for="draft-name">Theme Name</label>
              <input id="draft-name" type="text" class="settings-input" value="${esc(draft.name)}" placeholder="e.g. Tokyo Dusk" />
            </div>
            <div class="settings-field">
              <label for="draft-id">Theme ID</label>
              <input id="draft-id" type="text" class="settings-input" value="${esc(draft.id)}" placeholder="tokyo-dusk" />
            </div>
            <div class="settings-field">
              <label for="draft-mode">Polarity</label>
              <select id="draft-mode" class="settings-select">
                <option value="dark" ${draft.mode !== "light" ? "selected" : ""}>Dark</option>
                <option value="light" ${draft.mode === "light" ? "selected" : ""}>Light</option>
              </select>
            </div>
          </div>

          <div class="theme-colors-grid">${colorsHtml}</div>

          <div class="theme-select-grid">
            <div class="settings-field">
              <label for="draft-radius">Corner Radius</label>
              <select id="draft-radius" class="settings-select">${radiusOptions}</select>
            </div>
            <div class="settings-field">
              <label for="draft-density">Spacing Density</label>
              <select id="draft-density" class="settings-select">${densityOptions}</select>
            </div>
            <div class="settings-field">
              <label for="draft-font">Typography</label>
              <select id="draft-font" class="settings-select">${fontOptions}</select>
            </div>
          </div>

          <div class="settings-field" style="margin-top:12px">
            <label for="draft-ambient">Cover Ambient Glow (<span id="draft-ambient-val">${Math.round((draft.style.ambientStrength ?? 1) * 100)}%</span>)</label>
            <input id="draft-ambient" type="range" class="dsp-range" min="0" max="2" step="0.05" value="${draft.style.ambientStrength ?? 1}" />
          </div>

          <div class="settings-field" style="margin-top:10px">
            <label for="draft-gradient">Backdrop CSS Gradient (optional)</label>
            <input id="draft-gradient" type="text" class="settings-input" value="${esc(draft.style.backdropGradient || "")}" placeholder="radial-gradient(circle at 80% 10%, rgba(240,164,62,0.14), transparent 50%)" />
          </div>
        </div>

        <div class="settings-field" style="display:flex;flex-direction:column">
          <label for="draft-css">Custom CSS Overrides (sandboxed · max 32 KB)</label>
          <textarea id="draft-css" class="settings-textarea" style="flex:1" placeholder="/* Example:\n.media-card { border-width: 1px; }\n.command-header { backdrop-filter: blur(18px); }\n*/">${esc(draft.customCss || "")}</textarea>
          <p class="sound-helper-note">Changes preview live without risking playback or layout. External <code>@import</code> and scripts are stripped automatically. Press <strong>Ctrl+Alt+0</strong> anytime to restore Obsidian Amber.</p>
        </div>
      </div>

      <div class="theme-editor-foot">
        <span style="font-size:0.78rem;color:var(--ink-muted)">Stored locally in <code>%LOCALAPPDATA%\\TerminusM\\themes</code></span>
        <div style="display:flex;gap:8px;flex-wrap:wrap">
          <button type="button" class="btn btn-secondary btn-sm" id="theme-draft-export">Export JSON</button>
          <button type="button" class="btn btn-ghost btn-sm" id="theme-draft-discard">Discard</button>
          <button type="button" class="btn btn-primary btn-sm" id="theme-draft-save">Save &amp; Apply Theme</button>
        </div>
      </div>
    </section>`;
}

function renderThemesTab({ isTabSwitch = false, animate = true } = {}) {
  closeActiveSelectMenu(true);
  const all = themeManager.getAllThemes();
  const activeId = themeManager.activeThemeId;
  const warningsHtml = themeManager.warnings.length
    ? `<div class="error-banner"><p>${esc(themeManager.warnings[0])}</p></div>`
    : "";

  els.viewRoot.innerHTML = `
    <div class="settings-shell">
      ${renderSettingsShellHeader()}
      <div class="theme-toolbar">
        <div style="font-size:0.86rem;color:var(--ink-secondary)">Switch built-in looks or design shareable JSON themes with live CSS customization.</div>
        <div class="theme-toolbar-actions">
          <input type="file" id="theme-import-input" accept=".json,application/json" hidden />
          <button type="button" class="btn btn-primary btn-sm" id="theme-new-btn">${ICONS.plus}<span>New Custom Theme</span></button>
          <button type="button" class="btn btn-secondary btn-sm" id="theme-import-btn">Import JSON</button>
          <button type="button" class="btn btn-ghost btn-sm desktop-only-inline" id="theme-open-dir-btn">Open Themes Folder</button>
          <button type="button" class="btn btn-ghost btn-sm" id="theme-reset-default-btn">Reset Default</button>
        </div>
      </div>
      ${warningsHtml}
      ${state.themeDraft ? renderThemeEditorHtml(state.themeDraft) : ""}
      <div class="theme-grid">
        ${all.map((t) => renderThemeSwatchCard(t, t.id === activeId)).join("")}
      </div>
    </div>`;

  bindSettingsTabButtons();

  const applyDraftPreview = () => {
    if (state.themeDraft) {
      themeManager.applyTheme(state.themeDraft, { persistCache: false, notify: true });
    }
  };

  document.getElementById("theme-new-btn")?.addEventListener("click", () => {
    const base = cloneTheme(themeManager.getActiveTheme());
    base.builtin = false;
    base.name = `${base.name} Custom`;
    base.id = slugifyThemeId(base.name);
    if (themeManager.getAllThemes().some((t) => t.id === base.id)) {
      base.id = `${base.id}-${Date.now().toString(36).slice(-4)}`;
    }
    state.themeDraft = base;
    renderThemesTab();
  });

  document.getElementById("theme-import-btn")?.addEventListener("click", () => {
    document.getElementById("theme-import-input")?.click();
  });

  document.getElementById("theme-import-input")?.addEventListener("change", async (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      const parsed = themeManager.parseImportedThemeJson(text);
      await themeManager.saveCustomTheme(parsed);
      state.themeDraft = null;
      toast(`Imported & applied theme "${parsed.name}".`);
      renderThemesTab();
    } catch (err) {
      toast(`Theme import failed: ${err.message}`, true);
    }
  });

  document.getElementById("theme-open-dir-btn")?.addEventListener("click", () => {
    window.ipc?.postMessage?.("system:open-themes-dir");
  });

  document.getElementById("theme-reset-default-btn")?.addEventListener("click", async () => {
    state.themeDraft = null;
    const promise = themeManager.resetToDefault();
    renderThemesTab();
    const activeCard = els.viewRoot.querySelector('[data-theme-card="obsidian-amber"]');
    if (activeCard) animateThemeCardPop(activeCard);
    const { persisted } = await promise;
    toast(persisted ? "Reset to Obsidian Amber default theme." : "Reset to Obsidian Amber (saved locally).");
  });

  els.viewRoot.querySelectorAll("[data-theme-apply]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      state.themeDraft = null;
      const id = btn.dataset.themeApply;
      const promise = themeManager.selectTheme(id);
      renderThemesTab();
      const activeCard = els.viewRoot.querySelector(`[data-theme-card="${CSS.escape(id)}"]`);
      if (activeCard) animateThemeCardPop(activeCard);
      const { theme, persisted } = await promise;
      toast(
        persisted
          ? `Applied theme "${theme.name}".`
          : `Applied "${theme.name}" (saved locally in browser).`
      );
    });
  });

  els.viewRoot.querySelectorAll("[data-theme-dup]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const src = themeManager.findTheme(btn.dataset.themeDup);
      const draft = cloneTheme(src);
      draft.builtin = false;
      if (src.builtin) {
        draft.name = `${src.name} Custom`;
        draft.id = slugifyThemeId(draft.name);
      }
      state.themeDraft = draft;
      renderThemesTab();
      document.getElementById("theme-editor-panel")?.scrollIntoView({ behavior: "smooth", block: "nearest" });
    });
  });

  els.viewRoot.querySelectorAll("[data-theme-export]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const src = themeManager.findTheme(btn.dataset.themeExport);
      downloadJsonFile(`${src.id}.terminusm-theme.json`, themeManager.exportThemeJson(src));
      toast(`Exported "${src.name}".`);
    });
  });

  els.viewRoot.querySelectorAll("[data-theme-del]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.dataset.themeDel;
      try {
        await themeManager.deleteCustomTheme(id);
        if (state.themeDraft?.id === id) state.themeDraft = null;
        toast("Deleted custom theme.");
        renderThemesTab();
      } catch (err) {
        toast(err.message, true);
      }
    });
  });

  if (state.themeDraft) {
    const closeDiscard = () => {
      state.themeDraft = null;
      themeManager.applyTheme(themeManager.getActiveTheme(), { persistCache: false, notify: true });
      renderThemesTab();
    };
    document.getElementById("theme-draft-cancel")?.addEventListener("click", closeDiscard);
    document.getElementById("theme-draft-discard")?.addEventListener("click", closeDiscard);

    document.getElementById("draft-name")?.addEventListener("input", (e) => {
      state.themeDraft.name = e.target.value;
    });
    document.getElementById("draft-id")?.addEventListener("input", (e) => {
      state.themeDraft.id = e.target.value;
    });
    document.getElementById("draft-mode")?.addEventListener("change", (e) => {
      state.themeDraft.mode = e.target.value;
      applyDraftPreview();
    });
    document.getElementById("draft-radius")?.addEventListener("change", (e) => {
      state.themeDraft.style.radius = e.target.value;
      applyDraftPreview();
    });
    document.getElementById("draft-density")?.addEventListener("change", (e) => {
      state.themeDraft.style.density = e.target.value;
      applyDraftPreview();
    });
    document.getElementById("draft-font")?.addEventListener("change", (e) => {
      state.themeDraft.style.fontSans = e.target.value;
      applyDraftPreview();
    });
    document.getElementById("draft-ambient")?.addEventListener("input", (e) => {
      const val = Number(e.target.value);
      state.themeDraft.style.ambientStrength = val;
      const ro = document.getElementById("draft-ambient-val");
      if (ro) ro.textContent = `${Math.round(val * 100)}%`;
      applyDraftPreview();
    });
    document.getElementById("draft-gradient")?.addEventListener("input", (e) => {
      state.themeDraft.style.backdropGradient = e.target.value;
      applyDraftPreview();
    });
    document.getElementById("draft-css")?.addEventListener("input", (e) => {
      state.themeDraft.customCss = e.target.value;
      applyDraftPreview();
    });

    els.viewRoot.querySelectorAll("[data-draft-color]").forEach((picker) => {
      picker.addEventListener("input", (e) => {
        const key = picker.dataset.draftColor;
        state.themeDraft.tokens[key] = e.target.value;
        const hexInput = els.viewRoot.querySelector(`[data-draft-hex="${key}"]`);
        if (hexInput) hexInput.value = e.target.value;
        applyDraftPreview();
      });
    });
    els.viewRoot.querySelectorAll("[data-draft-hex]").forEach((hexInput) => {
      hexInput.addEventListener("input", (e) => {
        const key = hexInput.dataset.draftHex;
        const v = e.target.value.trim();
        state.themeDraft.tokens[key] = v;
        if (/^#[0-9a-f]{6}$/i.test(v)) {
          const picker = els.viewRoot.querySelector(`[data-draft-color="${key}"]`);
          if (picker) picker.value = v;
          applyDraftPreview();
        }
      });
    });

    document.getElementById("theme-draft-export")?.addEventListener("click", () => {
      downloadJsonFile(
        `${slugifyThemeId(state.themeDraft.id || state.themeDraft.name)}.terminusm-theme.json`,
        themeManager.exportThemeJson(state.themeDraft)
      );
    });

    document.getElementById("theme-draft-save")?.addEventListener("click", async () => {
      try {
        const saved = await themeManager.saveCustomTheme(state.themeDraft);
        state.themeDraft = null;
        toast(`Saved & applied theme "${saved.name}".`);
        renderThemesTab();
      } catch (err) {
        toast(err.message, true);
      }
    });
  }

  enhanceAnimatedSelects(els.viewRoot);

  if (animate) animateSettingsEnter(isTabSwitch);
}

function formatBytesMb(bytes) {
  const n = Number(bytes) || 0;
  if (n <= 0) return "0 MB";
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

function formatInlineChangelogMarkdown(raw) {
  const safe = esc(raw);
  return safe.replace(/`([^`\n]+)`|\*\*([^*\n]+)\*\*/g, (_, code, bold) => {
    if (code !== undefined) return `<code>${code}</code>`;
    return `<strong>${bold}</strong>`;
  });
}

function renderChangelogSectionsHtml(sections, fallbackNotes) {
  const validSections = Array.isArray(sections)
    ? sections.filter((s) => Array.isArray(s?.items) && s.items.length > 0)
    : [];
  if (validSections.length) {
    const labelMap = {
      added: "NEW",
      improved: "IMPROVED",
      fixed: "FIXED",
      notes: "NOTES",
    };
    return `<div class="changelog-sections">
      ${validSections
        .map((sec) => {
          const kind = ["added", "improved", "fixed", "notes"].includes(sec.kind) ? sec.kind : "notes";
          const items = sec.items.map((item) => `<li>${formatInlineChangelogMarkdown(item)}</li>`).join("");
          return `<div class="changelog-group">
            <div class="changelog-group-head">
              <span class="changelog-badge is-${kind}">${labelMap[kind]}</span>
              <span class="changelog-group-title">${esc(sec.title || labelMap[kind])}</span>
            </div>
            <ul class="changelog-list">${items}</ul>
          </div>`;
        })
        .join("")}
    </div>`;
  }
  if (fallbackNotes) {
    return `<pre class="update-notes">${esc(fallbackNotes)}</pre>`;
  }
  return "";
}

function stopUpdateStatusPoller() {
  if (state.updatePollTimer !== null) {
    clearTimeout(state.updatePollTimer);
    state.updatePollTimer = null;
  }
}

function updateProgressInPlace(inst) {
  const wrap = document.getElementById("update-progress-wrap");
  if (!wrap || !inst) return false;
  const msgEl = document.getElementById("update-progress-msg");
  const pctEl = document.getElementById("update-progress-pct");
  const fillEl = document.getElementById("update-progress-fill");
  const bytesEl = document.getElementById("update-progress-bytes");
  const speedEl = document.getElementById("update-progress-speed");
  const pct = Math.max(0, Math.min(100, inst.progressPct || 0));
  if (msgEl) msgEl.textContent = inst.message || inst.stage || "";
  if (pctEl) pctEl.textContent = `${Math.round(pct)}%`;
  if (fillEl) fillEl.style.width = `${pct.toFixed(1)}%`;
  if (bytesEl) {
    bytesEl.textContent = `${formatBytesMb(inst.downloadedBytes)} / ${formatBytesMb(inst.totalBytes)}`;
  }
  if (speedEl) {
    speedEl.textContent =
      inst.stage === "ready"
        ? inst.verified
          ? "SHA-256 VERIFIED"
          : "NO CHECKSUM"
        : inst.speedBps > 0
          ? `${(inst.speedBps / (1024 * 1024)).toFixed(2)} MB/s`
          : "";
  }
  return true;
}

function pollUpdateInstallStatus() {
  stopUpdateStatusPoller();
  state.updatePollTimer = setTimeout(async () => {
    state.updatePollTimer = null;
    try {
      const prevStage = state.updateInstallState?.stage;
      const st = await apiFetch("/api/app/update-status");
      state.updateInstallState = st;
      if (state.view === "settings" && state.settingsTab === "updates") {
        const sameActiveStage =
          (st.stage === "downloading" || st.stage === "verifying") && prevStage === st.stage;
        if (!sameActiveStage || !updateProgressInPlace(st)) {
          renderUpdatesTab({ animate: false });
        }
      }
      if (st.stage === "downloading" || st.stage === "verifying") {
        pollUpdateInstallStatus();
      } else if (st.stage === "ready") {
        toast(`TerminusM v${st.targetVersion} verified and ready to install.`);
      } else if (st.stage === "error" && st.error) {
        toast(st.error, true);
      }
    } catch {
      // Ignore transient poll errors
    }
  }, 350);
}

function formatShortAppVersion() {
  const raw = String(state.appInfo?.version || APP_VERSION_LABEL || "1.1.0").replace(/^v/i, "");
  const parts = raw.split(".");
  return parts.length >= 2 ? `v${parts[0]}.${parts[1]}` : "v1.1";
}

function syncSettingsUpdateBadge(checkRes) {
  if (!els.navSettingsBadge) return;
  if (checkRes?.status === "update_available" && checkRes.latestVersion) {
    els.navSettingsBadge.textContent = `v${checkRes.latestVersion}`;
    els.navSettingsBadge.classList.add("is-update");
    els.navSettingsBadge.title = `Update available: v${checkRes.latestVersion}`;
  } else {
    els.navSettingsBadge.textContent = formatShortAppVersion();
    els.navSettingsBadge.classList.remove("is-update");
    els.navSettingsBadge.title = "";
  }
}

async function maybeAutoCheckUpdatesOnStartup() {
  try {
    if (!state.appInfo) {
      state.appInfo = await apiFetch("/api/app/info");
      syncSettingsUpdateBadge(state.updateCheckState?.result || null);
    }
    if (!state.appInfo?.autoCheckUpdates) return;
    const res = await apiFetch("/api/app/check-update", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ force: false }),
    });
    state.updateCheckState = { loading: false, result: res };
    syncSettingsUpdateBadge(res);
    if (res?.status === "update_available" && res.latestVersion) {
      toast(`Update available: TerminusM v${res.latestVersion} (check Settings → Updates).`);
    }
  } catch {
    // Non-blocking background check
  }
}

async function renderUpdatesTab({ isTabSwitch = false, animate = true } = {}) {
  closeActiveSelectMenu(true);
  if (!state.appInfo) {
    els.viewRoot.innerHTML = `
      <div class="settings-shell">
        ${renderSettingsShellHeader()}
        <div class="skeleton-row"></div>
        <div class="skeleton-row"></div>
      </div>`;
    bindSettingsTabButtons();
    try {
      state.appInfo = await apiFetch("/api/app/info");
    } catch (err) {
      els.viewRoot.innerHTML = `
        <div class="settings-shell">
          ${renderSettingsShellHeader()}
          <div class="error-banner"><h2>Could not load app info</h2><p>${esc(err.message)}</p></div>
        </div>`;
      bindSettingsTabButtons();
      return;
    }
  }

  if (!state.updateInstallState) {
    apiFetch("/api/app/update-status")
      .then((st) => {
        state.updateInstallState = st;
        if (st.stage === "downloading" || st.stage === "verifying") {
          pollUpdateInstallStatus();
        }
      })
      .catch(() => {});
  }

  const info = state.appInfo;
  const check = state.updateCheckState;
  const result = check?.result || null;
  const inst = state.updateInstallState;
  const defaultSrc = info.defaultUpdateSource || "DynamicHorizon/TerminusM";
  const effectiveSrc = info.updateSource || defaultSrc;
  const busy = inst?.stage === "downloading" || inst?.stage === "verifying" || inst?.stage === "applying";
  const readyToApply = inst?.stage === "ready";
  const hasDownloadAsset = Boolean(result?.assetUrl || result?.assetApiUrl);

  let bannerClass = "";
  let bannerTitle = "Ready to check for updates";
  let bannerMsg = `Update source: ${effectiveSrc} (${info.updateChannel === "beta" ? "Beta" : "Stable"} channel). Click Check for Updates to query the latest release.`;

  if (check?.loading) {
    bannerTitle = "Checking for updates…";
    bannerMsg = `Contacting ${effectiveSrc}…`;
  } else if (result) {
    if (result.status === "update_available") {
      bannerClass = "is-available";
      bannerTitle = `Update Available · v${result.latestVersion}`;
      bannerMsg = result.message;
    } else if (result.status === "up_to_date") {
      bannerClass = "is-ok";
      bannerTitle = "Up to Date";
      bannerMsg = result.message;
    } else if (result.status === "error") {
      bannerClass = "is-error";
      bannerTitle = "Update Check Failed";
      bannerMsg = result.message;
    } else {
      bannerTitle = "Update Feed Not Configured";
      bannerMsg = result.message;
    }
  }

  const metaPills = [];
  if (result?.prerelease) metaPills.push(`<span class="update-meta-pill is-beta">BETA</span>`);
  if (result?.publishedAt) {
    const dt = new Date(result.publishedAt);
    if (!Number.isNaN(dt.getTime())) {
      metaPills.push(`<span class="update-meta-pill">${esc(dt.toLocaleDateString())}</span>`);
    }
  }
  if (result?.status === "update_available" && result?.assetSize > 0) {
    metaPills.push(`<span class="update-meta-pill">${esc(formatBytesMb(result.assetSize))}</span>`);
  }
  if (result?.fromCache) {
    metaPills.push(`<span class="update-meta-pill">ETAG CACHE</span>`);
  }
  if (info.privateAuthActive || result?.privateAuthActive) {
    metaPills.push(`<span class="update-meta-pill is-ok">DEV TOKEN</span>`);
  }

  const whatsNewHtml = info.whatsNew
    ? `<section class="whats-new-card" id="whats-new-card">
         <div class="sound-card-head" style="margin-bottom:8px">
           <h2 class="sound-card-title" style="margin:0">What's New in v${esc(info.whatsNew.version)}</h2>
           <button type="button" class="btn btn-ghost btn-sm" id="dismiss-whats-new-btn">Dismiss</button>
         </div>
         ${renderChangelogSectionsHtml(info.whatsNew.sections, info.whatsNew.notes)}
       </section>`
    : "";

  const progressHtml =
    inst && (inst.stage === "downloading" || inst.stage === "verifying" || inst.stage === "ready" || inst.stage === "applying" || inst.stage === "error")
      ? `<div class="update-progress-wrap" id="update-progress-wrap">
           <div class="update-progress-head">
             <span id="update-progress-msg">${esc(inst.message || inst.stage)}</span>
             <span id="update-progress-pct">${Math.round(inst.progressPct || 0)}%</span>
           </div>
           <div class="update-progress-bar">
             <div class="update-progress-fill" id="update-progress-fill" style="width:${Math.max(0, Math.min(100, inst.progressPct || 0)).toFixed(1)}%"></div>
           </div>
           <div class="update-progress-meta">
             <span id="update-progress-bytes">${esc(formatBytesMb(inst.downloadedBytes))} / ${esc(formatBytesMb(inst.totalBytes))}</span>
             <span id="update-progress-speed">${inst.stage === "ready" ? (inst.verified ? "SHA-256 VERIFIED" : "NO CHECKSUM") : inst.speedBps > 0 ? `${(inst.speedBps / (1024 * 1024)).toFixed(2)} MB/s` : ""}</span>
           </div>
         </div>`
      : "";

  const downloadActionHtml =
    result?.status === "update_available" && result.canSelfReplace && hasDownloadAsset && !readyToApply
      ? `<button type="button" class="btn btn-primary btn-sm" id="download-update-btn" ${busy ? "disabled" : ""}>${ICONS.download}<span>${busy ? "Installing…" : `Download & Install v${esc(result.latestVersion)}`}</span></button>`
      : "";

  const applyActionHtml = readyToApply
    ? `<button type="button" class="btn btn-primary btn-sm" id="apply-update-btn">${ICONS.refresh}<span>Restart &amp; Apply v${esc(inst.targetVersion || result?.latestVersion || "")}</span></button>`
    : "";

  const releaseActionHtml = result?.releaseUrl
    ? `<button type="button" class="btn btn-secondary btn-sm" id="open-release-btn">${ICONS.externalLink}<span>Open Release Page</span></button>`
    : "";

  const changelogHtml = renderChangelogSectionsHtml(result?.sections, result?.releaseNotes);
  const bannerChangelogHtml =
    result?.status === "up_to_date" && changelogHtml
      ? `<details class="changelog-collapse">
           <summary>View v${esc(result.latestVersion || info.version)} release notes</summary>
           ${changelogHtml}
         </details>`
      : changelogHtml;

  els.viewRoot.innerHTML = `
    <div class="settings-shell">
      ${renderSettingsShellHeader()}
      ${whatsNewHtml}
      <div class="update-panel">
        <section class="sound-card">
          <div class="sound-card-head">
            <h2 class="sound-card-title">Updates</h2>
            <span class="version-pill">v${esc(info.version)}</span>
          </div>
          <div class="dsp-slider-group">
            <div class="update-status-banner ${bannerClass}">
              <div class="update-status-title">${esc(bannerTitle)}</div>
              <p class="update-status-msg">${esc(bannerMsg)}</p>
              ${metaPills.length ? `<div class="update-meta-pills">${metaPills.join("")}</div>` : ""}
              ${bannerChangelogHtml}
            </div>
            ${progressHtml}
            <div style="display:flex;gap:8px;flex-wrap:wrap;align-items:center">
              ${applyActionHtml}
              ${downloadActionHtml}
              <button type="button" class="btn ${downloadActionHtml || applyActionHtml ? "btn-secondary" : "btn-primary"} btn-sm" id="check-update-btn" ${check?.loading || busy ? "disabled" : ""}>${ICONS.refresh}<span>${check?.loading ? "Checking…" : "Check for Updates"}</span></button>
              ${releaseActionHtml}
            </div>
            <div class="settings-field" style="margin-top:4px">
              <label for="update-channel-select">Release Channel</label>
              <select id="update-channel-select" class="settings-select">
                <option value="stable" ${info.updateChannel !== "beta" ? "selected" : ""}>Stable (Recommended)</option>
                <option value="beta" ${info.updateChannel === "beta" ? "selected" : ""}>Beta (Pre-releases)</option>
              </select>
            </div>
            <label class="switch-row">
              <span>Auto-check on startup</span>
              <input type="checkbox" id="update-autocheck-toggle" ${info.autoCheckUpdates ? "checked" : ""} />
            </label>
            <details class="update-advanced-box">
              <summary>Advanced: Custom update source</summary>
              <div class="settings-field" style="margin-top:8px">
                <label for="update-source-input">GitHub <code>owner/repo</code> or HTTPS JSON URL</label>
                <div style="display:flex;gap:8px;align-items:center">
                  <input id="update-source-input" type="text" class="settings-input" style="flex:1" value="${esc(info.updateSource || "")}" placeholder="${esc(defaultSrc)}" />
                  <button type="button" class="btn btn-secondary btn-sm" id="save-update-cfg-btn">Save Source</button>
                </div>
              </div>
            </details>
          </div>
        </section>

        <section class="sound-card">
          <h2 class="sound-card-title">About TerminusM</h2>
          <div class="about-kv-list">
            <div class="about-kv-row">
              <span class="about-kv-key">Version</span>
              <span class="about-kv-val">v${esc(info.version)} (${info.version.includes("-") ? "Beta Pre-release" : "Official Release"})</span>
            </div>
            <div class="about-kv-row">
              <span class="about-kv-key">Runtime</span>
              <span class="about-kv-val">Rust Backend &amp; Audio · WebView2 UI</span>
            </div>
            <div class="about-kv-row">
              <span class="about-kv-key">Platform</span>
              <span class="about-kv-val">${esc(info.platform)}</span>
            </div>
            <div class="about-kv-row">
              <span class="about-kv-key">Default Feed</span>
              <span class="about-kv-val">${esc(defaultSrc)}</span>
            </div>
            <div class="about-kv-row">
              <span class="about-kv-key">Last Checked</span>
              <span class="about-kv-val">${esc(info.lastCheckedAt ? formatRelativeTime(info.lastCheckedAt).replace(/^Synced /, "") : "Never")}</span>
            </div>
            <div class="about-kv-row">
              <span class="about-kv-key">Local Data Folder</span>
              <span class="about-kv-val is-path">${esc(info.dataDir).replace(/([\\/])/g, "$1<wbr>")}</span>
            </div>
            <div class="about-kv-row">
              <span class="about-kv-key">Custom Themes Folder</span>
              <span class="about-kv-val is-path">${esc(info.themesDir).replace(/([\\/])/g, "$1<wbr>")}</span>
            </div>
          </div>
          <div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:14px">
            <button type="button" class="btn btn-secondary btn-sm desktop-only-inline" id="about-open-data-btn">Open Data Folder</button>
            <button type="button" class="btn btn-secondary btn-sm desktop-only-inline" id="about-open-themes-btn">Open Themes Folder</button>
          </div>
          <div class="update-advanced-box" style="margin-top:14px;padding-top:12px">
            <div style="font-size:0.78rem;font-weight:700;color:var(--ink-secondary);margin-bottom:8px">Local Data &amp; Privacy</div>
            <div style="display:flex;gap:8px;flex-wrap:wrap">
              <button type="button" class="btn btn-secondary btn-sm" id="clear-audio-cache-btn">Clear Audio Cache</button>
              <button type="button" class="btn btn-danger btn-sm" id="clear-all-data-btn">Reset All Local Data</button>
            </div>
          </div>
          <p class="sound-helper-note" style="margin-top:12px">100% local architecture — updates are verified via SHA-256 and applied atomically without touching your library, themes, or offline audio.</p>
        </section>
      </div>
    </div>`;

  bindSettingsTabButtons();

  document.getElementById("dismiss-whats-new-btn")?.addEventListener("click", async () => {
    await apiFetch("/api/app/dismiss-whats-new", { method: "POST" }).catch(() => {});
    if (state.appInfo) state.appInfo.whatsNew = null;
    renderUpdatesTab({ animate: false });
  });

  document.getElementById("check-update-btn")?.addEventListener("click", async () => {
    const srcVal = document.getElementById("update-source-input")?.value?.trim() || "";
    const chVal = document.getElementById("update-channel-select")?.value || "stable";
    state.updateCheckState = { loading: true, result: null };
    renderUpdatesTab({ animate: false });
    try {
      const res = await apiFetch("/api/app/check-update", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          sourceOverride: srcVal || null,
          channelOverride: chVal,
          force: true,
        }),
      });
      state.updateCheckState = { loading: false, result: res };
      syncSettingsUpdateBadge(res);
      if (res.status !== "not_configured" && res.status !== "error") {
        state.appInfo = await apiFetch("/api/app/info").catch(() => state.appInfo);
      }
    } catch (err) {
      state.updateCheckState = {
        loading: false,
        result: { status: "error", message: err.message },
      };
    }
    if (state.view === "settings" && state.settingsTab === "updates") {
      renderUpdatesTab({ animate: false });
    }
  });

  document.getElementById("download-update-btn")?.addEventListener("click", async () => {
    const r = state.updateCheckState?.result;
    if (!r || (!r.assetUrl && !r.assetApiUrl)) return;
    try {
      const started = await apiFetch("/api/app/download-update", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          version: r.latestVersion || "",
          assetUrl: r.assetUrl || null,
          assetApiUrl: r.assetApiUrl || null,
          assetName: r.assetName || null,
          assetSize: r.assetSize || null,
          checksumUrl: r.checksumUrl || null,
          checksumApiUrl: r.checksumApiUrl || null,
          releaseNotes: r.releaseNotes || null,
        }),
      });
      state.updateInstallState = started;
      renderUpdatesTab({ animate: false });
      pollUpdateInstallStatus();
    } catch (err) {
      toast(err.message, true);
    }
  });

  document.getElementById("apply-update-btn")?.addEventListener("click", async () => {
    try {
      const res = await apiFetch("/api/app/apply-update", { method: "POST" });
      if (res?.ok) {
        toast(`Restarting into TerminusM v${res.version}…`);
        if (typeof window.ipc?.postMessage === "function") {
          setTimeout(() => window.ipc.postMessage("app:quit-for-update"), 180);
        }
      }
    } catch (err) {
      toast(err.message, true);
    }
  });

  const persistUpdatePrefs = async ({ triggerCheck = false, note = "" } = {}) => {
    const updateSource = document.getElementById("update-source-input")?.value?.trim() || "";
    const updateChannel = document.getElementById("update-channel-select")?.value || "stable";
    const autoCheckUpdates = Boolean(document.getElementById("update-autocheck-toggle")?.checked);
    try {
      state.appInfo = await apiFetch("/api/app/update-config", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ updateSource, updateChannel, autoCheckUpdates }),
      });
      if (note) toast(note);
      if (triggerCheck) {
        state.updateCheckState = { loading: true, result: null };
        renderUpdatesTab({ animate: false });
        try {
          const res = await apiFetch("/api/app/check-update", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
              sourceOverride: updateSource || null,
              channelOverride: updateChannel,
              force: true,
            }),
          });
          state.updateCheckState = { loading: false, result: res };
          syncSettingsUpdateBadge(res);
          if (res.status !== "not_configured" && res.status !== "error") {
            state.appInfo = await apiFetch("/api/app/info").catch(() => state.appInfo);
          }
        } catch (err) {
          state.updateCheckState = {
            loading: false,
            result: { status: "error", message: err.message },
          };
        }
        if (state.view === "settings" && state.settingsTab === "updates") {
          renderUpdatesTab({ animate: false });
        }
      }
    } catch (err) {
      toast(err.message, true);
    }
  };

  document.getElementById("update-channel-select")?.addEventListener("change", (e) => {
    const label = e.target.value === "beta" ? "Beta (Pre-releases)" : "Stable (Recommended)";
    persistUpdatePrefs({ triggerCheck: true, note: `Switched to ${label} channel — checking…` });
  });

  document.getElementById("update-autocheck-toggle")?.addEventListener("change", (e) => {
    persistUpdatePrefs({
      triggerCheck: false,
      note: e.target.checked ? "Auto-check on startup enabled." : "Auto-check on startup disabled.",
    });
  });

  document.getElementById("save-update-cfg-btn")?.addEventListener("click", () => {
    persistUpdatePrefs({ triggerCheck: false, note: "Custom update source saved." });
  });

  document.getElementById("open-release-btn")?.addEventListener("click", () => {
    const url = state.updateCheckState?.result?.releaseUrl;
    if (!url) return;
    if (typeof window.ipc?.postMessage === "function") {
      window.ipc.postMessage(`system:open-url:${url}`);
    } else {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  });

  document.getElementById("about-open-data-btn")?.addEventListener("click", () => {
    window.ipc?.postMessage?.("system:open-data-dir");
  });
  document.getElementById("about-open-themes-btn")?.addEventListener("click", () => {
    window.ipc?.postMessage?.("system:open-themes-dir");
  });

  document.getElementById("clear-audio-cache-btn")?.addEventListener("click", async () => {
    try {
      const res = await apiFetch("/api/data/clear-cache", { method: "POST" });
      state.prefetchedIds.clear();
      toast(`Cleared audio cache (${res.filesRemoved || 0} files, ${formatBytesMb(res.bytesFreed || 0)} freed).`);
    } catch (err) {
      toast(err.message, true);
    }
  });

  const resetAllBtn = document.getElementById("clear-all-data-btn");
  if (resetAllBtn) {
    let confirmResetTimer = null;
    resetAllBtn.addEventListener("click", async () => {
      if (resetAllBtn.dataset.armed !== "1") {
        resetAllBtn.dataset.armed = "1";
        resetAllBtn.textContent = "Click Again to Confirm Reset";
        clearTimeout(confirmResetTimer);
        confirmResetTimer = setTimeout(() => {
          resetAllBtn.dataset.armed = "0";
          resetAllBtn.textContent = "Reset All Local Data";
        }, 5000);
        return;
      }
      clearTimeout(confirmResetTimer);
      resetAllBtn.disabled = true;
      try {
        await apiFetch("/api/data/clear-all", { method: "POST" });
        Object.keys(localStorage)
          .filter((k) => k.startsWith("terminusm_"))
          .forEach((k) => localStorage.removeItem(k));
        state.queue = [];
        state.queueIndex = -1;
        state.homeShelves = null;
        state.appInfo = null;
        state.updateCheckState = null;
        state.updateInstallState = null;
        updateNowPlayingUI(null);
        updateQueueBadge();
        await themeManager.resetToDefault();
        await refreshLibrary();
        toast("All local data, cache, and offline files have been cleared.");
        renderUpdatesTab({ animate: false });
      } catch (err) {
        resetAllBtn.disabled = false;
        resetAllBtn.dataset.armed = "0";
        resetAllBtn.textContent = "Reset All Local Data";
        toast(err.message, true);
      }
    });
  }

  enhanceAnimatedSelects(els.viewRoot);

  if (animate) animateSettingsEnter(isTabSwitch);
}

// ---------- Immersive Now Playing Stage ----------

function renderStageDspPills() {
  if (!els.stageDspPills) return;
  const activeId = dsp.config.spatialMode;
  els.stageDspPills.innerHTML = Object.values(SPATIAL_PRESETS)
    .map(
      (p) => `
      <button type="button" class="stage-dsp-pill ${activeId === p.id ? "is-active" : ""}" data-stage-dsp="${p.id}">
        ${esc(p.shortLabel)}
      </button>`
    )
    .join("");
  els.stageDspPills.querySelectorAll("[data-stage-dsp]").forEach((btn) => {
    btn.addEventListener("click", () => {
      dsp.setSpatialMode(btn.dataset.stageDsp);
      refreshDspPill();
      if (state.view === "settings" && state.settingsTab === "audio") {
        renderSoundView({ animate: false });
      }
    });
  });
}

function updateStageUI() {
  if (!els.stageTitle || !els.stageArtFrame) return;
  const track = getCurrentTrack();
  els.stageArtFrame.querySelector("img.stage-cover")?.remove();

  if (!track) {
    els.stageTitle.textContent = "No track selected";
    els.stageArtist.textContent = "Pick any song from Explore or Search";
    if (els.stagePlaysPill) {
      els.stagePlaysPill.hidden = true;
      els.stagePlaysPill.textContent = "";
    }
    if (els.stageArtPlaceholder) els.stageArtPlaceholder.hidden = false;
    if (els.stageLikeBtn) els.stageLikeBtn.disabled = true;
    if (els.stageDownloadBtn) els.stageDownloadBtn.disabled = true;
    return;
  }

  els.stageTitle.textContent = track.title;
  els.stageArtist.innerHTML = `${renderArtistLinks(track.artists)}${
    track.album?.title ? ` · <span>${esc(track.album.title)}</span>` : ""
  }`;
  bindDynamicLinks(els.stageArtist, []);
  if (els.stagePlaysPill) {
    const gp = track.globalPlays || state.currentAudioMeta?.globalPlays || "";
    els.stagePlaysPill.textContent = gp;
    els.stagePlaysPill.hidden = !gp;
  }

  if (track.thumbnail) {
    const img = document.createElement("img");
    img.className = "stage-cover";
    img.src = imgProxyHd(track.thumbnail, 600);
    img.alt = track.title;
    bindHdImageFallback(img, imgProxy(track.thumbnail));
    els.stageArtFrame.prepend(img);
    if (els.stageArtPlaceholder) els.stageArtPlaceholder.hidden = true;
  } else if (els.stageArtPlaceholder) {
    els.stageArtPlaceholder.hidden = false;
  }

  if (els.stageLikeBtn) {
    const liked = isTrackLiked(track);
    els.stageLikeBtn.disabled = false;
    els.stageLikeBtn.classList.toggle("is-liked", liked);
    const lbl = els.stageLikeBtn.querySelector("span");
    if (lbl) lbl.textContent = liked ? "Liked" : "Like";
  }

  if (els.stageDownloadBtn) {
    const off = isTrackOffline(track);
    els.stageDownloadBtn.disabled = false;
    els.stageDownloadBtn.classList.toggle("is-offline", off);
    const lbl = els.stageDownloadBtn.querySelector("span");
    if (lbl) lbl.textContent = off ? "Saved Offline" : "Save Offline";
  }
}

async function renderStageNotes() {
  if (!els.stageNotesBody) return;
  if (state.stageTab === "queue") {
    if (!state.queue.length) {
      els.stageNotesBody.innerHTML = `<div class="empty-state"><h2>Queue is empty</h2><p>Play any song to populate Up Next.</p></div>`;
      return;
    }
    els.stageNotesBody.innerHTML = renderQueueItemsHtml(state.queue, {
      draggable: true,
      currentIdx: state.queueIndex,
      attrName: "data-stage-q",
    });
    bindQueueInteractions(els.stageNotesBody, (idx) => startQueueIndex(idx), {
      draggable: true,
      attrName: "data-stage-q",
    });
    return;
  }

  const track = getCurrentTrack();
  if (!track) {
    els.stageNotesBody.innerHTML = `<div class="empty-state"><h2>No active track</h2><p>Start playing any track to view synced lyrics.</p></div>`;
    return;
  }
  if (state.lyricsCache.has(track.videoId)) {
    const cached = state.lyricsCache.get(track.videoId);
    els.stageNotesBody.innerHTML = cached?.lyrics
      ? `<pre class="lyrics-text">${esc(cached.lyrics)}</pre>${
          cached.source ? `<div class="lyrics-source">${esc(cached.source)}</div>` : ""
        }`
      : `<div class="empty-state"><h2>Lyrics unavailable</h2><p>YouTube Music did not return lyrics for this recording.</p></div>`;
    return;
  }

  els.stageNotesBody.innerHTML = `<div class="skeleton-row"></div><div class="skeleton-row"></div>`;
  try {
    let browseId = state.currentLyricsId;
    if (!browseId) {
      const watch = await apiFetch(`/api/watch/${encodeURIComponent(track.videoId)}`);
      browseId = watch.lyricsBrowseId;
      state.currentLyricsId = browseId;
    }
    const res = browseId
      ? await apiFetch(`/api/lyrics/${encodeURIComponent(browseId)}`)
      : { lyrics: null, source: null };
    state.lyricsCache.set(track.videoId, res);
    if (state.stageOpen && state.stageTab === "lyrics") {
      renderStageNotes();
    }
  } catch {
    els.stageNotesBody.innerHTML = `<div class="empty-state"><h2>Lyrics unavailable</h2><p>YouTube Music did not return lyrics for this recording.</p></div>`;
  }
}

function toggleStage(forceState = null) {
  const next = forceState !== null ? forceState : !state.stageOpen;
  if (next === state.stageOpen) {
    syncStudioDockButtons();
    return;
  }
  state.stageOpen = next;
  stageSpectrum.setActive(next);
  if (next) {
    state.drawerBeforeStage = state.drawerOpen;
    if (state.drawerOpen) toggleDrawer(false, null, { persist: false });
    syncStudioDockButtons();
    updateStageUI();
    renderStageDspPills();
    renderStageNotes();
    openStageAnimated(els.stageOverlay);
    stageSpectrum.resize();
  } else {
    closeStageAnimated(els.stageOverlay);
    const restoreDrawer = state.drawerBeforeStage;
    state.drawerBeforeStage = false;
    if (restoreDrawer && !state.drawerOpen && window.innerWidth >= 1080) {
      toggleDrawer(true, null, { persist: false });
    }
    syncStudioDockButtons();
  }
}

// ---------- Navigation & Views ----------

function updateHistoryButtons() {
  if (els.navBackBtn) els.navBackBtn.disabled = state.historyIndex <= 0;
  if (els.navForwardBtn) els.navForwardBtn.disabled = state.historyIndex >= state.viewHistory.length - 1;
}

function navigate(view, arg = null, { recordHistory = true } = {}) {
  closeActiveSelectMenu(true);
  if (view === "sound") {
    view = "settings";
    arg = "audio";
  }
  if (state.stageOpen) toggleStage(false);
  if (state.view === "settings" && (view !== "settings" || (arg && arg !== "audio"))) {
    stopSoundMeterLoop();
  }
  if (view === "settings" && arg && ["audio", "themes", "updates"].includes(arg)) {
    state.settingsTab = arg;
  }
  if (state.view === "settings" && view !== "settings" && state.themeDraft) {
    state.themeDraft = null;
    themeManager.applyTheme(themeManager.getActiveTheme(), { persistCache: false, notify: true });
  }
  if (recordHistory) {
    const cur = state.viewHistory[state.historyIndex];
    if (!cur || cur.view !== view || cur.arg !== arg) {
      state.viewHistory = state.viewHistory.slice(0, state.historyIndex + 1);
      state.viewHistory.push({ view, arg, query: view === "search" ? state.searchQuery : "" });
      state.historyIndex = state.viewHistory.length - 1;
    }
  }
  state.view = view;
  state.viewArg = arg;
  els.navItems.forEach((btn) => {
    btn.classList.toggle("is-active", btn.dataset.nav === view);
  });
  els.audioDspPill?.classList.toggle("is-active", view === "settings" && state.settingsTab === "audio");
  updateHistoryButtons();
  closeMobileNav();
  els.workspace.scrollTop = 0;
  renderCurrentView();
}

function goHistory(delta) {
  const nextIdx = state.historyIndex + delta;
  if (nextIdx < 0 || nextIdx >= state.viewHistory.length) return;
  state.historyIndex = nextIdx;
  const entry = state.viewHistory[nextIdx];
  if (entry.view === "search" && entry.query) {
    state.searchQuery = entry.query;
    els.searchInput.value = entry.query;
  }
  navigate(entry.view, entry.arg, { recordHistory: false });
}

function renderArtistLinks(artists) {
  if (!artists || !artists.length) return "<span>Unknown Artist</span>";
  return artists
    .map((a) =>
      a.browseId
        ? `<button type="button" class="inline-link" data-artist="${esc(a.browseId)}">${esc(a.name)}</button>`
        : `<span>${esc(a.name)}</span>`
    )
    .join(", ");
}

function bindDynamicLinks(root, tracksContext = []) {
  root.querySelectorAll("[data-artist]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      navigate("artist", btn.dataset.artist);
    });
  });
  root.querySelectorAll("[data-album]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      navigate("album", btn.dataset.album);
    });
  });
  root.querySelectorAll("[data-playlist]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      navigate("playlist", btn.dataset.playlist);
    });
  });
  root.querySelectorAll("[data-play-idx]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const row = btn.closest(".track-row, .quick-pick-item");
      if (row) animateTrackRowPress(row);
      const idx = Number(btn.dataset.playIdx);
      playTrackList(tracksContext, idx);
    });
  });
  const isRowActionTarget = (target) =>
    Boolean(
      target?.closest(
        "button:not([data-play-idx]), a, input, [data-artist], [data-album], [data-playlist], [data-queue-idx], [data-like-idx], [data-dl-idx], [data-offline-del]"
      )
    );
  root.querySelectorAll(".track-row[data-row-idx], .quick-pick-item[data-row-idx]").forEach((row) => {
    row.addEventListener("pointerdown", (e) => {
      if (e.button === 0 && !isRowActionTarget(e.target)) {
        row.classList.add("is-pressing");
      }
    });
    const clearPress = () => row.classList.remove("is-pressing");
    row.addEventListener("pointerup", clearPress);
    row.addEventListener("pointerleave", clearPress);
    row.addEventListener("pointercancel", clearPress);
    row.addEventListener("click", (e) => {
      clearPress();
      if (isRowActionTarget(e.target) || e.target.closest("[data-play-idx]")) return;
      if (window.getSelection?.()?.toString()) return;
      const idx = Number(row.dataset.rowIdx);
      if (!Number.isInteger(idx) || idx < 0) return;
      animateTrackRowPress(row);
      playTrackList(tracksContext, idx);
    });
  });
  root.querySelectorAll("[data-queue-idx]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const idx = Number(btn.dataset.queueIdx);
      if (tracksContext[idx]) enqueueTrack(tracksContext[idx]);
    });
  });
  root.querySelectorAll("[data-like-idx]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const idx = Number(btn.dataset.likeIdx);
      if (tracksContext[idx]) toggleLikeTrack(tracksContext[idx], btn);
    });
  });
  root.querySelectorAll("[data-dl-idx]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const idx = Number(btn.dataset.dlIdx);
      if (tracksContext[idx]) downloadTrackOffline(tracksContext[idx], btn);
    });
  });

  // Warm cache quietly when hovering a track row so click-to-play feels instant
  root.querySelectorAll(".track-row[data-vid]").forEach((row) => {
    let timer = null;
    row.addEventListener("pointerenter", () => {
      const vid = row.dataset.vid;
      if (!vid || state.prefetchedIds.has(vid)) return;
      timer = setTimeout(() => prefetchTrack({ videoId: vid }), 300);
    });
    row.addEventListener("pointerleave", () => {
      if (timer) {
        clearTimeout(timer);
        timer = null;
      }
    });
  });
}

function renderTrackTable(tracks, showAlbumCol = true) {
  if (!tracks || !tracks.length) return "";
  const currentVid = getCurrentTrack()?.videoId;
  const hasAlbumData = showAlbumCol && tracks.some((t) => Boolean(t.album?.title));
  const hasDurations = tracks.some((t) => Boolean(t.duration));
  const hasPlays = tracks.some((t) => Boolean(t.globalPlays));
  const rowClasses = [
    hasAlbumData ? "" : "no-album",
    hasDurations ? "" : "no-duration",
    hasPlays ? "" : "no-plays",
  ]
    .filter(Boolean)
    .join(" ");

  const rows = tracks
    .map((t, idx) => {
      const liked = isTrackLiked(t);
      const offline = isTrackOffline(t);
      const downloading = state.downloadingIds.has(t.videoId);
      const isPlaying = currentVid && currentVid === t.videoId;
      const lazyAttr = idx >= 10 ? `loading="lazy"` : "";
      const albumCell = hasAlbumData
        ? `<div class="track-album track-col-album">${
            t.album?.browseId
              ? `<button type="button" class="inline-link" data-album="${esc(t.album.browseId)}">${esc(t.album.title)}</button>`
              : esc(t.album?.title || "—")
          }</div>`
        : "";
      const playsCell = hasPlays
        ? `<div class="track-plays track-col-plays">${esc(t.globalPlays || "—")}</div>`
        : "";
      const durCell = hasDurations
        ? `<div class="track-duration">${esc(t.duration || "—")}</div>`
        : "";
      const badgesHtml = [
        t.isExplicit ? `<span class="explicit-tag" title="Explicit">E</span>` : "",
        offline ? `<span class="offline-badge" title="Saved locally for offline playback">OFFLINE</span>` : "",
        t.playCount > 0 ? `<span class="play-count-tag" title="Local play count">${t.playCount}×</span>` : "",
      ].join("");

      return `
      <div class="track-row ${rowClasses} ${isPlaying ? "is-playing" : ""}" data-vid="${esc(t.videoId)}" data-row-idx="${idx}">
        <div class="track-idx">${idx + 1}</div>
        <button type="button" class="track-thumb-btn" data-play-idx="${idx}" aria-label="Play ${esc(t.title)}">
          ${t.thumbnail ? `<img src="${imgProxy(t.thumbnail)}" alt="" ${lazyAttr} />` : ""}
          <span class="track-thumb-play">${ICONS.play}</span>
        </button>
        <div class="track-primary">
          <button type="button" class="track-title-btn" data-play-idx="${idx}">
            ${esc(t.title)}${badgesHtml}
          </button>
          <div class="track-artists">${renderArtistLinks(t.artists)}</div>
        </div>
        ${albumCell}
        ${playsCell}
        ${durCell}
        <div class="track-actions">
          <button type="button" class="icon-btn download-btn ${offline ? "is-offline" : ""} ${downloading ? "is-downloading" : ""}" data-vid="${esc(t.videoId)}" data-dl-idx="${idx}" aria-label="${offline ? "Remove offline copy of" : "Download"} ${esc(t.title)}" title="${offline ? "Saved Offline (click to remove)" : "Download for Offline"}">
            ${offline ? ICONS.check : ICONS.download}
          </button>
          <button type="button" class="icon-btn like-btn ${liked ? "is-liked" : ""}" data-vid="${esc(t.videoId)}" data-like-idx="${idx}" aria-label="Like ${esc(t.title)}" aria-pressed="${liked}">
            ${ICONS.heart}
          </button>
          <button type="button" class="icon-btn" data-queue-idx="${idx}" aria-label="Add ${esc(t.title)} to queue" title="Add to Up Next">
            ${ICONS.queueAdd}
          </button>
        </div>
      </div>`;
    })
    .join("");

  return `
    <div class="track-table-wrap">
      <div class="track-list">
        <div class="track-row track-row-head ${rowClasses}">
          <div class="track-idx">#</div>
          <div></div>
          <div>Title</div>
          ${hasAlbumData ? `<div class="track-col-album">Album</div>` : ""}
          ${hasPlays ? `<div class="track-col-plays" style="text-align:right">Plays</div>` : ""}
          ${hasDurations ? `<div style="text-align:right">Time</div>` : ""}
          <div></div>
        </div>
        ${rows}
      </div>
    </div>`;
}

function renderCardGrid(items) {
  return `<div class="card-grid">${items.map((item, idx) => renderShelfCard(item, idx)).join("")}</div>`;
}

function renderShelfCard(item, idx = 99) {
  const lazyAttr = idx >= 8 ? `loading="lazy"` : "";
  if (item.kind === "album") {
    const a = item.album;
    return `
      <article class="media-card">
        <div class="card-art-wrap">
          <button type="button" class="card-link-btn" data-album="${esc(a.browseId)}" aria-label="Open album ${esc(a.title)}">
            ${a.thumbnail ? `<img class="card-art" src="${imgProxy(a.thumbnail)}" alt="${esc(a.title)}" ${lazyAttr} />` : ""}
          </button>
          <button type="button" class="card-play-fab" data-album-play="${esc(a.browseId)}" aria-label="Play ${esc(a.title)}">${ICONS.play}</button>
        </div>
        <button type="button" class="card-link-btn" data-album="${esc(a.browseId)}">
          <h3 class="card-title">${esc(a.title)}</h3>
          <p class="card-sub">${esc((a.artists || []).map((x) => x.name).join(", ") || a.albumType || "Album")}${a.year ? ` · ${esc(a.year)}` : ""}</p>
        </button>
      </article>`;
  }
  if (item.kind === "playlist") {
    const p = item.playlist;
    return `
      <article class="media-card">
        <div class="card-art-wrap">
          <button type="button" class="card-link-btn" data-playlist="${esc(p.browseId)}" aria-label="Open playlist ${esc(p.title)}">
            ${p.thumbnail ? `<img class="card-art" src="${imgProxy(p.thumbnail)}" alt="${esc(p.title)}" ${lazyAttr} />` : ""}
          </button>
          <button type="button" class="card-play-fab" data-playlist-play="${esc(p.browseId)}" aria-label="Play ${esc(p.title)}">${ICONS.play}</button>
        </div>
        <button type="button" class="card-link-btn" data-playlist="${esc(p.browseId)}">
          <h3 class="card-title">${esc(p.title)}</h3>
          <p class="card-sub">${esc([p.author, p.trackCount].filter(Boolean).join(" · ") || "Playlist")}</p>
        </button>
      </article>`;
  }
  if (item.kind === "artist") {
    const ar = item.artist;
    return `
      <article class="media-card">
        <div class="card-art-wrap is-artist">
          <button type="button" class="card-link-btn" data-artist="${esc(ar.browseId)}" aria-label="Open artist ${esc(ar.name)}">
            ${ar.thumbnail ? `<img class="card-art" src="${imgProxy(ar.thumbnail)}" alt="${esc(ar.name)}" ${lazyAttr} />` : ""}
          </button>
        </div>
        <button type="button" class="card-link-btn" data-artist="${esc(ar.browseId)}">
          <h3 class="card-title">${esc(ar.name)}</h3>
          <p class="card-sub">${esc(ar.subscribers || "Artist")}</p>
        </button>
      </article>`;
  }
  // Track card
  const t = item.track;
  return `
    <article class="media-card">
      <div class="card-art-wrap">
        <button type="button" class="card-link-btn" data-single-play="${esc(t.videoId)}" aria-label="Play ${esc(t.title)}">
          ${t.thumbnail ? `<img class="card-art" src="${imgProxy(t.thumbnail)}" alt="${esc(t.title)}" ${lazyAttr} />` : ""}
        </button>
        <button type="button" class="card-play-fab" data-single-play="${esc(t.videoId)}" aria-label="Play ${esc(t.title)}">${ICONS.play}</button>
      </div>
      <button type="button" class="card-link-btn" data-single-play="${esc(t.videoId)}">
        <h3 class="card-title">${esc(t.title)}</h3>
        <p class="card-sub">${esc((t.artists || []).map((x) => x.name).join(", ") || "Song")}</p>
      </button>
    </article>`;
}

function bindCardActions(root, singleTrackLookup) {
  root.querySelectorAll("[data-single-play]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const vid = btn.dataset.singlePlay;
      const track = singleTrackLookup.get(vid);
      if (track) playTrackList([track], 0);
    });
  });
  root.querySelectorAll("[data-album-play]").forEach((btn) => {
    btn.addEventListener("click", async (e) => {
      e.stopPropagation();
      try {
        const detail = await apiFetch(`/api/album/${encodeURIComponent(btn.dataset.albumPlay)}`);
        if (detail.tracks?.length) playTrackList(detail.tracks, 0, detail.playlistId);
      } catch (err) {
        toast(err.message, true);
      }
    });
  });
  root.querySelectorAll("[data-playlist-play]").forEach((btn) => {
    btn.addEventListener("click", async (e) => {
      e.stopPropagation();
      try {
        const detail = await apiFetch(`/api/playlist/${encodeURIComponent(btn.dataset.playlistPlay)}`);
        if (detail.tracks?.length) playTrackList(detail.tracks, 0, detail.playlistId);
      } catch (err) {
        toast(err.message, true);
      }
    });
  });
}

async function renderCurrentView({ animate = true } = {}) {
  switch (state.view) {
    case "explore":
      await renderExplore();
      break;
    case "search":
      await renderSearch();
      break;
    case "liked":
      renderLikedSongs({ animate });
      break;
    case "albums":
      renderSavedAlbums();
      break;
    case "playlists":
      renderPlaylists();
      break;
    case "history":
      renderHistory({ animate });
      break;
    case "offline":
      renderOfflineView({ animate });
      break;
    case "settings":
    case "sound":
      renderSettingsView();
      break;
    case "album":
      await renderAlbumDetail(state.viewArg);
      break;
    case "artist":
      await renderArtistDetail(state.viewArg);
      break;
    case "playlist":
      await renderPlaylistDetail(state.viewArg);
      break;
  }
}

function getExploreGreeting() {
  const hr = new Date().getHours();
  let base = "Good evening";
  if (hr >= 5 && hr < 12) base = "Good morning";
  else if (hr >= 12 && hr < 18) base = "Good afternoon";
  else if (hr < 5) base = "Late night listening";
  if (state.library.authStatus.connected) {
    const compact = formatCompactAccountName(state.library.authStatus);
    if (compact && compact !== "Account") {
      return `${base}, ${compact}`;
    }
  }
  return base;
}

function buildQuickAccessItems(shelves) {
  const items = [];
  const seen = new Set();

  if (state.library.likedSongs.length > 0) {
    items.push({
      type: "liked",
      id: "liked",
      title: "Liked Songs",
      sub: `${state.library.likedSongs.length} liked tracks`,
      thumb: null,
    });
    seen.add("liked");
  }

  for (const pl of (state.library.playlists || []).slice(0, 2)) {
    if (!seen.has(pl.browseId)) {
      seen.add(pl.browseId);
      items.push({
        type: "playlist",
        id: pl.browseId,
        title: pl.title,
        sub: [pl.author, pl.trackCount].filter(Boolean).join(" · ") || "Playlist",
        thumb: pl.thumbnail,
      });
    }
  }

  for (const tr of state.library.recentHistory || []) {
    if (items.length >= 6) break;
    if (!seen.has(tr.videoId)) {
      seen.add(tr.videoId);
      items.push({
        type: "track",
        id: tr.videoId,
        title: tr.title,
        sub: (tr.artists || []).map((a) => a.name).join(", ") || "Recently Played",
        thumb: tr.thumbnail,
        track: tr,
      });
    }
  }

  for (const shelf of shelves || []) {
    for (const it of shelf.items || []) {
      if (items.length >= 6) break;
      if (it.kind === "album" && !seen.has(it.album.browseId)) {
        seen.add(it.album.browseId);
        items.push({
          type: "album",
          id: it.album.browseId,
          title: it.album.title,
          sub: (it.album.artists || []).map((a) => a.name).join(", ") || "Album",
          thumb: it.album.thumbnail,
        });
      } else if (it.kind === "playlist" && !seen.has(it.playlist.browseId)) {
        seen.add(it.playlist.browseId);
        items.push({
          type: "playlist",
          id: it.playlist.browseId,
          title: it.playlist.title,
          sub: [it.playlist.author, it.playlist.trackCount].filter(Boolean).join(" · ") || "Playlist",
          thumb: it.playlist.thumbnail,
        });
      } else if (it.kind === "track" && !seen.has(it.track.videoId)) {
        seen.add(it.track.videoId);
        items.push({
          type: "track",
          id: it.track.videoId,
          title: it.track.title,
          sub: (it.track.artists || []).map((a) => a.name).join(", ") || "Song",
          thumb: it.track.thumbnail,
          track: it.track,
        });
      }
    }
  }

  return items.slice(0, 6);
}

function filterShelfItemsByCategory(items, category) {
  if (category === "all") return items;
  if (category === "music") return items.filter((it) => it.kind === "track");
  if (category === "albums") return items.filter((it) => it.kind === "album");
  if (category === "playlists") return items.filter((it) => it.kind === "playlist");
  if (category === "artists") return items.filter((it) => it.kind === "artist");
  return items;
}

async function renderExplore() {
  if (!state.homeShelves) {
    els.viewRoot.innerHTML = `
      <section class="explore-header">
        <h1 class="explore-greeting">${esc(getExploreGreeting())}</h1>
      </section>
      <div class="skeleton-grid">
        <div class="skeleton-card"></div><div class="skeleton-card"></div>
        <div class="skeleton-card"></div><div class="skeleton-card"></div>
      </div>`;
    try {
      const url = state.forceRefreshHome ? "/api/home?refresh=1" : "/api/home";
      state.forceRefreshHome = false;
      state.homeShelves = await apiFetch(url);
    } catch (err) {
      els.viewRoot.innerHTML = `
        <section class="explore-header">
          <h1 class="explore-greeting">Explore</h1>
        </section>
        <div class="error-banner">
          <h2>Unable to load YouTube Music home shelves</h2>
          <p>${esc(err.message)}</p>
          <button type="button" class="btn btn-primary btn-sm" id="retry-home-btn">Retry</button>
        </div>`;
      document.getElementById("retry-home-btn")?.addEventListener("click", () => {
        state.homeShelves = null;
        renderExplore();
      });
      return;
    }
  }

  const singleTrackLookup = new Map();
  const trackHighlights = [];
  for (const shelf of state.homeShelves) {
    for (const it of shelf.items) {
      if (it.kind === "track") {
        singleTrackLookup.set(it.track.videoId, it.track);
        if (trackHighlights.length < 9) trackHighlights.push(it.track);
      }
    }
  }

  const quickAccess = buildQuickAccessItems(state.homeShelves);
  if (!getCurrentTrack() && quickAccess.find((x) => x.thumb)?.thumb) {
    extractAmbientColor(quickAccess.find((x) => x.thumb).thumb);
  } else if (!getCurrentTrack()) {
    const rgb = themeManager.getActiveAccentRgb();
    setAmbientRgb(rgb[0], rgb[1], rgb[2]);
  }

  const cats = [
    ["all", "All"],
    ["music", "Music"],
    ["albums", "Albums"],
    ["playlists", "Playlists"],
    ["artists", "Artists"],
  ];

  const chipsHtml = `
    <div class="explore-chips" role="tablist" aria-label="Explore filter">
      ${cats
        .map(
          ([id, label]) =>
            `<button type="button" class="chip-tab ${state.exploreCategory === id ? "is-active" : ""}" data-explore-cat="${id}">${label}</button>`
        )
        .join("")}
    </div>`;

  const quickAccessHtml =
    state.exploreCategory === "all" && quickAccess.length
      ? `<section class="quick-access-grid" aria-label="Quick access">
          ${quickAccess
            .map((qa) => {
              const artHtml =
                qa.type === "liked"
                  ? `<div class="quick-access-art is-liked-tile">${ICONS.heart}</div>`
                  : `<img class="quick-access-art" src="${qa.thumb ? imgProxy(qa.thumb) : ""}" alt="" />`;
              const navAttr =
                qa.type === "liked"
                  ? `data-qa-nav="liked"`
                  : qa.type === "playlist"
                    ? `data-playlist="${esc(qa.id)}"`
                    : qa.type === "album"
                      ? `data-album="${esc(qa.id)}"`
                      : `data-single-play="${esc(qa.id)}"`;
              const playAttr =
                qa.type === "liked"
                  ? `data-qa-play-liked="1"`
                  : qa.type === "playlist"
                    ? `data-playlist-play="${esc(qa.id)}"`
                    : qa.type === "album"
                      ? `data-album-play="${esc(qa.id)}"`
                      : `data-single-play="${esc(qa.id)}"`;
              if (qa.track) singleTrackLookup.set(qa.track.videoId, qa.track);
              return `
                <article class="quick-access-card" ${qa.thumb ? `data-qa-thumb="${esc(qa.thumb)}"` : ""}>
                  <button type="button" class="quick-access-main" ${navAttr}>
                    ${artHtml}
                    <div class="quick-access-meta">
                      <div class="quick-access-title">${esc(qa.title)}</div>
                      <div class="quick-access-sub">${esc(qa.sub)}</div>
                    </div>
                  </button>
                  <button type="button" class="quick-access-play" ${playAttr} aria-label="Play ${esc(qa.title)}">${ICONS.play}</button>
                </article>`;
            })
            .join("")}
        </section>`
      : "";

  const showQuickPicks =
    (state.exploreCategory === "all" || state.exploreCategory === "music") && trackHighlights.length;
  const currentVid = getCurrentTrack()?.videoId;
  const quickPicksHtml = showQuickPicks
    ? `<section class="section-block">
         <div class="section-header">
           <h2 class="section-title">Quick Picks</h2>
           <button type="button" class="btn btn-secondary btn-sm" id="play-quick-picks">Play All</button>
         </div>
         <div class="quick-pick-grid">
           ${trackHighlights
             .map((t, idx) => {
               const liked = isTrackLiked(t);
               const offline = isTrackOffline(t);
               const isPlaying = currentVid && currentVid === t.videoId;
               const artistText = (t.artists || []).map((a) => a.name).join(", ") || "Song";
               const subMeta = [artistText, t.globalPlays].filter(Boolean).join(" · ");
               return `
                 <div class="quick-pick-item ${isPlaying ? "is-playing" : ""}" data-vid="${esc(t.videoId)}" data-row-idx="${idx}">
                   <button type="button" class="quick-pick-thumb" data-play-idx="${idx}" aria-label="Play ${esc(t.title)}">
                     ${t.thumbnail ? `<img src="${imgProxy(t.thumbnail)}" alt="" ${idx >= 6 ? 'loading="lazy"' : ""} />` : ""}
                     <span class="track-thumb-play">${ICONS.play}</span>
                   </button>
                   <div class="quick-pick-info">
                     <button type="button" class="quick-pick-title" data-play-idx="${idx}">${esc(t.title)}</button>
                     <div class="quick-pick-sub">${esc(subMeta)}</div>
                   </div>
                   <div class="quick-pick-actions">
                     <button type="button" class="icon-btn download-btn ${offline ? "is-offline" : ""}" data-vid="${esc(t.videoId)}" data-dl-idx="${idx}" aria-label="Download ${esc(t.title)}" title="${offline ? "Saved Offline" : "Save Offline"}">${offline ? ICONS.check : ICONS.download}</button>
                     <button type="button" class="icon-btn like-btn ${liked ? "is-liked" : ""}" data-vid="${esc(t.videoId)}" data-like-idx="${idx}" aria-label="Like ${esc(t.title)}" aria-pressed="${liked}">${ICONS.heart}</button>
                   </div>
                 </div>`;
             })
             .join("")}
         </div>
       </section>`
    : "";

  const shelvesHtml = state.homeShelves
    .map((shelf, sIdx) => {
      const filtered = filterShelfItemsByCategory(shelf.items || [], state.exploreCategory);
      if (!filtered.length) return "";
      const cid = `shelf-carousel-${sIdx}`;
      return `
        <section class="section-block">
          <div class="section-header">
            <h2 class="section-title">${esc(shelf.title)}</h2>
            <div class="shelf-carousel-controls">
              <button type="button" class="shelf-scroll-btn" data-scroll-target="${cid}" data-scroll-dir="-1" aria-label="Scroll ${esc(shelf.title)} left">${ICONS.chevronLeft}</button>
              <button type="button" class="shelf-scroll-btn" data-scroll-target="${cid}" data-scroll-dir="1" aria-label="Scroll ${esc(shelf.title)} right">${ICONS.chevronRight}</button>
            </div>
          </div>
          <div class="shelf-carousel" id="${cid}">
            ${filtered.slice(0, 14).map((item, idx) => renderShelfCard(item, idx)).join("")}
          </div>
        </section>`;
    })
    .filter(Boolean)
    .join("");

  const emptyFiltered = !quickAccessHtml && !quickPicksHtml && !shelvesHtml
    ? `<div class="empty-state"><h2>No matching items in this feed</h2><p>Try switching back to All or refreshing the feed.</p></div>`
    : "";

  els.viewRoot.innerHTML = `
    <section class="explore-header">
      <h1 class="explore-greeting">${esc(getExploreGreeting())}</h1>
      ${
        state.library.authStatus.connected
          ? `<button type="button" class="btn btn-secondary btn-sm" id="explore-refresh-btn">${ICONS.refresh}<span>Refresh Feed</span></button>`
          : ""
      }
    </section>
    ${chipsHtml}
    ${quickAccessHtml}
    ${quickPicksHtml}
    ${shelvesHtml}
    ${emptyFiltered}`;

  els.viewRoot.querySelectorAll("[data-explore-cat]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.exploreCategory = btn.dataset.exploreCat;
      renderExplore();
    });
  });
  els.viewRoot.querySelectorAll("[data-qa-nav='liked']").forEach((btn) => {
    btn.addEventListener("click", () => navigate("liked"));
  });
  els.viewRoot.querySelectorAll("[data-qa-play-liked]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      if (state.library.likedSongs.length) playTrackList(state.library.likedSongs, 0);
    });
  });
  els.viewRoot.querySelectorAll("[data-qa-thumb]").forEach((card) => {
    card.addEventListener("pointerenter", () => {
      if (!getCurrentTrack() && card.dataset.qaThumb) {
        extractAmbientColor(card.dataset.qaThumb);
      }
    });
  });
  els.viewRoot.querySelectorAll("[data-scroll-target]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const target = document.getElementById(btn.dataset.scrollTarget);
      if (!target) return;
      const dir = Number(btn.dataset.scrollDir) || 1;
      target.scrollBy({ left: dir * 560, behavior: "smooth" });
    });
  });

  document.getElementById("explore-refresh-btn")?.addEventListener("click", () => {
    state.homeShelves = null;
    state.forceRefreshHome = true;
    renderExplore();
  });
  document.getElementById("play-quick-picks")?.addEventListener("click", () => {
    playTrackList(trackHighlights, 0);
  });

  bindDynamicLinks(els.viewRoot, trackHighlights);
  bindCardActions(els.viewRoot, singleTrackLookup);
  bindImageReveal(els.viewRoot);
  animateViewEnter(els.viewRoot);
  animateHeadingReveal(els.viewRoot.querySelector(".explore-greeting"));
  animateSectionHeaders(els.viewRoot.querySelectorAll(".section-title"));
  animateGridCards(els.viewRoot.querySelectorAll(".quick-access-card, .media-card"));
  if (trackHighlights[0]) prefetchTrack(trackHighlights[0]);
  if (trackHighlights[1]) prefetchTrack(trackHighlights[1]);
}

async function runSearch(query, filter = state.searchFilter) {
  const q = query.trim();
  if (!q) return;
  if (state.stageOpen) toggleStage(false);
  clearTimeout(suggestTimer);
  state.suggestions = [];
  els.suggestionsBox.hidden = true;
  state.searchQuery = q;
  state.searchFilter = filter;
  state.viewHistory = state.viewHistory.slice(0, state.historyIndex + 1);
  state.viewHistory.push({ view: "search", arg: null, query: q });
  state.historyIndex = state.viewHistory.length - 1;
  state.view = "search";
  els.navItems.forEach((b) => b.classList.toggle("is-active", b.dataset.nav === "search"));
  updateHistoryButtons();
  await renderSearch(true);
}

async function renderSearch(forceFetch = false) {
  const filters = [
    ["all", "All"],
    ["songs", "Songs"],
    ["albums", "Albums"],
    ["artists", "Artists"],
    ["playlists", "Playlists"],
    ["videos", "Videos"],
  ];
  const tabsHtml = `
    <div class="filter-row">
      <div class="chip-tabs" role="tablist" aria-label="Search categories">
        ${filters
          .map(
            ([id, label]) =>
              `<button type="button" class="chip-tab ${state.searchFilter === id ? "is-active" : ""}" data-search-filter="${id}">${label}</button>`
          )
          .join("")}
      </div>
    </div>`;

  if (!state.searchQuery) {
    els.viewRoot.innerHTML = `
      <section class="page-head">
        <div>
          <h1>Search YouTube Music</h1>
          <p class="page-sub">Search songs, albums, artists, playlists, or live performances.</p>
        </div>
      </section>
      <div class="empty-state">
        <h2>Start typing in the search bar above</h2>
        <p>Press <strong>Ctrl+K</strong> or <strong>/</strong> anytime to jump straight to YouTube Music search with live autocomplete.</p>
      </div>`;
    animateViewEnter(els.viewRoot);
    return;
  }

  if (forceFetch || !state.searchResults || state.searchResults.query !== state.searchQuery || state.searchResults.filter !== state.searchFilter) {
    els.viewRoot.innerHTML = `
      <section class="page-head">
        <div>
          <h1>Search: ${esc(state.searchQuery)}</h1>
          <p class="page-sub">Querying YouTube Music...</p>
        </div>
      </section>
      ${tabsHtml}
      <div class="skeleton-row"></div><div class="skeleton-row"></div><div class="skeleton-row"></div>`;
    try {
      state.searchResults = await apiFetch(
        `/api/search?q=${encodeURIComponent(state.searchQuery)}&filter=${encodeURIComponent(state.searchFilter)}`
      );
    } catch (err) {
      els.viewRoot.innerHTML = `
        <section class="page-head"><div><h1>Search: ${esc(state.searchQuery)}</h1></div></section>
        ${tabsHtml}
        <div class="error-banner">
          <h2>Search failed</h2>
          <p>${esc(err.message)}</p>
          <button type="button" class="btn btn-primary btn-sm" id="retry-search-btn">Retry</button>
        </div>`;
      bindSearchFilterTabs();
      document.getElementById("retry-search-btn")?.addEventListener("click", () => renderSearch(true));
      return;
    }
  }

  const res = state.searchResults;
  const allTracks = [...res.songs, ...res.videos];
  const singleLookup = new Map();
  allTracks.forEach((t) => singleLookup.set(t.videoId, t));

  let topHtml = "";
  if (res.topResult) {
    const tr = res.topResult;
    if (tr.kind === "track") {
      singleLookup.set(tr.track.videoId, tr.track);
      topHtml = `
        <div class="top-result-card">
          <div class="top-result-main">
            ${tr.track.thumbnail ? `<img class="top-result-art" src="${imgProxy(tr.track.thumbnail)}" alt="${esc(tr.track.title)}" />` : ""}
            <div>
              <h2 class="top-result-title">${esc(tr.track.title)}</h2>
              <p class="top-result-sub">Top Result · Song · ${esc((tr.track.artists || []).map((a) => a.name).join(", "))}${tr.track.globalPlays ? ` · ${esc(tr.track.globalPlays)}` : ""}</p>
            </div>
          </div>
          <button type="button" class="btn btn-primary" data-single-play="${esc(tr.track.videoId)}">${ICONS.play}<span>Play</span></button>
        </div>`;
    } else if (tr.kind === "artist") {
      topHtml = `
        <div class="top-result-card">
          <div class="top-result-main">
            ${tr.artist.thumbnail ? `<img class="top-result-art" style="border-radius:50%" src="${imgProxy(tr.artist.thumbnail)}" alt="${esc(tr.artist.name)}" />` : ""}
            <div>
              <h2 class="top-result-title">${esc(tr.artist.name)}</h2>
              <p class="top-result-sub">Top Result · Artist · ${esc(tr.artist.subscribers || "")}</p>
            </div>
          </div>
          <button type="button" class="btn btn-secondary" data-artist="${esc(tr.artist.browseId)}">View Artist</button>
        </div>`;
    } else if (tr.kind === "album") {
      topHtml = `
        <div class="top-result-card">
          <div class="top-result-main">
            ${tr.album.thumbnail ? `<img class="top-result-art" src="${imgProxy(tr.album.thumbnail)}" alt="${esc(tr.album.title)}" />` : ""}
            <div>
              <h2 class="top-result-title">${esc(tr.album.title)}</h2>
              <p class="top-result-sub">Top Result · Album · ${esc((tr.album.artists || []).map((a) => a.name).join(", "))}</p>
            </div>
          </div>
          <button type="button" class="btn btn-secondary" data-album="${esc(tr.album.browseId)}">Open Album</button>
        </div>`;
    }
  }

  const hasAny =
    res.topResult ||
    res.songs.length ||
    res.albums.length ||
    res.artists.length ||
    res.playlists.length ||
    res.videos.length;

  els.viewRoot.innerHTML = `
    <section class="page-head">
      <div>
        <h1>Results for "${esc(res.query)}"</h1>
        <p class="page-sub">${allTracks.length} tracks · ${res.albums.length} albums · ${res.artists.length} artists</p>
      </div>
    </section>
    ${tabsHtml}
    ${topHtml}
    ${
      !hasAny
        ? `<div class="empty-state"><h2>No matches found</h2><p>Try a broader query or switch to the "All" filter tab.</p></div>`
        : ""
    }
    ${
      res.songs.length
        ? `<section class="section-block">
             <div class="section-header"><h2 class="section-title">Songs</h2><span class="section-meta">${res.songs.length}</span></div>
             ${renderTrackTable(res.songs)}
           </section>`
        : ""
    }
    ${
      res.albums.length
        ? `<section class="section-block">
             <div class="section-header"><h2 class="section-title">Albums</h2><span class="section-meta">${res.albums.length}</span></div>
             ${renderCardGrid(res.albums.map((album) => ({ kind: "album", album })))}
           </section>`
        : ""
    }
    ${
      res.artists.length
        ? `<section class="section-block">
             <div class="section-header"><h2 class="section-title">Artists</h2><span class="section-meta">${res.artists.length}</span></div>
             ${renderCardGrid(res.artists.map((artist) => ({ kind: "artist", artist })))}
           </section>`
        : ""
    }
    ${
      res.playlists.length
        ? `<section class="section-block">
             <div class="section-header"><h2 class="section-title">Playlists</h2><span class="section-meta">${res.playlists.length}</span></div>
             ${renderCardGrid(res.playlists.map((playlist) => ({ kind: "playlist", playlist })))}
           </section>`
        : ""
    }
    ${
      res.videos.length
        ? `<section class="section-block">
             <div class="section-header"><h2 class="section-title">Videos</h2><span class="section-meta">${res.videos.length}</span></div>
             ${renderTrackTable(res.videos, false)}
           </section>`
        : ""
    }`;

  bindSearchFilterTabs();
  bindDynamicLinks(els.viewRoot, res.songs.length ? res.songs : res.videos);
  bindCardActions(els.viewRoot, singleLookup);
  animateViewEnter(els.viewRoot);
  animateListRows(els.viewRoot.querySelectorAll(".track-row:not(.track-row-head)"));
  animateGridCards(els.viewRoot.querySelectorAll(".media-card"));
}

function bindSearchFilterTabs() {
  els.viewRoot.querySelectorAll("[data-search-filter]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.searchFilter = btn.dataset.searchFilter;
      renderSearch(true);
    });
  });
}

function renderLikedSongs({ animate = true } = {}) {
  const all = state.library.likedSongs;
  const q = state.libraryFilter.trim().toLowerCase();
  const filtered = q
    ? all.filter(
        (t) =>
          t.title.toLowerCase().includes(q) ||
          (t.artists || []).some((a) => a.name.toLowerCase().includes(q)) ||
          (t.album?.title || "").toLowerCase().includes(q)
      )
    : all;

  els.viewRoot.innerHTML = `
    <section class="page-head">
      <div>
        <h1>Liked Songs</h1>
        <p class="page-sub">${all.length} saved tracks${state.library.authStatus.lastSyncedAt ? ` · ${formatRelativeTime(state.library.authStatus.lastSyncedAt)}` : ""}</p>
      </div>
      <div class="page-head-actions">
        <input type="search" class="inline-filter" id="liked-filter-input" placeholder="Filter liked songs..." value="${esc(state.libraryFilter)}" aria-label="Filter liked songs" />
        <button type="button" class="btn btn-secondary btn-sm" id="liked-download-btn" ${!filtered.length ? "disabled" : ""}>${ICONS.download}<span>Download All</span></button>
        <button type="button" class="btn btn-secondary btn-sm" id="liked-shuffle-btn" ${!filtered.length ? "disabled" : ""}>Shuffle</button>
        <button type="button" class="btn btn-primary btn-sm" id="liked-play-btn" ${!filtered.length ? "disabled" : ""}>${ICONS.play}<span>Play All</span></button>
      </div>
    </section>
    ${
      !all.length
        ? `<div class="empty-state">
             <h2>No liked songs cached yet</h2>
             <p>${
               state.library.authStatus.connected
                 ? "Click Sync Library to pull your Liked Music from YouTube Music, or heart any track while browsing."
                 : "Connect your YouTube account to sync your YouTube Music Liked Songs, or press the heart button on any song."
             }</p>
             ${
               !state.library.authStatus.connected
                 ? `<button type="button" class="btn btn-primary btn-sm" id="liked-connect-btn">Connect YouTube</button>`
                 : `<button type="button" class="btn btn-primary btn-sm" id="liked-sync-btn">Sync Now</button>`
             }
           </div>`
        : !filtered.length
        ? `<div class="empty-state"><h2>No tracks match "${esc(state.libraryFilter)}"</h2><p>Clear the filter to view all ${all.length} liked songs.</p></div>`
        : renderTrackTable(filtered)
    }`;

  const filterInput = document.getElementById("liked-filter-input");
  filterInput?.addEventListener("input", (e) => {
    state.libraryFilter = e.target.value;
    renderLikedSongs({ animate: false });
    const restored = document.getElementById("liked-filter-input");
    if (restored) {
      restored.focus();
      restored.setSelectionRange(restored.value.length, restored.value.length);
    }
  });
  document.getElementById("liked-play-btn")?.addEventListener("click", () => {
    state.shuffle = false;
    els.shuffleBtn.setAttribute("aria-pressed", "false");
    playTrackList(filtered, 0);
  });
  document.getElementById("liked-shuffle-btn")?.addEventListener("click", () => {
    state.shuffle = true;
    els.shuffleBtn.setAttribute("aria-pressed", "true");
    const idx = Math.floor(Math.random() * filtered.length);
    playTrackList(filtered, idx);
  });
  document.getElementById("liked-download-btn")?.addEventListener("click", () => {
    batchDownloadTracks(filtered, "Liked Songs");
  });
  document.getElementById("liked-connect-btn")?.addEventListener("click", openAuthDialog);
  document.getElementById("liked-sync-btn")?.addEventListener("click", runSync);

  bindDynamicLinks(els.viewRoot, filtered);
  if (animate) {
    animateViewEnter(els.viewRoot);
    animateListRows(els.viewRoot.querySelectorAll(".track-row:not(.track-row-head)"));
  }
}

function renderSavedAlbums() {
  const all = state.library.savedAlbums;
  const q = state.albumFilter.trim().toLowerCase();
  const filtered = q
    ? all.filter(
        (a) =>
          a.title.toLowerCase().includes(q) ||
          (a.artists || []).some((ar) => ar.name.toLowerCase().includes(q))
      )
    : all;

  els.viewRoot.innerHTML = `
    <section class="page-head">
      <div>
        <h1>Saved Albums</h1>
        <p class="page-sub">${all.length} albums in your library</p>
      </div>
      <div class="page-head-actions">
        <input type="search" class="inline-filter" id="album-filter-input" placeholder="Filter saved albums..." value="${esc(state.albumFilter)}" aria-label="Filter saved albums" />
      </div>
    </section>
    ${
      !all.length
        ? `<div class="empty-state">
             <h2>No saved albums yet</h2>
             <p>Connect your YouTube account with the Cookie/cURL method to sync albums saved in YouTube Music, or click "Save Album" on any album page.</p>
             ${
               !state.library.authStatus.connected
                 ? `<button type="button" class="btn btn-primary btn-sm" id="albums-connect-btn">Connect YouTube</button>`
                 : `<button type="button" class="btn btn-primary btn-sm" id="albums-sync-btn">Sync Now</button>`
             }
           </div>`
        : !filtered.length
        ? `<div class="empty-state"><h2>No albums match "${esc(state.albumFilter)}"</h2><p>Try a different album or artist name.</p></div>`
        : renderCardGrid(filtered.map((album) => ({ kind: "album", album })))
    }`;

  document.getElementById("album-filter-input")?.addEventListener("input", (e) => {
    state.albumFilter = e.target.value;
    renderSavedAlbums();
    const restored = document.getElementById("album-filter-input");
    if (restored) {
      restored.focus();
      restored.setSelectionRange(restored.value.length, restored.value.length);
    }
  });
  document.getElementById("albums-connect-btn")?.addEventListener("click", openAuthDialog);
  document.getElementById("albums-sync-btn")?.addEventListener("click", runSync);

  bindDynamicLinks(els.viewRoot, []);
  bindCardActions(els.viewRoot, new Map());
  animateViewEnter(els.viewRoot);
  animateGridCards(els.viewRoot.querySelectorAll(".media-card"));
}

function renderPlaylists() {
  const pls = state.library.playlists;
  els.viewRoot.innerHTML = `
    <section class="page-head">
      <div>
        <h1>Playlists</h1>
        <p class="page-sub">${pls.length} synced playlists</p>
      </div>
    </section>
    ${
      !pls.length
        ? `<div class="empty-state">
             <h2>No synced playlists yet</h2>
             <p>Connect your YouTube account to pull your playlists into TerminusM.</p>
             ${
               !state.library.authStatus.connected
                 ? `<button type="button" class="btn btn-primary btn-sm" id="pl-connect-btn">Connect YouTube</button>`
                 : `<button type="button" class="btn btn-primary btn-sm" id="pl-sync-btn">Sync Now</button>`
             }
           </div>`
        : renderCardGrid(pls.map((playlist) => ({ kind: "playlist", playlist })))
    }`;

  document.getElementById("pl-connect-btn")?.addEventListener("click", openAuthDialog);
  document.getElementById("pl-sync-btn")?.addEventListener("click", runSync);
  bindDynamicLinks(els.viewRoot, []);
  bindCardActions(els.viewRoot, new Map());
  animateViewEnter(els.viewRoot);
  animateGridCards(els.viewRoot.querySelectorAll(".media-card"));
}

function renderHistory({ animate = true } = {}) {
  const hist = state.library.recentHistory;
  els.viewRoot.innerHTML = `
    <section class="page-head">
      <div>
        <h1>Recently Played</h1>
        <p class="page-sub">${hist.length} recent tracks stored locally in SQLite</p>
      </div>
      <div class="page-head-actions">
        <button type="button" class="btn btn-primary btn-sm" id="hist-play-btn" ${!hist.length ? "disabled" : ""}>${ICONS.play}<span>Play All</span></button>
      </div>
    </section>
    ${
      !hist.length
        ? `<div class="empty-state">
             <h2>No listening history yet</h2>
             <p>Tracks you play in TerminusM appear here for quick replay.</p>
           </div>`
        : renderTrackTable(hist)
    }`;

  document.getElementById("hist-play-btn")?.addEventListener("click", () => playTrackList(hist, 0));
  bindDynamicLinks(els.viewRoot, hist);
  if (animate) {
    animateViewEnter(els.viewRoot);
    animateListRows(els.viewRoot.querySelectorAll(".track-row:not(.track-row-head)"));
  }
}

function renderOfflineView({ animate = true } = {}) {
  const items = state.library.offlineTracks || [];
  const tracks = items.map((item) => ({
    ...item.track,
    isOffline: true,
    codecTag: `${(item.meta.codec || "opus").toUpperCase()} · ${formatBytes(item.meta.fileSize)}`,
  }));

  els.viewRoot.innerHTML = `
    <section class="page-head">
      <div>
        <h1>Offline Library</h1>
        <p class="page-sub">${items.length} downloaded tracks · ${formatBytes(state.library.offlineTotalBytes)} stored locally for zero-network playback</p>
      </div>
      <div class="page-head-actions">
        <select class="format-select" id="offline-format-select" aria-label="Download format">
          <option value="best" ${state.downloadFormat === "best" ? "selected" : ""}>Original Best (Opus / AAC)</option>
          <option value="flac" ${state.downloadFormat === "flac" ? "selected" : ""}>FLAC Archival (FFmpeg)</option>
          <option value="wav" ${state.downloadFormat === "wav" ? "selected" : ""}>Uncompressed PCM WAV (FFmpeg)</option>
        </select>
        <button type="button" class="btn btn-secondary btn-sm" id="offline-shuffle-btn" ${!tracks.length ? "disabled" : ""}>Shuffle</button>
        <button type="button" class="btn btn-primary btn-sm" id="offline-play-btn" ${!tracks.length ? "disabled" : ""}>${ICONS.play}<span>Play All</span></button>
      </div>
    </section>
    ${
      !items.length
        ? `<div class="empty-state">
             <h2>No offline tracks saved yet</h2>
             <p>Click the download icon on any track, album, or playlist to store the highest-quality audio file locally for instant offline playback.</p>
           </div>`
        : `<div class="track-table-wrap">
             <div class="track-list">
               <div class="track-row track-row-head">
                 <div class="track-idx">#</div>
                 <div></div>
                 <div>Title</div>
                 <div class="track-col-album">Format</div>
                 <div style="text-align:right">Time</div>
                 <div></div>
               </div>
               ${items
                 .map((item, idx) => {
                   const t = item.track;
                   const m = item.meta;
                   const isPlaying = getCurrentTrack()?.videoId === t.videoId;
                   return `
                     <div class="track-row ${isPlaying ? "is-playing" : ""}" data-vid="${esc(t.videoId)}" data-row-idx="${idx}">
                       <div class="track-idx">${idx + 1}</div>
                       <button type="button" class="track-thumb-btn" data-play-idx="${idx}" aria-label="Play ${esc(t.title)}">
                         ${t.thumbnail ? `<img src="${imgProxy(t.thumbnail)}" alt="" />` : ""}
                         <span class="track-thumb-play">${ICONS.play}</span>
                       </button>
                       <div class="track-primary">
                         <button type="button" class="track-title-btn" data-play-idx="${idx}">
                           ${esc(t.title)}${t.playCount > 0 ? `<span class="play-count-tag">${t.playCount}×</span>` : ""}
                         </button>
                         <div class="track-artists">${renderArtistLinks(t.artists)}</div>
                       </div>
                       <div class="track-album track-col-album">
                         <span class="codec-badge">${esc((m.codec || "opus").toUpperCase())} ${m.bitrateKbps || 135}k · ${Math.round((m.sampleRate || 48000) / 1000)}kHz</span>
                         <span class="codec-badge">${formatBytes(m.fileSize)}</span>
                       </div>
                       <div class="track-duration">${esc(t.duration || "—")}</div>
                       <div class="track-actions">
                         <button type="button" class="icon-btn" data-queue-idx="${idx}" aria-label="Add to Up Next" title="Add to Up Next">${ICONS.queueAdd}</button>
                         <button type="button" class="icon-btn" data-offline-del="${esc(t.videoId)}" aria-label="Remove offline copy" title="Remove Offline Copy">${ICONS.trash}</button>
                       </div>
                     </div>`;
                 })
                 .join("")}
             </div>
           </div>`
    }`;

  document.getElementById("offline-format-select")?.addEventListener("change", (e) => {
    state.downloadFormat = e.target.value;
    localStorage.setItem("terminusm_dl_fmt", state.downloadFormat);
    const fmtLabel =
      state.downloadFormat === "flac"
        ? "FLAC Archival"
        : state.downloadFormat === "wav"
          ? "Uncompressed PCM WAV"
          : "Original Best (Opus/AAC)";
    toast(`Download format set to ${fmtLabel}`);
  });
  document.getElementById("offline-play-btn")?.addEventListener("click", () => playTrackList(tracks, 0));
  document.getElementById("offline-shuffle-btn")?.addEventListener("click", () => {
    state.shuffle = true;
    els.shuffleBtn.setAttribute("aria-pressed", "true");
    playTrackList(tracks, Math.floor(Math.random() * tracks.length));
  });
  els.viewRoot.querySelectorAll("[data-offline-del]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const vid = btn.dataset.offlineDel;
      await apiFetch(`/api/offline/${encodeURIComponent(vid)}`, { method: "DELETE" });
      await refreshLibrary();
      toast("Removed offline track.");
    });
  });

  bindDynamicLinks(els.viewRoot, tracks);
  enhanceAnimatedSelects(els.viewRoot);
  if (animate) {
    animateViewEnter(els.viewRoot);
    animateListRows(els.viewRoot.querySelectorAll(".track-row:not(.track-row-head)"));
  }
}

async function renderAlbumDetail(browseId) {
  els.viewRoot.innerHTML = `<div class="skeleton-row"></div><div class="skeleton-row"></div><div class="skeleton-row"></div>`;
  try {
    const album = await apiFetch(`/api/album/${encodeURIComponent(browseId)}`);
    els.viewRoot.innerHTML = `
      <div style="margin-bottom:14px">
        <button type="button" class="btn btn-ghost btn-sm" id="detail-back-btn">${ICONS.back}<span>Back</span></button>
      </div>
      <section class="detail-hero">
        ${album.thumbnail ? `<img class="detail-cover" src="${imgProxyHd(album.thumbnail, 600)}" data-fallback-src="${esc(imgProxy(album.thumbnail))}" alt="${esc(album.title)}" />` : ""}
        <div class="detail-info">
          <h1 class="detail-title">${esc(album.title)}</h1>
          <div class="detail-meta">
            ${esc(album.albumType || "Album")}
            ${album.artists?.length ? ` · ${renderArtistLinks(album.artists)}` : ""}
            ${album.year ? ` · ${esc(album.year)}` : ""}
            ${album.trackCount ? ` · ${esc(album.trackCount)}` : ""}
            ${album.duration ? ` · ${esc(album.duration)}` : ""}
          </div>
          ${album.description ? `<p class="detail-desc">${esc(album.description)}</p>` : ""}
          <div class="detail-actions">
            <button type="button" class="btn btn-primary" id="album-play-all" ${!album.tracks.length ? "disabled" : ""}>${ICONS.play}<span>Play Album</span></button>
            <button type="button" class="btn btn-secondary" id="album-save-btn">${album.saved ? "Saved to Library" : "Save Album"}</button>
            <button type="button" class="btn btn-secondary" id="album-download-all" ${!album.tracks.length ? "disabled" : ""}>${ICONS.download}<span>Download Album</span></button>
          </div>
        </div>
      </section>
      ${renderTrackTable(album.tracks, false)}`;

    document.getElementById("detail-back-btn")?.addEventListener("click", () => {
      if (state.historyIndex > 0) goHistory(-1);
      else navigate("explore");
    });
    document.getElementById("album-play-all")?.addEventListener("click", () => {
      playTrackList(album.tracks, 0, album.playlistId);
    });
    const saveBtn = document.getElementById("album-save-btn");
    saveBtn?.addEventListener("click", () => toggleSaveAlbum(album, saveBtn));
    document.getElementById("album-download-all")?.addEventListener("click", () => {
      batchDownloadTracks(album.tracks, album.title);
    });

    bindDynamicLinks(els.viewRoot, album.tracks);
    bindAllHdFallbacks(els.viewRoot);
    animateViewEnter(els.viewRoot);
    animateListRows(els.viewRoot.querySelectorAll(".track-row:not(.track-row-head)"));
  } catch (err) {
    els.viewRoot.innerHTML = `<div class="error-banner"><h2>Could not load album</h2><p>${esc(err.message)}</p></div>`;
  }
}

async function renderArtistDetail(browseId) {
  els.viewRoot.innerHTML = `<div class="skeleton-row"></div><div class="skeleton-row"></div>`;
  try {
    const artist = await apiFetch(`/api/artist/${encodeURIComponent(browseId)}`);
    els.viewRoot.innerHTML = `
      <div style="margin-bottom:14px">
        <button type="button" class="btn btn-ghost btn-sm" id="artist-back-btn">${ICONS.back}<span>Back</span></button>
      </div>
      <section class="detail-hero">
        ${artist.thumbnail ? `<img class="detail-cover is-artist" src="${imgProxyHd(artist.thumbnail, 600)}" data-fallback-src="${esc(imgProxy(artist.thumbnail))}" alt="${esc(artist.name)}" />` : ""}
        <div class="detail-info">
          <h1 class="detail-title">${esc(artist.name)}</h1>
          <div class="detail-meta">${esc(artist.subscribers || "Artist")}</div>
          ${artist.description ? `<p class="detail-desc">${esc(artist.description.slice(0, 260))}${artist.description.length > 260 ? "…" : ""}</p>` : ""}
          <div class="detail-actions">
            <button type="button" class="btn btn-primary" id="artist-play-top" ${!artist.topSongs.length ? "disabled" : ""}>${ICONS.play}<span>Play Top Songs</span></button>
          </div>
        </div>
      </section>
      ${
        artist.topSongs.length
          ? `<section class="section-block">
               <div class="section-header"><h2 class="section-title">Top Songs</h2></div>
               ${renderTrackTable(artist.topSongs)}
             </section>`
          : ""
      }
      ${
        artist.albums.length
          ? `<section class="section-block">
               <div class="section-header"><h2 class="section-title">Albums</h2></div>
               ${renderCardGrid(artist.albums.map((album) => ({ kind: "album", album })))}
             </section>`
          : ""
      }
      ${
        artist.singles.length
          ? `<section class="section-block">
               <div class="section-header"><h2 class="section-title">Singles &amp; EPs</h2></div>
               ${renderCardGrid(artist.singles.map((album) => ({ kind: "album", album })))}
             </section>`
          : ""
      }`;

    document.getElementById("artist-back-btn")?.addEventListener("click", () => {
      if (state.historyIndex > 0) goHistory(-1);
      else navigate("explore");
    });
    document.getElementById("artist-play-top")?.addEventListener("click", () => {
      playTrackList(artist.topSongs, 0);
    });
    bindDynamicLinks(els.viewRoot, artist.topSongs);
    bindAllHdFallbacks(els.viewRoot);
    bindCardActions(els.viewRoot, new Map());
    animateViewEnter(els.viewRoot);
  } catch (err) {
    els.viewRoot.innerHTML = `<div class="error-banner"><h2>Could not load artist</h2><p>${esc(err.message)}</p></div>`;
  }
}

async function renderPlaylistDetail(browseId) {
  els.viewRoot.innerHTML = `<div class="skeleton-row"></div><div class="skeleton-row"></div>`;
  try {
    const pl = await apiFetch(`/api/playlist/${encodeURIComponent(browseId)}`);
    els.viewRoot.innerHTML = `
      <div style="margin-bottom:14px">
        <button type="button" class="btn btn-ghost btn-sm" id="pl-back-btn">${ICONS.back}<span>Back</span></button>
      </div>
      <section class="detail-hero">
        ${pl.thumbnail ? `<img class="detail-cover" src="${imgProxyHd(pl.thumbnail, 600)}" data-fallback-src="${esc(imgProxy(pl.thumbnail))}" alt="${esc(pl.title)}" />` : ""}
        <div class="detail-info">
          <h1 class="detail-title">${esc(pl.title)}</h1>
          <div class="detail-meta">
            ${esc(pl.author || "Playlist")}
            ${pl.trackCount ? ` · ${esc(pl.trackCount)}` : ""}
            ${pl.duration ? ` · ${esc(pl.duration)}` : ""}
          </div>
          ${pl.description ? `<p class="detail-desc">${esc(pl.description)}</p>` : ""}
          <div class="detail-actions">
            <button type="button" class="btn btn-primary" id="pl-play-all" ${!pl.tracks.length ? "disabled" : ""}>${ICONS.play}<span>Play Playlist</span></button>
            <button type="button" class="btn btn-secondary" id="pl-download-all" ${!pl.tracks.length ? "disabled" : ""}>${ICONS.download}<span>Download All</span></button>
          </div>
        </div>
      </section>
      ${renderTrackTable(pl.tracks)}`;

    document.getElementById("pl-back-btn")?.addEventListener("click", () => {
      if (state.historyIndex > 0) goHistory(-1);
      else navigate("playlists");
    });
    document.getElementById("pl-play-all")?.addEventListener("click", () => {
      playTrackList(pl.tracks, 0, pl.playlistId);
    });
    document.getElementById("pl-download-all")?.addEventListener("click", () => {
      batchDownloadTracks(pl.tracks, pl.title);
    });
    bindDynamicLinks(els.viewRoot, pl.tracks);
    bindAllHdFallbacks(els.viewRoot);
    animateViewEnter(els.viewRoot);
    animateListRows(els.viewRoot.querySelectorAll(".track-row:not(.track-row-head)"));
  } catch (err) {
    els.viewRoot.innerHTML = `<div class="error-banner"><h2>Could not load playlist</h2><p>${esc(err.message)}</p></div>`;
  }
}

// ---------- Search Autocomplete ----------

let suggestTimer = null;
els.searchInput.addEventListener("input", () => {
  clearTimeout(suggestTimer);
  const q = els.searchInput.value.trim();
  state.suggestionIndex = -1;
  if (!q) {
    state.suggestions = [];
    els.suggestionsBox.hidden = true;
    return;
  }
  suggestTimer = setTimeout(async () => {
    try {
      const list = await apiFetch(`/api/search/suggestions?q=${encodeURIComponent(q)}`);
      state.suggestions = list.slice(0, 7);
      if (!state.suggestions.length || document.activeElement !== els.searchInput) {
        els.suggestionsBox.hidden = true;
        return;
      }
      els.suggestionsBox.innerHTML = state.suggestions
        .map(
          (s, i) => `
        <button type="button" class="suggestion-option" role="option" data-suggest-idx="${i}">
          ${ICONS.search}
          <span>${esc(s)}</span>
        </button>`
        )
        .join("");
      const wasHidden = els.suggestionsBox.hidden;
      els.suggestionsBox.hidden = false;
      if (wasHidden) animatePopoverIn(els.suggestionsBox);
      els.suggestionsBox.querySelectorAll("[data-suggest-idx]").forEach((btn) => {
        btn.addEventListener("mousedown", (e) => {
          e.preventDefault();
          const text = state.suggestions[Number(btn.dataset.suggestIdx)];
          els.searchInput.value = text;
          runSearch(text);
        });
      });
    } catch {
      els.suggestionsBox.hidden = true;
    }
  }, 190);
});

els.searchInput.addEventListener("keydown", (e) => {
  if (els.suggestionsBox.hidden || !state.suggestions.length) return;
  if (e.key === "ArrowDown") {
    e.preventDefault();
    state.suggestionIndex = (state.suggestionIndex + 1) % state.suggestions.length;
    updateSuggestionSelection();
  } else if (e.key === "ArrowUp") {
    e.preventDefault();
    state.suggestionIndex =
      state.suggestionIndex <= 0 ? state.suggestions.length - 1 : state.suggestionIndex - 1;
    updateSuggestionSelection();
  } else if (e.key === "Escape") {
    els.suggestionsBox.hidden = true;
  }
});

function updateSuggestionSelection() {
  const opts = els.suggestionsBox.querySelectorAll(".suggestion-option");
  opts.forEach((o, i) => o.classList.toggle("is-selected", i === state.suggestionIndex));
  if (state.suggestionIndex >= 0 && state.suggestions[state.suggestionIndex]) {
    els.searchInput.value = state.suggestions[state.suggestionIndex];
  }
}

els.searchInput.addEventListener("blur", () => {
  setTimeout(() => {
    els.suggestionsBox.hidden = true;
  }, 140);
});

els.searchForm.addEventListener("submit", (e) => {
  e.preventDefault();
  clearTimeout(suggestTimer);
  els.suggestionsBox.hidden = true;
  runSearch(els.searchInput.value);
});

// ---------- Auth Dialog ----------

function stopBrowserOauthPolling() {
  if (state.browserOauthPollTimer !== null) {
    clearInterval(state.browserOauthPollTimer);
    state.browserOauthPollTimer = null;
  }
  state.browserOauthBusy = false;
  if (els.browserOauthActions) els.browserOauthActions.hidden = true;
}

function openExternalAuthUrl(url) {
  if (!url) return;
  if (typeof window.ipc?.postMessage === "function") {
    window.ipc.postMessage(`system:open-url:${url}`);
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

function setGoogleAuthUiState(busy, statusText = "", isError = false, activeMode = "ytm") {
  if (els.googleSigninBtn) els.googleSigninBtn.disabled = busy;
  if (els.browserOauthBtn) els.browserOauthBtn.disabled = busy;

  if (els.browserOauthLabel) {
    els.browserOauthLabel.textContent =
      busy && activeMode === "browser"
        ? statusText || "Waiting for Default Browser..."
        : "Sign in via Default Browser";
  }
  if (els.googleSigninLabel) {
    if (busy && activeMode === "ytm") {
      els.googleSigninLabel.textContent = statusText || "Signing in via Google...";
    } else {
      els.googleSigninLabel.textContent =
        state.library.authStatus.connected && state.library.authStatus.mode === "cookie"
          ? "Switch Google Account"
          : "Sign in via Google";
    }
  }
  if (els.googleAuthStatus) {
    els.googleAuthStatus.hidden = !statusText;
    els.googleAuthStatus.textContent = statusText;
    els.googleAuthStatus.classList.toggle("is-error", Boolean(isError));
  }
}

function openAuthDialog() {
  els.authError.hidden = true;
  els.oauthError.hidden = true;
  if (els.oauthClientSetup && !state.library.authStatus?.oauthConfigured) {
    els.oauthClientSetup.open = false;
  }
  if (state.library.authStatus?.connected && state.library.authStatus?.sessionExpired) {
    setGoogleAuthUiState(
      false,
      "Your Google session expired, so syncing stopped. Click Sign in via Google to reconnect (your local cache stays safe).",
      true
    );
  } else if (!state.browserOauthBusy) {
    setGoogleAuthUiState(false, "");
  }
  openDialogAnimated(els.authDialog);
}

els.saveOauthConfigBtn?.addEventListener("click", async () => {
  const clientId = (els.oauthClientIdInput?.value || "").trim();
  const clientSecret = (els.oauthClientSecretInput?.value || "").trim();
  els.saveOauthConfigBtn.disabled = true;
  try {
    const status = await apiFetch("/api/auth/oauth/config", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        clientId,
        clientSecret: clientSecret || null,
      }),
    });
    state.library.authStatus = status;
    updateAuthUI();
    if (els.oauthClientSecretInput) els.oauthClientSecretInput.value = "";
    if (status.oauthConfigured) {
      if (els.oauthClientSetup) els.oauthClientSetup.open = false;
      setGoogleAuthUiState(false, "Client ID saved locally. Click Sign in via Default Browser to continue.");
      toast("Saved Google Desktop OAuth Client ID locally.");
    } else {
      setGoogleAuthUiState(false, "Cleared saved OAuth Client ID.");
      toast("Cleared OAuth Client ID.");
    }
  } catch (err) {
    setGoogleAuthUiState(false, err.message, true);
  } finally {
    els.saveOauthConfigBtn.disabled = false;
  }
});

els.browserOauthBtn?.addEventListener("click", async () => {
  if (!state.library.authStatus?.oauthConfigured) {
    if (els.oauthClientSetup) els.oauthClientSetup.open = true;
    setGoogleAuthUiState(
      false,
      "Add your Google Desktop OAuth Client ID once below to sign in via your default browser."
    );
    els.oauthClientIdInput?.focus();
    return;
  }

  stopBrowserOauthPolling();
  state.browserOauthBusy = true;
  setGoogleAuthUiState(true, "Opening your default browser...", false, "browser");
  try {
    const res = await apiFetch("/api/auth/oauth/browser-start", { method: "POST" });
    state.browserOauthUrl = res.authUrl || null;
    if (els.browserOauthActions) els.browserOauthActions.hidden = false;
    setGoogleAuthUiState(
      true,
      "Waiting for you to pick your Google account in your default browser...",
      false,
      "browser"
    );

    state.browserOauthPollTimer = setInterval(async () => {
      try {
        const poll = await apiFetch("/api/auth/oauth/browser-status");
        if (poll.status === "syncing") {
          setGoogleAuthUiState(true, "Syncing your YouTube library locally...", false, "browser");
        } else if (poll.status === "done") {
          stopBrowserOauthPolling();
          state.browserOauthUrl = null;
          setGoogleAuthUiState(false, "");
          state.homeShelves = null;
          await refreshLibrary();
          if (els.authDialog.open) closeDialogAnimated(els.authDialog);
          const r = poll.syncReport || {};
          toast(
            `Connected! Synced ${r.likedSynced ?? 0} liked songs and ${r.playlistsSynced ?? 0} playlists.`
          );
          if (state.view === "explore") renderExplore();
        } else if (poll.status === "error") {
          stopBrowserOauthPolling();
          setGoogleAuthUiState(false, poll.error || "Browser sign-in failed.", true);
        } else if (poll.status === "idle") {
          stopBrowserOauthPolling();
          setGoogleAuthUiState(false, "");
        }
      } catch {
        // Keep polling on transient error
      }
    }, 1000);
  } catch (err) {
    stopBrowserOauthPolling();
    setGoogleAuthUiState(false, err.message, true);
  }
});

els.browserOauthReopenBtn?.addEventListener("click", () => {
  openExternalAuthUrl(state.browserOauthUrl);
});

els.browserOauthCancelBtn?.addEventListener("click", async () => {
  stopBrowserOauthPolling();
  state.browserOauthUrl = null;
  await fetch("/api/auth/oauth/browser-cancel", { method: "POST" }).catch(() => {});
  setGoogleAuthUiState(false, "Browser sign-in cancelled.");
});

els.authDialog?.addEventListener("close", () => {
  if (state.browserOauthBusy) {
    stopBrowserOauthPolling();
    state.browserOauthUrl = null;
    fetch("/api/auth/oauth/browser-cancel", { method: "POST" }).catch(() => {});
    setGoogleAuthUiState(false, "");
  }
});

els.googleSigninBtn?.addEventListener("click", () => {
  if (typeof window.ipc?.postMessage === "function") {
    setGoogleAuthUiState(true, "Signing in via Google...", false, "ytm");
    window.ipc.postMessage("auth:google-login");
  } else {
    setGoogleAuthUiState(
      false,
      "Desktop Google Sign-In runs inside the TerminusM app. Use Advanced options below in web mode."
    );
    if (els.advancedAuthDetails) els.advancedAuthDetails.open = true;
  }
});

els.openDataDirBtn?.addEventListener("click", () => {
  window.ipc?.postMessage?.("system:open-data-dir");
});

window.addEventListener("terminusm:auth-progress", (e) => {
  if (e.detail?.stage === "syncing") {
    setGoogleAuthUiState(true, "Syncing your YouTube Music library locally...", false, "ytm");
  }
});

window.addEventListener("terminusm:auth-cancelled", () => {
  setGoogleAuthUiState(false, "");
});

window.addEventListener("terminusm:auth-complete", async (e) => {
  const detail = e.detail || {};
  if (detail.ok) {
    setGoogleAuthUiState(false, "");
    state.homeShelves = null;
    await refreshLibrary();
    closeDialogAnimated(els.authDialog);
    const r = detail.syncReport || {};
    toast(
      `Connected! Synced ${r.likedSynced ?? 0} liked songs and ${r.albumsSynced ?? 0} albums locally.`
    );
    if (state.view === "explore") renderExplore();
  } else {
    setGoogleAuthUiState(false, detail.error || "Google Sign-In failed.", true);
  }
});

window.addEventListener("terminusm:auth-refreshed", async () => {
  state.homeShelves = null;
  await refreshLibrary();
  if (state.view === "explore") renderExplore();
});

els.headerAccountBtn.addEventListener("click", openAuthDialog);
els.headerSyncBtn?.addEventListener("click", () => runSync({ silent: false }));
els.closeAuthDialog.addEventListener("click", () => closeDialogAnimated(els.authDialog));
els.cancelCookieAuth.addEventListener("click", () => closeDialogAnimated(els.authDialog));
els.cancelOauthAuth.addEventListener("click", () => closeDialogAnimated(els.authDialog));
els.authDialog?.addEventListener("click", (e) => {
  if (e.target === els.authDialog) closeDialogAnimated(els.authDialog);
});

els.authTabs.forEach((tab) => {
  tab.addEventListener("click", () => {
    const mode = tab.dataset.authTab;
    els.authTabs.forEach((t) => t.classList.toggle("is-active", t === tab));
    if (els.browserOauthPanel) els.browserOauthPanel.hidden = mode !== "browser";
    els.cookieAuthForm.hidden = mode !== "cookie";
    els.oauthAuthForm.hidden = mode !== "oauth";
  });
});

els.cookieAuthForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  els.authError.hidden = true;
  els.submitCookieAuth.disabled = true;
  els.submitCookieAuth.textContent = "Verifying & Syncing...";
  try {
    const res = await apiFetch("/api/auth/cookie", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ rawInput: els.cookieInput.value }),
    });
    els.cookieInput.value = "";
    state.homeShelves = null;
    await refreshLibrary();
    closeDialogAnimated(els.authDialog);
    const r = res.syncReport;
    toast(`Connected! Synced ${r.likedSynced} liked songs and ${r.albumsSynced} albums.`);
    if (state.view === "explore") renderExplore();
  } catch (err) {
    els.authError.textContent = err.message;
    els.authError.hidden = false;
  } finally {
    els.submitCookieAuth.disabled = false;
    els.submitCookieAuth.textContent = "Connect & Sync";
  }
});

els.oauthAuthForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  els.oauthError.hidden = true;
  els.submitOauthAuth.disabled = true;
  els.submitOauthAuth.textContent = "Verifying & Syncing...";
  try {
    const res = await apiFetch("/api/auth/oauth", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ accessToken: els.oauthInput.value }),
    });
    els.oauthInput.value = "";
    await refreshLibrary();
    closeDialogAnimated(els.authDialog);
    const r = res.syncReport;
    toast(`Connected! Synced ${r.likedSynced} liked tracks and ${r.playlistsSynced} playlists.`);
  } catch (err) {
    els.oauthError.textContent = err.message;
    els.oauthError.hidden = false;
  } finally {
    els.submitOauthAuth.disabled = false;
    els.submitOauthAuth.textContent = "Connect & Sync";
  }
});

els.dialogSyncNowBtn.addEventListener("click", async () => {
  await runSync();
  closeDialogAnimated(els.authDialog);
});

els.dialogDisconnectBtn.addEventListener("click", async () => {
  await apiFetch("/api/auth/disconnect", { method: "POST" });
  state.homeShelves = null;
  await refreshLibrary();
  closeDialogAnimated(els.authDialog);
  toast("Disconnected YouTube account.");
});

// ---------- Mobile Nav Drawer & Controls ----------

function openMobileNav() {
  els.navRail.classList.add("is-open");
  els.navScrim.hidden = false;
}
function closeMobileNav() {
  els.navRail.classList.remove("is-open");
  els.navScrim.hidden = true;
}

els.openNavBtn.addEventListener("click", openMobileNav);
els.closeNavBtn.addEventListener("click", closeMobileNav);
els.navScrim.addEventListener("click", closeMobileNav);

els.navItems.forEach((btn) => {
  btn.addEventListener("click", () => navigate(btn.dataset.nav));
});
els.navBackBtn?.addEventListener("click", () => goHistory(-1));
els.navForwardBtn?.addEventListener("click", () => goHistory(1));

// ---------- Transport Controls & Audio Events ----------

els.playPauseBtn.addEventListener("click", togglePlayPause);
els.nextBtn.addEventListener("click", () => {
  animateTransportNudge(els.nextBtn, 4);
  playNext();
});
els.prevBtn.addEventListener("click", () => {
  animateTransportNudge(els.prevBtn, -4);
  playPrev();
});

els.npCoverWrap?.addEventListener("click", () => toggleStage());
els.transportDock?.querySelector(".dock-inner")?.addEventListener("click", (e) => {
  if (
    e.target.closest(
      "button:not(:disabled), a, input, .seek-track, .volume-control, .transport-buttons, .dsp-pill, .icon-btn, [data-artist], [data-album]"
    )
  ) {
    return;
  }
  if (window.getSelection?.()?.toString()) return;
  toggleStage();
});
els.stageToggleBtn?.addEventListener("click", () => toggleStage());
els.closeStageBtn?.addEventListener("click", () => toggleStage(false));
els.stageLikeBtn?.addEventListener("click", () => {
  const track = getCurrentTrack();
  if (track) toggleLikeTrack(track, els.stageLikeBtn).then(updateStageUI);
});
els.stageDownloadBtn?.addEventListener("click", () => {
  const track = getCurrentTrack();
  if (track) downloadTrackOffline(track, els.stageDownloadBtn).then(updateStageUI);
});
els.stageTabs.forEach((tab) => {
  tab.addEventListener("click", () => {
    state.stageTab = tab.dataset.stageTab;
    els.stageTabs.forEach((t) => t.classList.toggle("is-active", t === tab));
    renderStageNotes();
  });
});

els.npLikeBtn.addEventListener("click", () => {
  const track = getCurrentTrack();
  if (track) toggleLikeTrack(track, els.npLikeBtn);
});

els.npDownloadBtn.addEventListener("click", () => {
  const track = getCurrentTrack();
  if (track) downloadTrackOffline(track, els.npDownloadBtn);
});

function toggleSoundView() {
  if (state.view === "settings" && state.settingsTab === "audio") {
    if (state.historyIndex > 0) goHistory(-1);
    else navigate("explore");
  } else {
    state.settingsTab = "audio";
    navigate("settings", "audio");
  }
}

els.audioDspPill?.addEventListener("click", toggleSoundView);

els.shuffleBtn.addEventListener("click", () => {
  state.shuffle = !state.shuffle;
  state.nextShuffleIndex = -1;
  els.shuffleBtn.setAttribute("aria-pressed", String(state.shuffle));
  els.shuffleBtn.title = state.shuffle ? "Shuffle: On" : "Shuffle: Off";
  animateTransportPulse(els.shuffleBtn);
  prefetchUpcomingTracks();
  syncNextTrackPreload();
  persistPlaybackSession({ force: true });
});

els.repeatBtn.addEventListener("click", () => {
  const order = ["off", "all", "one"];
  state.repeat = order[(order.indexOf(state.repeat) + 1) % order.length];
  els.repeatBtn.setAttribute("aria-pressed", String(state.repeat !== "off"));
  els.repeatBtn.setAttribute("aria-label", `Repeat mode: ${state.repeat}`);
  els.repeatBtn.title = `Repeat: ${state.repeat === "off" ? "Off" : state.repeat === "all" ? "All" : "One"}`;
  els.repeatBadge.hidden = state.repeat !== "one";
  animateTransportPulse(els.repeatBtn);
  syncNextTrackPreload();
  persistPlaybackSession({ force: true });
});

els.studioPanelBtn?.addEventListener("click", () => toggleDrawer(null, "now"));
els.queueToggleBtn.addEventListener("click", () => toggleDrawer(null, "queue"));
els.closeDrawerBtn.addEventListener("click", () => {
  toggleDrawer(false);
  if (els.studioPanelBtn) animateTransportPulse(els.studioPanelBtn);
});

els.drawerTabs.forEach((tab) => {
  tab.addEventListener("click", () => {
    const nextTab = tab.dataset.drawerTab;
    if (state.drawerTab === nextTab) return;
    state.drawerTab = nextTab;
    syncDrawerTabsUI();
    renderDrawer();
    animateSubpanelEnter(els.drawerBody);
  });
});

// Volume (post-limiter perceptual curve)
function clampVolume(val) {
  const n = Number(val);
  return Number.isFinite(n) ? Math.max(0, Math.min(1, n)) : 0.85;
}

function applyMasterVolume(sliderVal, muted = isNativeEngine() ? nativeState.muted : els.audio.muted, immediate = false) {
  const v = clampVolume(sliderVal);
  try {
    localStorage.setItem("terminusm_volume", String(v));
  } catch {
    // Ignore storage quota errors
  }
  nativeState.muted = Boolean(muted);
  if (isNativeEngine()) {
    dsp.masterVolume = v;
    dsp.masterMuted = Boolean(muted);
    enginePost("/api/engine/volume", { volume: v, muted: Boolean(muted) });
    els.audio.muted = Boolean(muted);
  } else if (dsp.ctx) {
    els.audio.volume = 1.0;
    els.audio.muted = Boolean(muted);
    dsp.setMasterVolume(v, muted, immediate);
  } else {
    els.audio.volume = v <= 0 ? 0 : Math.pow(v, 1.85);
    els.audio.muted = Boolean(muted);
    dsp.masterVolume = v;
    dsp.masterMuted = Boolean(muted);
  }
  updateMuteIcons();
}

const savedVolumeRaw = (() => {
  try {
    return localStorage.getItem("terminusm_volume");
  } catch {
    return null;
  }
})();
const initialVolume = savedVolumeRaw !== null ? clampVolume(savedVolumeRaw) : clampVolume(els.volumeSlider.value);
els.volumeSlider.value = String(initialVolume);
applyMasterVolume(initialVolume, false, true);

els.volumeSlider.addEventListener("input", () => {
  const v = clampVolume(els.volumeSlider.value);
  applyMasterVolume(v, v === 0, false);
});

els.muteBtn.addEventListener("click", () => {
  const curMuted = isNativeEngine() ? nativeState.muted : els.audio.muted;
  applyMasterVolume(Number(els.volumeSlider.value), !curMuted, false);
});

function updateMuteIcons() {
  const curMuted = isNativeEngine() ? nativeState.muted : els.audio.muted;
  const muted = curMuted || Number(els.volumeSlider.value) === 0;
  setSvgVisible(els.muteBtn.querySelector(".vol-on"), !muted);
  setSvgVisible(els.muteBtn.querySelector(".vol-off"), muted);
}

// Seek Bar
function previewSeekFraction(frac) {
  const clamped = Math.max(0, Math.min(1, frac));
  const pct = `${(clamped * 100).toFixed(2)}%`;
  els.seekFill.style.width = pct;
  els.seekThumb.style.left = pct;
  els.seekTrack.setAttribute("aria-valuenow", String(Math.round(clamped * 100)));
  const dur = state.restoredSession ? state.pendingResumeDuration : getPlaybackDuration();
  if (Number.isFinite(dur) && dur > 0) {
    els.timeElapsed.textContent = formatTime(clamped * dur);
  }
}

function seekToFraction(frac) {
  const clamped = Math.max(0, Math.min(1, frac));
  if (state.restoredSession) {
    if (state.pendingResumeDuration <= 0) return;
    state.pendingResumeTime = clamped * state.pendingResumeDuration;
    previewSeekFraction(clamped);
    persistPlaybackSession({ force: true });
    return;
  }
  const dur = getPlaybackDuration();
  if (!Number.isFinite(dur) || dur <= 0) return;
  seekPlayback(clamped * dur);
  previewSeekFraction(clamped);
  persistPlaybackSession({ force: true });
}

els.seekTrack.addEventListener("pointerdown", (e) => {
  state.isSeeking = true;
  els.seekTrack.classList.add("is-seeking");
  const rect = els.seekTrack.getBoundingClientRect();
  const frac = Math.max(0, Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)));
  state.pendingSeekFraction = frac;
  previewSeekFraction(frac);
});

window.addEventListener("pointermove", (e) => {
  if (!state.isSeeking) return;
  const rect = els.seekTrack.getBoundingClientRect();
  const frac = Math.max(0, Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)));
  state.pendingSeekFraction = frac;
  previewSeekFraction(frac);
});

const finishSeekDrag = () => {
  if (!state.isSeeking) return;
  const frac = state.pendingSeekFraction;
  state.isSeeking = false;
  state.pendingSeekFraction = null;
  els.seekTrack.classList.remove("is-seeking");
  if (frac !== null) {
    seekToFraction(frac);
  }
};

window.addEventListener("pointerup", finishSeekDrag);
window.addEventListener("pointercancel", finishSeekDrag);

els.seekTrack.addEventListener("keydown", (e) => {
  if (e.key === "ArrowRight") {
    e.preventDefault();
    seekPlayback(Math.min(getPlaybackDuration() || 0, getPlaybackTime() + 5));
  } else if (e.key === "ArrowLeft") {
    e.preventDefault();
    seekPlayback(Math.max(0, getPlaybackTime() - 5));
  }
});

els.audio.addEventListener("timeupdate", () => {
  if (state.isSeeking) return;
  const dur = els.audio.duration;
  const cur = els.audio.currentTime;
  els.timeElapsed.textContent = formatTime(cur);
  if (Number.isFinite(dur) && dur > 0) {
    els.timeTotal.textContent = formatTime(dur);
    const pct = (cur / dur) * 100;
    els.seekFill.style.width = `${pct.toFixed(2)}%`;
    els.seekThumb.style.left = `${pct.toFixed(2)}%`;
    els.seekTrack.setAttribute("aria-valuenow", String(Math.round(pct)));
    if ("mediaSession" in navigator && typeof navigator.mediaSession.setPositionState === "function") {
      try {
        navigator.mediaSession.setPositionState({
          duration: dur,
          playbackRate: els.audio.playbackRate || 1,
          position: Math.min(cur, dur),
        });
      } catch {
        // Ignore transient position-state updates
      }
    }
    persistPlaybackSession({ force: false });
    maybeReportPlayProgress(cur, dur);
  }
});

els.audio.addEventListener("ended", () => {
  dsp.scheduleIdleSuspend(5000);
  playNext();
});
els.audio.addEventListener("pause", () => {
  dsp.scheduleIdleSuspend(5000);
  if (!state.isBuffering) setPlayingState(false);
  persistPlaybackSession({ force: true });
});
els.audio.addEventListener("play", () => {
  dsp.resumeIfNeeded();
  if (!state.isBuffering) setPlayingState(true);
});
els.audio.addEventListener("playing", () => {
  setBufferingState(false);
  setPlayingState(true);
});
els.audio.addEventListener("seeked", () => {
  dsp.notifySeek();
});
els.audio.addEventListener("canplay", () => {
  if (!els.audio.paused) {
    setBufferingState(false);
    setPlayingState(true);
  }
});

// MediaSession handlers
if ("mediaSession" in navigator) {
  navigator.mediaSession.setActionHandler("play", () => togglePlayPause());
  navigator.mediaSession.setActionHandler("pause", () => togglePlayPause());
  navigator.mediaSession.setActionHandler("nexttrack", playNext);
  navigator.mediaSession.setActionHandler("previoustrack", playPrev);
}

window.addEventListener("terminusm:tray-cmd", (e) => {
  wakeNativeEnginePoller(false);
  const cmd = e.detail;
  if (cmd === "toggle") togglePlayPause();
  else if (cmd === "play") {
    if (isPlaybackPaused()) togglePlayPause();
  } else if (cmd === "pause") {
    if (!isPlaybackPaused()) togglePlayPause();
  } else if (cmd === "next") playNext();
  else if (cmd === "prev") playPrev();
});

// Global Keyboard Shortcuts
window.addEventListener("keydown", (e) => {
  const tag = document.activeElement?.tagName;
  const inInput = tag === "INPUT" || tag === "TEXTAREA";

  if (e.ctrlKey && e.altKey && e.key === "0") {
    e.preventDefault();
    state.themeDraft = null;
    const promise = themeManager.resetToDefault();
    if (state.view === "settings" && state.settingsTab === "themes") {
      renderThemesTab();
      const card = els.viewRoot.querySelector('[data-theme-card="obsidian-amber"]');
      if (card) animateThemeCardPop(card);
    }
    promise.then(() => toast("Reset to Obsidian Amber default theme."));
    return;
  }
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    els.searchInput.focus();
    els.searchInput.select();
    return;
  }
  if (inInput) return;

  if (e.key === "/") {
    e.preventDefault();
    els.searchInput.focus();
  } else if (e.key === "Escape" && state.stageOpen) {
    toggleStage(false);
  } else if (e.code === "Space") {
    e.preventDefault();
    togglePlayPause();
  } else if (e.key.toLowerCase() === "q") {
    toggleDrawer();
  } else if (e.key.toLowerCase() === "s") {
    toggleSoundView();
  } else if (e.key.toLowerCase() === "f") {
    toggleStage();
  } else if (e.key.toLowerCase() === "l") {
    const track = getCurrentTrack();
    if (track) toggleLikeTrack(track, els.npLikeBtn);
  } else if (e.key === "ArrowRight") {
    const dur = getPlaybackDuration();
    if (Number.isFinite(dur) && dur > 0) {
      seekPlayback(Math.min(dur, getPlaybackTime() + 5));
      persistPlaybackSession({ force: true });
    }
  } else if (e.key === "ArrowLeft") {
    seekPlayback(Math.max(0, getPlaybackTime() - 5));
    persistPlaybackSession({ force: true });
  }
});

// ---------- Boot & Auto-Sync ----------

window.addEventListener("focus", () => {
  maybeAutoSync(180_000);
  refreshDetectedOutputDevice();
});
window.addEventListener("pagehide", () => persistPlaybackSession({ force: true, beacon: true }));
window.addEventListener("beforeunload", () => persistPlaybackSession({ force: true, beacon: true }));
document.addEventListener("visibilitychange", () => {
  if (document.hidden) {
    stopSoundMeterLoop();
    scheduleNativeEnginePoll();
    persistPlaybackSession({ force: true, beacon: true });
  } else {
    wakeNativeEnginePoller(true);
    if (state.view === "settings" && state.settingsTab === "audio") {
      startSoundMeterLoop();
    }
    maybeAutoSync(180_000);
  }
});
setInterval(() => {
  if (document.hidden && isPlaybackPaused()) return;
  maybeAutoSync(240_000);
}, 300_000);

let marqueeResizeTimer = null;
window.addEventListener("resize", () => {
  if (window.innerWidth < 1080 && state.drawerOpen) {
    toggleDrawer(false);
  }
  clearTimeout(marqueeResizeTimer);
  marqueeResizeTimer = setTimeout(() => {
    syncMarqueeText(els.npTitleWrap);
    syncMarqueeText(document.getElementById("studio-title-wrap"));
    if (state.drawerOpen) railSpectrum.resize();
  }, 150);
});

els.workspace?.addEventListener("click", () => {
  if (window.innerWidth < 1080 && state.drawerOpen) {
    toggleDrawer(false);
  }
});

(async function boot() {
  initDesktopWindowControls();
  updateHistoryButtons();
  refreshDspPill();
  if (state.drawerOpen) {
    els.sideDrawer.hidden = false;
    syncStudioDockButtons();
    renderDrawer();
  } else {
    els.sideDrawer.hidden = true;
    syncStudioDockButtons();
  }
  playLaunchIntro();
  await Promise.all([
    themeManager.loadFromServer(),
    refreshDetectedOutputDevice(),
    refreshLibrary(),
    renderExplore(),
    restorePlaybackSession(),
  ]);
  if (state.drawerOpen) renderDrawer();
  if (isNativeEngine()) {
    dsp.syncToNativeEngine(true);
    scheduleNativeEnginePoll();
  }
  maybeAutoSync(120_000);
  setTimeout(maybeAutoCheckUpdatesOnStartup, 4000);
})();
