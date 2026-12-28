use tauri::AppHandle;

#[cfg(target_os = "windows")]
use std::{
    sync::{
        atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering},
        Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
#[cfg(target_os = "windows")]
use tauri::Manager;
#[cfg(target_os = "windows")]
use windows::{
    Foundation::{IPropertyValue, PropertyValue},
    Graphics::Effects::{
        IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl,
    },
    System::DispatcherQueueController,
    Win32::{
        Foundation::HWND as CompositionHwnd,
        Graphics::Direct2D::{
            CLSID_D2D1GaussianBlur, Common::D2D1_BORDER_MODE_HARD,
            D2D1_GAUSSIANBLUR_OPTIMIZATION_SPEED,
        },
        System::WinRT::{
            Composition::ICompositorDesktopInterop,
            CreateDispatcherQueueController, DispatcherQueueOptions,
            Graphics::Direct2D::{
                IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
                GRAPHICS_EFFECT_PROPERTY_MAPPING, GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT,
            },
            DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
        },
    },
    UI::Composition::Desktop::DesktopWindowTarget,
    UI::Composition::{
        CompositionBackdropBrush, CompositionEffectBrush, CompositionEffectSourceParameter,
        CompositionGeometricClip, CompositionRoundedRectangleGeometry, Compositor, ContainerVisual,
        SpriteVisual,
    },
};
#[cfg(target_os = "windows")]
use windows_core::{implement, Error as WindowsError, Interface, HRESULT, HSTRING, PCWSTR};
#[cfg(target_os = "windows")]
use windows_numerics::{Vector2, Vector3};
#[cfg(target_os = "windows")]
use windows_sys::core::GUID;
#[cfg(target_os = "windows")]
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Dwm::{
        DwmGetWindowAttribute, DwmIsCompositionEnabled, DwmSetWindowAttribute,
        DWMWA_USE_HOSTBACKDROPBRUSH,
    },
    System::LibraryLoader::GetModuleHandleW,
    System::Power::{
        GetSystemPowerStatus, RegisterPowerSettingNotification, RegisterSuspendResumeNotification,
        UnregisterPowerSettingNotification, UnregisterSuspendResumeNotification, HPOWERNOTIFY,
        POWERBROADCAST_SETTING, SYSTEM_POWER_STATUS,
    },
    System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
    System::RemoteDesktop::{
        WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    },
    System::SystemServices::{
        GUID_CONSOLE_DISPLAY_STATE, GUID_LIDSWITCH_STATE_CHANGE, GUID_MONITOR_POWER_ON,
        GUID_POWER_SAVING_STATUS, GUID_SESSION_DISPLAY_STATUS,
    },
    System::Threading::GetCurrentThreadId,
    UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongW, GetWindowRect, IsWindow,
        IsWindowVisible, RegisterClassW, RegisterWindowMessageW, SetWindowPos, ShowWindow,
        DEVICE_NOTIFY_WINDOW_HANDLE, GWL_EXSTYLE, HTTRANSPARENT, MA_NOACTIVATE,
        PBT_APMPOWERSTATUSCHANGE, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMECRITICAL,
        PBT_APMRESUMESUSPEND, PBT_POWERSETTINGCHANGE, SWP_NOACTIVATE, SWP_NOOWNERZORDER,
        SWP_SHOWWINDOW, SW_HIDE, WM_DISPLAYCHANGE, WM_DWMCOMPOSITIONCHANGED,
        WM_DWMNCRENDERINGCHANGED, WM_MOUSEACTIVATE, WM_NCHITTEST, WM_POWERBROADCAST,
        WM_SETTINGCHANGE, WM_WTSSESSION_CHANGE, WNDCLASSW, WTS_CONSOLE_CONNECT, WTS_REMOTE_CONNECT,
        WTS_SESSION_LOGON, WTS_SESSION_UNLOCK, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    },
};

#[cfg(target_os = "windows")]
const COMPACT_INSET: f32 = 10.0;
#[cfg(target_os = "windows")]
const COMPACT_SIZE: f32 = 80.0;
#[cfg(target_os = "windows")]
const COMPACT_RADIUS: f32 = 28.0;
#[cfg(target_os = "windows")]
const EXPANDED_RADIUS: f32 = 38.0;
#[cfg(target_os = "windows")]
const CONTROL_RADIUS: f32 = 24.0;
#[cfg(target_os = "windows")]
const BLUR_EDGE_INSET: f32 = 1.0;
#[cfg(target_os = "windows")]
const BLUR_AMOUNT: f32 = 4.5;
#[cfg(target_os = "windows")]
const EXPAND_MORPH_MS: u64 = 400;
#[cfg(target_os = "windows")]
const COLLAPSE_MORPH_DELAY_MS: u64 = 90;
#[cfg(target_os = "windows")]
const COLLAPSE_MORPH_MS: u64 = 190;
#[cfg(target_os = "windows")]
const MORPH_FRAME_MS: u64 = 16;
#[cfg(target_os = "windows")]
const CONTROL_CLOSED_SCALE: f32 = 0.985;
#[cfg(target_os = "windows")]
const CONTROL_CLOSED_TRANSLATE_Y: f32 = -10.0;
#[cfg(target_os = "windows")]
const CONTROL_OPEN_FRAME_DELAY_MS: u64 = 32;
#[cfg(target_os = "windows")]
const PALETTE_OPEN_OPACITY_MS: u64 = 200;
#[cfg(target_os = "windows")]
const PALETTE_OPEN_TRANSFORM_MS: u64 = 280;
#[cfg(target_os = "windows")]
const EDITOR_OPEN_DELAY_MS: u64 = 60;
#[cfg(target_os = "windows")]
const PALETTE_CLOSE_DELAY_MS: u64 = 55;
#[cfg(target_os = "windows")]
const PALETTE_CLOSE_OPACITY_MS: u64 = 140;
#[cfg(target_os = "windows")]
const PALETTE_CLOSE_TRANSFORM_MS: u64 = 180;
#[cfg(target_os = "windows")]
const EDITOR_CLOSE_OPACITY_MS: u64 = 130;
#[cfg(target_os = "windows")]
const EDITOR_CLOSE_TRANSFORM_MS: u64 = 170;
#[cfg(target_os = "windows")]
const MATERIAL_SETTLE_DELAY_MS: u64 = 500;
#[cfg(target_os = "windows")]
const STARTUP_SETTLE_DELAY_MS: u64 = 1800;
#[cfg(target_os = "windows")]
const WIDGET_SURFACE_TTL: Duration = Duration::from_secs(180);

// Mirrors --morph-spring in src/styles.css. Keeping the native blur surface on
// the card's existing curve prevents a second, visibly faster morph.
#[cfg(target_os = "windows")]
const MORPH_KEYFRAMES: [(f64, f64); 15] = [
    (0.0, 0.0),
    (0.05, 0.02),
    (0.10, 0.08),
    (0.15, 0.18),
    (0.20, 0.32),
    (0.25, 0.48),
    (0.30, 0.62),
    (0.35, 0.74),
    (0.40, 0.84),
    (0.45, 0.92),
    (0.50, 0.98),
    (0.60, 1.018),
    (0.72, 0.996),
    (0.82, 1.006),
    (1.0, 1.0),
];

#[cfg(target_os = "windows")]
static CLIP_GENERATION: AtomicU64 = AtomicU64::new(0);
#[cfg(target_os = "windows")]
static CLIP_PROGRESS: AtomicI32 = AtomicI32::new(0);
#[cfg(target_os = "windows")]
static CLIP_PROGRESS_SET: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "windows")]
static WIDGET_SYNC_PENDING: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "windows")]
static PALETTE_SYNC_PENDING: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "windows")]
static PALETTE_MATERIAL_GENERATION: AtomicU64 = AtomicU64::new(0);
#[cfg(target_os = "windows")]
static PALETTE_TRANSFORM_PROGRESS: AtomicI32 = AtomicI32::new(0);
#[cfg(target_os = "windows")]
static PALETTE_OPACITY_PROGRESS: AtomicI32 = AtomicI32::new(0);
#[cfg(target_os = "windows")]
static EDITOR_TRANSFORM_PROGRESS: AtomicI32 = AtomicI32::new(0);
#[cfg(target_os = "windows")]
static EDITOR_OPACITY_PROGRESS: AtomicI32 = AtomicI32::new(0);
#[cfg(target_os = "windows")]
static WEBVIEW_SCALE_BITS: AtomicU32 = AtomicU32::new(0);
#[cfg(target_os = "windows")]
static WEBVIEW_SCALE_VERIFIED: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "windows")]
static MAIN_THREAD_ID: AtomicU32 = AtomicU32::new(0);
#[cfg(target_os = "windows")]
static MATERIAL_EPOCH: AtomicU64 = AtomicU64::new(1);
#[cfg(target_os = "windows")]
static MATERIAL_REFRESH_PENDING: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "windows")]
static MATERIAL_SETTLE_GENERATION: AtomicU64 = AtomicU64::new(0);
#[cfg(target_os = "windows")]
static STARTUP_SETTLE_PENDING: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "windows")]
static TTL_REFRESH_PENDING: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "windows")]
static CACHED_BLUR_SUPPORTED: AtomicBool = AtomicBool::new(true);
#[cfg(target_os = "windows")]
static BLUR_SUPPORTED_INITIALIZED: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "windows")]
static BLUR_SUPPORTED_DIRTY: AtomicBool = AtomicBool::new(true);
#[cfg(target_os = "windows")]
static WATCHDOG_STARTED: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "windows")]
static WATCHER_INITIALIZING: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "windows")]
static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);
#[cfg(target_os = "windows")]
static APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();
#[cfg(target_os = "windows")]
static SHARED_COMPOSITOR: Mutex<Option<(u64, Compositor)>> = Mutex::new(None);
#[cfg(target_os = "windows")]
static MATERIAL_WATCHER: Mutex<Option<MaterialWatcher>> = Mutex::new(None);

