use crate::audio::decoder::{AudioTrackDecoder, DecodeStep, HybridMediaSource, OptionalResampler};
use crate::audio::device::detect_default_output_device;
use crate::audio::dsp::RustAudioDsp;
use crate::audio::output::{WasapiMode, WasapiOutput};
use crate::audio::prescan::{prescan_local_file, PRESCAN_SCHEMA_VERSION};
use crate::db::Database;
use crate::models::{
    AuthMode, EngineDspConfig, EnginePlayRequest, EngineStateSnapshot, TrackAcousticFingerprint,
};
use crate::ytmusic::stream::{AudioSource, StreamResolver};
use ringbuf::traits::{Observer, Producer, Split};
use ringbuf::HeapRb;
use std::fs::File;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use symphonia::core::io::MediaSource;

const RINGBUF_CAPACITY_FRAMES: usize = 16_384; // ~341ms stereo @ 48 kHz max capacity
const TARGET_RINGBUF_MS: usize = 110;
const ENGINE_DEEP_IDLE_AFTER: Duration = Duration::from_secs(30);
const DEFAULT_CROSSFADE_SEC: f64 = 3.0;
const MAX_CROSSFADE_SEC: f64 = 8.0;

pub fn target_ringbuf_frames(out_rate: u32) -> usize {
    let desired = ((out_rate.max(8000) as usize) * TARGET_RINGBUF_MS) / 1000;
    desired.clamp(2_400, RINGBUF_CAPACITY_FRAMES.saturating_sub(2_048))
}

pub fn equal_power_gains(t: f64) -> (f32, f32) {
    let u = t.clamp(0.0, 1.0);
    // S-curve equal-power law: preserves g_out^2 + g_in^2 == 1.0 with zero slope at t=0 and t=1.
    let s = 0.5 - 0.5 * (u * std::f64::consts::PI).cos();
    ((1.0 - s).sqrt() as f32, s.sqrt() as f32)
}

enum EngineCommand {
    Play(EnginePlayRequest),
    Pause,
    Resume,
    Stop,
    Seek(f64),
    Volume { volume: f64, muted: bool },
    Dsp(Box<EngineDspConfig>),
    WasapiMode(WasapiMode),
    Loudness { video_id: String, loudness_db: f64 },
    SetCrossfade(f64),
    PreloadNext(Option<EnginePlayRequest>),
    EnterIdleTrim,
    Shutdown,
}

struct PreloadResult {
    gen: u64,
    req: EnginePlayRequest,
    result: Result<AudioTrackDecoder, String>,
}

struct PrescanResult {
    sig: TrackAcousticFingerprint,
}

fn spawn_prescan_thread(
    video_id: String,
    path: std::path::PathBuf,
    tx: Sender<PrescanResult>,
) {
    let _ = std::thread::Builder::new()
        .name("terminusm-prescan".to_string())
        .spawn(move || {
            if let Ok(sig) = prescan_local_file(&video_id, &path) {
                let _ = tx.send(PrescanResult { sig });
            }
        });
}

struct PreloadedTrack {
    req: EnginePlayRequest,
    decoder: AudioTrackDecoder,
    resampler: OptionalResampler,
}

struct ActiveCrossfade {
    incoming_req: EnginePlayRequest,
    incoming_dec: AudioTrackDecoder,
    incoming_resampler: OptionalResampler,
    incoming_raw: Vec<f32>,
    incoming_resampled: Vec<f32>,
    incoming_pcm: Vec<f32>,
    incoming_offset: usize,
    incoming_frames_read: u64,
    frames_mixed: u64,
    total_frames: u64,
    incoming_eof: bool,
}

impl ActiveCrossfade {
    fn from_preloaded(pre: PreloadedTrack, out_rate: u32, crossfade_sec: f64) -> Self {
        let total_frames = ((crossfade_sec * out_rate.max(8000) as f64).round() as u64).max(1);
        let mut xf = Self {
            incoming_req: pre.req,
            incoming_dec: pre.decoder,
            incoming_resampler: pre.resampler,
            incoming_raw: Vec::with_capacity(11_520),
            incoming_resampled: Vec::with_capacity(11_520),
            incoming_pcm: Vec::with_capacity(16_384),
            incoming_offset: 0,
            incoming_frames_read: 0,
            frames_mixed: 0,
            total_frames,
            incoming_eof: false,
        };
        xf.trim_leading_silence(out_rate);
        xf
    }

    fn trim_leading_silence(&mut self, out_rate: u32) {
        const SILENCE_THRESH: f32 = 0.004; // ~ -48 dBFS
        let max_trim_frames = (out_rate.max(8000) as f64 * 1.5) as u64;
        let mut trimmed: u64 = 0;
        while trimmed < max_trim_frames && !self.incoming_eof {
            self.fill_incoming(2048);
            if self.incoming_offset + 1 >= self.incoming_pcm.len() {
                break;
            }
            let mut found_audio = false;
            while self.incoming_offset + 1 < self.incoming_pcm.len() && trimmed < max_trim_frames {
                let l = self.incoming_pcm[self.incoming_offset].abs();
                let r = self.incoming_pcm[self.incoming_offset + 1].abs();
                if l >= SILENCE_THRESH || r >= SILENCE_THRESH {
                    found_audio = true;
                    break;
                }
                self.incoming_offset += 2;
                self.incoming_frames_read += 1;
                trimmed += 1;
            }
            if found_audio {
                break;
            }
        }
    }

    fn fill_incoming(&mut self, needed_floats: usize) {
        if self.incoming_offset >= self.incoming_pcm.len() {
            self.incoming_pcm.clear();
            self.incoming_offset = 0;
        } else if self.incoming_offset >= 4096 {
            self.incoming_pcm.drain(0..self.incoming_offset);
            self.incoming_offset = 0;
        }
        while !self.incoming_eof && (self.incoming_pcm.len() - self.incoming_offset) < needed_floats {
            match self.incoming_dec.decode_next_stereo(&mut self.incoming_raw) {
                Ok(DecodeStep::Samples(n)) if n > 0 => {
                    self.incoming_resampler
                        .process_stereo(&self.incoming_raw, &mut self.incoming_resampled);
                    if !self.incoming_resampled.is_empty() {
                        self.incoming_pcm.extend_from_slice(&self.incoming_resampled);
                    }
                }
                Ok(DecodeStep::Samples(_)) => {}
                Ok(DecodeStep::Eof) | Err(_) => {
                    self.incoming_eof = true;
                    break;
                }
            }
        }
    }
}

