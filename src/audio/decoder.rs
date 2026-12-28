use crate::ytmusic::stream::{FastStartEntry, StreamResolver, FAST_START_BYTES};
use rubato::{
    Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};
use rusty_opus::OpusDecoder;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_OPUS};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

pub enum DecodeStep {
    Samples(usize), // Number of stereo frames written to dst_interleaved
    Eof,
}

enum SourceBackend {
    Local {
        file: File,
        len: u64,
    },
    Hybrid {
        fast: Arc<FastStartEntry>,
        pos: u64,
        full_file: Option<File>,
        full_len: u64,
        resolver: Arc<StreamResolver>,
        rt: tokio::runtime::Handle,
        video_id: String,
        cookie: Option<String>,
        cancel: Arc<AtomicBool>,
    },
}

/// Hybrid media source that serves Symphonia reads instantly from RAM (`FastStartEntry`)
/// and transparently transitions to the full cached file when reading/seeking past 512 KiB.
pub struct HybridMediaSource {
    backend: SourceBackend,
}

impl HybridMediaSource {
    pub fn local(file: File) -> io::Result<Self> {
        let len = file.metadata()?.len();
        Ok(Self {
            backend: SourceBackend::Local { file, len },
        })
    }

    pub fn hybrid(
        fast: Arc<FastStartEntry>,
        resolver: Arc<StreamResolver>,
        rt: tokio::runtime::Handle,
        video_id: String,
        cookie: Option<String>,
        cancel: Arc<AtomicBool>,
    ) -> Self {
        let full_len = fast.total_len.max(fast.bytes.len() as u64);
        Self {
            backend: SourceBackend::Hybrid {
                fast,
                pos: 0,
                full_file: None,
                full_len,
                resolver,
                rt,
                video_id,
                cookie,
                cancel,
            },
        }
    }

    fn try_upgrade_nonblocking(
        resolver: &StreamResolver,
        video_id: &str,
        pos: u64,
    ) -> Option<(File, u64)> {
        let cached = resolver.find_cached_file(video_id)?;
        let mut f = File::open(&cached.path).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(pos)).ok()?;
        Some((f, len))
    }

    fn upgrade_blocking(
        resolver: &Arc<StreamResolver>,
        rt: &tokio::runtime::Handle,
        video_id: &str,
        cookie: Option<&str>,
        pos: u64,
        cancel: &Arc<AtomicBool>,
    ) -> io::Result<(File, u64)> {
        if let Some(ok) = Self::try_upgrade_nonblocking(resolver, video_id, pos) {
            return Ok(ok);
        }
        let res = rt.block_on(async {
            let fut = resolver.resolve_audio_for_range(video_id, FAST_START_BYTES as u64, cookie);
            tokio::pin!(fut);
            let mut ticker = tokio::time::interval(std::time::Duration::from_millis(80));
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
        let resolved = match res {
            Some(Ok(src)) => src,
            Some(Err(e)) => return Err(io::Error::other(e)),
            None => return Err(io::Error::new(io::ErrorKind::Interrupted, "playback canceled")),
        };
        match resolved {
            crate::ytmusic::stream::AudioSource::LocalFile(cached) => {
                let mut f = File::open(&cached.path)?;
                let len = f.metadata()?.len();
                f.seek(SeekFrom::Start(pos))?;
                Ok((f, len))
            }
            crate::ytmusic::stream::AudioSource::FastStart(_) => {
                Err(io::Error::new(io::ErrorKind::UnexpectedEof, "full stream unavailable"))
            }
        }
    }
}

impl Read for HybridMediaSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        match &mut self.backend {
            SourceBackend::Local { file, .. } => file.read(buf),
            SourceBackend::Hybrid {
                fast,
                pos,
                full_file,
                full_len,
                resolver,
                rt,
                video_id,
                cookie,
                cancel,
            } => {
                if cancel.load(Ordering::Acquire) {
                    return Err(io::Error::new(io::ErrorKind::Interrupted, "playback canceled"));
                }
                if let Some(ref mut f) = full_file {
                    let n = f.read(buf)?;
                    *pos += n as u64;
                    return Ok(n);
                }
                if let Some((mut f, len)) = Self::try_upgrade_nonblocking(resolver, video_id, *pos) {
                    let n = f.read(buf)?;
                    *pos += n as u64;
                    *full_len = len;
                    *full_file = Some(f);
                    return Ok(n);
                }
                let p = *pos as usize;
                let ram_len = fast.bytes.len();
                if p < ram_len {
                    let take = (ram_len - p).min(buf.len());
                    buf[..take].copy_from_slice(&fast.bytes[p..p + take]);
                    *pos += take as u64;
                    return Ok(take);
                }
                if *pos >= *full_len {
                    return Ok(0);
                }
                let (mut f, len) = Self::upgrade_blocking(
                    resolver,
                    rt,
                    video_id,
                    cookie.as_deref(),
                    *pos,
                    cancel,
                )?;
                let n = f.read(buf)?;
                *pos += n as u64;
                *full_len = len;
                *full_file = Some(f);
                Ok(n)
            }
        }
    }
}