#[cfg(target_os = "windows")]
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct GaussianBlurEffect {
    blur_amount: f32,
    source: IGraphicsEffectSource,
}

#[cfg(target_os = "windows")]
impl IGraphicsEffectSource_Impl for GaussianBlurEffect_Impl {}

#[cfg(target_os = "windows")]
impl IGraphicsEffect_Impl for GaussianBlurEffect_Impl {
    fn Name(&self) -> windows_core::Result<HSTRING> {
        Ok(HSTRING::from("QuotaBeaconLightBlur"))
    }

    fn SetName(&self, _name: &HSTRING) -> windows_core::Result<()> {
        Ok(())
    }
}

#[cfg(target_os = "windows")]
impl IGraphicsEffectD2D1Interop_Impl for GaussianBlurEffect_Impl {
    fn GetEffectId(&self) -> windows_core::Result<windows_core::GUID> {
        Ok(CLSID_D2D1GaussianBlur)
    }

    fn GetNamedPropertyMapping(
        &self,
        _name: &PCWSTR,
        index: *mut u32,
        mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> windows_core::Result<()> {
        if index.is_null() || mapping.is_null() {
            return Err(invalid_argument());
        }
        unsafe {
            index.write(0);
            mapping.write(GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT);
        }
        Ok(())
    }

    fn GetPropertyCount(&self) -> windows_core::Result<u32> {
        Ok(3)
    }

    fn GetProperty(&self, index: u32) -> windows_core::Result<IPropertyValue> {
        let value = match index {
            0 => PropertyValue::CreateSingle(self.blur_amount)?,
            1 => PropertyValue::CreateUInt32(D2D1_GAUSSIANBLUR_OPTIMIZATION_SPEED.0 as u32)?,
            2 => PropertyValue::CreateUInt32(D2D1_BORDER_MODE_HARD.0 as u32)?,
            _ => return Err(invalid_argument()),
        };
        value.cast()
    }

    fn GetSource(&self, index: u32) -> windows_core::Result<IGraphicsEffectSource> {
        if index != 0 {
            return Err(invalid_argument());
        }
        Ok(self.source.clone())
    }

    fn GetSourceCount(&self) -> windows_core::Result<u32> {
        Ok(1)
    }
}

#[cfg(target_os = "windows")]
fn invalid_argument() -> WindowsError {
    WindowsError::from_hresult(HRESULT(0x8007_0057_u32 as i32))
}

#[cfg(target_os = "windows")]
struct CompositionSurface {
    _compositor: Compositor,
    _target: DesktopWindowTarget,
    _root: ContainerVisual,
    sprite: SpriteVisual,
    geometry: CompositionRoundedRectangleGeometry,
    _clip: CompositionGeometricClip,
    _effect_brush: CompositionEffectBrush,
    _backdrop: CompositionBackdropBrush,
}

#[cfg(target_os = "windows")]
struct BlurSurface {
    hwnd: isize,
    topmost: bool,
    epoch: u64,
    created_at: Instant,
    hwnd_rect: RECT,
    last_geometry: Option<SurfaceGeometry>,
    last_opacity_bits: u32,
    composition: CompositionSurface,
}

#[cfg(target_os = "windows")]
struct MaterialWatcher {
    hwnd: isize,
    wts_registered: bool,
    power_handles: Vec<HPOWERNOTIFY>,
    suspend_handle: HPOWERNOTIFY,
}

#[cfg(target_os = "windows")]
struct BlurWindow {
    label: &'static str,
    kind: BlurWindowKind,
    parent: isize,
    surface: Option<BlurSurface>,
    sync_verified: AtomicBool,
}

#[cfg(target_os = "windows")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BlurWindowKind {
    Widget,
    Palette,
    PaletteEditor,
    Control,
}

#[cfg(target_os = "windows")]
#[derive(Clone, Copy, Debug, PartialEq)]
struct SurfaceGeometry {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    radius: f32,
}

#[cfg(target_os = "windows")]
static BLUR_WINDOWS: OnceLock<Mutex<Vec<BlurWindow>>> = OnceLock::new();
#[cfg(target_os = "windows")]
static WINDOW_CLASS: OnceLock<Result<(), String>> = OnceLock::new();
#[cfg(target_os = "windows")]
static WATCHER_CLASS: OnceLock<Result<(), String>> = OnceLock::new();
#[cfg(target_os = "windows")]
static DISPATCHER_QUEUE: OnceLock<Result<DispatcherQueueController, String>> = OnceLock::new();

#[cfg(target_os = "windows")]
fn is_immersive_color_set_change(lparam: LPARAM) -> bool {
    if lparam == 0 {
        return true;
    }
    const TARGET: &str = "ImmersiveColorSet";
    const MAX_LEN: usize = 64;
    let ptr = lparam as *const u16;
    let mut len = 0usize;
    while len < MAX_LEN {
        if unsafe { *ptr.add(len) } == 0 {
            break;
        }
        len += 1;
    }
    if len == MAX_LEN {
        return false;
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    String::from_utf16_lossy(slice).eq_ignore_ascii_case(TARGET)
}

#[cfg(target_os = "windows")]
fn guid_eq(left: GUID, right: GUID) -> bool {
    (left.data1, left.data2, left.data3, left.data4)
        == (right.data1, right.data2, right.data3, right.data4)
}

#[cfg(target_os = "windows")]
fn is_widget_animation_settled(clip_progress: i32) -> bool {
    clip_progress <= 0 || clip_progress >= 1000
}

#[cfg(target_os = "windows")]
fn should_refresh_on_session_change(wparam: WPARAM) -> bool {
    matches!(
        wparam as u32,
        WTS_SESSION_UNLOCK | WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT | WTS_SESSION_LOGON
    )
}

#[cfg(target_os = "windows")]
fn should_refresh_on_power_setting(setting_guid: GUID, value: Option<u32>) -> bool {
    if guid_eq(setting_guid, GUID_POWER_SAVING_STATUS) {
        return true;
    }
    if guid_eq(setting_guid, GUID_CONSOLE_DISPLAY_STATE)
        || guid_eq(setting_guid, GUID_SESSION_DISPLAY_STATUS)
        || guid_eq(setting_guid, GUID_MONITOR_POWER_ON)
        || guid_eq(setting_guid, GUID_LIDSWITCH_STATE_CHANGE)
    {
        return value != Some(0);
    }
    false
}

#[cfg(target_os = "windows")]
fn dispatch_material_refresh() {
    let Some(app) = APP_HANDLE.get() else {
        return;
    };
    if MATERIAL_REFRESH_PENDING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    if let Some(window) = app.get_webview_window("widget") {
        let sync_app = app.clone();
        let dispatched = window.run_on_main_thread(move || {
            MATERIAL_REFRESH_PENDING.store(false, Ordering::SeqCst);
            sync_window_material_on_main_thread(&sync_app);
        });
        if dispatched.is_err() {
            MATERIAL_REFRESH_PENDING.store(false, Ordering::SeqCst);
        }
    } else {
        MATERIAL_REFRESH_PENDING.store(false, Ordering::SeqCst);
    }
}

#[cfg(target_os = "windows")]
fn schedule_material_refresh(with_settled_followup: bool) {
    BLUR_SUPPORTED_DIRTY.store(true, Ordering::SeqCst);
    MATERIAL_EPOCH.fetch_add(1, Ordering::SeqCst);
    dispatch_material_refresh();
    if !with_settled_followup {
        return;
    }
    let generation = MATERIAL_SETTLE_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(MATERIAL_SETTLE_DELAY_MS)).await;
        if MATERIAL_SETTLE_GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        MATERIAL_EPOCH.fetch_add(1, Ordering::SeqCst);
        dispatch_material_refresh();
    });
}