pub struct NativeAudioEngine {
    cmd_tx: Sender<EngineCommand>,
    snapshot: Arc<RwLock<EngineStateSnapshot>>,
    cancel_flag: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl NativeAudioEngine {
    pub fn new(
        stream_resolver: Arc<StreamResolver>,
        db: Arc<Database>,
        rt: tokio::runtime::Handle,
    ) -> Self {
        let dev = detect_default_output_device();
        let initial_snapshot = EngineStateSnapshot {
            available: cfg!(windows),
            device_name: dev.device_name,
            form_factor: dev.form_factor,
            endpoint_id: dev.endpoint_id,
            connection_type: dev.connection_type,
            hardware_vendor: dev.hardware_vendor,
            apo_vendors: dev.apo_vendors,
            sysfx_enabled: dev.sysfx_enabled,
            ..Default::default()
        };
        let snapshot = Arc::new(RwLock::new(initial_snapshot));
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let (cmd_tx, cmd_rx) = mpsc::channel();

        let snap_c = Arc::clone(&snapshot);
        let cancel_c = Arc::clone(&cancel_flag);
        let thread = std::thread::Builder::new()
            .name("terminusm-engine".to_string())
            .spawn(move || {
                run_engine_worker(cmd_rx, snap_c, cancel_c, stream_resolver, db, rt);
            })
            .expect("spawn native audio engine thread");

        Self {
            cmd_tx,
            snapshot,
            cancel_flag,
            thread: Mutex::new(Some(thread)),
        }
    }

    pub fn snapshot(&self) -> EngineStateSnapshot {
        self.snapshot
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn play(&self, req: EnginePlayRequest) {
        self.cancel_flag.store(true, Ordering::Release);
        let _ = self.cmd_tx.send(EngineCommand::Play(req));
    }

    pub fn pause(&self) {
        let _ = self.cmd_tx.send(EngineCommand::Pause);
    }

    pub fn resume(&self) {
        let _ = self.cmd_tx.send(EngineCommand::Resume);
    }

    pub fn stop(&self) {
        self.cancel_flag.store(true, Ordering::Release);
        let _ = self.cmd_tx.send(EngineCommand::Stop);
    }

    pub fn seek(&self, pos_sec: f64) {
        let _ = self.cmd_tx.send(EngineCommand::Seek(pos_sec));
    }

    pub fn set_volume(&self, volume: f64, muted: bool) {
        let _ = self.cmd_tx.send(EngineCommand::Volume { volume, muted });
    }

    pub fn set_dsp(&self, cfg: EngineDspConfig) {
        let _ = self.cmd_tx.send(EngineCommand::Dsp(Box::new(cfg)));
    }

    pub fn set_wasapi_mode(&self, mode_str: &str) {
        let mode = WasapiMode::from_str_mode(mode_str);
        let _ = self.cmd_tx.send(EngineCommand::WasapiMode(mode));
    }

    pub fn set_loudness(&self, video_id: String, loudness_db: f64) {
        let _ = self.cmd_tx.send(EngineCommand::Loudness {
            video_id,
            loudness_db,
        });
    }

    pub fn set_crossfade_sec(&self, seconds: f64) {
        let _ = self.cmd_tx.send(EngineCommand::SetCrossfade(seconds));
    }

    pub fn preload_next(&self, req: Option<EnginePlayRequest>) {
        let _ = self.cmd_tx.send(EngineCommand::PreloadNext(req));
    }

    pub fn enter_idle_trim(&self) {
        let _ = self.cmd_tx.send(EngineCommand::EnterIdleTrim);
    }

    pub fn is_active_playback(&self) -> bool {
        self.snapshot
            .read()
            .map(|g| g.playing || g.buffering)
            .unwrap_or(false)
    }

    pub fn shutdown(&self) {
        self.cancel_flag.store(true, Ordering::Release);
        let _ = self.cmd_tx.send(EngineCommand::Shutdown);
        if let Ok(mut g) = self.thread.lock() {
            if let Some(handle) = g.take() {
                let deadline = Instant::now() + Duration::from_millis(600);
                while !handle.is_finished() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(10));
                }
                if handle.is_finished() {
                    let _ = handle.join();
                } else {
                    tracing::warn!("Audio engine thread did not stop within 600ms; detaching on exit");
                }
            }
        }
    }
}

impl Drop for NativeAudioEngine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn cookie_from_db(db: &Database) -> Option<String> {
    db.load_auth()
        .ok()
        .filter(|a| a.mode == AuthMode::Cookie)
        .and_then(|a| a.cookie_header)
}

fn open_track_decoder(
    req: &EnginePlayRequest,
    resolver: &Arc<StreamResolver>,
    db: &Database,
    rt: &tokio::runtime::Handle,
    cancel: &Arc<AtomicBool>,
) -> Result<AudioTrackDecoder, String> {
    let cookie = cookie_from_db(db);
    let source = rt.block_on(async {
        let fut = resolver.resolve_audio_for_range(&req.video_id, 0, cookie.as_deref());
        tokio::pin!(fut);
        let mut ticker = tokio::time::interval(Duration::from_millis(60));
        loop {
            tokio::select! {
                r = &mut fut => break Some(r),
                _ = ticker.tick() => {
                    if cancel.load(Ordering::Acquire) {
                        break None;
                    }
                }
            }
        }
    });

    let audio_src = match source {
        Some(Ok(src)) => src,
        Some(Err(e)) => return Err(e),
        None => return Err("playback canceled".to_string()),
    };

    let (media_src, ext_hint): (Box<dyn MediaSource>, Option<String>) = match audio_src {
        AudioSource::LocalFile(cached) => {
            let file = File::open(&cached.path).map_err(|e| format!("Open audio file: {e}"))?;
            let ext = cached
                .path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_string);
            let hybrid = HybridMediaSource::local(file).map_err(|e| e.to_string())?;
            (Box::new(hybrid), ext)
        }
        AudioSource::FastStart(fast) => {
            let ext = if !fast.meta.container.is_empty() {
                Some(fast.meta.container.clone())
            } else {
                Some("webm".to_string())
            };
            let hybrid = HybridMediaSource::hybrid(
                fast,
                Arc::clone(resolver),
                rt.clone(),
                req.video_id.clone(),
                cookie,
                Arc::clone(cancel),
            );
            (Box::new(hybrid), ext)
        }
    };

    AudioTrackDecoder::open(media_src, ext_hint.as_deref())
}

