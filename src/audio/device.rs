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
        || lower.contains("moondrop")
        || lower.contains("dawn pro")
        || lower.contains("moonriver")
        || lower.contains("chu ii")
        || lower.contains("free dsp")
        || lower.contains("space travel")
        || lower.contains("qudelix")
        || lower.contains("fiio ka")
        || lower.contains("fiio btr")
        || lower.contains("apple usb-c")
        || lower.contains("galaxy buds")
        || lower.contains("bose qc")
        || lower.contains("truthear")
        || lower.contains("jabra")
        || lower.contains("beats")
        || lower.contains("momentum")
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

/// Classify a Windows APO CLSID friendly name or DLL path into a known vendor label.
pub fn classify_apo_vendor(raw: &str) -> Option<&'static str> {
    let s = raw.to_ascii_lowercase();
    if s.contains("dtsapo") || s.contains("dts_mfx") || s.contains("dts_efx") || s.contains("dts") {
        Some("DTS")
    } else if s.contains("dolby") || s.contains("atmos") || s.contains("dax") {
        Some("Dolby")
    } else if s.contains("harman") || s.contains("kardon") {
        Some("Harman Kardon")
    } else if s.contains("nahimic") || s.contains("a-volute") || s.contains("sonic studio") {
        Some("Nahimic")
    } else if s.contains("maxxaudio") || s.contains("waves") {
        Some("MaxxAudio")
    } else if s.contains("sonarworks") || s.contains("soundid") {
        Some("Sonarworks")
    } else if s.contains("equalizerapo") || s.contains("equalizer apo") {
        Some("Equalizer APO")
    } else if s.contains("windows sonic") || s.contains("spatialaudio") {
        Some("Windows Sonic")
    } else if s.contains("rtkapo") || s.contains("realtek") {
        Some("Realtek")
    } else {
        None
    }
}

/// Returns true when the vendor APO applies spatialization / virtual surround processing.
pub fn is_spatial_apo_vendor(vendor: &str) -> bool {
    matches!(
        vendor,
        "DTS" | "Dolby" | "Windows Sonic" | "Nahimic" | "MaxxAudio"
    )
}

/// Returns true when the vendor APO applies tonal EQ, loudness, or acoustic tuning.
pub fn is_tuning_oem_apo_vendor(vendor: &str) -> bool {
    matches!(
        vendor,
        "DTS"
            | "Dolby"
            | "Harman Kardon"
            | "Nahimic"
            | "MaxxAudio"
            | "Sonarworks"
            | "Equalizer APO"
            | "Windows Sonic"
    )
}

/// Recognize well-known digital or branded audio hardware from friendly name / instance ID.
pub fn classify_hardware_vendor(friendly_name: &str, instance_id: &str) -> Option<String> {
    let combined = format!("{friendly_name} {instance_id}").to_ascii_lowercase();
    const BRANDS: &[(&str, &str)] = &[
        ("moondrop", "Moondrop"),
        ("fiio", "FiiO"),
        ("topping", "Topping"),
        ("ifi ", "iFi"),
        ("ifi audio", "iFi"),
        ("qudelix", "Qudelix"),
        ("shanling", "Shanling"),
        ("truthear", "Truthear"),
        ("apple", "Apple"),
        ("airpods", "Apple"),
        ("sony", "Sony"),
        ("wh-1000", "Sony"),
        ("wf-1000", "Sony"),
        ("sennheiser", "Sennheiser"),
        ("momentum", "Sennheiser"),
        ("bose", "Bose"),
        ("audio-technica", "Audio-Technica"),
        ("beyerdynamic", "Beyerdynamic"),
        ("harman kardon", "Harman Kardon"),
        ("harman", "Harman Kardon"),
        ("bang & olufsen", "Bang & Olufsen"),
        ("edifier", "Edifier"),
        ("jbl", "JBL"),
        ("steelseries", "SteelSeries"),
        ("hyperx", "HyperX"),
        ("logitech", "Logitech"),
        ("razer", "Razer"),
        ("creative", "Creative"),
        ("marshall", "Marshall"),
        ("realtek", "Realtek"),
    ];
    for &(needle, label) in BRANDS {
        if combined.contains(needle) {
            return Some(label.to_string());
        }
    }
    None
}

