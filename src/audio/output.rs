use crate::audio::device::detect_default_output_device;
use ringbuf::traits::Consumer;
use ringbuf::HeapCons;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasapiMode {
    Shared,
    Exclusive,
}

impl WasapiMode {
    pub fn from_str_mode(s: &str) -> Self {
        if s.trim().eq_ignore_ascii_case("exclusive") {
            Self::Exclusive
        } else {
            Self::Shared
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Shared => "shared",
            Self::Exclusive => "exclusive",
        }
    }
}

#[derive(Debug, Clone)]
pub struct WasapiOutputStatus {
    pub requested_mode: String,
    pub active_mode: String,
    pub sample_rate: u32,
    pub bit_depth: u16,
    pub is_float: bool,
    pub device_name: String,
    pub form_factor: String,
    pub raw_stream_requested: bool,
    pub raw_stream_active: bool,
    pub windows_effects_active: usize,
    pub fallback_note: Option<String>,
}

impl Default for WasapiOutputStatus {
    fn default() -> Self {
        let info = detect_default_output_device();
        Self {
            requested_mode: "shared".to_string(),
            active_mode: "idle".to_string(),
            sample_rate: 48000,
            bit_depth: 32,
            is_float: true,
            device_name: info.device_name,
            form_factor: info.form_factor,
            raw_stream_requested: true,
            raw_stream_active: false,
            windows_effects_active: 0,
            fallback_note: None,
        }
    }
}