#[cfg(target_os = "windows")]
unsafe extern "system" fn material_watcher_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if WATCHER_INITIALIZING.load(Ordering::SeqCst) {
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    }
    let taskbar_msg = TASKBAR_CREATED_MSG.load(Ordering::SeqCst);
    if taskbar_msg != 0 && message == taskbar_msg {
        BLUR_SUPPORTED_DIRTY.store(true, Ordering::SeqCst);
        schedule_material_refresh(true);
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    }
    match message {
        WM_DWMCOMPOSITIONCHANGED | WM_DWMNCRENDERINGCHANGED | WM_DISPLAYCHANGE => {
            BLUR_SUPPORTED_DIRTY.store(true, Ordering::SeqCst);
            schedule_material_refresh(true);
        }
        WM_SETTINGCHANGE => {
            BLUR_SUPPORTED_DIRTY.store(true, Ordering::SeqCst);
            if is_immersive_color_set_change(lparam) {
                schedule_material_refresh(false);
            }
        }
        WM_WTSSESSION_CHANGE => {
            BLUR_SUPPORTED_DIRTY.store(true, Ordering::SeqCst);
            if should_refresh_on_session_change(wparam) {
                schedule_material_refresh(true);
            }
        }
        WM_POWERBROADCAST => {
            BLUR_SUPPORTED_DIRTY.store(true, Ordering::SeqCst);
            match wparam as u32 {
                PBT_APMPOWERSTATUSCHANGE => schedule_material_refresh(false),
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND | PBT_APMRESUMECRITICAL => {
                    schedule_material_refresh(true);
                }
                PBT_POWERSETTINGCHANGE if lparam != 0 => {
                    let setting = unsafe { &*(lparam as *const POWERBROADCAST_SETTING) };
                    let value = if setting.DataLength >= std::mem::size_of::<u32>() as u32 {
                        Some(unsafe { std::ptr::read_unaligned(setting.Data.as_ptr().cast::<u32>()) })
                    } else {
                        None
                    };
                    if should_refresh_on_power_setting(setting.PowerSetting, value) {
                        let followup = !guid_eq(setting.PowerSetting, GUID_POWER_SAVING_STATUS);
                        schedule_material_refresh(followup);
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

#[cfg(target_os = "windows")]
unsafe extern "system" fn blur_window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

#[cfg(target_os = "windows")]
fn class_name() -> Vec<u16> {
    "QuotaBeaconLightBlur\0".encode_utf16().collect()
}

#[cfg(target_os = "windows")]
fn watcher_class_name() -> Vec<u16> {
    "QuotaBeaconMaterialWatcher\0".encode_utf16().collect()
}

#[cfg(target_os = "windows")]
fn ensure_watcher_class() -> Result<(), String> {
    WATCHER_CLASS
        .get_or_init(|| {
            let name = watcher_class_name();
            let taskbar_name: Vec<u16> = "TaskbarCreated\0".encode_utf16().collect();
            let taskbar_msg = unsafe { RegisterWindowMessageW(taskbar_name.as_ptr()) };
            if taskbar_msg != 0 {
                TASKBAR_CREATED_MSG.store(taskbar_msg, Ordering::SeqCst);
            }
            let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
            if instance.is_null() {
                return Err("GetModuleHandleW failed".to_string());
            }
            let class = WNDCLASSW {
                lpfnWndProc: Some(material_watcher_proc),
                hInstance: instance,
                lpszClassName: name.as_ptr(),
                ..Default::default()
            };
            if unsafe { RegisterClassW(&class) } == 0 {
                let error = unsafe { GetLastError() };
                if error != ERROR_CLASS_ALREADY_EXISTS {
                    return Err(format!("RegisterClassW watcher failed with error {error}"));
                }
            }
            Ok(())
        })
        .clone()
}

#[cfg(target_os = "windows")]
fn ensure_material_watcher() {
    let Ok(mut guard) = MATERIAL_WATCHER.lock() else {
        return;
    };
    if let Some(watcher) = guard.as_ref() {
        if unsafe { IsWindow(watcher.hwnd as HWND) } != 0 {
            return;
        }
    }
    if let Err(error) = ensure_watcher_class() {
        eprintln!("material watcher class unavailable: {error}");
        return;
    }
    let name = watcher_class_name();
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    if instance.is_null() {
        eprintln!("material watcher skipped: GetModuleHandleW failed");
        return;
    }
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            name.as_ptr(),
            name.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        eprintln!("material watcher skipped: CreateWindowExW failed");
        return;
    }
    // Suppress synchronous initial PBT_POWERSETTINGCHANGE callbacks fired during registration.
    WATCHER_INITIALIZING.store(true, Ordering::SeqCst);
    let wts_registered = unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) } != 0;
    let suspend_handle =
        unsafe { RegisterSuspendResumeNotification(hwnd.cast(), DEVICE_NOTIFY_WINDOW_HANDLE) };
    let guids = [
        GUID_CONSOLE_DISPLAY_STATE,
        GUID_SESSION_DISPLAY_STATUS,
        GUID_MONITOR_POWER_ON,
        GUID_LIDSWITCH_STATE_CHANGE,
        GUID_POWER_SAVING_STATUS,
    ];
    let mut power_handles = Vec::with_capacity(guids.len());
    for guid in &guids {
        let handle = unsafe {
            RegisterPowerSettingNotification(hwnd.cast(), guid, DEVICE_NOTIFY_WINDOW_HANDLE)
        };
        if handle != 0 {
            power_handles.push(handle);
        }
    }
    WATCHER_INITIALIZING.store(false, Ordering::SeqCst);
    *guard = Some(MaterialWatcher {
        hwnd: hwnd as isize,
        wts_registered,
        power_handles,
        suspend_handle,
    });
}

#[cfg(target_os = "windows")]
fn teardown_material_watcher() {
    let watcher = MATERIAL_WATCHER
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    let Some(watcher) = watcher else {
        return;
    };
    let hwnd = watcher.hwnd as HWND;
    if watcher.suspend_handle != 0 {
        unsafe { UnregisterSuspendResumeNotification(watcher.suspend_handle) };
    }
    for handle in watcher.power_handles {
        unsafe { UnregisterPowerSettingNotification(handle) };
    }
    if watcher.wts_registered && unsafe { IsWindow(hwnd) } != 0 {
        unsafe { WTSUnRegisterSessionNotification(hwnd) };
    }
    if unsafe { IsWindow(hwnd) } != 0 {
        unsafe { DestroyWindow(hwnd) };
    }
}

#[cfg(target_os = "windows")]
fn ensure_window_class() -> Result<(), String> {
    WINDOW_CLASS
        .get_or_init(|| {
            let name = class_name();
            let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
            if instance.is_null() {
                return Err("GetModuleHandleW failed".to_string());
            }
            let class = WNDCLASSW {
                lpfnWndProc: Some(blur_window_proc),
                hInstance: instance,
                lpszClassName: name.as_ptr(),
                ..Default::default()
            };
            if unsafe { RegisterClassW(&class) } == 0 {
                let error = unsafe { GetLastError() };
                if error != ERROR_CLASS_ALREADY_EXISTS {
                    return Err(format!("RegisterClassW failed with error {error}"));
                }
            }
            Ok(())
        })
        .clone()
}

#[cfg(target_os = "windows")]
fn ensure_dispatcher_queue() -> Result<(), String> {
    DISPATCHER_QUEUE
        .get_or_init(|| {
            let options = DispatcherQueueOptions {
                dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_STA,
            };
            unsafe { CreateDispatcherQueueController(options) }.map_err(|error| error.to_string())
        })
        .as_ref()
        .map(|_| ())
        .map_err(Clone::clone)
}

#[cfg(target_os = "windows")]
fn enable_host_backdrop(hwnd: HWND) -> Result<(), String> {
    let enabled = 1i32;
    let result = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_HOSTBACKDROPBRUSH as u32,
            (&enabled as *const i32).cast(),
            std::mem::size_of_val(&enabled) as u32,
        )
    };
    if result < 0 {
        return Err(format!(
            "DWMWA_USE_HOSTBACKDROPBRUSH failed with HRESULT {result:#010x}"
        ));
    }
    let mut actual = 0i32;
    let result = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_USE_HOSTBACKDROPBRUSH as u32,
            (&mut actual as *mut i32).cast(),
            std::mem::size_of_val(&actual) as u32,
        )
    };
    if result >= 0 && actual == 0 {
        return Err(format!(
            "DWMWA_USE_HOSTBACKDROPBRUSH readback returned disabled: value {actual}"
        ));
    }
    if result < 0 {
        eprintln!("host backdrop readback unavailable: HRESULT {result:#010x}; set call succeeded");
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn reassert_host_backdrop(hwnd: HWND) {
    let enabled = 1i32;
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_HOSTBACKDROPBRUSH as u32,
            (&enabled as *const i32).cast(),
            std::mem::size_of_val(&enabled) as u32,
        )
    };
}

#[cfg(target_os = "windows")]
fn should_enable_blur_surface(
    composition_enabled: bool,
    transparency_enabled: bool,
    battery_saver_active: bool,
) -> bool {
    composition_enabled && transparency_enabled && !battery_saver_active
}

#[cfg(target_os = "windows")]
fn surface_needs_rebuild(
    has_surface: bool,
    handle_valid: bool,
    surface_topmost: bool,
    parent_topmost: bool,
    surface_epoch: u64,
    current_epoch: u64,
    force_refresh: bool,
) -> bool {
    !has_surface
        || !handle_valid
        || surface_topmost != parent_topmost
        || surface_epoch != current_epoch
        || force_refresh
}

#[cfg(target_os = "windows")]
fn query_system_blur_supported() -> bool {
    let mut composition_enabled = 0i32;
    let dwm_ok = unsafe { DwmIsCompositionEnabled(&mut composition_enabled) } >= 0;
    let composition = if dwm_ok {
        composition_enabled != 0
    } else {
        true
    };

    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
        .encode_utf16()
        .collect();
    let value_name: Vec<u16> = "EnableTransparency\0".encode_utf16().collect();
    let mut transparency_value = 1u32;
    let mut data_size = std::mem::size_of::<u32>() as u32;
    let reg_status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value_name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut transparency_value as *mut u32).cast(),
            &mut data_size,
        )
    };
    let transparency = if reg_status == 0 {
        transparency_value != 0
    } else {
        true
    };

    let mut power_status = SYSTEM_POWER_STATUS::default();
    let power_ok = unsafe { GetSystemPowerStatus(&mut power_status) } != 0;
    let battery_saver_active = power_ok && power_status.SystemStatusFlag != 0;

    should_enable_blur_surface(composition, transparency, battery_saver_active)
}

#[cfg(target_os = "windows")]
fn system_blur_supported(allow_refresh: bool) -> bool {
    if !BLUR_SUPPORTED_INITIALIZED.load(Ordering::SeqCst) {
        let supported = query_system_blur_supported();
        CACHED_BLUR_SUPPORTED.store(supported, Ordering::SeqCst);
        BLUR_SUPPORTED_DIRTY.store(false, Ordering::SeqCst);
        BLUR_SUPPORTED_INITIALIZED.store(true, Ordering::SeqCst);
        return supported;
    }
    if allow_refresh && BLUR_SUPPORTED_DIRTY.swap(false, Ordering::SeqCst) {
        let supported = query_system_blur_supported();
        CACHED_BLUR_SUPPORTED.store(supported, Ordering::SeqCst);
        return supported;
    }
    CACHED_BLUR_SUPPORTED.load(Ordering::SeqCst)
}

#[cfg(target_os = "windows")]
fn on_main_thread() -> bool {
    let main_id = MAIN_THREAD_ID.load(Ordering::SeqCst);
    main_id != 0 && main_id == unsafe { GetCurrentThreadId() }
}