/// Classify endpoint transport/connection type from Windows enumerator, friendly name, and instance ID.
pub fn classify_connection_type(
    enumerator: &str,
    friendly_name: &str,
    instance_id: &str,
) -> &'static str {
    let en = enumerator.to_ascii_lowercase();
    let name = friendly_name.to_ascii_lowercase();
    let inst = instance_id.to_ascii_lowercase();
    if en.contains("bth")
        || inst.contains("bth")
        || name.contains("bluetooth")
        || name.contains("hands-free")
        || name.contains("airpods")
        || name.contains("galaxy buds")
    {
        "bluetooth"
    } else if en.contains("usb")
        || name.contains("usb")
        || inst.contains("usbaudio")
        || inst.contains("vid_")
    {
        "usb"
    } else if name.contains("hdmi")
        || name.contains("displayport")
        || name.contains("nvidia high definition")
        || name.contains("amd high definition")
        || name.contains("display audio")
    {
        "hdmi"
    } else if name.contains("vb-audio")
        || name.contains("voicemeeter")
        || name.contains("virtual")
        || name.contains("cable")
    {
        "virtual"
    } else if en.contains("hdaudio")
        || inst.contains("hdaudio")
        || name.contains("realtek")
        || name.contains("high definition audio")
    {
        "analog"
    } else {
        "unknown"
    }
}

/// Extract normalized `"VID_XXXX&PID_XXXX"` from a Windows hardware/instance ID string.
pub fn extract_usb_vid_pid(text: &str) -> Option<String> {
    let upper = text.to_ascii_uppercase();
    let vid_pos = upper.find("VID_")?;
    let vid = upper.get(vid_pos + 4..vid_pos + 8)?;
    if !vid.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let after_vid = &upper[vid_pos + 8..];
    let pid_pos = after_vid.find("PID_")?;
    let pid = after_vid.get(pid_pos + 4..pid_pos + 8)?;
    if !pid.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("VID_{vid}&PID_{pid}"))
}

/// Parse `REG_SZ` or `REG_MULTI_SZ` UTF-16 registry buffer into deduplicated `{GUID}` CLSID strings.
pub fn parse_clsid_list_utf16(buf: &[u16]) -> Vec<String> {
    const ZERO_GUID: &str = "{00000000-0000-0000-0000-000000000000}";
    let mut out = Vec::new();
    for segment in buf.split(|&c| c == 0) {
        if segment.is_empty() {
            continue;
        }
        let s = String::from_utf16_lossy(segment).trim().to_string();
        if s.len() != 38 || !s.starts_with('{') || !s.ends_with('}') {
            continue;
        }
        if s.eq_ignore_ascii_case(ZERO_GUID) {
            continue;
        }
        let inner_valid = s[1..37]
            .bytes()
            .all(|b| b.is_ascii_hexdigit() || b == b'-');
        if !inner_valid {
            continue;
        }
        let norm = s.to_ascii_uppercase();
        if !out.iter().any(|existing: &String| existing == &norm) {
            out.push(norm);
        }
    }
    out
}

#[cfg(windows)]
fn extract_endpoint_guid(raw_id: &str) -> String {
    if let Some(pos) = raw_id.rfind(".{") {
        let candidate = &raw_id[pos + 1..];
        if candidate.starts_with('{') && candidate.ends_with('}') {
            return candidate.to_string();
        }
    }
    raw_id.trim().to_string()
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn reg_query_dword(
    hkey: windows::Win32::System::Registry::HKEY,
    value_name: &str,
) -> Option<u32> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegQueryValueExW, REG_DWORD, REG_VALUE_TYPE};

    let name_w = to_wide_null(value_name);
    let mut vtype = REG_VALUE_TYPE(0);
    let mut data: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut vtype),
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut size),
        )
    };
    if status.is_ok() && vtype == REG_DWORD && size == 4 {
        Some(data)
    } else {
        None
    }
}