pub struct WasapiOutput {
    status: Arc<Mutex<WasapiOutputStatus>>,
    reconfig_gen: Arc<AtomicU64>,
    active: Arc<AtomicBool>,
    flush_flag: Arc<AtomicBool>,
    shutdown: Arc<AtomicBool>,
    desired_mode: Arc<Mutex<WasapiMode>>,
    desired_rate: Arc<AtomicU64>,
    raw_stream: Arc<AtomicBool>,
    wake_signal: Arc<(Mutex<u64>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

fn notify_wake(wake: &Arc<(Mutex<u64>, Condvar)>) {
    if let Ok(mut g) = wake.0.lock() {
        *g = g.wrapping_add(1);
        wake.1.notify_one();
    }
}

impl WasapiOutput {
    pub fn spawn(consumer: HeapCons<f32>, initial_mode: WasapiMode) -> Self {
        let status = Arc::new(Mutex::new(WasapiOutputStatus {
            requested_mode: initial_mode.as_str().to_string(),
            ..Default::default()
        }));
        let reconfig_gen = Arc::new(AtomicU64::new(0));
        let active = Arc::new(AtomicBool::new(false));
        let flush_flag = Arc::new(AtomicBool::new(false));
        let shutdown = Arc::new(AtomicBool::new(false));
        let desired_mode = Arc::new(Mutex::new(initial_mode));
        let desired_rate = Arc::new(AtomicU64::new(48000));
        let raw_stream = Arc::new(AtomicBool::new(true));
        let wake_signal = Arc::new((Mutex::new(0u64), Condvar::new()));

        let st_c = Arc::clone(&status);
        let gen_c = Arc::clone(&reconfig_gen);
        let act_c = Arc::clone(&active);
        let flush_c = Arc::clone(&flush_flag);
        let shut_c = Arc::clone(&shutdown);
        let mode_c = Arc::clone(&desired_mode);
        let rate_c = Arc::clone(&desired_rate);
        let raw_c = Arc::clone(&raw_stream);
        let wake_c = Arc::clone(&wake_signal);

        let thread = std::thread::Builder::new()
            .name("terminusm-wasapi".to_string())
            .spawn(move || {
                #[cfg(windows)]
                run_wasapi_thread(
                    consumer, st_c, gen_c, act_c, flush_c, shut_c, mode_c, rate_c, raw_c, wake_c,
                );
                #[cfg(not(windows))]
                run_stub_thread(
                    consumer, st_c, gen_c, act_c, flush_c, shut_c, mode_c, rate_c, raw_c, wake_c,
                );
            })
            .expect("spawn wasapi output thread");

        Self {
            status,
            reconfig_gen,
            active,
            flush_flag,
            shutdown,
            desired_mode,
            desired_rate,
            raw_stream,
            wake_signal,
            thread: Some(thread),
        }
    }

    pub fn set_active(&self, active: bool) {
        self.active.store(active, Ordering::Release);
        notify_wake(&self.wake_signal);
    }

    pub fn request_flush(&self) {
        self.flush_flag.store(true, Ordering::Release);
        notify_wake(&self.wake_signal);
    }

    pub fn set_mode(&self, mode: WasapiMode) {
        if let Ok(mut g) = self.desired_mode.lock() {
            *g = mode;
        }
        if let Ok(mut st) = self.status.lock() {
            st.requested_mode = mode.as_str().to_string();
        }
        notify_wake(&self.wake_signal);
    }

    pub fn set_raw_stream(&self, enabled: bool) {
        self.raw_stream.store(enabled, Ordering::Release);
        if let Ok(mut st) = self.status.lock() {
            st.raw_stream_requested = enabled;
        }
        notify_wake(&self.wake_signal);
    }

    pub fn set_desired_rate(&self, rate: u32) {
        self.desired_rate.store(rate.max(8000) as u64, Ordering::Release);
        notify_wake(&self.wake_signal);
    }

    pub fn reconfig_gen(&self) -> u64 {
        self.reconfig_gen.load(Ordering::Acquire)
    }

    pub fn status(&self) -> WasapiOutputStatus {
        self.status.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn shutdown(&mut self) {
        self.active.store(false, Ordering::Release);
        self.shutdown.store(true, Ordering::Release);
        notify_wake(&self.wake_signal);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for WasapiOutput {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(not(windows))]
#[allow(clippy::too_many_arguments)]
fn run_stub_thread(
    mut consumer: HeapCons<f32>,
    status: Arc<Mutex<WasapiOutputStatus>>,
    _reconfig_gen: Arc<AtomicU64>,
    active: Arc<AtomicBool>,
    flush_flag: Arc<AtomicBool>,
    shutdown: Arc<AtomicBool>,
    _desired_mode: Arc<Mutex<WasapiMode>>,
    _desired_rate: Arc<AtomicU64>,
    _raw_stream: Arc<AtomicBool>,
    wake_signal: Arc<(Mutex<u64>, Condvar)>,
) {
    if let Ok(mut st) = status.lock() {
        st.active_mode = "unavailable".to_string();
        st.fallback_note = Some("WASAPI is only available on Windows".to_string());
    }
    let mut scratch = [0.0f32; 512];
    while !shutdown.load(Ordering::Acquire) {
        if flush_flag.swap(false, Ordering::AcqRel) {
            while consumer.pop_slice(&mut scratch) > 0 {}
        }
        if active.load(Ordering::Acquire) {
            let _ = consumer.pop_slice(&mut scratch);
            std::thread::sleep(std::time::Duration::from_millis(16));
        } else {
            let guard = wake_signal.0.lock().unwrap_or_else(|e| e.into_inner());
            drop(wake_signal.1.wait_while(guard, |_| {
                !active.load(Ordering::Acquire)
                    && !shutdown.load(Ordering::Acquire)
                    && !flush_flag.load(Ordering::Acquire)
            }));
        }
    }
}

#[cfg(windows)]
#[derive(Clone, Copy)]
enum PcmFormat {
    F32,
    I32,
    I24In32,
    I24Packed,
    I16,
}

#[cfg(windows)]
fn xorshift32(state: &mut u32) -> f32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    (x as f32) / (u32::MAX as f32)
}

#[cfg(windows)]
fn encode_stereo_frames(
    src_f32: &[f32],
    dst_bytes: &mut Vec<u8>,
    fmt: PcmFormat,
    dither_state: &mut u32,
) {
    dst_bytes.clear();
    match fmt {
        PcmFormat::F32 => {
            dst_bytes.reserve(src_f32.len() * 4);
            for &s in src_f32 {
                let v = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
                dst_bytes.extend_from_slice(&v.to_le_bytes());
            }
        }
        PcmFormat::I32 => {
            dst_bytes.reserve(src_f32.len() * 4);
            for &s in src_f32 {
                let v = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
                let q = (v as f64 * 2_147_483_647.0).round() as i32;
                dst_bytes.extend_from_slice(&q.to_le_bytes());
            }
        }
        PcmFormat::I24In32 => {
            dst_bytes.reserve(src_f32.len() * 4);
            for &s in src_f32 {
                let v = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
                let q = ((v as f64 * 8_388_607.0).round() as i32) << 8;
                dst_bytes.extend_from_slice(&q.to_le_bytes());
            }
        }
        PcmFormat::I24Packed => {
            dst_bytes.reserve(src_f32.len() * 3);
            for &s in src_f32 {
                let v = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
                let q = (v as f64 * 8_388_607.0).round() as i32;
                let b = q.to_le_bytes();
                dst_bytes.extend_from_slice(&b[..3]);
            }
        }
        PcmFormat::I16 => {
            dst_bytes.reserve(src_f32.len() * 2);
            for &s in src_f32 {
                let v = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
                // TPDF dither for transparent 16-bit quantization
                let d = (xorshift32(dither_state) - xorshift32(dither_state)) * 0.5;
                let q = (v * 32767.0 + d).round().clamp(-32768.0, 32767.0) as i16;
                dst_bytes.extend_from_slice(&q.to_le_bytes());
            }
        }
    }
}

#[cfg(windows)]
fn open_wasapi_client(
    mode: WasapiMode,
    desired_rate: u32,
    want_raw: bool,
) -> Result<(wasapi::AudioClient, wasapi::AudioRenderClient, wasapi::Handle, PcmFormat, WasapiOutputStatus), String> {
    use wasapi::{DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};

    let dev_info = detect_default_output_device();
    let enumerator = DeviceEnumerator::new().map_err(|e| format!("DeviceEnumerator: {e}"))?;
    let device = enumerator
        .get_default_device(Direction::Render)
        .map_err(|e| format!("Default render device: {e}"))?;
    let mut client = device
        .get_iaudioclient()
        .map_err(|e| format!("IAudioClient: {e}"))?;

    if mode == WasapiMode::Exclusive {
        let candidates = [
            (32usize, 32usize, SampleType::Float, PcmFormat::F32),
            (32, 32, SampleType::Int, PcmFormat::I32),
            (32, 24, SampleType::Int, PcmFormat::I24In32),
            (24, 24, SampleType::Int, PcmFormat::I24Packed),
            (16, 16, SampleType::Int, PcmFormat::I16),
        ];
        let mut last_err = String::new();
        for &(store, valid, stype, pcm_fmt) in &candidates {
            let wf = WaveFormat::new(store, valid, stype, desired_rate as usize, 2, None);
            if let Ok(accepted) = client.is_supported_exclusive_with_quirks(&wf) {
                let (def_p, _min_p) = client.get_device_period().unwrap_or((100_000, 30_000));
                let period = client
                    .calculate_aligned_period_near(def_p.max(100_000), Some(128), &accepted)
                    .unwrap_or(def_p);
                let init_res = client.initialize_client(
                    &accepted,
                    Direction::Render,
                    StreamMode::EventsExclusive { period_hns: period },
                    None,
                );
                if init_res.is_ok() {
                    if let (Ok(ev), Ok(render)) =
                        (client.set_get_eventhandle(), client.get_audiorenderclient())
                    {
                        let status = WasapiOutputStatus {
                            requested_mode: "exclusive".to_string(),
                            active_mode: "exclusive".to_string(),
                            sample_rate: accepted.get_samplespersec(),
                            bit_depth: accepted.get_validbitspersample(),
                            is_float: matches!(stype, SampleType::Float),
                            device_name: dev_info.device_name,
                            form_factor: dev_info.form_factor,
                            raw_stream_requested: want_raw,
                            raw_stream_active: true,
                            windows_effects_active: 0,
                            fallback_note: None,
                        };
                        return Ok((client, render, ev, pcm_fmt, status));
                    }
                } else if let Err(e) = init_res {
                    last_err = e.to_string();
                }
                // Re-create client after failed initialize attempt (IAudioClient cannot be re-initialized).
                client = device
                    .get_iaudioclient()
                    .map_err(|e| format!("IAudioClient reopen: {e}"))?;
            }
        }
        // Fallback cleanly to Shared Mode
        let (c, r, ev, pf, mut st) = open_wasapi_shared(&device, client, dev_info, want_raw)?;
        st.requested_mode = "exclusive".to_string();
        st.fallback_note = Some(if last_err.is_empty() {
            "Device rejected Exclusive format; fell back to Shared Mode".to_string()
        } else {
            format!("Exclusive busy/unavailable ({last_err}); using Shared Mode")
        });
        return Ok((c, r, ev, pf, st));
    }

    open_wasapi_shared(&device, client, dev_info, want_raw)
}

#[cfg(windows)]
fn count_active_windows_effects(client: &wasapi::AudioClient) -> usize {
    client
        .get_audio_effects_manager()
        .ok()
        .and_then(|mgr| mgr.get_audio_effects().ok().flatten())
        .map(|list| {
            list.iter()
                .filter(|e| e.state.0 == windows::Win32::Media::Audio::AUDIO_EFFECT_STATE_ON.0)
                .count()
        })
        .unwrap_or(0)
}

#[cfg(windows)]
fn open_wasapi_shared(
    device: &wasapi::Device,
    mut client: wasapi::AudioClient,
    dev_info: crate::models::OutputDeviceInfo,
    want_raw: bool,
) -> Result<(wasapi::AudioClient, wasapi::AudioRenderClient, wasapi::Handle, PcmFormat, WasapiOutputStatus), String> {
    use wasapi::{AudioClientProperties, Direction, SampleType, StreamCategory, StreamMode, StreamOption};

    let mut raw_active = false;
    let mut fallback_note: Option<String> = None;

    if want_raw {
        let props = AudioClientProperties::new()
            .set_category(StreamCategory::Media)
            .set_option(StreamOption::Raw);
        if client.set_properties(props).is_ok() {
            raw_active = true;
        } else {
            fallback_note =
                Some("Driver does not support RAW stream; using standard Shared Mode".to_string());
            let _ = client.set_properties(
                AudioClientProperties::new().set_category(StreamCategory::Media),
            );
        }
    } else {
        let _ = client
            .set_properties(AudioClientProperties::new().set_category(StreamCategory::Media));
    }

    let mix_fmt = client
        .get_mixformat()
        .map_err(|e| format!("GetMixFormat: {e}"))?;
    let mut sample_rate = mix_fmt.get_samplespersec();
    let wf = wasapi::WaveFormat::new(32, 32, SampleType::Float, sample_rate as usize, 2, None);

    let init_res = client.initialize_client(
        &wf,
        Direction::Render,
        StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: 400_000,
        },
        None,
    );

    if init_res.is_err() && raw_active {
        // Fresh IAudioClient required after a failed initialize attempt on Windows.
        client = device
            .get_iaudioclient()
            .map_err(|e| format!("IAudioClient reopen: {e}"))?;
        let _ = client
            .set_properties(AudioClientProperties::new().set_category(StreamCategory::Media));
        let mix_retry = client
            .get_mixformat()
            .map_err(|e| format!("GetMixFormat retry: {e}"))?;
        sample_rate = mix_retry.get_samplespersec();
        let wf_retry =
            wasapi::WaveFormat::new(32, 32, SampleType::Float, sample_rate as usize, 2, None);
        client
            .initialize_client(
                &wf_retry,
                Direction::Render,
                StreamMode::EventsShared {
                    autoconvert: true,
                    buffer_duration_hns: 400_000,
                },
                None,
            )
            .map_err(|e| format!("Shared init: {e}"))?;
        raw_active = false;
        fallback_note =
            Some("Driver does not support RAW stream; using standard Shared Mode".to_string());
    } else {
        init_res.map_err(|e| format!("Shared init: {e}"))?;
    }

    let windows_effects_active = count_active_windows_effects(&client);
    let ev = client
        .set_get_eventhandle()
        .map_err(|e| format!("Event handle: {e}"))?;
    let render = client
        .get_audiorenderclient()
        .map_err(|e| format!("RenderClient: {e}"))?;
    let status = WasapiOutputStatus {
        requested_mode: "shared".to_string(),
        active_mode: "shared".to_string(),
        sample_rate,
        bit_depth: 32,
        is_float: true,
        device_name: dev_info.device_name,
        form_factor: dev_info.form_factor,
        raw_stream_requested: want_raw,
        raw_stream_active: raw_active,
        windows_effects_active,
        fallback_note,
    };
    Ok((client, render, ev, PcmFormat::F32, status))
}

#[cfg(windows)]
fn apply_declick_ramp(buf: &mut [f32], gain: &mut f32, target: f32, step: f32) {
    let mut g = *gain;
    if (g - target).abs() <= 1e-5 {
        if target <= 1e-5 {
            buf.fill(0.0);
        }
        *gain = target;
        return;
    }
    for frame in buf.as_chunks_mut::<2>().0 {
        if g < target {
            g = (g + step).min(target);
        } else if g > target {
            g = (g - step).max(target);
        }
        frame[0] *= g;
        frame[1] *= g;
    }
    *gain = g;
}

#[cfg(windows)]
fn decay_tail(buf: &mut [f32], last_l: f32, last_r: f32) {
    let total_frames = buf.len() / 2;
    let decay_frames = total_frames.min(64);
    for (i, frame) in buf.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        if i < decay_frames {
            let t = 1.0 - (i as f32 + 1.0) / (decay_frames as f32 + 1.0);
            frame[0] = last_l * t;
            frame[1] = last_r * t;
        } else {
            frame[0] = 0.0;
            frame[1] = 0.0;
        }
    }
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn run_wasapi_thread(
    mut consumer: HeapCons<f32>,
    status: Arc<Mutex<WasapiOutputStatus>>,
    reconfig_gen: Arc<AtomicU64>,
    active: Arc<AtomicBool>,
    flush_flag: Arc<AtomicBool>,
    shutdown: Arc<AtomicBool>,
    desired_mode: Arc<Mutex<WasapiMode>>,
    desired_rate: Arc<AtomicU64>,
    raw_stream: Arc<AtomicBool>,
    wake_signal: Arc<(Mutex<u64>, Condvar)>,
) {
    let _ = wasapi::initialize_mta();
    let mut f32_buf = vec![0.0f32; 4800 * 2];
    let mut byte_buf = Vec::<u8>::with_capacity(4800 * 8);
    let mut dither_state: u32 = 0x1357_9BDF;

    while !shutdown.load(Ordering::Acquire) {
        if flush_flag.swap(false, Ordering::AcqRel) {
            consumer.clear();
        }
        if !active.load(Ordering::Acquire) {
            if let Ok(mut st) = status.lock() {
                if st.active_mode != "idle" {
                    st.active_mode = "idle".to_string();
                }
            }
            let guard = wake_signal.0.lock().unwrap_or_else(|e| e.into_inner());
            drop(wake_signal.1.wait_while(guard, |_| {
                !active.load(Ordering::Acquire)
                    && !shutdown.load(Ordering::Acquire)
                    && !flush_flag.load(Ordering::Acquire)
            }));
            continue;
        }

        let mode = desired_mode.lock().map(|g| *g).unwrap_or(WasapiMode::Shared);
        let req_rate = desired_rate.load(Ordering::Acquire) as u32;
        let want_raw = raw_stream.load(Ordering::Acquire);

        let opened = match open_wasapi_client(mode, req_rate, want_raw) {
            Ok(v) => v,
            Err(e) => {
                if let Ok(mut st) = status.lock() {
                    st.active_mode = "error".to_string();
                    st.fallback_note = Some(e);
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
                continue;
            }
        };

        let (client, render, ev, pcm_fmt, opened_status) = opened;
        let buffer_frames = client.get_buffer_size().unwrap_or(1024) as usize;
        let ramp_step = 1.0 / (opened_status.sample_rate.max(8000) as f32 * 0.015);
        if let Ok(mut st) = status.lock() {
            *st = opened_status;
        }
        reconfig_gen.fetch_add(1, Ordering::AcqRel);

        // Pre-fill initial buffer with silence so startup never glitches
        let init_frames = buffer_frames.min(f32_buf.len() / 2);
        f32_buf[..init_frames * 2].fill(0.0);
        encode_stereo_frames(&f32_buf[..init_frames * 2], &mut byte_buf, pcm_fmt, &mut dither_state);
        let _ = render.write_to_device(&byte_buf, None);

        if client.start_stream().is_err() {
            std::thread::sleep(std::time::Duration::from_millis(120));
            continue;
        }

        let mut error_retries = 0u32;
        let mut ramp_gain: f32 = 0.0;
        let mut last_l: f32 = 0.0;
        let mut last_r: f32 = 0.0;
        let mut fading_out = false;
        let mut silent_tail_periods: u8 = 0;

        while !shutdown.load(Ordering::Acquire) {
            let cur_mode = desired_mode.lock().map(|g| *g).unwrap_or(WasapiMode::Shared);
            if cur_mode != mode {
                break; // Re-open immediately for requested Shared <-> Exclusive switch
            }
            if mode == WasapiMode::Exclusive && desired_rate.load(Ordering::Acquire) as u32 != req_rate {
                break;
            }
            if mode == WasapiMode::Shared && raw_stream.load(Ordering::Acquire) != want_raw {
                break; // Re-open immediately when Clean-Path RAW toggle changes
            }

            let want_active = active.load(Ordering::Acquire);
            if want_active {
                if fading_out || silent_tail_periods > 0 {
                    // Resumed mid-fade: smoothly ramp right back up without closing hardware!
                    fading_out = false;
                    silent_tail_periods = 0;
                }
            } else if !fading_out && silent_tail_periods == 0 {
                if ramp_gain > 0.001 {
                    fading_out = true;
                    silent_tail_periods = 1;
                } else {
                    break;
                }
            }

            if ev.wait_for_event(100).is_err() {
                error_retries += 1;
                if error_retries >= 15 {
                    break; // Re-initialize on stalled/invalidated endpoint
                }
                continue;
            }
            error_retries = 0;

            let avail = match client.get_available_space_in_frames() {
                Ok(n) => n as usize,
                Err(_) => break, // Device invalidated / unplugged -> reopen
            };
            if avail == 0 {
                continue;
            }

            let frames = avail.min(f32_buf.len() / 2);
            let samples_needed = frames * 2;
            if flush_flag.swap(false, Ordering::AcqRel) {
                consumer.clear();
                ramp_gain = 0.0;
                last_l = 0.0;
                last_r = 0.0;
            }

            if !fading_out && silent_tail_periods > 0 {
                f32_buf[..samples_needed].fill(0.0);
                last_l = 0.0;
                last_r = 0.0;
                silent_tail_periods -= 1;
            } else {
                let got = consumer.pop_slice(&mut f32_buf[..samples_needed]);
                if got < samples_needed {
                    decay_tail(&mut f32_buf[got..samples_needed], last_l, last_r);
                    if !fading_out && got == 0 {
                        ramp_gain = 0.0;
                    }
                }
                let target_gain = if fading_out { 0.0 } else { 1.0 };
                apply_declick_ramp(&mut f32_buf[..samples_needed], &mut ramp_gain, target_gain, ramp_step);
                if samples_needed >= 2 {
                    last_l = f32_buf[samples_needed - 2];
                    last_r = f32_buf[samples_needed - 1];
                }
                if fading_out && ramp_gain <= 0.001 {
                    fading_out = false;
                }
                if got < samples_needed && !fading_out {
                    ramp_gain = 0.0;
                }
            }

            encode_stereo_frames(
                &f32_buf[..samples_needed],
                &mut byte_buf,
                pcm_fmt,
                &mut dither_state,
            );
            if render.write_to_device(&byte_buf, None).is_err() {
                break;
            }

            if !want_active && !fading_out && silent_tail_periods == 0 {
                break;
            }
        }

        let _ = client.stop_stream();
        // Dropping `client` immediately releases Exclusive mode hardware access when paused/stopped!
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::{apply_declick_ramp, decay_tail};

    #[test]
    fn declick_ramp_eliminates_step_discontinuity() {
        let mut buf = vec![0.8f32; 200];
        let mut gain = 0.0f32;
        let step = 1.0 / 50.0;
        apply_declick_ramp(&mut buf, &mut gain, 1.0, step);
        assert!(buf[0].abs() < 0.03);
        assert!((buf[198] - 0.8).abs() < 1e-4);
        assert!((gain - 1.0).abs() < 1e-4);

        let mut fade_out = vec![0.8f32; 200];
        apply_declick_ramp(&mut fade_out, &mut gain, 0.0, step);
        assert!(fade_out[0] > 0.75);
        assert!(fade_out[199].abs() < 1e-4);
        assert!(gain.abs() < 1e-4);

        let mut tail = vec![0.0f32; 256];
        decay_tail(&mut tail, 0.5, -0.5);
        assert!(tail[0] > 0.45 && tail[0] < 0.5);
        assert!(tail[1] < -0.45 && tail[1] > -0.5);
        assert_eq!(tail[200], 0.0);
    }
}