fn compute_playback_position_sec(
    position_base_sec: f64,
    position_frames_pushed: u64,
    rb_frames: f64,
    out_rate: u32,
    duration_sec: f64,
) -> f64 {
    let sr = out_rate.max(8000) as f64;
    let pushed_sec = position_frames_pushed as f64 / sr;
    let played_sec = (position_base_sec + pushed_sec - rb_frames / sr).max(0.0);
    if duration_sec > 0.0 {
        played_sec.min(duration_sec)
    } else {
        played_sec
    }
}

fn run_engine_worker(
    cmd_rx: Receiver<EngineCommand>,
    snapshot: Arc<RwLock<EngineStateSnapshot>>,
    cancel_flag: Arc<AtomicBool>,
    resolver: Arc<StreamResolver>,
    db: Arc<Database>,
    rt: tokio::runtime::Handle,
) {
    let rb = HeapRb::<f32>::new(RINGBUF_CAPACITY_FRAMES * 2);
    let (mut prod, cons) = rb.split();
    let mut output = WasapiOutput::spawn(cons, WasapiMode::Shared);

    let mut last_reconfig_gen = output.reconfig_gen();
    let mut out_status = output.status();
    let mut out_rate = out_status.sample_rate.max(8000);
    let mut dsp = RustAudioDsp::new(out_rate, &out_status.form_factor);

    let mut decoder: Option<AudioTrackDecoder> = None;
    let mut resampler = OptionalResampler::PassThrough;
    let mut current_video_id: Option<String> = None;
    let mut playing = false;
    let mut buffering = false;
    let mut play_seq: u64 = 0;
    let mut ended_seq: u64 = 0;
    let mut auto_transition_seq: u64 = 0;
    let mut crossfade_sec: f64 = DEFAULT_CROSSFADE_SEC;
    let mut position_frames_pushed: u64 = 0;
    let mut position_base_sec: f64 = 0.0;
    let mut duration_sec: f64 = 0.0;
    let mut last_error: Option<String> = None;
    let mut raw_pcm = Vec::<f32>::with_capacity(11_520);
    let mut resampled_pcm = Vec::<f32>::with_capacity(11_520);
    let mut pending_pcm = Vec::<f32>::with_capacity(11_520);
    let mut pending_offset = 0usize;
    let mut last_snap_push = Instant::now();
    let mut track_eof = false;
    let mut eof_drain_deadline: Option<Instant> = None;

    let (preload_tx, preload_rx) = mpsc::channel::<PreloadResult>();
    let (prescan_tx, prescan_rx) = mpsc::channel::<PrescanResult>();
    let mut prescan_in_flight_vid: Option<String> = None;
    let mut preload_gen: u64 = 0;
    let mut preload_cancel = Arc::new(AtomicBool::new(false));
    let mut preload_in_flight = false;
    let mut queued_next: Option<EnginePlayRequest> = None;
    let mut preloaded_next: Option<PreloadedTrack> = None;
    let mut active_xfade: Option<ActiveCrossfade> = None;
    let mut outro_silent_frames: u64 = 0;
    let mut idle_since: Option<Instant> = None;
    let mut deep_idle_trimmed = false;

    #[allow(clippy::too_many_arguments)]
    let publish_snapshot = |snap_lock: &Arc<RwLock<EngineStateSnapshot>>,
                            dsp: &mut RustAudioDsp,
                            out: &WasapiOutput,
                            prod: &ringbuf::HeapProd<f32>,
                            current_video_id: &Option<String>,
                            playing: bool,
                            buffering: bool,
                            play_seq: u64,
                            ended_seq: u64,
                            auto_transition_seq: u64,
                            crossfade_sec: f64,
                            position_base_sec: f64,
                            position_frames_pushed: u64,
                            duration_sec: f64,
                            out_rate: u32,
                            last_error: &Option<String>| {
        let st = out.status();
        let rb_frames = prod.occupied_len() as f64 / 2.0;
        let pos_sec = compute_playback_position_sec(
            position_base_sec,
            position_frames_pushed,
            rb_frames,
            out_rate,
            duration_sec,
        );
        let (tp_db, red_db) = dsp.take_meter();
        let (enh_active, mud_db, voc_db, sib_db) = dsp.enhancement_telemetry();
        let spatial_active = dsp.spatial_active_label().to_string();
        let (apo_yield_active, apo_yield_spatial, apo_yield_eq, apo_yield_vendor, apo_yield_reason) =
            dsp.apo_yield_telemetry();
        if let Ok(mut g) = snap_lock.write() {
            g.available = cfg!(windows);
            g.playing = playing;
            g.buffering = buffering;
            g.play_seq = play_seq;
            g.ended_seq = ended_seq;
            g.auto_transition_seq = auto_transition_seq;
            g.crossfade_sec = crossfade_sec;
            g.video_id = current_video_id.clone();
            g.position_sec = pos_sec;
            g.duration_sec = duration_sec;
            g.wasapi_mode_requested = st.requested_mode;
            g.wasapi_mode_active = st.active_mode;
            g.output_sample_rate = st.sample_rate;
            g.output_bit_depth = st.bit_depth;
            g.output_is_float = st.is_float;
            g.device_name = st.device_name;
            g.form_factor = st.form_factor;
            g.status_note = st.fallback_note;
            g.raw_stream_active = st.raw_stream_active;
            g.windows_effects_active = st.windows_effects_active;
            g.endpoint_id = st.endpoint_id;
            g.connection_type = st.connection_type;
            g.hardware_vendor = st.hardware_vendor;
            g.apo_vendors = st.apo_vendors;
            g.sysfx_enabled = st.sysfx_enabled;
            g.windows_effect_types = st.windows_effect_types;
            g.apo_yield_active = apo_yield_active;
            g.apo_yield_spatial = apo_yield_spatial;
            g.apo_yield_eq = apo_yield_eq;
            g.apo_yield_vendor = apo_yield_vendor;
            g.apo_yield_reason = apo_yield_reason;
            g.prescan_source = dsp.prescan_source().map(str::to_string);
            g.measured_lufs = dsp.measured_lufs();
            g.enhancement_active = enh_active;
            g.spatial_active = spatial_active;
            g.dyn_eq_mud_db = mud_db;
            g.dyn_eq_vocal_db = voc_db;
            g.dyn_eq_sibilance_db = sib_db;
            g.dsp_engine_style = dsp.dsp_engine_style().to_string();
            g.autoeq_active = dsp.autoeq_active();
            g.true_peak_db = tp_db;
            g.reduction_db = red_db;
            g.auto_headroom_db = dsp.auto_headroom_db();
            g.auto_profile = dsp.active_auto_profile().cloned();
            g.spectrum = dsp.spectrum_snapshot();
            g.error = last_error.clone();
        }
    };

    loop {
        // Collect finished background acoustic prescan results non-blockingly
        while let Ok(res) = prescan_rx.try_recv() {
            let _ = db.save_track_signature(&res.sig);
            if prescan_in_flight_vid.as_deref() == Some(res.sig.video_id.as_str()) {
                prescan_in_flight_vid = None;
            }
            if current_video_id.as_deref() == Some(res.sig.video_id.as_str()) {
                dsp.seed_prescan_signature(&res.sig, "prescan", false);
            }
        }

        // Collect finished background preload results non-blockingly
        while let Ok(res) = preload_rx.try_recv() {
            if res.gen != preload_gen {
                continue;
            }
            preload_in_flight = false;
            if let Ok(mut dec) = res.result {
                if dec.duration_sec() <= 0.0 {
                    if let Some(hint) = res
                        .req
                        .duration_hint_sec
                        .filter(|v| v.is_finite() && *v > 0.0)
                    {
                        dec.set_duration_fallback(hint);
                    }
                }
                let next_resampler = OptionalResampler::new(dec.sample_rate(), out_rate)
                    .unwrap_or(OptionalResampler::PassThrough);
                preloaded_next = Some(PreloadedTrack {
                    req: res.req,
                    decoder: dec,
                    resampler: next_resampler,
                });
            } else {
                preloaded_next = None;
            }
        }

        // Drain pending commands non-blockingly when actively decoding, slow-poll during idle grace,
        // and block with zero wakeups once deep-idle is entered.
        let completely_idle = !playing
            && !buffering
            && !preload_in_flight
            && prescan_in_flight_vid.is_none();
        if !completely_idle {
            idle_since = None;
            deep_idle_trimmed = false;
        }
        let cmd_opt = if playing && decoder.is_some() {
            match cmd_rx.try_recv() {
                Ok(c) => Some(c),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(EngineCommand::Shutdown),
            }
        } else if completely_idle {
            let started = *idle_since.get_or_insert_with(Instant::now);
            if started.elapsed() >= ENGINE_DEEP_IDLE_AFTER {
                if !deep_idle_trimmed {
                    raw_pcm.clear();
                    raw_pcm.shrink_to(0);
                    resampled_pcm.clear();
                    resampled_pcm.shrink_to(0);
                    if pending_offset >= pending_pcm.len() {
                        pending_pcm.clear();
                        pending_pcm.shrink_to(0);
                        pending_offset = 0;
                    }
                    preloaded_next = None;
                    publish_snapshot(
                        &snapshot,
                        &mut dsp,
                        &output,
                        &prod,
                        &current_video_id,
                        playing,
                        buffering,
                        play_seq,
                        ended_seq,
                        auto_transition_seq,
                        crossfade_sec,
                        position_base_sec,
                        position_frames_pushed,
                        duration_sec,
                        out_rate,
                        &last_error,
                    );
                    deep_idle_trimmed = true;
                }
                match cmd_rx.recv() {
                    Ok(c) => Some(c),
                    Err(_) => Some(EngineCommand::Shutdown),
                }
            } else {
                let out_mode = output.status().active_mode;
                let snap_mode = snapshot
                    .read()
                    .map(|g| g.wasapi_mode_active.clone())
                    .unwrap_or_default();
                if out_mode != snap_mode {
                    match cmd_rx.try_recv() {
                        Ok(c) => Some(c),
                        Err(TryRecvError::Empty) => None,
                        Err(TryRecvError::Disconnected) => Some(EngineCommand::Shutdown),
                    }
                } else {
                    let wait_ms = if out_mode != "idle" { 25 } else { 250 };
                    match cmd_rx.recv_timeout(Duration::from_millis(wait_ms)) {
                        Ok(c) => Some(c),
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(mpsc::RecvTimeoutError::Disconnected) => Some(EngineCommand::Shutdown),
                    }
                }
            }
        } else {
            match cmd_rx.recv_timeout(Duration::from_millis(60)) {
                Ok(c) => Some(c),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => Some(EngineCommand::Shutdown),
            }
        };

        if let Some(cmd) = cmd_opt {
            match cmd {
                EngineCommand::Shutdown => {
                    preload_cancel.store(true, Ordering::Release);
                    output.shutdown();
                    break;
                }
                EngineCommand::Play(req) => {
                    cancel_flag.store(false, Ordering::Release);
                    preload_cancel.store(true, Ordering::Release);
                    preload_gen = preload_gen.wrapping_add(1);
                    preload_cancel = Arc::new(AtomicBool::new(false));
                    preload_in_flight = false;
                    queued_next = None;
                    preloaded_next = None;
                    active_xfade = None;
                    outro_silent_frames = 0;

                    // Clear old ring buffer safely before starting the new track
                    output.set_active(false);
                    output.request_flush();
                    pending_pcm.clear();
                    pending_offset = 0;
                    decoder = None;
                    track_eof = false;
                    eof_drain_deadline = None;
                    last_error = None;
                    current_video_id = Some(req.video_id.clone());
                    play_seq = req.play_seq;
                    buffering = true;
                    playing = false;
                    position_base_sec = req.resume_at.max(0.0);
                    position_frames_pushed = 0;
                    duration_sec = req.duration_hint_sec.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(0.0);
                    prescan_in_flight_vid = None;
                    dsp.notify_track(req.title.clone(), req.artist.clone(), req.loudness_db);
                    if let Ok(Some(cached_sig)) =
                        db.load_track_signature(&req.video_id, PRESCAN_SCHEMA_VERSION)
                    {
                        dsp.seed_prescan_signature(&cached_sig, "cache", true);
                    }

                    publish_snapshot(
                        &snapshot,
                        &mut dsp,
                        &output,
                        &prod,
                        &current_video_id,
                        false,
                        true,
                        play_seq,
                        ended_seq,
                        auto_transition_seq,
                        crossfade_sec,
                        position_base_sec,
                        0,
                        duration_sec,
                        out_rate,
                        &last_error,
                    );

                    match open_track_decoder(&req, &resolver, &db, &rt, &cancel_flag) {
                        Ok(mut dec) => {
                            if cancel_flag.load(Ordering::Acquire) {
                                continue;
                            }
                            if dec.duration_sec() <= 0.0 {
                                if let Some(hint) = req.duration_hint_sec.filter(|v| v.is_finite() && *v > 0.0) {
                                    dec.set_duration_fallback(hint);
                                }
                            }
                            duration_sec = dec.duration_sec();
                            if req.resume_at > 1.0 {
                                if let Ok(actual) = dec.seek(req.resume_at) {
                                    position_base_sec = actual;
                                }
                            }
                            output.set_desired_rate(dec.sample_rate());
                            output.set_active(true);
                            // Wait briefly for initial WASAPI open if needed so sample rate matches cleanly
                            for _ in 0..10 {
                                if output.reconfig_gen() != last_reconfig_gen {
                                    break;
                                }
                                std::thread::sleep(Duration::from_millis(8));
                            }
                            if output.reconfig_gen() != last_reconfig_gen {
                                last_reconfig_gen = output.reconfig_gen();
                                out_status = output.status();
                                out_rate = out_status.sample_rate.max(8000);
                                dsp.set_sample_rate(out_rate);
                                dsp.set_detected_form_factor(&out_status.form_factor);
                                dsp.set_external_apo_state(out_status.external_apo.clone());
                            }
                            resampler = OptionalResampler::new(dec.sample_rate(), out_rate)
                                .unwrap_or(OptionalResampler::PassThrough);
                            decoder = Some(dec);
                            playing = true;
                            buffering = false;
                        }
                        Err(e) => {
                            if e != "playback canceled" {
                                last_error = Some(e);
                            }
                            buffering = false;
                            playing = false;
                            output.set_active(false);
                        }
                    }
                    publish_snapshot(
                        &snapshot,
                        &mut dsp,
                        &output,
                        &prod,
                        &current_video_id,
                        playing,
                        buffering,
                        play_seq,
                        ended_seq,
                        auto_transition_seq,
                        crossfade_sec,
                        position_base_sec,
                        position_frames_pushed,
                        duration_sec,
                        out_rate,
                        &last_error,
                    );
                }
                EngineCommand::Pause => {
                    playing = false;
                    buffering = false;
                    // Immediately release hardware (crucial for WASAPI Exclusive!)
                    // Keep position_frames_pushed intact because rb_frames still sit in ringbuf.
                    output.set_active(false);
                    publish_snapshot(
                        &snapshot,
                        &mut dsp,
                        &output,
                        &prod,
                        &current_video_id,
                        false,
                        false,
                        play_seq,
                        ended_seq,
                        auto_transition_seq,
                        crossfade_sec,
                        position_base_sec,
                        position_frames_pushed,
                        duration_sec,
                        out_rate,
                        &last_error,
                    );
                }
                EngineCommand::Resume => {
                    if decoder.is_some() && !track_eof {
                        playing = true;
                        output.set_active(true);
                    }
                    publish_snapshot(
                        &snapshot,
                        &mut dsp,
                        &output,
                        &prod,
                        &current_video_id,
                        playing,
                        false,
                        play_seq,
                        ended_seq,
                        auto_transition_seq,
                        crossfade_sec,
                        position_base_sec,
                        position_frames_pushed,
                        duration_sec,
                        out_rate,
                        &last_error,
                    );
                }
                EngineCommand::Stop => {
                    cancel_flag.store(false, Ordering::Release);
                    preload_cancel.store(true, Ordering::Release);
                    preload_gen = preload_gen.wrapping_add(1);
                    preload_cancel = Arc::new(AtomicBool::new(false));
                    preload_in_flight = false;
                    queued_next = None;
                    preloaded_next = None;
                    active_xfade = None;
                    outro_silent_frames = 0;
                    playing = false;
                    buffering = false;
                    track_eof = false;
                    eof_drain_deadline = None;
                    decoder = None;
                    pending_pcm.clear();
                    pending_offset = 0;
                    position_base_sec = 0.0;
                    position_frames_pushed = 0;
                    output.set_active(false);
                    output.request_flush();
                    publish_snapshot(
                        &snapshot,
                        &mut dsp,
                        &output,
                        &prod,
                        &current_video_id,
                        false,
                        false,
                        play_seq,
                        ended_seq,
                        auto_transition_seq,
                        crossfade_sec,
                        0.0,
                        0,
                        duration_sec,
                        out_rate,
                        &last_error,
                    );
                }
                EngineCommand::Seek(target) => {
                    active_xfade = None;
                    outro_silent_frames = 0;
                    if let Some(ref mut dec) = decoder {
                        match dec.seek(target) {
                            Ok(actual) => {
                                position_base_sec = actual;
                                position_frames_pushed = 0;
                                pending_pcm.clear();
                                pending_offset = 0;
                                output.request_flush();
                                track_eof = false;
                                eof_drain_deadline = None;
                                resampler.reset();
                                dsp.notify_seek();
                            }
                            Err(e) => {
                                last_error = Some(e);
                            }
                        }
                    } else {
                        position_base_sec = target.max(0.0);
                    }
                    publish_snapshot(
                        &snapshot,
                        &mut dsp,
                        &output,
                        &prod,
                        &current_video_id,
                        playing,
                        buffering,
                        play_seq,
                        ended_seq,
                        auto_transition_seq,
                        crossfade_sec,
                        position_base_sec,
                        position_frames_pushed,
                        duration_sec,
                        out_rate,
                        &last_error,
                    );
                }
                EngineCommand::Volume { volume, muted } => {
                    dsp.set_master_volume(volume, muted);
                }
                EngineCommand::Dsp(cfg) => {
                    output.set_raw_stream(cfg.raw_stream);
                    dsp.set_config(*cfg);
                }
                EngineCommand::WasapiMode(mode) => {
                    output.set_mode(mode);
                }
                EngineCommand::Loudness {
                    video_id,
                    loudness_db,
                } => {
                    if current_video_id.as_deref() == Some(video_id.as_str()) {
                        dsp.notify_loudness(loudness_db);
                    }
                }
                EngineCommand::SetCrossfade(seconds) => {
                    if seconds.is_finite() {
                        crossfade_sec = seconds.clamp(0.0, MAX_CROSSFADE_SEC);
                    }
                    publish_snapshot(
                        &snapshot,
                        &mut dsp,
                        &output,
                        &prod,
                        &current_video_id,
                        playing,
                        buffering,
                        play_seq,
                        ended_seq,
                        auto_transition_seq,
                        crossfade_sec,
                        position_base_sec,
                        position_frames_pushed,
                        duration_sec,
                        out_rate,
                        &last_error,
                    );
                }
                EngineCommand::PreloadNext(opt_req) => {
                    let same_preloaded = match (&opt_req, &preloaded_next) {
                        (Some(r), Some(p)) => r.video_id == p.req.video_id,
                        _ => false,
                    };
                    let same_queued = match (&opt_req, &queued_next) {
                        (Some(r), Some(q)) => r.video_id == q.video_id,
                        (None, None) => true,
                        _ => false,
                    };
                    if let Some(ref mut pre) = preloaded_next {
                        if let Some(ref r) = opt_req {
                            if pre.req.video_id == r.video_id {
                                pre.req = r.clone();
                            }
                        }
                    }
                    if !same_preloaded && !same_queued {
                        preload_cancel.store(true, Ordering::Release);
                        preload_gen = preload_gen.wrapping_add(1);
                        preload_cancel = Arc::new(AtomicBool::new(false));
                        preload_in_flight = false;
                        preloaded_next = None;
                        if let Some(ref xf) = active_xfade {
                            let matches_xf = opt_req
                                .as_ref()
                                .map(|r| r.video_id == xf.incoming_req.video_id)
                                .unwrap_or(false);
                            if !matches_xf {
                                active_xfade = None;
                            }
                        }
                    }
                    queued_next = opt_req;
                }
                EngineCommand::EnterIdleTrim => {
                    if !playing
                        && !buffering
                        && !preload_in_flight
                        && prescan_in_flight_vid.is_none()
                    {
                        idle_since = Some(Instant::now() - ENGINE_DEEP_IDLE_AFTER);
                        deep_idle_trimmed = false;
                    }
                }
            }
        }

        // React to hot-plug / Shared <-> Exclusive reconfiguration from the WASAPI thread
        let cur_gen = output.reconfig_gen();
        if cur_gen != last_reconfig_gen {
            last_reconfig_gen = cur_gen;
            out_status = output.status();
            let new_rate = out_status.sample_rate.max(8000);
            if new_rate != out_rate {
                let rb_frames = prod.occupied_len() as f64 / 2.0;
                position_base_sec = (position_base_sec
                    + position_frames_pushed as f64 / out_rate.max(8000) as f64
                    - rb_frames / out_rate.max(8000) as f64)
                    .max(0.0);
                position_frames_pushed = 0;
                out_rate = new_rate;
                dsp.set_sample_rate(out_rate);
                if let Some(ref dec) = decoder {
                    resampler = OptionalResampler::new(dec.sample_rate(), out_rate)
                        .unwrap_or(OptionalResampler::PassThrough);
                }
                if let Some(ref mut pre) = preloaded_next {
                    pre.resampler = OptionalResampler::new(pre.decoder.sample_rate(), out_rate)
                        .unwrap_or(OptionalResampler::PassThrough);
                }
                if let Some(ref mut xf) = active_xfade {
                    xf.incoming_resampler =
                        OptionalResampler::new(xf.incoming_dec.sample_rate(), out_rate)
                            .unwrap_or(OptionalResampler::PassThrough);
                }
            }
            dsp.set_detected_form_factor(&out_status.form_factor);
            dsp.set_external_apo_state(out_status.external_apo.clone());
        }

        // Helper closure-style transition macros for promoting an incoming track
        macro_rules! promote_preloaded {
            ($pre:expr, $reset_base:expr) => {{
                let mut xf = ActiveCrossfade::from_preloaded($pre, out_rate, 0.05);
                let next_vid = xf.incoming_req.video_id.clone();
                let next_dur = xf.incoming_dec.duration_sec();
                let promoted_base = ($reset_base as f64)
                    .max(xf.incoming_frames_read as f64 / out_rate.max(8000) as f64);
                dsp.notify_seamless_transition(
                    xf.incoming_req.title,
                    xf.incoming_req.artist,
                    xf.incoming_req.loudness_db,
                );
                if let Ok(Some(cached_sig)) =
                    db.load_track_signature(&next_vid, PRESCAN_SCHEMA_VERSION)
                {
                    dsp.seed_prescan_signature(&cached_sig, "cache", false);
                }
                prescan_in_flight_vid = None;
                if xf.incoming_offset < xf.incoming_pcm.len() {
                    let tail = &mut xf.incoming_pcm[xf.incoming_offset..];
                    dsp.process_interleaved(tail);
                    if pending_offset >= pending_pcm.len() {
                        pending_pcm.clear();
                        pending_offset = 0;
                    }
                    pending_pcm.extend_from_slice(tail);
                }
                decoder = Some(xf.incoming_dec);
                resampler = xf.incoming_resampler;
                current_video_id = Some(next_vid);
                duration_sec = next_dur;
                position_base_sec = promoted_base;
                position_frames_pushed = 0;
                track_eof = xf.incoming_eof;
                eof_drain_deadline = None;
                outro_silent_frames = 0;
                queued_next = None;
                auto_transition_seq = auto_transition_seq.wrapping_add(1);
                publish_snapshot(
                    &snapshot,
                    &mut dsp,
                    &output,
                    &prod,
                    &current_video_id,
                    true,
                    false,
                    play_seq,
                    ended_seq,
                    auto_transition_seq,
                    crossfade_sec,
                    position_base_sec,
                    position_frames_pushed,
                    duration_sec,
                    out_rate,
                    &last_error,
                );
            }};
        }

        macro_rules! promote_active_xfade {
            ($xf:expr) => {{
                let mut xf = $xf;
                let next_vid = xf.incoming_req.video_id.clone();
                let next_dur = xf.incoming_dec.duration_sec();
                let promoted_base = xf.incoming_frames_read as f64 / out_rate.max(8000) as f64;
                dsp.notify_seamless_transition(
                    xf.incoming_req.title,
                    xf.incoming_req.artist,
                    xf.incoming_req.loudness_db,
                );
                if let Ok(Some(cached_sig)) =
                    db.load_track_signature(&next_vid, PRESCAN_SCHEMA_VERSION)
                {
                    dsp.seed_prescan_signature(&cached_sig, "cache", false);
                }
                prescan_in_flight_vid = None;
                if xf.incoming_offset < xf.incoming_pcm.len() {
                    let tail = &mut xf.incoming_pcm[xf.incoming_offset..];
                    dsp.process_interleaved(tail);
                    if pending_offset >= pending_pcm.len() {
                        pending_pcm.clear();
                        pending_offset = 0;
                    }
                    pending_pcm.extend_from_slice(tail);
                }
                decoder = Some(xf.incoming_dec);
                resampler = xf.incoming_resampler;
                current_video_id = Some(next_vid);
                duration_sec = next_dur;
                position_base_sec = promoted_base;
                position_frames_pushed = 0;
                track_eof = xf.incoming_eof;
                eof_drain_deadline = None;
                outro_silent_frames = 0;
                queued_next = None;
                preloaded_next = None;
                auto_transition_seq = auto_transition_seq.wrapping_add(1);
                publish_snapshot(
                    &snapshot,
                    &mut dsp,
                    &output,
                    &prod,
                    &current_video_id,
                    true,
                    false,
                    play_seq,
                    ended_seq,
                    auto_transition_seq,
                    crossfade_sec,
                    position_base_sec,
                    position_frames_pushed,
                    duration_sec,
                    out_rate,
                    &last_error,
                );
            }};
        }

        // Actively decode -> optional crossfade mix -> f64 DSP -> push to lock-free ringbuf
        if playing {
            if let Some(ref vid) = current_video_id {
                let needs_prescan = !matches!(dsp.prescan_source(), Some("cache" | "prescan"));
                if needs_prescan && prescan_in_flight_vid.as_deref() != Some(vid.as_str()) {
                    if let Some(cached) = resolver.find_cached_file(vid) {
                        prescan_in_flight_vid = Some(vid.clone());
                        spawn_prescan_thread(vid.clone(), cached.path, prescan_tx.clone());
                    }
                }
            }

            if !track_eof && active_xfade.is_none() && duration_sec > crossfade_sec + 2.0 {
                // Track decoder time (ahead of ringbuf) so the S-curve finishes cleanly at EOF.
                let decoded_sec =
                    position_base_sec + position_frames_pushed as f64 / out_rate.max(8000) as f64;
                let decoder_remaining = (duration_sec - decoded_sec).max(0.0);
                let trigger_preload = (crossfade_sec + 12.0).max(14.0);

                if preloaded_next.is_none() && !preload_in_flight && decoder_remaining <= trigger_preload {
                    if let Some(ref next_req) = queued_next {
                        preload_in_flight = true;
                        let my_gen = preload_gen;
                        let mut req_clone = next_req.clone();
                        let res_clone = Arc::clone(&resolver);
                        let db_clone = Arc::clone(&db);
                        let rt_clone = rt.clone();
                        let cancel_clone = Arc::clone(&preload_cancel);
                        let tx_clone = preload_tx.clone();
                        let _ = std::thread::Builder::new()
                            .name("terminusm-preload".to_string())
                            .spawn(move || {
                                let res = open_track_decoder(
                                    &req_clone,
                                    &res_clone,
                                    &db_clone,
                                    &rt_clone,
                                    &cancel_clone,
                                );
                                if req_clone.loudness_db.is_none() {
                                    req_clone.loudness_db =
                                        res_clone.get_cached_loudness_db(&req_clone.video_id);
                                }
                                if res.is_ok()
                                    && matches!(
                                        db_clone.load_track_signature(
                                            &req_clone.video_id,
                                            PRESCAN_SCHEMA_VERSION,
                                        ),
                                        Ok(None)
                                    )
                                {
                                    if let Some(cached) =
                                        res_clone.find_cached_file(&req_clone.video_id)
                                    {
                                        if let Ok(sig) =
                                            prescan_local_file(&req_clone.video_id, &cached.path)
                                        {
                                            let _ = db_clone.save_track_signature(&sig);
                                        }
                                    }
                                }
                                let _ = tx_clone.send(PreloadResult {
                                    gen: my_gen,
                                    req: req_clone,
                                    result: res,
                                });
                            });
                    }
                }

                let outro_bridge_ready = outro_silent_frames
                    >= (out_rate.max(8000) as f64 * 0.35) as u64
                    && decoder_remaining <= crossfade_sec + 4.5;
                if crossfade_sec > 0.05
                    && preloaded_next.is_some()
                    && (decoder_remaining <= crossfade_sec || outro_bridge_ready)
                {
                    if let Some(pre) = preloaded_next.take() {
                        let blend_sec = decoder_remaining.min(crossfade_sec).max(0.25);
                        active_xfade =
                            Some(ActiveCrossfade::from_preloaded(pre, out_rate, blend_sec));
                        outro_silent_frames = 0;
                    }
                }
            }

            let target_samples = target_ringbuf_frames(out_rate) * 2;
            if pending_offset < pending_pcm.len() {
                let written = prod.push_slice(&pending_pcm[pending_offset..]);
                pending_offset += written;
                position_frames_pushed += (written / 2) as u64;
                if pending_offset >= pending_pcm.len() {
                    pending_pcm.clear();
                    pending_offset = 0;
                }
            } else if !track_eof && prod.occupied_len() < target_samples && prod.vacant_len() >= 2048 {
                if let Some(ref mut dec) = decoder {
                    match dec.decode_next_stereo(&mut raw_pcm) {
                        Ok(DecodeStep::Samples(n)) if n > 0 => {
                            resampler.process_stereo(&raw_pcm, &mut resampled_pcm);
                            if !resampled_pcm.is_empty() {
                                if active_xfade.is_none() && preloaded_next.is_some() {
                                    let decoded_sec = position_base_sec
                                        + position_frames_pushed as f64 / out_rate.max(8000) as f64;
                                    let dec_rem = (duration_sec - decoded_sec).max(0.0);
                                    if dec_rem <= crossfade_sec + 4.5 {
                                        let peak = resampled_pcm
                                            .iter()
                                            .fold(0.0f32, |m, &s| m.max(s.abs()));
                                        if peak < 0.008 {
                                            outro_silent_frames += (resampled_pcm.len() / 2) as u64;
                                        } else {
                                            outro_silent_frames = 0;
                                        }
                                    } else {
                                        outro_silent_frames = 0;
                                    }
                                }
                                let mut promote_now = false;
                                if let Some(ref mut xf) = active_xfade {
                                    xf.fill_incoming(resampled_pcm.len());
                                    let frames = resampled_pcm.len() / 2;
                                    for f in 0..frames {
                                        let t = (xf.frames_mixed + f as u64) as f64
                                            / xf.total_frames as f64;
                                        let (g_out, g_in) = equal_power_gains(t);
                                        let (in_l, in_r) =
                                            if xf.incoming_offset + 1 < xf.incoming_pcm.len() {
                                                let l = xf.incoming_pcm[xf.incoming_offset];
                                                let r = xf.incoming_pcm[xf.incoming_offset + 1];
                                                xf.incoming_offset += 2;
                                                xf.incoming_frames_read += 1;
                                                (l, r)
                                            } else {
                                                (0.0, 0.0)
                                            };
                                        resampled_pcm[f * 2] =
                                            resampled_pcm[f * 2] * g_out + in_l * g_in;
                                        resampled_pcm[f * 2 + 1] =
                                            resampled_pcm[f * 2 + 1] * g_out + in_r * g_in;
                                    }
                                    xf.frames_mixed += frames as u64;
                                    if xf.frames_mixed >= xf.total_frames {
                                        promote_now = true;
                                    }
                                }

                                dsp.process_interleaved(&mut resampled_pcm);
                                let written = prod.push_slice(&resampled_pcm);
                                position_frames_pushed += (written / 2) as u64;
                                if written < resampled_pcm.len() {
                                    pending_pcm.clear();
                                    pending_pcm.extend_from_slice(&resampled_pcm[written..]);
                                    pending_offset = 0;
                                }

                                if promote_now {
                                    if let Some(xf) = active_xfade.take() {
                                        promote_active_xfade!(xf);
                                    }
                                }
                            }
                        }
                        Ok(DecodeStep::Samples(_)) => {}
                        Ok(DecodeStep::Eof) => {
                            if let Some(xf) = active_xfade.take() {
                                promote_active_xfade!(xf);
                            } else if let Some(pre) = preloaded_next.take() {
                                promote_preloaded!(pre, 0.0);
                            } else {
                                track_eof = true;
                                let drain_ms = ((prod.occupied_len() as f64 / 2.0)
                                    / out_rate.max(8000) as f64
                                    * 1000.0)
                                    .clamp(40.0, 600.0) as u64;
                                eof_drain_deadline =
                                    Some(Instant::now() + Duration::from_millis(drain_ms));
                            }
                        }
                        Err(e) => {
                            if e != "playback canceled" {
                                last_error = Some(e);
                            }
                            active_xfade = None;
                            playing = false;
                            buffering = false;
                            output.set_active(false);
                        }
                    }
                }
            } else if track_eof {
                let drained = prod.occupied_len() < 128
                    || eof_drain_deadline
                        .map(|d| Instant::now() >= d)
                        .unwrap_or(true);
                if drained {
                    playing = false;
                    // Keep `decoder` alive so Repeat One (`Seek(0)` + `Resume`) replays immediately!
                    eof_drain_deadline = None;
                    ended_seq = ended_seq.wrapping_add(1);
                    output.set_active(false);
                } else {
                    std::thread::sleep(Duration::from_millis(8));
                }
            } else {
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        let out_mode = output.status().active_mode;
        let mode_dirty = !playing
            && !buffering
            && snapshot
                .read()
                .map(|g| g.wasapi_mode_active != out_mode)
                .unwrap_or(false);
        let snap_interval = if playing || buffering || out_mode != "idle" {
            Duration::from_millis(28)
        } else {
            Duration::from_millis(250)
        };
        if mode_dirty || last_snap_push.elapsed() >= snap_interval {
            last_snap_push = Instant::now();
            publish_snapshot(
                &snapshot,
                &mut dsp,
                &output,
                &prod,
                &current_video_id,
                playing,
                buffering,
                play_seq,
                ended_seq,
                auto_transition_seq,
                crossfade_sec,
                position_base_sec,
                position_frames_pushed,
                duration_sec,
                out_rate,
                &last_error,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{compute_playback_position_sec, equal_power_gains};

    #[test]
    fn equal_power_crossfade_preserves_constant_energy() {
        for step in 0..=100 {
            let t = step as f64 / 100.0;
            let (g_out, g_in) = equal_power_gains(t);
            let power = g_out * g_out + g_in * g_in;
            assert!((power - 1.0).abs() < 1e-5, "t={t} power={power}");
        }
        let (o0, i0) = equal_power_gains(0.0);
        let (o1, i1) = equal_power_gains(1.0);
        let (_, i_early) = equal_power_gains(0.02);
        assert!((o0 - 1.0).abs() < 1e-5 && i0.abs() < 1e-5);
        assert!(o1.abs() < 1e-5 && (i1 - 1.0).abs() < 1e-5);
        // S-curve starts gently (slope ~0) rather than jumping steeply at t=0.02
        assert!(i_early < 0.04, "expected gentle S-curve onset, got {i_early}");
    }

    #[test]
    fn playback_position_never_jumps_backward_across_pause_resume() {
        let rate = 48_000;
        let pushed_frames = 48_000 * 10; // 10.0s pushed
        let rb_frames = 9_600.0; // 0.2s buffered in ringbuf
        let before_pause = compute_playback_position_sec(0.0, pushed_frames, rb_frames, rate, 200.0);
        let while_paused = compute_playback_position_sec(0.0, pushed_frames, rb_frames, rate, 200.0);
        assert!((before_pause - 9.8).abs() < 0.001);
        assert_eq!(before_pause, while_paused);
    }

    #[test]
    fn playback_position_respects_real_duration_without_premature_clamp() {
        let pos = compute_playback_position_sec(0.0, 48_000 * 125, 0.0, 48_000, 204.0);
        assert!((pos - 125.0).abs() < 0.001);
        let clamped = compute_playback_position_sec(0.0, 48_000 * 220, 0.0, 48_000, 204.0);
        assert!((clamped - 204.0).abs() < 0.001);
    }

    #[test]
    fn target_ringbuf_frames_tracks_110ms_and_clamps() {
        use super::{target_ringbuf_frames, RINGBUF_CAPACITY_FRAMES};
        assert_eq!(target_ringbuf_frames(48_000), 5_280);
        assert_eq!(target_ringbuf_frames(96_000), 10_560);
        assert_eq!(
            target_ringbuf_frames(192_000),
            RINGBUF_CAPACITY_FRAMES - 2_048
        );
        assert_eq!(target_ringbuf_frames(8_000), 2_400);
    }
}