#[cfg(windows)]
fn reg_query_utf16_raw(
    hkey: windows::Win32::System::Registry::HKEY,
    value_name: Option<&str>,
) -> Option<(windows::Win32::System::Registry::REG_VALUE_TYPE, Vec<u16>)> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegQueryValueExW, REG_MULTI_SZ, REG_SZ, REG_VALUE_TYPE};

    let name_w = value_name.map(to_wide_null);
    let name_ptr = name_w
        .as_ref()
        .map(|w| PCWSTR(w.as_ptr()))
        .unwrap_or(PCWSTR::null());

    let mut vtype = REG_VALUE_TYPE(0);
    let mut size: u32 = 0;
    let probe = unsafe { RegQueryValueExW(hkey, name_ptr, None, Some(&mut vtype), None, Some(&mut size)) };
    if probe.is_err() || !(2..=65_536).contains(&size) || (vtype != REG_SZ && vtype != REG_MULTI_SZ) {
        return None;
    }

    let words = (size as usize).div_ceil(2);
    let mut buf = vec![0u16; words];
    let mut actual_size = (words * 2) as u32;
    let read = unsafe {
        RegQueryValueExW(
            hkey,
            name_ptr,
            None,
            Some(&mut vtype),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut actual_size),
        )
    };
    if read.is_err() {
        return None;
    }
    let valid_words = (actual_size as usize / 2).min(buf.len());
    buf.truncate(valid_words);
    Some((vtype, buf))
}

#[cfg(windows)]
fn reg_query_default_string(
    root: windows::Win32::System::Registry::HKEY,
    subkey: &str,
) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, HKEY, KEY_READ};

    let sub_w = to_wide_null(subkey);
    let mut hk = HKEY::default();
    let ok = unsafe { RegOpenKeyExW(root, PCWSTR(sub_w.as_ptr()), Some(0), KEY_READ, &mut hk) };
    if ok.is_err() {
        return None;
    }
    let res = reg_query_utf16_raw(hk, None).map(|(_, buf)| {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end]).trim().to_string()
    });
    unsafe {
        let _ = RegCloseKey(hk);
    }
    res.filter(|s| !s.is_empty())
}

#[cfg(windows)]
fn inspect_clsid_vendor(clsid: &str) -> Option<&'static str> {
    use windows::Win32::System::Registry::HKEY_CLASSES_ROOT;

    if let Some(name) = reg_query_default_string(HKEY_CLASSES_ROOT, &format!("CLSID\\{clsid}")) {
        if let Some(v) = classify_apo_vendor(&name) {
            return Some(v);
        }
    }
    if let Some(dll) =
        reg_query_default_string(HKEY_CLASSES_ROOT, &format!("CLSID\\{clsid}\\InprocServer32"))
    {
        if let Some(v) = classify_apo_vendor(&dll) {
            return Some(v);
        }
    }
    None
}

#[cfg(windows)]
fn inspect_fx_properties(endpoint_id: &str) -> (Vec<String>, bool, bool) {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
    };

    if endpoint_id.is_empty() {
        return (Vec::new(), false, false);
    }
    let subkey = format!(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\MMDevices\\Audio\\Render\\{endpoint_id}\\FxProperties"
    );
    let sub_w = to_wide_null(&subkey);
    let mut fx_key = HKEY::default();
    let open = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(sub_w.as_ptr()),
            Some(0),
            KEY_READ,
            &mut fx_key,
        )
    };
    if open.is_err() {
        return (Vec::new(), false, false);
    }

    // PKEY_AudioEndpoint_Disable_SysFx: absent means enhancements allowed/enabled.
    let disable_sysfx = reg_query_dword(fx_key, "{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5");
    let sysfx_enabled = disable_sysfx != Some(1);

    let mut vendors: Vec<String> = Vec::new();
    let mut has_efx_oem_apo = false;

    const SFX_MFX_KEYS: &[&str] = &[
        "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},5",
        "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},6",
        "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},13",
        "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},14",
    ];
    const EFX_KEYS: &[&str] = &[
        "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},7",
        "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},15",
    ];

    for key_name in SFX_MFX_KEYS {
        if let Some((_, buf)) = reg_query_utf16_raw(fx_key, Some(key_name)) {
            for clsid in parse_clsid_list_utf16(&buf) {
                if let Some(vendor) = inspect_clsid_vendor(&clsid) {
                    if !vendors.iter().any(|v| v == vendor) {
                        vendors.push(vendor.to_string());
                    }
                }
            }
        }
    }

    for key_name in EFX_KEYS {
        if let Some((_, buf)) = reg_query_utf16_raw(fx_key, Some(key_name)) {
            for clsid in parse_clsid_list_utf16(&buf) {
                if let Some(vendor) = inspect_clsid_vendor(&clsid) {
                    if is_tuning_oem_apo_vendor(vendor) {
                        has_efx_oem_apo = true;
                    }
                    if !vendors.iter().any(|v| v == vendor) {
                        vendors.push(vendor.to_string());
                    }
                }
            }
        }
    }

    unsafe {
        let _ = RegCloseKey(fx_key);
    }

    // Order tuning/spatial OEM vendors first, generic "Realtek" last.
    vendors.sort_by_key(|v| if v == "Realtek" { 1u8 } else { 0u8 });
    (vendors, has_efx_oem_apo, sysfx_enabled)
}

