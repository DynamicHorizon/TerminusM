#[cfg(windows)]
mod imp {
    use std::collections::{HashMap, HashSet};
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Condvar, Mutex};
    use std::thread::JoinHandle;
    use std::time::Duration;
    use tao::platform::windows::WindowExtWindows;
    use windows::core::{w, Interface, GUID, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, FILETIME, HANDLE, HWND, PROPERTYKEY,
    };
    use windows::Win32::Media::Audio::{
        eRender, AudioSessionStateExpired, IAudioSessionControl, IAudioSessionControl2,
        IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows::Win32::System::Threading::{
        CreateMutexW, GetCurrentProcess, GetProcessTimes, OpenProcess, SetProcessWorkingSetSize,
        TerminateProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_QUOTA, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::{
        IPropertyStore, SHGetPropertyStoreForWindow,
    };
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    const APP_AUMID: PCWSTR = w!("TerminusM.Desktop.App");
    const APP_DISPLAY_NAME: PCWSTR = w!("TerminusM");
    const APP_ICO_BYTES: &[u8] = include_bytes!("../assets/icon.ico");

    // Fixed grouping GUID so multiple WebView2 streams merge into a single Volume Mixer slider.
    const TERMINUSM_AUDIO_GROUP_GUID: GUID =
        GUID::from_u128(0x7465726D_696E_4D31_9B20_617564696F31);

    // System.AppUserModel property keys (fmtid {9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3})
    const FMTID_APP_USER_MODEL: GUID = GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3);
    const PKEY_AUMID_ID: PROPERTYKEY = PROPERTYKEY {
        fmtid: FMTID_APP_USER_MODEL,
        pid: 5,
    };
    const PKEY_AUMID_RELAUNCH_DISPLAY_NAME: PROPERTYKEY = PROPERTYKEY {
        fmtid: FMTID_APP_USER_MODEL,
        pid: 4,
    };
    const PKEY_AUMID_RELAUNCH_ICON: PROPERTYKEY = PROPERTYKEY {
        fmtid: FMTID_APP_USER_MODEL,
        pid: 3,
    };
    const PKEY_AUMID_RELAUNCH_COMMAND: PROPERTYKEY = PROPERTYKEY {
        fmtid: FMTID_APP_USER_MODEL,
        pid: 2,
    };

    pub struct HandleGuard(HANDLE);

    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    pub fn acquire_single_instance_or_focus() -> Option<HandleGuard> {
        unsafe {
            let Ok(mutex) = CreateMutexW(None, false, w!("Local\\TerminusM.SingleInstance.Mutex"))
            else {
                return None;
            };
            if GetLastError() == ERROR_ALREADY_EXISTS {
                if let Ok(hwnd) = FindWindowW(PCWSTR::null(), w!("TerminusM")) {
                    if !hwnd.0.is_null() {
                        let _ = ShowWindow(hwnd, SW_SHOW);
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                        let _ = SetForegroundWindow(hwnd);
                    }
                }
                let _ = CloseHandle(mutex);
                return None;
            }
            Some(HandleGuard(mutex))
        }
    }

    pub fn attach_kill_on_close_job() -> Option<HandleGuard> {
        unsafe {
            let Ok(job) = CreateJobObjectW(None, PCWSTR::null()) else {
                return None;
            };
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags =
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
            let set_ok = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .is_ok();
            if set_ok && AssignProcessToJobObject(job, GetCurrentProcess()).is_ok() {
                Some(HandleGuard(job))
            } else {
                let _ = CloseHandle(job);
                None
            }
        }
    }

    pub(super) fn ensure_ico_file(data_dir: &Path) -> PathBuf {
        let _ = std::fs::create_dir_all(data_dir);
        let ico_path = data_dir.join("terminusm.ico");
        let needs_write = match std::fs::metadata(&ico_path) {
            Ok(meta) => meta.len() != APP_ICO_BYTES.len() as u64,
            Err(_) => true,
        };
        if needs_write {
            let _ = std::fs::write(&ico_path, APP_ICO_BYTES);
        }
        ico_path
    }

    pub fn init_app_identity(data_dir: &Path) -> PathBuf {
        unsafe {
            let _ = SetCurrentProcessExplicitAppUserModelID(APP_AUMID);
        }
        ensure_ico_file(data_dir)
    }

    pub fn apply_window_identity(window: &tao::window::Window, icon_path: &Path) {
        let hwnd = HWND(window.hwnd() as *mut _);
        let icon_str = icon_path.to_string_lossy().to_string();
        let exe_str = std::env::current_exe()
            .ok()
            .map(|p| p.to_string_lossy().to_string());

        unsafe {
            if let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(hwnd) {
                let _ = store.SetValue(&PKEY_AUMID_ID, &PROPVARIANT::from("TerminusM.Desktop.App"));
                let _ = store.SetValue(
                    &PKEY_AUMID_RELAUNCH_DISPLAY_NAME,
                    &PROPVARIANT::from("TerminusM"),
                );
                let _ = store.SetValue(
                    &PKEY_AUMID_RELAUNCH_ICON,
                    &PROPVARIANT::from(icon_str.as_str()),
                );
                if let Some(ref exe) = exe_str {
                    let _ = store.SetValue(
                        &PKEY_AUMID_RELAUNCH_COMMAND,
                        &PROPVARIANT::from(exe.as_str()),
                    );
                }
                let _ = store.Commit();
            }
        }
    }

    pub(super) fn is_brandable_exe_name(name: &str) -> bool {
        let file = name.rsplit(['\\', '/']).next().unwrap_or(name).trim();
        file.eq_ignore_ascii_case("terminus-m.exe")
            || file.eq_ignore_ascii_case("msedgewebview2.exe")
    }

    pub(super) fn is_brandable_session_id(sid: &str) -> bool {
        let lower = sid.to_ascii_lowercase();
        lower.contains("terminus-m.exe") || lower.contains("msedgewebview2.exe")
    }

    pub(super) fn is_valid_child_timestamp(
        parent_created: Option<u64>,
        child_created: Option<u64>,
    ) -> bool {
        match (parent_created, child_created) {
            (Some(p), Some(c)) => c >= p,
            _ => false,
        }
    }

    fn utf16_z_to_string(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    fn filetime_to_u64(ft: FILETIME) -> u64 {
        ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
    }

    fn process_creation_time(pid: u32) -> Option<u64> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut creation = FILETIME::default();
            let mut exit = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            let ok = GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user).is_ok();
            let _ = CloseHandle(handle);
            ok.then(|| filetime_to_u64(creation))
        }
    }

    /// Walks running processes once and returns `root_pid` plus descendant `terminus-m.exe`
    /// and `msedgewebview2.exe` PIDs whose creation time is not earlier than their parent,
    /// preventing Windows PID reuse from ever pulling third-party apps into the family set.
    pub(super) fn collect_descendant_pids(root_pid: u32) -> HashSet<u32> {
        struct ProcNode {
            pid: u32,
            exe_name: String,
        }

        let Some(root_created) = process_creation_time(root_pid) else {
            return HashSet::from([root_pid]);
        };

        let mut children: HashMap<u32, Vec<ProcNode>> = HashMap::new();
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return HashSet::from([root_pid]);
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snap, &mut entry).is_ok() {
                loop {
                    let exe_name = utf16_z_to_string(&entry.szExeFile);
                    if entry.th32ProcessID != 0 && is_brandable_exe_name(&exe_name) {
                        children
                            .entry(entry.th32ParentProcessID)
                            .or_default()
                            .push(ProcNode {
                                pid: entry.th32ProcessID,
                                exe_name,
                            });
                    }
                    if Process32NextW(snap, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }

        let mut family = HashSet::from([root_pid]);
        let mut stack = vec![(root_pid, root_created)];
        while let Some((pid, parent_created)) = stack.pop() {
            if let Some(kids) = children.get(&pid) {
                for kid in kids {
                    if !is_brandable_exe_name(&kid.exe_name) {
                        continue;
                    }
                    let kid_created = process_creation_time(kid.pid);
                    if is_valid_child_timestamp(Some(parent_created), kid_created)
                        && family.insert(kid.pid)
                    {
                        stack.push((kid.pid, kid_created.unwrap_or(parent_created)));
                    }
                }
            }
        }
        family
    }

    unsafe fn take_pwstr(res: windows::core::Result<PWSTR>) -> String {
        match res {
            Ok(ptr) if !ptr.is_null() => {
                let text = ptr.to_string().unwrap_or_default();
                CoTaskMemFree(Some(ptr.0 as *const std::ffi::c_void));
                text
            }
            _ => String::new(),
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn brand_matching_audio_sessions(root_pid: u32, icon_path: &str) {
        let family_pids = collect_descendant_pids(root_pid);
        let icon_wide = to_wide_null(icon_path);

        let Ok(enumerator): windows::core::Result<IMMDeviceEnumerator> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return;
        };
        let Ok(collection) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else {
            return;
        };
        let Ok(dev_count) = collection.GetCount() else {
            return;
        };

        for dev_idx in 0..dev_count {
            let Ok(device) = collection.Item(dev_idx) else {
                continue;
            };
            let Ok(manager): windows::core::Result<IAudioSessionManager2> =
                device.Activate(CLSCTX_ALL, None)
            else {
                continue;
            };
            let Ok(sessions) = manager.GetSessionEnumerator() else {
                continue;
            };
            let Ok(sess_count) = sessions.GetCount() else {
                continue;
            };

            for sess_idx in 0..sess_count {
                let Ok(control): windows::core::Result<IAudioSessionControl> =
                    sessions.GetSession(sess_idx)
                else {
                    continue;
                };
                if matches!(control.GetState(), Ok(state) if state == AudioSessionStateExpired) {
                    continue;
                }
                let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                let Ok(session_pid) = control2.GetProcessId() else {
                    continue;
                };
                if session_pid == 0 || !family_pids.contains(&session_pid) {
                    continue;
                }

                let sid = take_pwstr(control2.GetSessionIdentifier());
                if !is_brandable_session_id(&sid) {
                    continue;
                }

                let current_name = take_pwstr(control.GetDisplayName());
                if current_name != "TerminusM" {
                    let _ = control.SetDisplayName(APP_DISPLAY_NAME, std::ptr::null());
                }

                let current_icon = take_pwstr(control.GetIconPath());
                if !current_icon.eq_ignore_ascii_case(icon_path) {
                    let _ = control.SetIconPath(PCWSTR(icon_wide.as_ptr()), std::ptr::null());
                }

                if control
                    .GetGroupingParam()
                    .map(|g| g != TERMINUSM_AUDIO_GROUP_GUID)
                    .unwrap_or(false)
                {
                    let _ =
                        control.SetGroupingParam(&TERMINUSM_AUDIO_GROUP_GUID, std::ptr::null());
                }
            }
        }
    }

    struct BrandState {
        playing: bool,
        kick_gen: u64,
        shutdown: bool,
    }

    pub struct VolumeMixerBrander {
        state: Arc<(Mutex<BrandState>, Condvar)>,
        thread: Mutex<Option<JoinHandle<()>>>,
    }

    impl VolumeMixerBrander {
        pub fn notify_playback_active(&self, playing: bool) {
            if let Ok(mut g) = self.state.0.lock() {
                let starting = playing && !g.playing;
                g.playing = playing;
                if starting {
                    g.kick_gen = g.kick_gen.wrapping_add(1);
                }
                self.state.1.notify_one();
            }
        }

        pub fn shutdown(&self) {
            if let Ok(mut g) = self.state.0.lock() {
                g.shutdown = true;
                self.state.1.notify_one();
            }
            if let Ok(mut t) = self.thread.lock() {
                if let Some(handle) = t.take() {
                    let _ = handle.join();
                }
            }
        }
    }

    impl Drop for VolumeMixerBrander {
        fn drop(&mut self) {
            self.shutdown();
        }
    }

    pub fn spawn_volume_mixer_brander(icon_path: PathBuf) -> VolumeMixerBrander {
        let root_pid = std::process::id();
        let icon_str = icon_path.to_string_lossy().to_string();
        let state = Arc::new((
            Mutex::new(BrandState {
                playing: false,
                kick_gen: 0,
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let st_c = Arc::clone(&state);
        let thread = std::thread::Builder::new()
            .name("terminusm-audio-brand".to_string())
            .spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                // Two quick boot passes to brand any initial audio session, then park on Condvar.
                for wait_ms in [350u64, 1500u64] {
                    let guard = st_c.0.lock().unwrap_or_else(|e| e.into_inner());
                    let (g, _) = st_c
                        .1
                        .wait_timeout_while(guard, Duration::from_millis(wait_ms), |s| !s.shutdown)
                        .unwrap_or_else(|e| e.into_inner());
                    if g.shutdown {
                        return;
                    }
                    drop(g);
                    unsafe {
                        brand_matching_audio_sessions(root_pid, &icon_str);
                    }
                }

                let mut seen_gen = 0u64;
                loop {
                    let (fresh_kick, playing) = {
                        let guard = st_c.0.lock().unwrap_or_else(|e| e.into_inner());
                        let guard = st_c
                            .1
                            .wait_while(guard, |s| {
                                !s.playing && !s.shutdown && s.kick_gen == seen_gen
                            })
                            .unwrap_or_else(|e| e.into_inner());
                        if guard.shutdown {
                            break;
                        }
                        let kicked = guard.kick_gen != seen_gen;
                        seen_gen = guard.kick_gen;
                        (kicked, guard.playing)
                    };

                    if playing || fresh_kick {
                        unsafe {
                            brand_matching_audio_sessions(root_pid, &icon_str);
                        }
                        if fresh_kick {
                            // One quick follow-up so a newly created WASAPI session gets branded.
                            let guard = st_c.0.lock().unwrap_or_else(|e| e.into_inner());
                            let (g, _) = st_c
                                .1
                                .wait_timeout_while(guard, Duration::from_millis(1500), |s| {
                                    s.playing && !s.shutdown && s.kick_gen == seen_gen
                                })
                                .unwrap_or_else(|e| e.into_inner());
                            if g.shutdown {
                                break;
                            }
                            let still_playing = g.playing;
                            drop(g);
                            if still_playing {
                                unsafe {
                                    brand_matching_audio_sessions(root_pid, &icon_str);
                                }
                            }
                        }
                        let guard = st_c.0.lock().unwrap_or_else(|e| e.into_inner());
                        drop(st_c.1.wait_timeout_while(
                            guard,
                            Duration::from_secs(15),
                            |s| s.playing && !s.shutdown && s.kick_gen == seen_gen,
                        ));
                    }
                }
            })
            .ok();

        VolumeMixerBrander {
            state,
            thread: Mutex::new(thread),
        }
    }

    pub fn trim_app_working_sets(include_webview_children: bool) {
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
        if !include_webview_children {
            return;
        }
        let me = std::process::id();
        for pid in collect_descendant_pids(me) {
            if pid == me {
                continue;
            }
            unsafe {
                if let Ok(handle) = OpenProcess(PROCESS_SET_QUOTA, false, pid) {
                    let _ = SetProcessWorkingSetSize(handle, usize::MAX, usize::MAX);
                    let _ = CloseHandle(handle);
                }
            }
        }
    }

    /// Terminates `root_pid` and all descendant processes (any exe name, e.g. PyInstaller
    /// child `yt-dlp.exe` and `conhost.exe`) whose creation time is not earlier than their
    /// parent, preventing PID reuse from killing unrelated processes.
    pub fn kill_process_tree(root_pid: u32) {
        if root_pid == 0 || root_pid == std::process::id() {
            return;
        }
        let Some(root_created) = process_creation_time(root_pid) else {
            return;
        };

        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return;
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snap, &mut entry).is_ok() {
                loop {
                    if entry.th32ProcessID != 0 {
                        children
                            .entry(entry.th32ParentProcessID)
                            .or_default()
                            .push(entry.th32ProcessID);
                    }
                    if Process32NextW(snap, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }

        let mut order: Vec<u32> = Vec::new();
        let mut seen: HashSet<u32> = HashSet::from([root_pid]);
        let mut stack: Vec<(u32, u64)> = vec![(root_pid, root_created)];
        order.push(root_pid);

        while let Some((pid, parent_created)) = stack.pop() {
            if let Some(kids) = children.get(&pid) {
                for &kid in kids {
                    if kid == std::process::id() {
                        continue;
                    }
                    let kid_created = process_creation_time(kid);
                    if is_valid_child_timestamp(Some(parent_created), kid_created)
                        && seen.insert(kid)
                    {
                        order.push(kid);
                        stack.push((kid, kid_created.unwrap_or(parent_created)));
                    }
                }
            }
        }

        // Terminate deepest children first, then root_pid.
        for pid in order.into_iter().rev() {
            unsafe {
                if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                    let _ = TerminateProcess(handle, 1);
                    let _ = CloseHandle(handle);
                }
            }
        }
    }

    pub fn wait_for_process_exit(pid: u32, timeout: Duration) {
        if pid == 0 || pid == std::process::id() {
            return;
        }
        let ms = timeout.as_millis().min(u32::MAX as u128) as u32;
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                let _ = WaitForSingleObject(handle, ms);
                let _ = CloseHandle(handle);
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::{Path, PathBuf};

    pub struct HandleGuard;

    pub fn acquire_single_instance_or_focus() -> Option<HandleGuard> {
        Some(HandleGuard)
    }

    pub fn attach_kill_on_close_job() -> Option<HandleGuard> {
        Some(HandleGuard)
    }

    pub fn init_app_identity(data_dir: &Path) -> PathBuf {
        data_dir.join("terminusm.ico")
    }

    pub fn apply_window_identity(_window: &tao::window::Window, _icon_path: &Path) {}

    pub struct VolumeMixerBrander;

    impl VolumeMixerBrander {
        pub fn notify_playback_active(&self, _playing: bool) {}
        pub fn shutdown(&self) {}
    }

    pub fn spawn_volume_mixer_brander(_icon_path: PathBuf) -> VolumeMixerBrander {
        VolumeMixerBrander
    }

    pub fn trim_app_working_sets(_include_webview_children: bool) {}

    pub fn kill_process_tree(_root_pid: u32) {}

    pub fn wait_for_process_exit(_pid: u32, _timeout: std::time::Duration) {}
}

pub use imp::{
    acquire_single_instance_or_focus, apply_window_identity, attach_kill_on_close_job,
    init_app_identity, kill_process_tree, spawn_volume_mixer_brander, trim_app_working_sets,
    wait_for_process_exit,
};

#[cfg(all(test, windows))]
mod tests {
    use super::imp::{
        collect_descendant_pids, ensure_ico_file, is_brandable_exe_name, is_brandable_session_id,
        is_valid_child_timestamp,
    };

    #[test]
    fn collect_descendant_pids_includes_self() {
        let me = std::process::id();
        let pids = collect_descendant_pids(me);
        assert!(pids.contains(&me));
    }

    #[test]
    fn writes_canonical_ico_to_data_dir() {
        let dir = std::env::temp_dir().join(format!("terminusm_ico_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = ensure_ico_file(&dir);
        let bytes = std::fs::read(&path).expect("read ico file");
        assert!(bytes.len() > 1024);
        assert_eq!(&bytes[0..4], &[0x00, 0x00, 0x01, 0x00]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn brandable_allowlist_blocks_unrelated_apps() {
        assert!(is_brandable_exe_name("terminus-m.exe"));
        assert!(is_brandable_exe_name("msedgewebview2.exe"));
        assert!(is_brandable_exe_name("C:\\EdgeWebView\\MSEdgeWebView2.exe"));
        assert!(!is_brandable_exe_name("SilverPalaceClient-Win64-Shipping.exe"));
        assert!(!is_brandable_exe_name("chrome.exe"));
        assert!(!is_brandable_exe_name("discord.exe"));
        assert!(!is_brandable_exe_name("msedge.exe"));

        assert!(is_brandable_session_id(
            "{0.0.0.00000000}.{id}|\\Device\\HarddiskVolume3\\msedgewebview2.exe%b{0}"
        ));
        assert!(!is_brandable_session_id(
            "{0.0.0.00000000}.{id}|\\Device\\HarddiskVolume7\\SilverPalaceClient-Win64-Shipping.exe%b{0}"
        ));
    }

    #[test]
    fn rejects_older_child_pid_reuse() {
        assert!(is_valid_child_timestamp(Some(1000), Some(1000)));
        assert!(is_valid_child_timestamp(Some(1000), Some(2500)));
        assert!(!is_valid_child_timestamp(Some(2500), Some(1000)));
        assert!(!is_valid_child_timestamp(Some(1000), None));
        assert!(!is_valid_child_timestamp(None, Some(1000)));
    }

    #[test]
    fn kill_process_tree_ignores_zero_and_self() {
        super::kill_process_tree(0);
        super::kill_process_tree(std::process::id());
    }

    #[test]
    fn volume_mixer_brander_shuts_down_and_trim_succeeds() {
        let dir = std::env::temp_dir().join(format!("terminusm_brand_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let icon = ensure_ico_file(&dir);
        let brander = super::spawn_volume_mixer_brander(icon);
        brander.notify_playback_active(true);
        brander.notify_playback_active(false);
        brander.shutdown();
        super::trim_app_working_sets(false);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