impl Seek for HybridMediaSource {
    fn seek(&mut self, style: SeekFrom) -> io::Result<u64> {
        match &mut self.backend {
            SourceBackend::Local { file, .. } => file.seek(style),
            SourceBackend::Hybrid {
                pos,
                full_file,
                full_len,
                ..
            } => {
                let target = match style {
                    SeekFrom::Start(n) => n as i128,
                    SeekFrom::Current(delta) => *pos as i128 + delta as i128,
                    SeekFrom::End(delta) => *full_len as i128 + delta as i128,
                };
                if target < 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "negative seek position",
                    ));
                }
                let next = target as u64;
                if let Some(ref mut f) = full_file {
                    let actual = f.seek(SeekFrom::Start(next))?;
                    *pos = actual;
                    return Ok(actual);
                }
                *pos = next;
                Ok(*pos)
            }
        }
    }
}

impl MediaSource for HybridMediaSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        match &self.backend {
            SourceBackend::Local { len, .. } => Some(*len),
            SourceBackend::Hybrid { full_len, .. } => Some(*full_len),
        }
    }
}

enum DecoderBackend {
    Opus {
        decoder: Box<OpusDecoder>,
        channels: usize,
        scratch: Vec<f32>,
        pre_skip_remaining: usize,
        pre_skip_initial: usize,
    },
    Symphonia {
        decoder: Box<dyn Decoder>,
        sample_buf: Option<SampleBuffer<f32>>,
    },
}

struct SharedMediaSource(Arc<Mutex<Box<dyn MediaSource>>>);

impl Read for SharedMediaSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut guard = self
            .0
            .lock()
            .map_err(|_| io::Error::other("media source lock poisoned"))?;
        guard.read(buf)
    }
}

impl Seek for SharedMediaSource {
    fn seek(&mut self, style: SeekFrom) -> io::Result<u64> {
        let mut guard = self
            .0
            .lock()
            .map_err(|_| io::Error::other("media source lock poisoned"))?;
        guard.seek(style)
    }
}

impl MediaSource for SharedMediaSource {
    fn is_seekable(&self) -> bool {
        self.0.lock().map(|g| g.is_seekable()).unwrap_or(false)
    }

    fn byte_len(&self) -> Option<u64> {
        self.0.lock().ok().and_then(|g| g.byte_len())
    }
}

fn probe_format(
    shared_source: &Arc<Mutex<Box<dyn MediaSource>>>,
    ext_hint: Option<&str>,
) -> Result<Box<dyn FormatReader>, String> {
    let mss = MediaSourceStream::new(
        Box::new(SharedMediaSource(Arc::clone(shared_source))),
        Default::default(),
    );
    let mut hint = Hint::new();
    if let Some(ext) = ext_hint {
        hint.with_extension(ext);
    }
    symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map(|p| p.format)
        .map_err(|e| format!("Container probe failed: {e}"))
}