#[cfg(target_os = "windows")]
fn get_or_create_compositor(epoch: u64) -> Result<Compositor, String> {
    ensure_dispatcher_queue()?;
    let mut guard = SHARED_COMPOSITOR
        .lock()
        .map_err(|_| "compositor mutex poisoned".to_string())?;
    if let Some((cached_epoch, compositor)) = guard.as_ref() {
        if *cached_epoch == epoch {
            return Ok(compositor.clone());
        }
    }
    let compositor = Compositor::new().map_err(|error| format!("create compositor: {error}"))?;
    *guard = Some((epoch, compositor.clone()));
    Ok(compositor)
}

#[cfg(target_os = "windows")]
fn reset_shared_compositor() {
    if let Ok(mut guard) = SHARED_COMPOSITOR.lock() {
        *guard = None;
    }
}

#[cfg(target_os = "windows")]
fn create_composition_surface(surface: HWND, epoch: u64) -> Result<CompositionSurface, String> {
    enable_host_backdrop(surface)?;
    let compositor = get_or_create_compositor(epoch)?;
    let interop: ICompositorDesktopInterop = compositor
        .cast()
        .map_err(|error| format!("get desktop compositor interop: {error}"))?;
    let target =
        unsafe { interop.CreateDesktopWindowTarget(CompositionHwnd(surface.cast()), false) }
            .map_err(|error| format!("create desktop window target: {error}"))?;
    let root = compositor
        .CreateContainerVisual()
        .map_err(|error| format!("create root visual: {error}"))?;
    let sprite = compositor
        .CreateSpriteVisual()
        .map_err(|error| format!("create sprite visual: {error}"))?;
    let source_name = HSTRING::from("backdrop");
    let source_parameter = CompositionEffectSourceParameter::Create(&source_name)
        .map_err(|error| format!("create effect source parameter: {error}"))?;
    let effect_source: IGraphicsEffectSource = source_parameter
        .cast()
        .map_err(|error| format!("cast effect source parameter: {error}"))?;
    let effect: IGraphicsEffect = GaussianBlurEffect {
        blur_amount: BLUR_AMOUNT,
        source: effect_source,
    }
    .into();
    let effect_factory = compositor
        .CreateEffectFactory(&effect)
        .map_err(|error| format!("create blur effect factory: {error}"))?;
    let effect_brush = effect_factory
        .CreateBrush()
        .map_err(|error| format!("create blur effect brush: {error}"))?;
    let backdrop = compositor
        .CreateHostBackdropBrush()
        .map_err(|error| format!("create host backdrop brush: {error}"))?;
    effect_brush
        .SetSourceParameter(&source_name, &backdrop)
        .map_err(|error| format!("bind host backdrop brush: {error}"))?;
    sprite
        .SetBrush(&effect_brush)
        .map_err(|error| format!("set sprite brush: {error}"))?;
    let geometry = compositor
        .CreateRoundedRectangleGeometry()
        .map_err(|error| format!("create rounded geometry: {error}"))?;
    let clip = compositor
        .CreateGeometricClipWithGeometry(&geometry)
        .map_err(|error| format!("create rounded clip: {error}"))?;
    sprite
        .SetClip(&clip)
        .map_err(|error| format!("set rounded clip: {error}"))?;
    root.Children()
        .and_then(|children| children.InsertAtTop(&sprite))
        .map_err(|error| format!("insert blur visual: {error}"))?;
    target
        .SetRoot(&root)
        .map_err(|error| format!("set desktop target root: {error}"))?;
    Ok(CompositionSurface {
        _compositor: compositor,
        _target: target,
        _root: root,
        sprite,
        geometry,
        _clip: clip,
        _effect_brush: effect_brush,
        _backdrop: backdrop,
    })
}