#[cfg(windows)]
pub fn detect_default_output_device() -> OutputDeviceInfo {
    use windows::core::GUID;
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED, STGM_READ,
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
    // PKEY_Device_EnumeratorName {A45C254E-DF1C-4EFD-8020-67D146A850E0}, pid 24
    const PKEY_ENUMERATOR_NAME: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0),
        pid: 24,
    };
    // PKEY_Device_InstanceId {78C34FC8-104A-4ACA-9EA4-524D52996E57}, pid 256
    const PKEY_INSTANCE_ID: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x78C34FC8_104A_4ACA_9EA4_524D52996E57),
        pid: 256,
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

            let endpoint_id = match device.GetId() {
                Ok(id_ptr) => {
                    let s = id_ptr.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(id_ptr.0 as *const core::ffi::c_void));
                    extract_endpoint_guid(&s)
                }
                Err(_) => String::new(),
            };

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

            let enumerator_name = store
                .GetValue(&PKEY_ENUMERATOR_NAME)
                .ok()
                .map(|v| v.to_string().trim().to_string())
                .unwrap_or_default();

            let instance_id = store
                .GetValue(&PKEY_INSTANCE_ID)
                .ok()
                .map(|v| v.to_string().trim().to_string())
                .unwrap_or_default();

            let (apo_vendors, has_efx_oem_apo, sysfx_enabled) =
                inspect_fx_properties(&endpoint_id);
            let form_factor = classify_form_factor(raw_code, &device_name).to_string();
            let connection_type =
                classify_connection_type(&enumerator_name, &device_name, &instance_id).to_string();
            let hardware_vendor = classify_hardware_vendor(&device_name, &instance_id);
            let usb_vid_pid = extract_usb_vid_pid(&instance_id)
                .or_else(|| extract_usb_vid_pid(&device_name));

            Some(OutputDeviceInfo {
                form_factor,
                device_name,
                platform: std::env::consts::OS.to_string(),
                endpoint_id,
                connection_type,
                hardware_vendor,
                usb_vid_pid,
                apo_vendors,
                has_efx_oem_apo,
                sysfx_enabled,
            })
        })();

        if should_uninit {
            CoUninitialize();
        }

        outcome.unwrap_or_else(|| OutputDeviceInfo {
            device_name: "Default Windows Audio".to_string(),
            ..Default::default()
        })
    };
    store_cached_device(&info);
    info
}

#[cfg(not(windows))]
pub fn detect_default_output_device() -> OutputDeviceInfo {
    let info = OutputDeviceInfo {
        device_name: "System Default Output".to_string(),
        ..Default::default()
    };
    store_cached_device(&info);
    info
}

#[cfg(test)]
mod tests {
    use super::{
        classify_apo_vendor, classify_connection_type, classify_form_factor,
        classify_hardware_vendor, extract_usb_vid_pid, get_cached_device_if_fresh,
        is_spatial_apo_vendor, is_tuning_oem_apo_vendor, parse_clsid_list_utf16, DEVICE_CACHE_TTL,
    };
    use crate::models::OutputDeviceInfo;
    use std::time::{Duration, Instant};

    #[test]
    fn classifies_headphones_headsets_and_usb_dacs() {
        assert_eq!(classify_form_factor(3, "Realtek Audio"), "headphones");
        assert_eq!(classify_form_factor(5, "HyperX Cloud"), "headphones");
        assert_eq!(classify_form_factor(1, "Sony WH-1000XM5 Stereo"), "headphones");
        assert_eq!(classify_form_factor(1, "Moondrop Dawn Pro"), "headphones");
        assert_eq!(classify_form_factor(1, "Apple USB-C to 3.5mm"), "headphones");
        assert_eq!(classify_form_factor(1, "FiiO KA13 USB Audio"), "headphones");
    }

