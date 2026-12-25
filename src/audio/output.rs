use crate::audio::device::detect_default_output_device;
use ringbuf::traits::Consumer;
use ringbuf::HeapCons;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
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
    thread: Option<JoinHandle<()>>,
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

        let st_c = Arc::clone(&status);
        let gen_c = Arc::clone(&reconfig_gen);
        let act_c = Arc::clone(&active);
        let flush_c = Arc::clone(&flush_flag);
        let shut_c = Arc::clone(&shutdown);
        let mode_c = Arc::clone(&desired_mode);
        let rate_c = Arc::clone(&desired_rate);

        let thread = std::thread::Builder::new()
            .name("terminusm-wasapi".to_string())
            .spawn(move || {
                #[cfg(windows)]
                run_wasapi_thread(consumer, st_c, gen_c, act_c, flush_c, shut_c, mode_c, rate_c);
                #[cfg(not(windows))]
                run_stub_thread(consumer, st_c, gen_c, act_c, flush_c, shut_c, mode_c, rate_c);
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
            thread: Some(thread),
        }
    }

    pub fn set_active(&self, active: bool) {
        self.active.store(active, Ordering::Release);
    }

    pub fn request_flush(&self) {
        self.flush_flag.store(true, Ordering::Release);
    }

    pub fn set_mode(&self, mode: WasapiMode) {
        if let Ok(mut g) = self.desired_mode.lock() {
            *g = mode;
        }
        if let Ok(mut st) = self.status.lock() {
            st.requested_mode = mode.as_str().to_string();
        }
    }

    pub fn set_desired_rate(&self, rate: u32) {
        self.desired_rate.store(rate.max(8000) as u64, Ordering::Release);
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
fn run_stub_thread(
    mut consumer: HeapCons<f32>,
    status: Arc<Mutex<WasapiOutputStatus>>,
    _reconfig_gen: Arc<AtomicU64>,
    active: Arc<AtomicBool>,
    flush_flag: Arc<AtomicBool>,
    shutdown: Arc<AtomicBool>,
    _desired_mode: Arc<Mutex<WasapiMode>>,
    _desired_rate: Arc<AtomicU64>,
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
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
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
        let (c, r, ev, pf, mut st) = open_wasapi_shared(client, dev_info)?;
        st.requested_mode = "exclusive".to_string();
        st.fallback_note = Some(if last_err.is_empty() {
            "Device rejected Exclusive format; fell back to Shared Mode".to_string()
        } else {
            format!("Exclusive busy/unavailable ({last_err}); using Shared Mode")
        });
        return Ok((c, r, ev, pf, st));
    }

    open_wasapi_shared(client, dev_info)
}

#[cfg(windows)]
fn open_wasapi_shared(
    mut client: wasapi::AudioClient,
    dev_info: crate::models::OutputDeviceInfo,
) -> Result<(wasapi::AudioClient, wasapi::AudioRenderClient, wasapi::Handle, PcmFormat, WasapiOutputStatus), String> {
    use wasapi::{Direction, SampleType, StreamMode};

    let mix_fmt = client
        .get_mixformat()
        .map_err(|e| format!("GetMixFormat: {e}"))?;
    let sample_rate = mix_fmt.get_samplespersec();
    let wf = wasapi::WaveFormat::new(32, 32, SampleType::Float, sample_rate as usize, 2, None);

    client
        .initialize_client(
            &wf,
            Direction::Render,
            StreamMode::EventsShared {
                autoconvert: true,
                buffer_duration_hns: 400_000,
            },
            None,
        )
        .map_err(|e| format!("Shared init: {e}"))?;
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
        fallback_note: None,
    };
    Ok((client, render, ev, PcmFormat::F32, status))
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
            std::thread::sleep(std::time::Duration::from_millis(20));
            continue;
        }

        let mode = desired_mode.lock().map(|g| *g).unwrap_or(WasapiMode::Shared);
        let req_rate = desired_rate.load(Ordering::Acquire) as u32;

        let opened = match open_wasapi_client(mode, req_rate) {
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
        while active.load(Ordering::Acquire) && !shutdown.load(Ordering::Acquire) {
            let cur_mode = desired_mode.lock().map(|g| *g).unwrap_or(WasapiMode::Shared);
            if cur_mode != mode {
                break; // Re-open immediately for requested Shared <-> Exclusive switch
            }
            if mode == WasapiMode::Exclusive && desired_rate.load(Ordering::Acquire) as u32 != req_rate {
                break;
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
            }
            let got = consumer.pop_slice(&mut f32_buf[..samples_needed]);
            if got < samples_needed {
                f32_buf[got..samples_needed].fill(0.0);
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
        }

        let _ = client.stop_stream();
        // Dropping `client` immediately releases Exclusive mode hardware access when paused/stopped!
    }
}