#[cfg(target_os = "windows")]
fn create_blur_window(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    topmost: bool,
    epoch: u64,
) -> Result<BlurSurface, String> {
    ensure_window_class()?;
    let name = class_name();
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    if instance.is_null() {
        return Err("GetModuleHandleW failed".to_string());
    }
    let mut ex_style =
        WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT;
    if topmost {
        ex_style |= WS_EX_TOPMOST;
    }
    let surface = unsafe {
        CreateWindowExW(
            ex_style,
            name.as_ptr(),
            name.as_ptr(),
            WS_POPUP,
            x,
            y,
            width.max(1),
            height.max(1),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    if surface.is_null() {
        return Err("CreateWindowExW failed".to_string());
    }
    match create_composition_surface(surface, epoch) {
        Ok(composition) => Ok(BlurSurface {
            hwnd: surface as isize,
            topmost,
            epoch,
            created_at: Instant::now(),
            hwnd_rect: RECT {
                left: x,
                top: y,
                right: x + width.max(1),
                bottom: y + height.max(1),
            },
            last_geometry: None,
            last_opacity_bits: 0,
            composition,
        }),
        Err(error) => {
            unsafe { DestroyWindow(surface) };
            Err(error)
        }
    }
}

#[cfg(target_os = "windows")]
fn teardown_surface(surface: BlurSurface) {
    let hwnd = surface.hwnd as HWND;
    if unsafe { IsWindow(hwnd) } != 0 && unsafe { IsWindowVisible(hwnd) } != 0 {
        unsafe { ShowWindow(hwnd, SW_HIDE) };
    }
    drop(surface.composition);
    if unsafe { IsWindow(hwnd) } != 0 {
        unsafe { DestroyWindow(hwnd) };
    }
}

#[cfg(target_os = "windows")]
fn teardown_blur_surface(window: &mut BlurWindow) {
    if let Some(surface) = window.surface.take() {
        teardown_surface(surface);
    }
}

#[cfg(target_os = "windows")]
fn morph_curve(linear: f64) -> f64 {
    let linear = linear.clamp(0.0, 1.0);
    for pair in MORPH_KEYFRAMES.windows(2) {
        let (start_time, start_value) = pair[0];
        let (end_time, end_value) = pair[1];
        if linear <= end_time {
            let segment = (linear - start_time) / (end_time - start_time);
            return start_value + (end_value - start_value) * segment;
        }
    }
    1.0
}

#[cfg(target_os = "windows")]
fn widget_geometry(parent: RECT, scale: f32, progress: f32) -> SurfaceGeometry {
    let progress = progress.clamp(-0.05, 1.05);
    let outer_x = (COMPACT_INSET * scale * (1.0 - progress)).ceil().max(0.0) as i32;
    let outer_y = outer_x;
    let parent_width = parent.right - parent.left;
    let parent_height = parent.bottom - parent.top;
    let compact_size = COMPACT_SIZE * scale;
    let outer_width = (compact_size + (parent_width as f32 - compact_size) * progress)
        .floor()
        .max(1.0) as i32;
    let outer_height = (compact_size + (parent_height as f32 - compact_size) * progress)
        .floor()
        .max(1.0) as i32;
    let outer_width = outer_width.min((parent_width - outer_x).max(1));
    let outer_height = outer_height.min((parent_height - outer_y).max(1));

    // The WebView owns the antialiased 1px border. Keeping the native blur
    // inside that border prevents two rounded clips from forming bright ears
    // where their independently rasterized curves meet on scaled displays.
    let edge_inset = (BLUR_EDGE_INSET * scale).ceil().max(1.0) as i32;
    let x = outer_x + edge_inset;
    let y = outer_y + edge_inset;
    SurfaceGeometry {
        x,
        y,
        width: (outer_width - edge_inset * 2).max(1),
        height: (outer_height - edge_inset * 2).max(1),
        radius: ((COMPACT_RADIUS + (EXPANDED_RADIUS - COMPACT_RADIUS) * progress
            - BLUR_EDGE_INSET)
            * scale)
            .max(0.0),
    }
}

#[cfg(target_os = "windows")]
fn control_geometry(parent: RECT, scale: f32, progress: f32) -> SurfaceGeometry {
    let progress = progress.clamp(0.0, 1.0);
    let parent_width = parent.right - parent.left;
    let parent_height = parent.bottom - parent.top;
    let shell_scale = CONTROL_CLOSED_SCALE + (1.0 - CONTROL_CLOSED_SCALE) * progress;
    let transformed_width = parent_width as f32 * shell_scale;
    let transformed_height = parent_height as f32 * shell_scale;
    let translate_y = CONTROL_CLOSED_TRANSLATE_Y * scale * (1.0 - progress);
    let outer_x = ((parent_width as f32 - transformed_width) / 2.0)
        .round()
        .max(0.0) as i32;
    // The WebView clips the translated shell at the transparent window edge.
    // Matching that visible bound prevents the separate native blur HWND from
    // appearing before the CSS shell or lingering outside it while closing.
    let outer_y = translate_y.max(0.0).round() as i32;
    let visible_bottom = (translate_y + transformed_height)
        .min(parent_height as f32)
        .max(1.0);
    let outer_width = transformed_width.floor().max(1.0) as i32;
    let outer_height = (visible_bottom - outer_y as f32).floor().max(1.0) as i32;
    let edge_inset = (BLUR_EDGE_INSET * scale).ceil().max(1.0) as i32;
    SurfaceGeometry {
        x: outer_x + edge_inset,
        y: outer_y + edge_inset,
        width: (outer_width.min(parent_width - outer_x) - edge_inset * 2).max(1),
        height: (outer_height.min(parent_height - outer_y) - edge_inset * 2).max(1),
        radius: ((CONTROL_RADIUS * shell_scale - BLUR_EDGE_INSET) * scale).max(0.0),
    }
}

#[cfg(target_os = "windows")]
fn cubic_bezier_value(linear: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let linear = linear.clamp(0.0, 1.0);
    if linear <= f64::EPSILON {
        return 0.0;
    }
    if 1.0 - linear <= f64::EPSILON {
        return 1.0;
    }
    let sample = |time: f64, first: f64, second: f64| {
        let inverse = 1.0 - time;
        3.0 * inverse * inverse * time * first
            + 3.0 * inverse * time * time * second
            + time * time * time
    };
    let mut lower = 0.0;
    let mut upper = 1.0;
    for _ in 0..14 {
        let time = (lower + upper) / 2.0;
        if sample(time, x1, x2) < linear {
            lower = time;
        } else {
            upper = time;
        }
    }
    sample((lower + upper) / 2.0, y1, y2)
}

#[cfg(target_os = "windows")]
fn transition_progress(
    elapsed_ms: f64,
    start: f64,
    target: f64,
    delay_ms: u64,
    duration_ms: u64,
    curve: (f64, f64, f64, f64),
) -> f64 {
    if elapsed_ms <= delay_ms as f64 {
        return start;
    }
    let linear = ((elapsed_ms - delay_ms as f64) / duration_ms as f64).clamp(0.0, 1.0);
    let eased = cubic_bezier_value(linear, curve.0, curve.1, curve.2, curve.3);
    start + (target - start) * eased
}

#[cfg(target_os = "windows")]
fn active_window_scale(app: &AppHandle, label: &str) -> f32 {
    if label == "widget" {
        let stored = f32::from_bits(WEBVIEW_SCALE_BITS.load(Ordering::SeqCst));
        if stored.is_finite() && (0.5..=5.0).contains(&stored) {
            return stored;
        }
    }
    app.get_webview_window(label)
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(1.0) as f32
}

#[cfg(target_os = "windows")]
fn rect_eq(left: RECT, right: RECT) -> bool {
    left.left == right.left
        && left.top == right.top
        && left.right == right.right
        && left.bottom == right.bottom
}

#[cfg(target_os = "windows")]
fn surface_hwnd_needs_reposition(
    current_rect: RECT,
    parent_rect: RECT,
    animation_only: bool,
) -> bool {
    !animation_only || !rect_eq(current_rect, parent_rect)
}

#[cfg(target_os = "windows")]
fn surface_visuals_changed(
    last_geometry: Option<SurfaceGeometry>,
    last_opacity_bits: u32,
    geometry: SurfaceGeometry,
    opacity: f32,
) -> bool {
    last_geometry != Some(geometry) || last_opacity_bits != opacity.to_bits()
}

#[cfg(target_os = "windows")]
fn apply_surface_visuals(
    composition: &CompositionSurface,
    geometry: SurfaceGeometry,
    opacity: f32,
) -> Result<(), String> {
    let offset = Vector3 {
        X: geometry.x as f32,
        Y: geometry.y as f32,
        Z: 0.0,
    };
    let size = Vector2 {
        X: geometry.width as f32,
        Y: geometry.height as f32,
    };
    let radius = Vector2 {
        X: geometry.radius,
        Y: geometry.radius,
    };
    composition
        .sprite
        .SetOffset(offset)
        .map_err(|error| format!("set blur offset: {error}"))?;
    composition
        .sprite
        .SetOpacity(opacity.clamp(0.0, 1.0))
        .map_err(|error| format!("set blur opacity: {error}"))?;
    composition
        .sprite
        .SetSize(size)
        .map_err(|error| format!("set blur size: {error}"))?;
    composition
        .geometry
        .SetSize(size)
        .map_err(|error| format!("set clip size: {error}"))?;
    composition
        .geometry
        .SetCornerRadius(radius)
        .map_err(|error| format!("set clip radius: {error}"))?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn position_and_verify_surface(
    surface: HWND,
    parent: HWND,
    target_rect: RECT,
) -> Result<RECT, String> {
    let width = (target_rect.right - target_rect.left).max(1);
    let height = (target_rect.bottom - target_rect.top).max(1);
    let result = unsafe {
        SetWindowPos(
            surface,
            parent,
            target_rect.left,
            target_rect.top,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
        )
    };
    if result == 0 {
        return Err("SetWindowPos failed".to_string());
    }
    let expected = RECT {
        left: target_rect.left,
        top: target_rect.top,
        right: target_rect.left + width,
        bottom: target_rect.top + height,
    };
    let mut actual = RECT::default();
    if unsafe { GetWindowRect(surface, &mut actual) } == 0 {
        unsafe { ShowWindow(surface, SW_HIDE) };
        return Err("blur surface GetWindowRect failed".to_string());
    }
    if !rect_eq(actual, expected) {
        unsafe { ShowWindow(surface, SW_HIDE) };
        return Err(format!(
            "blur surface geometry mismatch: expected ({}, {}, {}, {}), got ({}, {}, {}, {})",
            expected.left,
            expected.top,
            expected.right,
            expected.bottom,
            actual.left,
            actual.top,
            actual.right,
            actual.bottom
        ));
    }
    Ok(actual)
}

#[cfg(target_os = "windows")]
fn build_ready_blur_surface(
    label: &'static str,
    parent: HWND,
    parent_rect: RECT,
    geometry: SurfaceGeometry,
    opacity: f32,
    parent_topmost: bool,
    initial_epoch: u64,
    reset_compositor_first: bool,
) -> Result<(BlurSurface, RECT), String> {
    let parent_width = (parent_rect.right - parent_rect.left).max(1);
    let parent_height = (parent_rect.bottom - parent_rect.top).max(1);
    let mut epoch = initial_epoch;
    if reset_compositor_first {
        epoch = MATERIAL_EPOCH.fetch_add(1, Ordering::SeqCst) + 1;
        reset_shared_compositor();
    }
    let mut candidate = create_blur_window(
        parent_rect.left,
        parent_rect.top,
        parent_width,
        parent_height,
        parent_topmost,
        epoch,
    )?;
    if let Err(first_error) = apply_surface_visuals(&candidate.composition, geometry, opacity) {
        if reset_compositor_first {
            teardown_surface(candidate);
            return Err(first_error);
        }
        eprintln!(
            "{label} light blur visual update failed ({first_error}); rebuilding compositor and surface"
        );
        teardown_surface(candidate);
        let retry_epoch = MATERIAL_EPOCH.fetch_add(1, Ordering::SeqCst) + 1;
        reset_shared_compositor();
        candidate = create_blur_window(
            parent_rect.left,
            parent_rect.top,
            parent_width,
            parent_height,
            parent_topmost,
            retry_epoch,
        )?;
        if let Err(retry_error) = apply_surface_visuals(&candidate.composition, geometry, opacity) {
            teardown_surface(candidate);
            return Err(retry_error);
        }
    }
    let surface_hwnd = candidate.hwnd as HWND;
    let actual = match position_and_verify_surface(surface_hwnd, parent, parent_rect) {
        Ok(rect) => rect,
        Err(error) => {
            teardown_surface(candidate);
            return Err(error);
        }
    };
    candidate.hwnd_rect = actual;
    candidate.last_geometry = Some(geometry);
    candidate.last_opacity_bits = opacity.to_bits();
    reassert_host_backdrop(surface_hwnd);
    Ok((candidate, actual))
}

#[cfg(target_os = "windows")]
fn sync_blur_window(
    window: &mut BlurWindow,
    app: &AppHandle,
    animation_only: bool,
) -> Result<(), String> {
    let parent = window.parent as HWND;
    if unsafe { IsWindowVisible(parent) } == 0 || !system_blur_supported(!animation_only) {
        teardown_blur_surface(window);
        return Ok(());
    }
    let mut parent_rect = RECT::default();
    if unsafe { GetWindowRect(parent, &mut parent_rect) } == 0 {
        teardown_blur_surface(window);
        return Err("GetWindowRect failed".to_string());
    }
    let scale = active_window_scale(app, window.label);
    let widget_progress = CLIP_PROGRESS.load(Ordering::SeqCst);
    let (geometry, opacity) = match window.kind {
        BlurWindowKind::Widget => {
            let progress = widget_progress as f32 / 1000.0;
            (widget_geometry(parent_rect, scale, progress), 1.0)
        }
        BlurWindowKind::Palette => {
            let progress = PALETTE_TRANSFORM_PROGRESS.load(Ordering::SeqCst) as f32 / 1000.0;
            let opacity = PALETTE_OPACITY_PROGRESS.load(Ordering::SeqCst) as f32 / 1000.0;
            (control_geometry(parent_rect, scale, progress), opacity)
        }
        BlurWindowKind::PaletteEditor => {
            let progress = EDITOR_TRANSFORM_PROGRESS.load(Ordering::SeqCst) as f32 / 1000.0;
            let opacity = EDITOR_OPACITY_PROGRESS.load(Ordering::SeqCst) as f32 / 1000.0;
            (control_geometry(parent_rect, scale, progress), opacity)
        }
        BlurWindowKind::Control => (control_geometry(parent_rect, scale, 1.0), 1.0),
    };
    let parent_topmost = (unsafe { GetWindowLongW(parent, GWL_EXSTYLE) } & WS_EX_TOPMOST as i32) != 0;
    let current_epoch = MATERIAL_EPOCH.load(Ordering::SeqCst);
    let widget_settled = window.kind == BlurWindowKind::Widget && is_widget_animation_settled(widget_progress);
    let startup_settle = !animation_only && widget_settled && STARTUP_SETTLE_PENDING.swap(false, Ordering::SeqCst);
    let ttl_refresh = !animation_only
        && widget_settled
        && TTL_REFRESH_PENDING.swap(false, Ordering::SeqCst)
        && window
            .surface
            .as_ref()
            .is_some_and(|surface| surface.created_at.elapsed() >= WIDGET_SURFACE_TTL);
    let force_refresh = startup_settle || ttl_refresh;
    let needs_rebuild = match window.surface.as_ref() {
        Some(surface) => surface_needs_rebuild(
            true,
            unsafe { IsWindow(surface.hwnd as HWND) } != 0,
            surface.topmost,
            parent_topmost,
            surface.epoch,
            current_epoch,
            force_refresh,
        ),
        None => surface_needs_rebuild(false, false, false, parent_topmost, 0, current_epoch, false),
    };
    let actual = if needs_rebuild {
        // Double-buffered swap: position and show the replacement behind parent
        // before tearing down the previous surface to avoid any visible blink.
        match build_ready_blur_surface(
            window.label,
            parent,
            parent_rect,
            geometry,
            opacity,
            parent_topmost,
            current_epoch,
            false,
        ) {
            Ok((replacement, rect)) => {
                if let Some(previous) = window.surface.replace(replacement) {
                    teardown_surface(previous);
                }
                rect
            }
            Err(error) => {
                teardown_blur_surface(window);
                return Err(error);
            }
        }
    } else {
        let opacity_bits = opacity.to_bits();
        let (visuals_dirty, need_reposition, current_hwnd_rect, surface_hwnd) = {
            let surface_ref = window
                .surface
                .as_ref()
                .ok_or_else(|| "blur surface missing after creation".to_string())?;
            (
                surface_visuals_changed(
                    surface_ref.last_geometry,
                    surface_ref.last_opacity_bits,
                    geometry,
                    opacity,
                ),
                surface_hwnd_needs_reposition(surface_ref.hwnd_rect, parent_rect, animation_only),
                surface_ref.hwnd_rect,
                surface_ref.hwnd as HWND,
            )
        };
        let apply_result = if visuals_dirty {
            let surface_ref = window
                .surface
                .as_ref()
                .ok_or_else(|| "blur surface missing after creation".to_string())?;
            apply_surface_visuals(&surface_ref.composition, geometry, opacity)
        } else {
            Ok(())
        };
        if let Err(first_error) = apply_result {
            eprintln!(
                "{} light blur visual update failed ({first_error}); rebuilding compositor and surface",
                window.label
            );
            match build_ready_blur_surface(
                window.label,
                parent,
                parent_rect,
                geometry,
                opacity,
                parent_topmost,
                current_epoch,
                true,
            ) {
                Ok((replacement, rect)) => {
                    if let Some(previous) = window.surface.replace(replacement) {
                        teardown_surface(previous);
                    }
                    rect
                }
                Err(error) => {
                    teardown_blur_surface(window);
                    return Err(error);
                }
            }
        } else {
            if visuals_dirty {
                if let Some(surface_mut) = window.surface.as_mut() {
                    surface_mut.last_geometry = Some(geometry);
                    surface_mut.last_opacity_bits = opacity_bits;
                }
            }
            if need_reposition {
                match position_and_verify_surface(surface_hwnd, parent, parent_rect) {
                    Ok(rect) => {
                        if let Some(surface_mut) = window.surface.as_mut() {
                            surface_mut.hwnd_rect = rect;
                        }
                        rect
                    }
                    Err(error) => {
                        teardown_blur_surface(window);
                        return Err(error);
                    }
                }
            } else {
                current_hwnd_rect
            }
        }
    };
    if !window.sync_verified.swap(true, Ordering::SeqCst) {
        eprintln!(
            "{} light blur verified: host backdrop enabled, parent {}x{}, surface {}x{} at ({}, {})",
            window.label,
            parent_rect.right - parent_rect.left,
            parent_rect.bottom - parent_rect.top,
            geometry.width,
            geometry.height,
            actual.left + geometry.x,
            actual.top + geometry.y
        );
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn sync_window_material_on_main_thread(app: &AppHandle) {
    let Some(slot) = BLUR_WINDOWS.get() else {
        return;
    };
    let Ok(mut slot) = slot.lock() else {
        return;
    };
    for window in slot.iter_mut() {
        if let Err(error) = sync_blur_window(window, app, false) {
            eprintln!("{} light blur sync failed: {error}", window.label);
        }
    }
}

#[cfg(target_os = "windows")]
fn sync_window_material_for_on_main_thread(app: &AppHandle, label: &str) {
    let Some(slot) = BLUR_WINDOWS.get() else {
        return;
    };
    let Ok(mut slot) = slot.lock() else {
        return;
    };
    if let Some(window) = slot.iter_mut().find(|window| window.label == label) {
        if let Err(error) = sync_blur_window(window, app, false) {
            eprintln!("{} light blur sync failed: {error}", window.label);
        }
    }
}

#[cfg(target_os = "windows")]
fn sync_window_material_animation_on_main_thread(app: &AppHandle, labels: &[&str]) {
    let Some(slot) = BLUR_WINDOWS.get() else {
        return;
    };
    let Ok(mut slot) = slot.lock() else {
        return;
    };
    for window in slot.iter_mut() {
        if labels.contains(&window.label) {
            if let Err(error) = sync_blur_window(window, app, true) {
                eprintln!("{} light blur sync failed: {error}", window.label);
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub fn sync_window_material(app: &AppHandle) {
    if on_main_thread() {
        sync_window_material_on_main_thread(app);
        return;
    }
    if let Some(window) = app.get_webview_window("widget") {
        let sync_app = app.clone();
        let _ = window.run_on_main_thread(move || {
            sync_window_material_on_main_thread(&sync_app);
        });
    }
}

#[cfg(target_os = "windows")]
pub fn sync_window_material_for(app: &AppHandle, label: &str) {
    if on_main_thread() {
        sync_window_material_for_on_main_thread(app, label);
        return;
    }
    if let Some(window) = app.get_webview_window("widget") {
        let sync_app = app.clone();
        let target_label = label.to_string();
        let _ = window.run_on_main_thread(move || {
            sync_window_material_for_on_main_thread(&sync_app, &target_label);
        });
    }
}

#[cfg(target_os = "windows")]
pub fn refresh_window_materials(app: &AppHandle) {
    BLUR_SUPPORTED_DIRTY.store(true, Ordering::SeqCst);
    MATERIAL_EPOCH.fetch_add(1, Ordering::SeqCst);
    sync_window_material(app);
}

#[cfg(target_os = "windows")]
fn normalize_clip_progress(progress: f32) -> i32 {
    if !progress.is_finite() {
        return 0;
    }
    (progress.clamp(0.0, 1.0) * 1000.0).round() as i32
}

#[cfg(target_os = "windows")]
fn is_plausible_css_scale(scale: f32, native_scale: f32) -> bool {
    if !scale.is_finite() || !(0.5..=5.0).contains(&scale) {
        return false;
    }
    if native_scale.is_finite() && native_scale > 0.0 {
        return scale >= native_scale * 0.5 && scale <= native_scale * 1.5;
    }
    true
}

#[cfg(target_os = "windows")]
pub fn set_widget_css_scale(app: &AppHandle, scale: f32) {
    let native_scale = app
        .get_webview_window("widget")
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(0.0) as f32;
    if !is_plausible_css_scale(scale, native_scale) {
        return;
    }
    WEBVIEW_SCALE_BITS.store(scale.to_bits(), Ordering::SeqCst);
    if !WEBVIEW_SCALE_VERIFIED.swap(true, Ordering::SeqCst) {
        let reported_native_scale = if native_scale > 0.0 {
            native_scale
        } else {
            1.0
        };
        eprintln!(
            "webview pixel scale synchronized: css {scale:.4}, native {reported_native_scale:.4}"
        );
    }
    sync_window_material(app);
}

#[cfg(target_os = "windows")]
pub fn set_widget_clip_progress(app: &AppHandle, progress: f32) {
    CLIP_GENERATION.fetch_add(1, Ordering::SeqCst);
    CLIP_PROGRESS_SET.store(true, Ordering::SeqCst);
    let quantized = normalize_clip_progress(progress);
    CLIP_PROGRESS.store(quantized, Ordering::SeqCst);
    let Some(window) = app.get_webview_window("widget") else {
        return;
    };
    if quantized == 0 || quantized == 1000 {
        let sync_app = app.clone();
        let _ = window.run_on_main_thread(move || {
            sync_window_material_animation_on_main_thread(&sync_app, &["widget"]);
            WIDGET_SYNC_PENDING.store(false, Ordering::SeqCst);
        });
    } else if WIDGET_SYNC_PENDING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        let sync_app = app.clone();
        let dispatched = window.run_on_main_thread(move || {
            sync_window_material_animation_on_main_thread(&sync_app, &["widget"]);
            WIDGET_SYNC_PENDING.store(false, Ordering::SeqCst);
        });
        if dispatched.is_err() {
            WIDGET_SYNC_PENDING.store(false, Ordering::SeqCst);
        }
    }
}

#[cfg(target_os = "windows")]
fn hide_window_material_on_main_thread() {
    let Some(slot) = BLUR_WINDOWS.get() else {
        return;
    };
    let Ok(mut slot) = slot.lock() else {
        return;
    };
    for window in slot.iter_mut() {
        teardown_blur_surface(window);
    }
}

#[cfg(target_os = "windows")]
pub fn hide_window_material() {
    if on_main_thread() {
        hide_window_material_on_main_thread();
        return;
    }
    if let Some(app) = APP_HANDLE.get() {
        if let Some(window) = app.get_webview_window("widget") {
            let _ = window.run_on_main_thread(move || {
                hide_window_material_on_main_thread();
            });
            return;
        }
    }
    hide_window_material_on_main_thread();
}

#[cfg(target_os = "windows")]
pub fn animate_widget_region(app: AppHandle, expanded: bool) {
    let generation = CLIP_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let start = CLIP_PROGRESS.load(Ordering::SeqCst) as f64 / 1000.0;
    let target = if expanded { 1.0 } else { 0.0 };
    tauri::async_runtime::spawn(async move {
        let distance = (target - start).abs().min(1.0);
        if distance <= f64::EPSILON {
            return;
        }

        if !expanded {
            let delay = std::time::Duration::from_millis(COLLAPSE_MORPH_DELAY_MS);
            let delay_started = tokio::time::Instant::now();
            while delay_started.elapsed() < delay {
                if CLIP_GENERATION.load(Ordering::SeqCst) != generation {
                    return;
                }
                let remaining = delay.saturating_sub(delay_started.elapsed());
                tokio::time::sleep(remaining.min(std::time::Duration::from_millis(MORPH_FRAME_MS)))
                    .await;
            }
        }

        let full_duration_ms = if expanded {
            EXPAND_MORPH_MS
        } else {
            COLLAPSE_MORPH_MS
        };
        let duration = std::time::Duration::from_secs_f64(
            std::time::Duration::from_millis(full_duration_ms).as_secs_f64() * distance,
        );
        let started = tokio::time::Instant::now();
        loop {
            if CLIP_GENERATION.load(Ordering::SeqCst) != generation {
                return;
            }
            let linear = (started.elapsed().as_secs_f64() / duration.as_secs_f64()).min(1.0);
            let eased = morph_curve(linear);
            let progress = start + (target - start) * eased;
            CLIP_PROGRESS.store((progress * 1000.0).round() as i32, Ordering::SeqCst);
            if let Some(window) = app.get_webview_window("widget") {
                if linear >= 1.0 {
                    let sync_app = app.clone();
                    let _ = window.run_on_main_thread(move || {
                        sync_window_material_animation_on_main_thread(&sync_app, &["widget"]);
                        WIDGET_SYNC_PENDING.store(false, Ordering::SeqCst);
                    });
                } else if WIDGET_SYNC_PENDING
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
                {
                    let sync_app = app.clone();
                    let dispatched = window.run_on_main_thread(move || {
                        sync_window_material_animation_on_main_thread(&sync_app, &["widget"]);
                        WIDGET_SYNC_PENDING.store(false, Ordering::SeqCst);
                    });
                    if dispatched.is_err() {
                        WIDGET_SYNC_PENDING.store(false, Ordering::SeqCst);
                    }
                }
            }
            if linear >= 1.0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(MORPH_FRAME_MS)).await;
        }
    });
}

#[cfg(target_os = "windows")]
pub fn reset_palette_material() {
    PALETTE_MATERIAL_GENERATION.fetch_add(1, Ordering::SeqCst);
    PALETTE_TRANSFORM_PROGRESS.store(0, Ordering::SeqCst);
    PALETTE_OPACITY_PROGRESS.store(0, Ordering::SeqCst);
    EDITOR_TRANSFORM_PROGRESS.store(0, Ordering::SeqCst);
    EDITOR_OPACITY_PROGRESS.store(0, Ordering::SeqCst);
}

#[cfg(target_os = "windows")]
pub fn animate_palette_material(app: AppHandle, opening: bool) {
    let generation = PALETTE_MATERIAL_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let palette_transform_start = PALETTE_TRANSFORM_PROGRESS.load(Ordering::SeqCst) as f64 / 1000.0;
    let palette_opacity_start = PALETTE_OPACITY_PROGRESS.load(Ordering::SeqCst) as f64 / 1000.0;
    let editor_transform_start = EDITOR_TRANSFORM_PROGRESS.load(Ordering::SeqCst) as f64 / 1000.0;
    let editor_opacity_start = EDITOR_OPACITY_PROGRESS.load(Ordering::SeqCst) as f64 / 1000.0;
    let target = if opening { 1.0 } else { 0.0 };

    tauri::async_runtime::spawn(async move {
        let started = tokio::time::Instant::now();
        let transform_curve = (0.2, 0.82, 0.2, 1.08);
        let opacity_curve = (0.25, 0.1, 0.25, 1.0);
        let (
            palette_delay,
            editor_delay,
            palette_opacity_ms,
            palette_transform_ms,
            editor_opacity_ms,
            editor_transform_ms,
        ) = if opening {
            (
                CONTROL_OPEN_FRAME_DELAY_MS,
                CONTROL_OPEN_FRAME_DELAY_MS + EDITOR_OPEN_DELAY_MS,
                PALETTE_OPEN_OPACITY_MS,
                PALETTE_OPEN_TRANSFORM_MS,
                PALETTE_OPEN_OPACITY_MS,
                PALETTE_OPEN_TRANSFORM_MS,
            )
        } else {
            (
                PALETTE_CLOSE_DELAY_MS,
                0,
                PALETTE_CLOSE_OPACITY_MS,
                PALETTE_CLOSE_TRANSFORM_MS,
                EDITOR_CLOSE_OPACITY_MS,
                EDITOR_CLOSE_TRANSFORM_MS,
            )
        };
        let total_ms =
            (palette_delay + palette_transform_ms).max(editor_delay + editor_transform_ms);

        loop {
            if PALETTE_MATERIAL_GENERATION.load(Ordering::SeqCst) != generation {
                return;
            }
            let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
            let palette_transform = transition_progress(
                elapsed_ms,
                palette_transform_start,
                target,
                palette_delay,
                palette_transform_ms,
                transform_curve,
            );
            let palette_opacity = transition_progress(
                elapsed_ms,
                palette_opacity_start,
                target,
                palette_delay,
                palette_opacity_ms,
                opacity_curve,
            );
            let editor_transform = transition_progress(
                elapsed_ms,
                editor_transform_start,
                target,
                editor_delay,
                editor_transform_ms,
                transform_curve,
            );
            let editor_opacity = transition_progress(
                elapsed_ms,
                editor_opacity_start,
                target,
                editor_delay,
                editor_opacity_ms,
                opacity_curve,
            );
            PALETTE_TRANSFORM_PROGRESS.store(
                (palette_transform * 1000.0).round() as i32,
                Ordering::SeqCst,
            );
            PALETTE_OPACITY_PROGRESS
                .store((palette_opacity * 1000.0).round() as i32, Ordering::SeqCst);
            EDITOR_TRANSFORM_PROGRESS
                .store((editor_transform * 1000.0).round() as i32, Ordering::SeqCst);
            EDITOR_OPACITY_PROGRESS
                .store((editor_opacity * 1000.0).round() as i32, Ordering::SeqCst);

            if let Some(window) = app.get_webview_window("palette") {
                if elapsed_ms >= total_ms as f64 {
                    let sync_app = app.clone();
                    let _ = window.run_on_main_thread(move || {
                        sync_window_material_animation_on_main_thread(
                            &sync_app,
                            &["palette", "palette-editor"],
                        );
                        PALETTE_SYNC_PENDING.store(false, Ordering::SeqCst);
                    });
                } else if PALETTE_SYNC_PENDING
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
                {
                    let sync_app = app.clone();
                    let dispatched = window.run_on_main_thread(move || {
                        sync_window_material_animation_on_main_thread(
                            &sync_app,
                            &["palette", "palette-editor"],
                        );
                        PALETTE_SYNC_PENDING.store(false, Ordering::SeqCst);
                    });
                    if dispatched.is_err() {
                        PALETTE_SYNC_PENDING.store(false, Ordering::SeqCst);
                    }
                }
            }
            if elapsed_ms >= total_ms as f64 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(MORPH_FRAME_MS)).await;
        }
    });
}

#[cfg(target_os = "windows")]
fn start_material_watchdog(app: AppHandle) {
    if WATCHDOG_STARTED
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(STARTUP_SETTLE_DELAY_MS)).await;
        STARTUP_SETTLE_PENDING.store(true, Ordering::SeqCst);
        sync_window_material_for(&app, "widget");

        loop {
            tokio::time::sleep(WIDGET_SURFACE_TTL).await;
            let widget_visible = app
                .get_webview_window("widget")
                .and_then(|window| window.is_visible().ok())
                .unwrap_or(false);
            if widget_visible && is_widget_animation_settled(CLIP_PROGRESS.load(Ordering::SeqCst)) {
                BLUR_SUPPORTED_DIRTY.store(true, Ordering::SeqCst);
                TTL_REFRESH_PENDING.store(true, Ordering::SeqCst);
                sync_window_material_for(&app, "widget");
            }
        }
    });
}

#[cfg(target_os = "windows")]
pub fn apply_window_materials(app: &AppHandle) {
    MAIN_THREAD_ID.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
    BLUR_SUPPORTED_DIRTY.store(true, Ordering::SeqCst);
    let _ = APP_HANDLE.set(app.clone());
    ensure_material_watcher();
    let Some(widget) = app.get_webview_window("widget") else {
        eprintln!("light blur skipped: widget window missing");
        return;
    };
    if !CLIP_PROGRESS_SET.load(Ordering::SeqCst) {
        let widget_scale = active_window_scale(app, "widget");
        let expanded = widget
            .outer_size()
            .map(|size| size.width as f64 / widget_scale as f64 > 120.0)
            .unwrap_or(false);
        CLIP_PROGRESS.store(if expanded { 1000 } else { 0 }, Ordering::SeqCst);
    }
    let slot = BLUR_WINDOWS.get_or_init(|| Mutex::new(Vec::new()));
    let Ok(mut slot) = slot.lock() else {
        return;
    };
    for (label, kind) in [
        ("widget", BlurWindowKind::Widget),
        ("palette", BlurWindowKind::Palette),
        ("palette-editor", BlurWindowKind::PaletteEditor),
        ("account-switcher", BlurWindowKind::Control),
    ] {
        if slot.iter().any(|window| window.label == label) {
            continue;
        }
        let Some(parent_window) = app.get_webview_window(label) else {
            eprintln!("{label} light blur skipped: window missing");
            continue;
        };
        let Ok(parent) = parent_window.hwnd() else {
            eprintln!("{label} light blur skipped: HWND unavailable");
            continue;
        };
        slot.push(BlurWindow {
            label,
            kind,
            parent: parent.0 as isize,
            surface: None,
            sync_verified: AtomicBool::new(false),
        });
        eprintln!("{label} light rounded host-backdrop blur registered");
    }
    for window in slot.iter_mut() {
        if let Err(error) = sync_blur_window(window, app, false) {
            eprintln!("{} light blur initial sync failed: {error}", window.label);
        }
    }
    drop(slot);
    start_material_watchdog(app.clone());
}

#[cfg(target_os = "windows")]
pub fn destroy_window_materials() {
    teardown_material_watcher();
    if let Some(slot) = BLUR_WINDOWS.get() {
        if let Ok(mut slot) = slot.lock() {
            for mut window in slot.drain(..) {
                teardown_blur_surface(&mut window);
            }
        }
    }
    reset_shared_compositor();
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;

    fn rect(width: i32, height: i32) -> RECT {
        RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        }
    }

    #[test]
    fn compact_blur_stays_inside_css_border() {
        assert_eq!(
            widget_geometry(rect(160, 160), 1.6, 0.0),
            SurfaceGeometry {
                x: 18,
                y: 18,
                width: 124,
                height: 124,
                radius: 43.2,
            }
        );
    }

    #[test]
    fn expanded_blur_stays_inside_css_border() {
        assert_eq!(
            widget_geometry(rect(512, 512), 1.6, 1.0),
            SurfaceGeometry {
                x: 2,
                y: 2,
                width: 508,
                height: 508,
                radius: 59.2,
            }
        );
    }

    #[test]
    fn control_blur_stays_inside_internal_stroke() {
        assert_eq!(
            control_geometry(rect(512, 166), 1.6, 1.0),
            SurfaceGeometry {
                x: 2,
                y: 2,
                width: 508,
                height: 162,
                radius: 36.8,
            }
        );
    }

    #[test]
    fn closed_palette_blur_matches_the_transformed_css_shell() {
        assert_eq!(
            control_geometry(rect(512, 166), 1.6, 0.0),
            SurfaceGeometry {
                x: 6,
                y: 2,
                width: 500,
                height: 143,
                radius: 36.224,
            }
        );
    }

    #[test]
    fn control_transition_curves_keep_exact_endpoints() {
        let curve = (0.2, 0.82, 0.2, 1.08);
        assert!((transition_progress(0.0, 0.0, 1.0, 32, 280, curve) - 0.0).abs() < 0.000_001);
        assert!((transition_progress(312.0, 0.0, 1.0, 32, 280, curve) - 1.0).abs() < 0.000_001);
    }

    #[test]
    fn compact_surface_stays_eighty_pixels_after_parent_expands() {
        assert_eq!(
            widget_geometry(rect(512, 512), 1.6, 0.0),
            SurfaceGeometry {
                x: 18,
                y: 18,
                width: 124,
                height: 124,
                radius: 43.2,
            }
        );
    }

    #[test]
    fn halfway_surface_uses_the_card_morph_geometry() {
        assert_eq!(
            widget_geometry(rect(512, 512), 1.6, 0.5),
            SurfaceGeometry {
                x: 10,
                y: 10,
                width: 316,
                height: 316,
                radius: 51.2,
            }
        );
    }

    #[test]
    fn native_morph_curve_matches_css_keyframes() {
        for (time, value) in MORPH_KEYFRAMES {
            assert!((morph_curve(time) - value).abs() < f64::EPSILON);
        }
        assert!((morph_curve(0.575) - 1.0085).abs() < 0.000_001);
    }

    #[test]
    fn compact_surface_tracks_webview_pixel_scale_without_corner_overhang() {
        assert_eq!(
            widget_geometry(rect(160, 160), 1.75, 0.0),
            SurfaceGeometry {
                x: 20,
                y: 20,
                width: 136,
                height: 136,
                radius: 47.25,
            }
        );
    }

    #[test]
    fn plausible_css_scale_rejects_transient_resize_mismatch() {
        assert!(is_plausible_css_scale(1.6, 1.5));
        assert!(is_plausible_css_scale(1.75, 1.6));
        assert!(!is_plausible_css_scale(3.2, 1.0));
        assert!(!is_plausible_css_scale(4.8, 1.5));
        assert!(!is_plausible_css_scale(0.3125, 1.0));
        assert!(!is_plausible_css_scale(f32::NAN, 1.5));
    }

    #[test]
    fn clip_progress_normalizes_and_clamps_to_unit_interval() {
        assert_eq!(normalize_clip_progress(-0.2), 0);
        assert_eq!(normalize_clip_progress(0.5), 500);
        assert_eq!(normalize_clip_progress(1.2), 1000);
        assert_eq!(normalize_clip_progress(f32::NAN), 0);
    }

    #[test]
    fn surface_needs_rebuild_detects_missing_invalid_topmost_epoch_and_force_refresh() {
        assert!(!surface_needs_rebuild(true, true, true, true, 3, 3, false));
        assert!(surface_needs_rebuild(false, false, false, false, 3, 3, false));
        assert!(surface_needs_rebuild(true, false, true, true, 3, 3, false));
        assert!(surface_needs_rebuild(true, true, false, true, 3, 3, false));
        assert!(surface_needs_rebuild(true, true, true, true, 2, 3, false));
        assert!(surface_needs_rebuild(true, true, true, true, 3, 3, true));
    }

    #[test]
    fn widget_animation_settled_only_at_endpoints() {
        assert!(is_widget_animation_settled(0));
        assert!(is_widget_animation_settled(-5));
        assert!(is_widget_animation_settled(1000));
        assert!(is_widget_animation_settled(1005));
        assert!(!is_widget_animation_settled(1));
        assert!(!is_widget_animation_settled(500));
        assert!(!is_widget_animation_settled(999));
    }

    #[test]
    fn session_change_refreshes_on_unlock_and_connect_only() {
        assert!(should_refresh_on_session_change(WTS_SESSION_UNLOCK as WPARAM));
        assert!(should_refresh_on_session_change(WTS_CONSOLE_CONNECT as WPARAM));
        assert!(should_refresh_on_session_change(WTS_REMOTE_CONNECT as WPARAM));
        assert!(should_refresh_on_session_change(WTS_SESSION_LOGON as WPARAM));
        assert!(!should_refresh_on_session_change(7)); // WTS_SESSION_LOCK
    }

    #[test]
    fn power_setting_refreshes_on_display_wake_or_power_saver_change() {
        assert!(should_refresh_on_power_setting(GUID_CONSOLE_DISPLAY_STATE, Some(1)));
        assert!(should_refresh_on_power_setting(GUID_CONSOLE_DISPLAY_STATE, Some(2)));
        assert!(!should_refresh_on_power_setting(GUID_CONSOLE_DISPLAY_STATE, Some(0)));
        assert!(should_refresh_on_power_setting(GUID_SESSION_DISPLAY_STATUS, Some(1)));
        assert!(!should_refresh_on_power_setting(GUID_SESSION_DISPLAY_STATUS, Some(0)));
        assert!(should_refresh_on_power_setting(GUID_MONITOR_POWER_ON, Some(1)));
        assert!(!should_refresh_on_power_setting(GUID_MONITOR_POWER_ON, Some(0)));
        assert!(should_refresh_on_power_setting(GUID_LIDSWITCH_STATE_CHANGE, Some(1)));
        assert!(!should_refresh_on_power_setting(GUID_LIDSWITCH_STATE_CHANGE, Some(0)));
        assert!(should_refresh_on_power_setting(GUID_POWER_SAVING_STATUS, Some(0)));
        assert!(should_refresh_on_power_setting(GUID_POWER_SAVING_STATUS, Some(1)));
        assert!(!should_refresh_on_power_setting(
            GUID::from_u128(0x11111111_2222_3333_4444_555555555555),
            Some(1),
        ));
    }

    #[test]
    fn blur_surface_disables_when_transparency_off_or_battery_saver_active() {
        assert!(should_enable_blur_surface(true, true, false));
        assert!(!should_enable_blur_surface(false, true, false));
        assert!(!should_enable_blur_surface(true, false, false));
        assert!(!should_enable_blur_surface(true, true, true));
    }

    #[test]
    fn animation_frame_skips_hwnd_reposition_when_parent_rect_unchanged() {
        let same_rect = RECT {
            left: 100,
            top: 200,
            right: 612,
            bottom: 712,
        };
        let moved_rect = RECT {
            left: 108,
            top: 200,
            right: 620,
            bottom: 712,
        };
        assert!(!surface_hwnd_needs_reposition(same_rect, same_rect, true));
        assert!(surface_hwnd_needs_reposition(same_rect, moved_rect, true));
        assert!(surface_hwnd_needs_reposition(same_rect, same_rect, false));
    }

    #[test]
    fn unchanged_visual_state_skips_redundant_dcomp_updates() {
        let geometry = SurfaceGeometry {
            x: 10,
            y: 10,
            width: 316,
            height: 316,
            radius: 51.2,
        };
        let changed_geometry = SurfaceGeometry {
            width: 320,
            ..geometry
        };
        let opacity = 1.0_f32;
        assert!(surface_visuals_changed(None, 0, geometry, opacity));
        assert!(!surface_visuals_changed(
            Some(geometry),
            opacity.to_bits(),
            geometry,
            opacity
        ));
        assert!(surface_visuals_changed(
            Some(geometry),
            opacity.to_bits(),
            changed_geometry,
            opacity
        ));
        assert!(surface_visuals_changed(
            Some(geometry),
            opacity.to_bits(),
            geometry,
            0.5
        ));
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_window_materials(_app: &AppHandle) {}

#[cfg(not(target_os = "windows"))]
pub fn sync_window_material(_app: &AppHandle) {}

#[cfg(not(target_os = "windows"))]
pub fn sync_window_material_for(_app: &AppHandle, _label: &str) {}

#[cfg(not(target_os = "windows"))]
pub fn refresh_window_materials(_app: &AppHandle) {}

#[cfg(not(target_os = "windows"))]
pub fn set_widget_css_scale(_app: &AppHandle, _scale: f32) {}

#[cfg(not(target_os = "windows"))]
pub fn set_widget_clip_progress(_app: &AppHandle, _progress: f32) {}

#[cfg(not(target_os = "windows"))]
pub fn hide_window_material() {}

#[cfg(not(target_os = "windows"))]
pub fn animate_widget_region(_app: AppHandle, _expanded: bool) {}

#[cfg(not(target_os = "windows"))]
pub fn reset_palette_material() {}

#[cfg(not(target_os = "windows"))]
pub fn animate_palette_material(_app: AppHandle, _opening: bool) {}

#[cfg(not(target_os = "windows"))]
pub fn destroy_window_materials() {}
