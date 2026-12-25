use crate::models::OutputDeviceInfo;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const DEVICE_CACHE_TTL: Duration = Duration::from_secs(4);

fn device_cache() -> &'static Mutex<Option<(Instant, OutputDeviceInfo)>> {
    static CACHE: OnceLock<Mutex<Option<(Instant, OutputDeviceInfo)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn store_cached_device(info: &OutputDeviceInfo) {
    if let Ok(mut guard) = device_cache().lock() {
        *guard = Some((Instant::now(), info.clone()));
    }
}

fn get_cached_device_if_fresh(
    entry: &Option<(Instant, OutputDeviceInfo)>,
    now: Instant,
    ttl: Duration,
) -> Option<OutputDeviceInfo> {
    let (ts, info) = entry.as_ref()?;
    if now.saturating_duration_since(*ts) < ttl {
        Some(info.clone())
    } else {
        None
    }
}

/// Returns a cached output device snapshot if younger than 4s; otherwise queries OS audio APIs.
pub fn detect_default_output_device_cached() -> OutputDeviceInfo {
    if let Ok(guard) = device_cache().lock() {
        if let Some(hit) = get_cached_device_if_fresh(&guard, Instant::now(), DEVICE_CACHE_TTL) {
            return hit;
        }
    }
    detect_default_output_device()
}

/// Classify a Windows `EndpointFormFactor` numeric code + friendly device name into a
/// DSP-ready hardware category.
/// Codes from Windows `EndpointFormFactor`:
/// - `1` Speakers, `2` LineLevel, `3` Headphones, `5` Headset, `8` Digital, `9` SPDIF
pub fn classify_form_factor(raw_code: u32, friendly_name: &str) -> &'static str {
    let lower = friendly_name.to_ascii_lowercase();
    if matches!(raw_code, 3 | 5)
        || lower.contains("headphone")
        || lower.contains("headset")
        || lower.contains("earbud")
        || lower.contains("airpods")
        || lower.contains("wh-1000")
        || lower.contains("wf-1000")
        || lower.contains("iem")
    {
        return "headphones";
    }

    if lower.contains("laptop")
        || lower.contains("internal")
        || lower.contains("built-in")
        || lower.contains("notebook")
        || lower.contains("monitor")
        || lower.contains("display audio")
    {
        return "small_speakers";
    }

    match raw_code {
        1 | 2 | 8 | 9 => "speakers",
        0 | 4 | 6 | 7 | 10 => "small_speakers",
        _ => "unknown",
    }
}

#[cfg(windows)]
pub fn detect_default_output_device() -> OutputDeviceInfo {
    use windows::core::GUID;
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
        STGM_READ,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;

    // PKEY_AudioEndpoint_FormFactor {1DA5D803-D492-4EDD-8C23-E0C0FFEE7F0E}, pid 0
    const PKEY_FORM_FACTOR: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x1DA5D803_D492_4EDD_8C23_E0C0FFEE7F0E),
        pid: 0,
    };
    // PKEY_Device_FriendlyName {A45C254E-DF1C-4EFD-8020-67D146A850E0}, pid 14
    const PKEY_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0),
        pid: 14,
    };

    let info = unsafe {
        let init_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let should_uninit = init_hr.is_ok();

        let outcome = (|| -> Option<OutputDeviceInfo> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .ok()?;
            let store: IPropertyStore = device.OpenPropertyStore(STGM_READ).ok()?;

            let device_name = store
                .GetValue(&PKEY_FRIENDLY_NAME)
                .ok()
                .map(|v| v.to_string().trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Default Windows Audio".to_string());

            let raw_code = store
                .GetValue(&PKEY_FORM_FACTOR)
                .ok()
                .and_then(|v| v.to_string().trim().parse::<u32>().ok())
                .unwrap_or(u32::MAX);

            let form_factor = classify_form_factor(raw_code, &device_name).to_string();
            Some(OutputDeviceInfo {
                form_factor,
                device_name,
                platform: std::env::consts::OS.to_string(),
            })
        })();

        if should_uninit {
            CoUninitialize();
        }

        outcome.unwrap_or_else(|| OutputDeviceInfo {
            form_factor: "unknown".to_string(),
            device_name: "Default Windows Audio".to_string(),
            platform: std::env::consts::OS.to_string(),
        })
    };
    store_cached_device(&info);
    info
}

#[cfg(not(windows))]
pub fn detect_default_output_device() -> OutputDeviceInfo {
    let info = OutputDeviceInfo {
        form_factor: "unknown".to_string(),
        device_name: "System Default Output".to_string(),
        platform: std::env::consts::OS.to_string(),
    };
    store_cached_device(&info);
    info
}

#[cfg(test)]
mod tests {
    use super::{classify_form_factor, get_cached_device_if_fresh, DEVICE_CACHE_TTL};
    use crate::models::OutputDeviceInfo;
    use std::time::{Duration, Instant};

    #[test]
    fn classifies_headphones_and_headsets() {
        assert_eq!(classify_form_factor(3, "Realtek Audio"), "headphones");
        assert_eq!(classify_form_factor(5, "HyperX Cloud"), "headphones");
        assert_eq!(classify_form_factor(1, "Sony WH-1000XM5 Stereo"), "headphones");
    }

    #[test]
    fn classifies_desktop_and_laptop_speakers() {
        assert_eq!(classify_form_factor(1, "Edifier S1000MKII Speakers"), "speakers");
        assert_eq!(classify_form_factor(9, "USB Optical SPDIF"), "speakers");
        assert_eq!(
            classify_form_factor(1, "Realtek Internal Laptop Speakers"),
            "small_speakers"
        );
        assert_eq!(
            classify_form_factor(1, "LG HDR Monitor Display Audio"),
            "small_speakers"
        );
        assert_eq!(classify_form_factor(99, "Unknown Device"), "unknown");
    }

    #[test]
    fn cache_returns_recent_entry_and_expires_old_entry() {
        let now = Instant::now();
        let sample = OutputDeviceInfo {
            form_factor: "headphones".to_string(),
            device_name: "Test Headset".to_string(),
            platform: "windows".to_string(),
        };
        let fresh_entry = Some((now, sample.clone()));
        let hit = get_cached_device_if_fresh(
            &fresh_entry,
            now + Duration::from_millis(500),
            DEVICE_CACHE_TTL,
        );
        assert_eq!(hit.map(|d| d.device_name), Some("Test Headset".to_string()));

        let expired_entry = Some((now, sample));
        let miss = get_cached_device_if_fresh(
            &expired_entry,
            now + DEVICE_CACHE_TTL + Duration::from_millis(10),
            DEVICE_CACHE_TTL,
        );
        assert!(miss.is_none());
    }
}