pub struct AudioTrackDecoder {
    format: Box<dyn FormatReader>,
    shared_source: Arc<Mutex<Box<dyn MediaSource>>>,
    ext_hint: Option<String>,
    track_id: u32,
    sample_rate: u32,
    duration_sec: f64,
    backend: DecoderBackend,
    time_base: Option<symphonia::core::units::TimeBase>,
}

pub fn compute_duration_sec(
    n_frames: Option<u64>,
    sample_rate: Option<u32>,
    time_base: Option<symphonia::core::units::TimeBase>,
) -> f64 {
    match (n_frames, time_base) {
        (Some(frames), Some(tb)) => {
            let t = tb.calc_time(frames);
            t.seconds as f64 + t.frac
        }
        (Some(frames), None) => match sample_rate {
            Some(sr) if sr > 0 => frames as f64 / sr as f64,
            _ => 0.0,
        },
        _ => 0.0,
    }
}

impl AudioTrackDecoder {
    pub fn open(source: Box<dyn MediaSource>, ext_hint: Option<&str>) -> Result<Self, String> {
        let shared_source = Arc::new(Mutex::new(source));
        let format = probe_format(&shared_source, ext_hint)?;
        let ext_owned = ext_hint.map(str::to_string);

        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
            .ok_or_else(|| "No decodable audio track found".to_string())?;
        let track_id = track.id;
        let params = track.codec_params.clone();
        let time_base = params.time_base;

        let duration_sec = compute_duration_sec(params.n_frames, params.sample_rate, params.time_base);

        if params.codec == CODEC_TYPE_OPUS {
            let channels = params
                .channels
                .map(|c| c.count())
                .unwrap_or(2)
                .clamp(1, 2);
            let decoder = OpusDecoder::new(48_000, channels)
                .map_err(|e| format!("rusty-opus init failed: {e:?}"))?;
            let pre_skip = params.delay.unwrap_or(0) as usize;
            Ok(Self {
                format,
                shared_source,
                ext_hint: ext_owned,
                track_id,
                sample_rate: 48_000,
                duration_sec,
                backend: DecoderBackend::Opus {
                    decoder: Box::new(decoder),
                    channels,
                    scratch: vec![0.0f32; 5760 * channels],
                    pre_skip_remaining: pre_skip,
                    pre_skip_initial: pre_skip,
                },
                time_base,
            })
        } else {
            let sample_rate = params.sample_rate.unwrap_or(48_000);
            let decoder = symphonia::default::get_codecs()
                .make(&params, &DecoderOptions::default())
                .map_err(|e| format!("Symphonia decoder init failed: {e}"))?;
            Ok(Self {
                format,
                shared_source,
                ext_hint: ext_owned,
                track_id,
                sample_rate,
                duration_sec,
                backend: DecoderBackend::Symphonia {
                    decoder,
                    sample_buf: None,
                },
                time_base,
            })
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn duration_sec(&self) -> f64 {
        self.duration_sec
    }

    pub fn set_duration_fallback(&mut self, fallback_sec: f64) {
        if self.duration_sec <= 0.0 && fallback_sec.is_finite() && fallback_sec > 0.0 {
            self.duration_sec = fallback_sec;
        }
    }

    pub fn decode_next_stereo(&mut self, dst: &mut Vec<f32>) -> Result<DecodeStep, String> {
        dst.clear();
        loop {
            let packet = match self.format.next_packet() {
                Ok(pkt) => pkt,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(DecodeStep::Eof);
                }
                Err(SymphoniaError::IoError(err)) if err.kind() == io::ErrorKind::Interrupted => {
                    return Err("playback canceled".to_string());
                }
                Err(SymphoniaError::ResetRequired) => {
                    if let DecoderBackend::Symphonia { ref mut decoder, .. } = self.backend {
                        decoder.reset();
                    }
                    continue;
                }
                Err(err) => return Err(format!("Demux error: {err}")),
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            match &mut self.backend {
                DecoderBackend::Opus {
                    decoder,
                    channels,
                    scratch,
                    pre_skip_remaining,
                    ..
                } => {
                    let decoded_frames = match decoder.decode(packet.buf(), 5760, scratch) {
                        Ok(n) => n,
                        Err(_) => continue, // Skip corrupted frame safely
                    };
                    let skip = (*pre_skip_remaining).min(decoded_frames);
                    *pre_skip_remaining -= skip;
                    let emit = decoded_frames - skip;
                    if emit == 0 {
                        continue;
                    }
                    dst.reserve(emit * 2);
                    if *channels == 1 {
                        for &s in scratch.iter().take(decoded_frames).skip(skip) {
                            dst.push(s);
                            dst.push(s);
                        }
                    } else {
                        for i in skip..decoded_frames {
                            dst.push(scratch[i * 2]);
                            dst.push(scratch[i * 2 + 1]);
                        }
                    }
                    return Ok(DecodeStep::Samples(emit));
                }
                DecoderBackend::Symphonia {
                    decoder,
                    sample_buf,
                } => {
                    let audio_buf = match decoder.decode(&packet) {
                        Ok(ab) => ab,
                        Err(SymphoniaError::DecodeError(_)) => continue,
                        Err(SymphoniaError::ResetRequired) => {
                            decoder.reset();
                            continue;
                        }
                        Err(e) => return Err(format!("Decode error: {e}")),
                    };
                    let spec = *audio_buf.spec();
                    if spec.rate > 0 {
                        self.sample_rate = spec.rate;
                    }
                    let ch = spec.channels.count().max(1);
                    let frames = audio_buf.frames();
                    if sample_buf
                        .as_ref()
                        .map(|sb| sb.capacity() < frames * ch)
                        .unwrap_or(true)
                    {
                        *sample_buf = Some(SampleBuffer::<f32>::new(audio_buf.capacity() as u64, spec));
                    }
                    if let Some(sb) = sample_buf.as_mut() {
                        sb.copy_interleaved_ref(audio_buf);
                        let raw = sb.samples();
                        dst.reserve(frames * 2);
                        if ch == 1 {
                            for &s in raw.iter().take(frames) {
                                dst.push(s);
                                dst.push(s);
                            }
                        } else {
                            for i in 0..frames {
                                dst.push(raw[i * ch]);
                                dst.push(raw[i * ch + 1]);
                            }
                        }
                        return Ok(DecodeStep::Samples(frames));
                    }
                }
            }
        }
    }

    fn rewind_and_reprobe(&mut self) -> Result<(), String> {
        {
            let mut guard = self
                .shared_source
                .lock()
                .map_err(|_| "media source lock poisoned".to_string())?;
            guard
                .seek(SeekFrom::Start(0))
                .map_err(|e| format!("Rewind failed: {e}"))?;
        }
        let fresh = probe_format(&self.shared_source, self.ext_hint.as_deref())?;
        self.format = fresh;
        Ok(())
    }

    pub fn seek(&mut self, target_sec: f64) -> Result<f64, String> {
        let clamped = if self.duration_sec > 0.0 {
            target_sec.clamp(0.0, (self.duration_sec - 0.1).max(0.0))
        } else {
            target_sec.max(0.0)
        };

        let actual_sec = if clamped <= 0.05 {
            self.rewind_and_reprobe()?;
            0.0
        } else {
            let secs = clamped.floor() as u64;
            let frac = clamped - secs as f64;
            let track_id = self.track_id;
            let time_base = self.time_base;
            let seek_to = || SeekTo::Time {
                time: Time::new(secs, frac),
                track_id: Some(track_id),
            };
            let calc_actual = |tb_opt: Option<symphonia::core::units::TimeBase>, ts: u64| {
                tb_opt
                    .map(|tb| {
                        let t = tb.calc_time(ts);
                        t.seconds as f64 + t.frac
                    })
                    .unwrap_or(clamped)
            };

            let first = self
                .format
                .seek(SeekMode::Accurate, seek_to())
                .or_else(|_| self.format.seek(SeekMode::Coarse, seek_to()));

            let needs_reprobe = match &first {
                Ok(s) => calc_actual(time_base, s.actual_ts) > clamped + 1.0,
                Err(_) => true,
            };

            if needs_reprobe {
                // symphonia-format-mkv never clears buffered frames on backward seek and
                // scans forward-only when clusters are empty — rewind and seek cleanly from 0.
                self.rewind_and_reprobe()?;
                let second = self
                    .format
                    .seek(SeekMode::Accurate, seek_to())
                    .or_else(|_| self.format.seek(SeekMode::Coarse, seek_to()))
                    .map_err(|e| format!("Seek failed: {e}"))?;
                calc_actual(time_base, second.actual_ts)
            } else {
                calc_actual(time_base, first.unwrap().actual_ts)
            }
        };

        match &mut self.backend {
            DecoderBackend::Opus {
                decoder,
                channels,
                pre_skip_remaining,
                pre_skip_initial,
                ..
            } => {
                if let Ok(fresh) = OpusDecoder::new(48_000, *channels) {
                    **decoder = fresh;
                }
                *pre_skip_remaining = if clamped <= 0.05 { *pre_skip_initial } else { 0 };
            }
            DecoderBackend::Symphonia { decoder, .. } => {
                decoder.reset();
            }
        }

        Ok(actual_sec)
    }
}

const RESAMPLE_CHUNK: usize = 1024;

pub enum OptionalResampler {
    PassThrough,
    Rubato {
        resampler: Box<SincFixedIn<f64>>,
        in_l: Vec<f64>,
        in_r: Vec<f64>,
        out_buf: Vec<Vec<f64>>,
        in_fill: usize,
    },
}

impl OptionalResampler {
    pub fn new(src_rate: u32, dst_rate: u32) -> Result<Self, String> {
        if src_rate == dst_rate || src_rate == 0 || dst_rate == 0 {
            return Ok(Self::PassThrough);
        }
        let ratio = dst_rate as f64 / src_rate as f64;
        let params = SincInterpolationParameters {
            sinc_len: 128,
            f_cutoff: 0.95,
            interpolation: SincInterpolationType::Linear,
            oversampling_factor: 160,
            window: WindowFunction::BlackmanHarris2,
        };
        let resampler = SincFixedIn::<f64>::new(ratio, 1.05, params, RESAMPLE_CHUNK, 2)
            .map_err(|e| format!("Rubato init failed: {e}"))?;
        let out_buf = resampler.output_buffer_allocate(true);
        Ok(Self::Rubato {
            resampler: Box::new(resampler),
            in_l: vec![0.0; RESAMPLE_CHUNK],
            in_r: vec![0.0; RESAMPLE_CHUNK],
            out_buf,
            in_fill: 0,
        })
    }

    pub fn reset(&mut self) {
        if let Self::Rubato {
            resampler, in_fill, ..
        } = self
        {
            resampler.reset();
            *in_fill = 0;
        }
    }

    pub fn process_stereo(&mut self, src_interleaved: &[f32], dst_interleaved: &mut Vec<f32>) {
        dst_interleaved.clear();
        match self {
            Self::PassThrough => {
                dst_interleaved.extend_from_slice(src_interleaved);
            }
            Self::Rubato {
                resampler,
                in_l,
                in_r,
                out_buf,
                in_fill,
            } => {
                let frames = src_interleaved.len() / 2;
                let mut pos = 0;
                while pos < frames {
                    let take = (RESAMPLE_CHUNK - *in_fill).min(frames - pos);
                    for i in 0..take {
                        in_l[*in_fill + i] = src_interleaved[(pos + i) * 2] as f64;
                        in_r[*in_fill + i] = src_interleaved[(pos + i) * 2 + 1] as f64;
                    }
                    *in_fill += take;
                    pos += take;

                    if *in_fill == RESAMPLE_CHUNK {
                        let waves = [&in_l[..], &in_r[..]];
                        if let Ok((_, out_len)) =
                            resampler.process_into_buffer(&waves, out_buf, None)
                        {
                            dst_interleaved.reserve(out_len * 2);
                            for i in 0..out_len {
                                dst_interleaved.push(out_buf[0][i] as f32);
                                dst_interleaved.push(out_buf[1][i] as f32);
                            }
                        }
                        *in_fill = 0;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AudioTrackDecoder, DecodeStep, OptionalResampler};
    use std::f64::consts::PI;
    use std::io::Cursor;

    fn build_wav_44k_stereo(frames: usize) -> Vec<u8> {
        let sr: u32 = 44100;
        let ch: u16 = 2;
        let bits: u16 = 16;
        let data_bytes = (frames * ch as usize * 2) as u32;
        let mut buf = Vec::with_capacity(44 + data_bytes as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        buf.extend_from_slice(b"WAVE");
        buf.extend_from_slice(b"fmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
        buf.extend_from_slice(&ch.to_le_bytes());
        buf.extend_from_slice(&sr.to_le_bytes());
        buf.extend_from_slice(&(sr * ch as u32 * 2).to_le_bytes());
        buf.extend_from_slice(&(ch * 2).to_le_bytes());
        buf.extend_from_slice(&bits.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..frames {
            let s = ((2.0 * PI * 440.0 * i as f64 / sr as f64).sin() * 16000.0) as i16;
            buf.extend_from_slice(&s.to_le_bytes());
            buf.extend_from_slice(&s.to_le_bytes());
        }
        buf
    }

    #[test]
    fn decodes_and_seeks_in_memory_wav_and_resamples_44k_to_48k() {
        let wav = build_wav_44k_stereo(44100 / 2); // 0.5s stereo 44.1 kHz
        let mut dec = AudioTrackDecoder::open(Box::new(Cursor::new(wav)), Some("wav"))
            .expect("open wav decoder");
        assert_eq!(dec.sample_rate(), 44100);
        assert!((dec.duration_sec() - 0.5).abs() < 0.02);

        let mut resampler = OptionalResampler::new(44100, 48000).expect("rubato init");
        let mut raw = Vec::new();
        let mut resampled = Vec::new();
        let mut out_frames = 0usize;

        while let DecodeStep::Samples(n) = dec.decode_next_stereo(&mut raw).expect("decode") {
            assert!(n > 0);
            resampler.process_stereo(&raw, &mut resampled);
            out_frames += resampled.len() / 2;
        }
        assert!(out_frames > 20_000, "expected ~23k resampled frames, got {out_frames}");

        let seeked = dec.seek(0.25).expect("seek");
        assert!((seeked - 0.25).abs() < 0.05);
        resampler.reset();
        match dec.decode_next_stereo(&mut raw).expect("decode after seek") {
            DecodeStep::Samples(n) => assert!(n > 0),
            DecodeStep::Eof => panic!("unexpected EOF after seek to 0.25s"),
        }
    }

    #[test]
    fn duration_uses_time_base_first_for_mkv_ms_and_mp4_timescale() {
        use super::compute_duration_sec;
        use symphonia::core::units::TimeBase;

        // WebM / MKV: n_frames is milliseconds (time_base = 1/1000), NOT 48 kHz samples!
        let mkv = compute_duration_sec(Some(204_000), Some(48_000), Some(TimeBase::new(1, 1000)));
        assert!((mkv - 204.0).abs() < 0.001, "expected 204.0s, got {mkv}");

        // ISOMP4: n_frames is timescale ticks (1/44100)
        let mp4 = compute_duration_sec(
            Some(44_100 * 185),
            Some(44_100),
            Some(TimeBase::new(1, 44_100)),
        );
        assert!((mp4 - 185.0).abs() < 0.001, "expected 185.0s, got {mp4}");

        // Fallback when time_base is absent
        let fallback = compute_duration_sec(Some(48_000 * 12), Some(48_000), None);
        assert!((fallback - 12.0).abs() < 0.001);
    }

    #[test]
    fn opus_encode_decode_roundtrip_produces_finite_stereo_pcm() {
        use rusty_opus::{Application, OpusDecoder, OpusEncoder};

        let mut enc = OpusEncoder::new(48_000, 2, Application::Audio).expect("opus encoder");
        enc.bitrate_bps = 128_000;
        let mut dec = OpusDecoder::new(48_000, 2).expect("opus decoder");
        let frame = 960usize;
        let mut input = vec![0.0f32; frame * 2];
        for i in 0..frame {
            let s = (2.0 * PI * 440.0 * i as f64 / 48_000.0).sin() as f32 * 0.4;
            input[i * 2] = s;
            input[i * 2 + 1] = s * 0.9;
        }
        let mut packet = vec![0u8; 1500];
        let pkt_len = enc.encode(&input, frame, &mut packet).expect("opus encode");
        let mut decoded = vec![0.0f32; 5760 * 2];
        let out_frames = dec
            .decode(&packet[..pkt_len], 5760, &mut decoded)
            .expect("opus decode");
        assert_eq!(out_frames, frame);
        assert!(decoded[..out_frames * 2].iter().all(|s| s.is_finite()));
        assert!(decoded[..out_frames * 2].iter().any(|s| s.abs() > 0.05));
    }

    fn ebml_elem(id: &[u8], body: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(id.len() + 4 + body.len());
        out.extend_from_slice(id);
        let size_vint = 0x1000_0000u32 | (body.len() as u32);
        out.extend_from_slice(&size_vint.to_be_bytes());
        out.extend_from_slice(body);
        out
    }

    fn build_webm_opus_3s() -> Vec<u8> {
        use rusty_opus::{Application, OpusEncoder};

        let mut enc = OpusEncoder::new(48_000, 2, Application::Audio).expect("opus encoder");
        enc.bitrate_bps = 96_000;
        let frame_samples = 960usize; // 20 ms
        let mut pcm = vec![0.0f32; frame_samples * 2];
        let mut pkt = vec![0u8; 1500];

        let mut ebml_body = Vec::new();
        ebml_body.extend(ebml_elem(&[0x42, 0x86], &[1])); // EBMLVersion
        ebml_body.extend(ebml_elem(&[0x42, 0xF7], &[1])); // EBMLReadVersion
        ebml_body.extend(ebml_elem(&[0x42, 0xF2], &[4])); // EBMLMaxIDLength
        ebml_body.extend(ebml_elem(&[0x42, 0xF3], &[8])); // EBMLMaxSizeLength
        ebml_body.extend(ebml_elem(&[0x42, 0x82], b"webm")); // DocType
        ebml_body.extend(ebml_elem(&[0x42, 0x87], &[4])); // DocTypeVersion
        ebml_body.extend(ebml_elem(&[0x42, 0x85], &[2])); // DocTypeReadVersion

        let mut info_body = Vec::new();
        info_body.extend(ebml_elem(&[0x2A, 0xD7, 0xB1], &1_000_000u32.to_be_bytes())); // 1ms
        info_body.extend(ebml_elem(&[0x44, 0x89], &3000.0_f64.to_be_bytes())); // 3s

        let mut opus_head = Vec::with_capacity(19);
        opus_head.extend_from_slice(b"OpusHead");
        opus_head.push(1); // version
        opus_head.push(2); // channels
        opus_head.extend_from_slice(&0u16.to_le_bytes()); // pre-skip
        opus_head.extend_from_slice(&48_000u32.to_le_bytes()); // input rate
        opus_head.extend_from_slice(&0i16.to_le_bytes()); // gain
        opus_head.push(0); // mapping family

        let mut audio_body = Vec::new();
        audio_body.extend(ebml_elem(&[0xB5], &48_000.0_f64.to_be_bytes()));
        audio_body.extend(ebml_elem(&[0x9F], &[2]));

        let mut entry_body = Vec::new();
        entry_body.extend(ebml_elem(&[0xD7], &[1])); // TrackNumber
        entry_body.extend(ebml_elem(&[0x73, 0xC5], &[1])); // TrackUid
        entry_body.extend(ebml_elem(&[0x83], &[2])); // Audio track
        entry_body.extend(ebml_elem(&[0x86], b"A_OPUS"));
        entry_body.extend(ebml_elem(&[0x63, 0xA2], &opus_head));
        entry_body.extend(ebml_elem(&[0xE1], &audio_body));
        let tracks_body = ebml_elem(&[0xAE], &entry_body);

        let mut seg_body = Vec::new();
        seg_body.extend(ebml_elem(&[0x15, 0x49, 0xA9, 0x66], &info_body));
        seg_body.extend(ebml_elem(&[0x16, 0x54, 0xAE, 0x6B], &tracks_body));

        let mut sample_idx = 0usize;
        for cluster_ms in [0u32, 1000u32, 2000u32] {
            let mut cl_body = Vec::new();
            cl_body.extend(ebml_elem(&[0xE7], &cluster_ms.to_be_bytes()));
            for rel in 0..50u16 {
                for i in 0..frame_samples {
                    let t = (sample_idx + i) as f64 / 48_000.0;
                    let s = (2.0 * PI * 440.0 * t).sin() as f32 * 0.35;
                    pcm[i * 2] = s;
                    pcm[i * 2 + 1] = s;
                }
                sample_idx += frame_samples;
                let n = enc.encode(&pcm, frame_samples, &mut pkt).expect("encode opus");
                let mut sb = Vec::with_capacity(4 + n);
                sb.push(0x81); // Track 1 vint
                sb.extend_from_slice(&(rel * 20).to_be_bytes());
                sb.push(0x80); // keyframe flag
                sb.extend_from_slice(&pkt[..n]);
                cl_body.extend(ebml_elem(&[0xA3], &sb));
            }
            seg_body.extend(ebml_elem(&[0x1F, 0x43, 0xB6, 0x75], &cl_body));
        }

        let mut out = ebml_elem(&[0x1A, 0x45, 0xDF, 0xA3], &ebml_body);
        out.extend(ebml_elem(&[0x18, 0x53, 0x80, 0x67], &seg_body));
        out
    }

    #[test]
    fn webm_opus_seeks_forward_and_backward_accurately() {
        let webm = build_webm_opus_3s();
        let mut dec = AudioTrackDecoder::open(Box::new(Cursor::new(webm)), Some("webm"))
            .expect("open webm opus decoder");
        let mut pcm = Vec::new();

        // Decode forward past 1.2s (60+ 20ms frames).
        let mut total_frames = 0usize;
        while total_frames < 65 * 960 {
            match dec.decode_next_stereo(&mut pcm).expect("decode forward") {
                DecodeStep::Samples(n) => total_frames += n,
                DecodeStep::Eof => break,
            }
        }
        assert!(total_frames >= 60 * 960, "expected >=1.2s decoded, got {total_frames}");

        // Seek backward to 0.2s — previously symphonia-format-mkv stayed at ~1.2s+!
        let back = dec.seek(0.2).expect("backward seek 0.2s");
        assert!(back <= 0.35, "expected backward seek <= 0.35s, got {back}");
        match dec.decode_next_stereo(&mut pcm).expect("decode after 0.2s seek") {
            DecodeStep::Samples(n) => {
                assert!(n > 0);
                assert!(pcm.iter().all(|s| s.is_finite()));
            }
            DecodeStep::Eof => panic!("unexpected EOF after backward seek to 0.2s"),
        }

        // Seek backward to 0.0s — must rewind cleanly to start.
        let start = dec.seek(0.0).expect("seek 0.0s");
        assert!(start <= 0.05, "expected seek to start <= 0.05s, got {start}");
        match dec.decode_next_stereo(&mut pcm).expect("decode after 0.0s seek") {
            DecodeStep::Samples(n) => assert!(n > 0),
            DecodeStep::Eof => panic!("unexpected EOF after seek to 0.0s"),
        }
    }
}