    #[test]
    fn classifies_apo_vendors_and_roles() {
        assert_eq!(classify_apo_vendor("DTS_EFX_APO Class"), Some("DTS"));
        assert_eq!(
            classify_apo_vendor(r"C:\Windows\System32\DTS\PC\APO4x\dtsapo64.dll"),
            Some("DTS")
        );
        assert_eq!(classify_apo_vendor("Dolby DAX3 APO"), Some("Dolby"));
        assert_eq!(classify_apo_vendor("Harman Kardon Audio FX"), Some("Harman Kardon"));
        assert_eq!(classify_apo_vendor("A-Volute Nahimic MFX"), Some("Nahimic"));
        assert_eq!(classify_apo_vendor("Waves MaxxAudio Pro"), Some("MaxxAudio"));
        assert_eq!(classify_apo_vendor("SoundID Reference APO"), Some("Sonarworks"));
        assert_eq!(classify_apo_vendor("EqualizerAPO"), Some("Equalizer APO"));
        assert_eq!(classify_apo_vendor("Windows Sonic"), Some("Windows Sonic"));
        assert_eq!(classify_apo_vendor("RtkAPOSFX Class"), Some("Realtek"));
        assert_eq!(classify_apo_vendor("Unknown Generic APO"), None);

        assert!(is_spatial_apo_vendor("DTS"));
        assert!(is_spatial_apo_vendor("Dolby"));
        assert!(!is_spatial_apo_vendor("Harman Kardon"));
        assert!(!is_spatial_apo_vendor("Realtek"));
        assert!(is_tuning_oem_apo_vendor("Harman Kardon"));
        assert!(is_tuning_oem_apo_vendor("Equalizer APO"));
        assert!(!is_tuning_oem_apo_vendor("Realtek"));
    }

    #[test]
    fn classifies_connection_vendor_and_usb_ids() {
        assert_eq!(
            classify_connection_type("USB", "Moondrop Dawn Pro", r"USB\VID_3302&PID_0001\123"),
            "usb"
        );
        assert_eq!(
            classify_connection_type("BTH", "Sony WH-1000XM5", r"BTHENUM\DEV_1234"),
            "bluetooth"
        );
        assert_eq!(
            classify_connection_type("HDAUDIO", "NVIDIA High Definition Audio", "HDAUDIO\\FUNC_01"),
            "hdmi"
        );
        assert_eq!(
            classify_connection_type("HDAUDIO", "Speakers (Realtek(R) Audio)", "HDAUDIO\\FUNC_01"),
            "analog"
        );
        assert_eq!(
            extract_usb_vid_pid(r"USB\vid_3302&pid_00ab\6&1234"),
            Some("VID_3302&PID_00AB".to_string())
        );
        assert_eq!(extract_usb_vid_pid("HDAUDIO\\FUNC_01"), None);
        assert_eq!(
            classify_hardware_vendor("Moondrop Dawn Pro", ""),
            Some("Moondrop".to_string())
        );
        assert_eq!(
            classify_hardware_vendor("Speakers (Realtek(R) Audio)", ""),
            Some("Realtek".to_string())
        );
    }

    #[test]
    fn parses_multi_sz_clsid_lists_and_ignores_zero_guid() {
        let raw = "{00000000-0000-0000-0000-000000000000}\0{fcdd3010-bb3f-4b24-8074-a18fc7d558f7}\0{A296D363-EE83-4af9-9BE7-729C1296150A}\0{FCDD3010-BB3F-4B24-8074-A18FC7D558F7}\0invalid\0\0";
        let utf16: Vec<u16> = raw.encode_utf16().collect();
        let parsed = parse_clsid_list_utf16(&utf16);
        assert_eq!(
            parsed,
            vec![
                "{FCDD3010-BB3F-4B24-8074-A18FC7D558F7}".to_string(),
                "{A296D363-EE83-4AF9-9BE7-729C1296150A}".to_string(),
            ]
        );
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
            ..Default::default()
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
