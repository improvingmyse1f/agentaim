#![allow(static_mut_refs)]

mod history;
use agentaim_core::{
    AimAngles, AimPoint, DisplayMode, GameProfile, MicroFlick, PerspectiveProjection, RoundStats,
    Sensitivity, SplitMix64, TargetField, TargetFieldParameters, TrainingHistory,
};
use agentaim_windows::avatar::Avatar;
use agentaim_windows::dwell::{Action, Dwell};
use agentaim_windows::event::{HookEvent, IPC_MAGIC, MAXIMUM_EVENT_BYTES};
use history::{HistoryEntry, HISTORY_CLASS};
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{
    GetLastError, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    AngleArc, BeginPaint, CreatePen, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect,
    GetStockObject, InvalidateRect, LineTo, MoveToEx, RectVisible, ScreenToClient, SelectObject,
    SetBkMode, SetDCBrushColor, SetTextColor, DC_BRUSH, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    HBRUSH, HDC, NULL_PEN, PAINTSTRUCT, PS_SOLID, TRANSPARENT, WHITE_BRUSH,
};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus, VK_ESCAPE};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, MOUSE_MOVE_ABSOLUTE, RAWINPUT, RAWINPUTDEVICE,
    RIDEV_INPUTSINK, RIDEV_NOLEGACY, RIDEV_REMOVE, RID_INPUT, RIM_TYPEMOUSE,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETVERSION,
    NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WINDOW_CLASS: &str = "AgentAimOverlayWindow";
const SETTINGS_CLASS: &str = "AgentAimSettingsWindow";
const TRAY_MESSAGE: u32 = WM_APP + 1;
const TIMER_ID: usize = 1;
const MARKER_TIMER: usize = 2;
const ID_MICRO: usize = 104;
const ID_HISTORY: usize = 105;
const ID_IMPORT: usize = 106;
const ID_RESTORE: usize = 107;
const ID_DOT: i32 = 1007;
const ID_COOL: i32 = 1008;
const ID_SOLID: i32 = 1009;
const ID_CONVERSION: i32 = 1010;
const INK: COLORREF = rgb(11, 16, 24);
const CORAL: COLORREF = rgb(255, 64, 54);
const MINT: COLORREF = rgb(89, 255, 212);
const WHITE: COLORREF = rgb(255, 255, 255);
const TARGET_COUNT: usize = 3;
const AIM_INSET: f64 = 18.0;
const ID_START: usize = 100;
const ID_SETTINGS: usize = 101;
const ID_AUTOSTART: usize = 102;
const ID_QUIT: usize = 103;
const ID_PROFILE: i32 = 1001;
const ID_DISPLAY: i32 = 1002;
const ID_SENSITIVITY: i32 = 1003;
const ID_DPI: i32 = 1004;
const ID_AUTO_CHECK: i32 = 1005;
const ID_LOGIN_CHECK: i32 = 1006;
const ID_SAVE: usize = 1;
const ID_CANCEL: usize = 2;
const COLOR_KEY: COLORREF = 0x0003_0201;

// Win32 window procedures for this process are dispatched on the one UI thread. Keeping the
// state here avoids sharing HWND/GDI values across threads; every access remains inside that
// message loop. The explicit allow documents this single-threaded callback invariant.
static mut APP: Option<AppState> = None;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    profile: String,
    sensitivity: f64,
    dpi: Option<f64>,
    display_mode: String,
    auto_start_on_agent_work: bool,
    launch_at_login: bool,
    dot: bool,
    cool: bool,
    solid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    avatar: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            profile: "valorant".to_owned(),
            sensitivity: 0.327,
            dpi: None,
            display_mode: "16:9".to_owned(),
            auto_start_on_agent_work: false,
            launch_at_login: false,
            dot: false,
            cool: false,
            solid: false,
            avatar: None,
        }
    }
}

impl Settings {
    fn load() -> Self {
        std::fs::read(settings_path())
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .filter(Self::is_valid)
            .unwrap_or_default()
    }

    fn save(&self) -> Result<(), String> {
        let path = settings_path();
        let directory = path.parent().ok_or("invalid settings path")?;
        std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
        let data = serde_json::to_vec_pretty(self).map_err(|error| error.to_string())?;
        std::fs::write(path, data).map_err(|error| error.to_string())?;
        set_startup(self.launch_at_login)
    }

    fn is_valid(&self) -> bool {
        matches!(self.profile.as_str(), "valorant" | "cs2")
            && self.sensitivity.is_finite()
            && self.sensitivity > 0.0
            && self.dpi.is_none_or(|dpi| dpi.is_finite() && dpi > 0.0)
            && matches!(self.display_mode.as_str(), "16:9" | "4:3")
    }

    fn sensitivity(&self) -> Sensitivity {
        Sensitivity::new(
            if self.profile == "cs2" {
                GameProfile::CounterStrike2
            } else {
                GameProfile::Valorant
            },
            self.sensitivity,
            self.dpi,
        )
        .unwrap_or_else(Sensitivity::default_tactical)
    }

    fn display_mode(&self) -> DisplayMode {
        if self.display_mode == "4:3" {
            DisplayMode::Stretched4x3
        } else {
            DisplayMode::Widescreen16x9
        }
    }
}

enum Mode {
    Idle,
    Armed(Dwell),
    Playing,
}

struct AppState {
    hwnd: HWND,
    settings_hwnd: HWND,
    mode: Mode,
    settings: Settings,
    field: TargetField,
    rng: SplitMix64,
    stats: RoundStats,
    history: TrainingHistory<HistoryEntry>,
    history_hwnd: HWND,
    saved_avatar: Option<Avatar>,
    draft_avatar: Option<Avatar>,
    round_avatar: Option<Avatar>,
    aim_angles: AimAngles,
    crosshair: AimPoint,
    round_started: Instant,
    last_activity: Instant,
    last_elapsed_second: u64,
    projection: Option<PerspectiveProjection>,
    round_sensitivity: Sensitivity,
    saved_cursor: POINT,
    cursor_hidden: bool,
    drill: Option<MicroFlick>,
    marker: Option<(AimPoint, bool)>,
    dot: bool,
    cool: bool,
    solid: bool,
    tray_icon: NOTIFYICONDATAW,
}

impl AppState {
    fn new(hwnd: HWND, settings: Settings) -> Self {
        let now = Instant::now();
        Self {
            hwnd,
            settings_hwnd: null_mut(),
            mode: Mode::Idle,
            saved_avatar: settings.avatar.as_deref().and_then(Avatar::decode),
            settings,
            field: TargetField::new(1.0, 1.0, TARGET_COUNT, TargetFieldParameters::default()),
            rng: SplitMix64::new(seed()),
            stats: RoundStats::new(false),
            history: TrainingHistory::default(),
            history_hwnd: null_mut(),
            draft_avatar: None,
            round_avatar: None,
            aim_angles: AimAngles::default(),
            crosshair: AimPoint::ZERO,
            round_started: now,
            last_activity: now,
            last_elapsed_second: 0,
            projection: None,
            round_sensitivity: Sensitivity::default_tactical(),
            saved_cursor: POINT { x: 0, y: 0 },
            cursor_hidden: false,
            drill: None,
            marker: None,
            dot: false,
            cool: false,
            solid: false,
            tray_icon: NOTIFYICONDATAW::default(),
        }
    }

    fn is_playing(&self) -> bool {
        matches!(self.mode, Mode::Playing)
    }

    unsafe fn arm(&mut self) {
        if self.is_playing() {
            return;
        }
        let width = 80;
        let height = 80;
        let screen_width = GetSystemMetrics(SM_CXSCREEN);
        let screen_height = GetSystemMetrics(SM_CYSCREEN);
        let x = (screen_width - width) / 2;
        let y = screen_height - height - 72;
        let style = (GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32)
            | WS_EX_TRANSPARENT
            | WS_EX_NOACTIVATE
            | WS_EX_TOOLWINDOW
            | WS_EX_LAYERED
            | WS_EX_TOPMOST;
        SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, style as isize);
        SetWindowPos(
            self.hwnd,
            HWND_TOPMOST,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        if SetTimer(self.hwnd, TIMER_ID, 50, None) == 0 {
            self.end_round();
            return;
        }
        self.mode = Mode::Armed(Dwell::new(
            Instant::now(),
            inside_ring(self.hwnd).unwrap_or(true),
        ));
        ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        InvalidateRect(self.hwnd, null(), 1);
    }

    unsafe fn begin_round(&mut self, micro: bool) {
        if self.is_playing() {
            return;
        }
        // A fixed sight must never be placed on a bezel or in a virtual desktop gap.
        let x = if micro {
            0
        } else {
            GetSystemMetrics(SM_XVIRTUALSCREEN)
        };
        let y = if micro {
            0
        } else {
            GetSystemMetrics(SM_YVIRTUALSCREEN)
        };
        let width = GetSystemMetrics(if micro {
            SM_CXSCREEN
        } else {
            SM_CXVIRTUALSCREEN
        })
        .max(1);
        let height = GetSystemMetrics(if micro {
            SM_CYSCREEN
        } else {
            SM_CYVIRTUALSCREEN
        })
        .max(1);
        if GetCursorPos(&mut self.saved_cursor) == 0 || register_raw_input(self.hwnd).is_err() {
            self.end_round();
            show_fatal_error("Cannot access mouse input. Training was cancelled.");
            return;
        }
        if SetTimer(self.hwnd, TIMER_ID, 1000, None) == 0 {
            let _ = register_raw_input(null_mut());
            self.end_round();
            return;
        }
        self.round_sensitivity = self.settings.sensitivity();
        self.projection = PerspectiveProjection::new(
            self.round_sensitivity
                .profile
                .horizontal_field_of_view(self.settings.display_mode()),
            width as f64,
            height as f64,
            AIM_INSET,
        );
        self.field.screen_width = width as f64;
        self.field.screen_height = height as f64;
        self.field.reset();
        self.rng = SplitMix64::new(seed());
        self.stats = RoundStats::new(micro);
        self.dot = self.settings.dot;
        self.cool = self.settings.cool;
        self.solid = self.settings.solid;
        self.round_avatar = self.saved_avatar.clone();
        if !self.history_hwnd.is_null() {
            ShowWindow(self.history_hwnd, SW_HIDE);
        }
        self.drill = None;
        if micro {
            let Some(camera) = self.projection else {
                let _ = register_raw_input(null_mut());
                KillTimer(self.hwnd, TIMER_ID);
                self.end_round();
                return;
            };
            let mut drill = MicroFlick::new(&mut self.rng);
            self.field
                .place(0, drill.advance(AimAngles::default(), camera));
            self.drill = Some(drill);
        } else {
            for index in 0..TARGET_COUNT {
                self.field.spawn(index, &mut self.rng);
            }
        }
        self.aim_angles = AimAngles::default();
        self.crosshair = AimPoint::new(width as f64 / 2.0, height as f64 / 2.0);
        self.round_started = Instant::now();
        self.last_activity = self.round_started;
        self.last_elapsed_second = 0;

        let style = ((GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32)
            & !(WS_EX_TRANSPARENT | WS_EX_NOACTIVATE))
            | WS_EX_LAYERED
            | WS_EX_TOOLWINDOW
            | WS_EX_TOPMOST;
        SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, style as isize);
        SetWindowPos(
            self.hwnd,
            HWND_TOPMOST,
            x,
            y,
            width,
            height,
            SWP_SHOWWINDOW | SWP_FRAMECHANGED,
        );
        self.mode = Mode::Playing;
        SetForegroundWindow(self.hwnd);
        SetFocus(self.hwnd);

        let center = POINT {
            x: x + width / 2,
            y: y + height / 2,
        };
        SetCursorPos(center.x, center.y);
        let clip = RECT {
            left: center.x,
            top: center.y,
            right: center.x + 1,
            bottom: center.y + 1,
        };
        if ClipCursor(&clip) == 0 {
            self.end_round();
            return;
        }
        while ShowCursor(0) >= 0 {}
        self.cursor_hidden = true;
        InvalidateRect(self.hwnd, null(), 1);
    }

    unsafe fn end_round(&mut self) {
        let was_playing = self.is_playing();
        if !was_playing && !matches!(self.mode, Mode::Armed(_)) {
            return;
        }
        self.mode = Mode::Idle;
        self.clear_marker();
        KillTimer(self.hwnd, TIMER_ID);
        if was_playing {
            let _ = register_raw_input(null_mut());
            ClipCursor(null());
            if self.cursor_hidden {
                while ShowCursor(1) < 0 {}
                self.cursor_hidden = false;
            }
            SetCursorPos(self.saved_cursor.x, self.saved_cursor.y);
        }
        ShowWindow(self.hwnd, SW_HIDE);
        if was_playing {
            let entry = HistoryEntry {
                elapsed: self.round_started.elapsed(),
                sensitivity: self.round_sensitivity,
                avatar: self.round_avatar.take(),
            };
            self.history.record(
                std::mem::replace(&mut self.stats, RoundStats::new(false)),
                entry,
            );
        }
    }

    unsafe fn process_raw_input(&mut self, lparam: LPARAM) {
        if !self.is_playing() {
            return;
        }
        // Only a mouse is registered. Use the aligned fixed-size buffer directly.
        let mut raw = RAWINPUT::default();
        let mut size = size_of::<RAWINPUT>() as u32;
        let received = GetRawInputData(
            lparam as _,
            RID_INPUT,
            (&mut raw as *mut RAWINPUT).cast(),
            &mut size,
            size_of::<windows_sys::Win32::UI::Input::RAWINPUTHEADER>() as u32,
        );
        if received != size_of::<RAWINPUT>() as u32 || raw.header.dwType != RIM_TYPEMOUSE {
            return;
        }
        let mouse = raw.data.mouse;
        if mouse.usFlags & MOUSE_MOVE_ABSOLUTE == 0 && (mouse.lLastX != 0 || mouse.lLastY != 0) {
            self.last_activity = Instant::now();
            let delta = self
                .round_sensitivity
                .angle_delta(mouse.lLastX as f64, mouse.lLastY as f64);
            if let Some(projection) = self.projection {
                if let Some(drill) = &mut self.drill {
                    let next = drill.advance(delta, projection);
                    let current = target_rect(next);
                    if let Some(old) = self.field.target(0) {
                        let previous = target_rect(old);
                        if previous.left != current.left || previous.top != current.top {
                            InvalidateRect(self.hwnd, &previous, 0);
                            InvalidateRect(self.hwnd, &current, 0);
                        }
                    }
                    self.field.place(0, next);
                } else {
                    self.aim_angles.yaw_degrees += delta.yaw_degrees;
                    self.aim_angles.pitch_degrees += delta.pitch_degrees;
                    let (angles, point) = projection.project(self.aim_angles);
                    self.aim_angles = angles;
                    let previous = dot_rect(self.crosshair);
                    self.crosshair = AimPoint::new(point.x, point.y);
                    let current = dot_rect(self.crosshair);
                    if previous.left != current.left || previous.top != current.top {
                        InvalidateRect(self.hwnd, &previous, 0);
                        InvalidateRect(self.hwnd, &current, 0);
                    }
                }
            }
        }
        let buttons = mouse.Anonymous.Anonymous.usButtonFlags as u32;
        if buttons & RI_MOUSE_RIGHT_BUTTON_DOWN != 0 {
            self.end_round();
            return;
        }
        if buttons & RI_MOUSE_LEFT_BUTTON_DOWN != 0 {
            self.fire();
        }
    }

    unsafe fn fire(&mut self) {
        self.last_activity = Instant::now();
        let elapsed = self.round_started.elapsed();
        let hit = match &self.round_avatar {
            Some(avatar) => self.stats.fire(
                self.crosshair,
                &self.field,
                elapsed,
                Some(&|point, target| avatar.contains(point, target)),
            ),
            None => self.stats.fire(self.crosshair, &self.field, elapsed, None),
        };
        if let Some(index) = hit {
            if let Some(target) = self.field.target(index) {
                InvalidateRect(self.hwnd, &target_rect(target), 0);
            }
            let next = if let (Some(drill), Some(camera)) = (&mut self.drill, self.projection) {
                *drill = MicroFlick::new(&mut self.rng);
                let next = drill.advance(AimAngles::default(), camera);
                self.field.place(0, next);
                next
            } else {
                self.field.spawn(index, &mut self.rng)
            };
            InvalidateRect(self.hwnd, &target_rect(next), 0);
        }
        let h = self.field.screen_height as i32;
        let scores = RECT {
            left: 99,
            top: h - 46,
            right: 256,
            bottom: h - 18,
        };
        InvalidateRect(self.hwnd, &scores, 0);
        self.clear_marker();
        let duration = if hit.is_some() { 120 } else { 150 };
        if SetTimer(self.hwnd, MARKER_TIMER, duration, None) != 0 {
            self.marker = Some((self.crosshair, hit.is_some()));
            InvalidateRect(self.hwnd, &area(self.crosshair, 18), 0);
        }
    }

    unsafe fn clear_marker(&mut self) {
        if let Some((point, _)) = self.marker.take() {
            KillTimer(self.hwnd, MARKER_TIMER);
            InvalidateRect(self.hwnd, &area(point, 18), 0);
        }
    }

    unsafe fn tick(&mut self) {
        match &mut self.mode {
            Mode::Idle => {}
            Mode::Playing => {
                if self.last_activity.elapsed() >= Duration::from_secs(90) {
                    self.end_round();
                } else {
                    let elapsed = self.round_started.elapsed().as_secs();
                    if elapsed != self.last_elapsed_second {
                        self.last_elapsed_second = elapsed;
                        let height = self.field.screen_height as i32;
                        let clock = RECT {
                            left: 24,
                            top: height - 46,
                            right: 96,
                            bottom: height - 18,
                        };
                        InvalidateRect(self.hwnd, &clock, 0);
                    }
                }
            }
            Mode::Armed(ring) => {
                let Some(inside) = inside_ring(self.hwnd) else {
                    self.end_round();
                    return;
                };
                match ring.sample(Instant::now(), inside) {
                    Action::Wait => (),
                    Action::Repaint => {
                        InvalidateRect(self.hwnd, null(), 0);
                    }
                    Action::Dismiss => self.end_round(),
                    Action::Start => self.begin_round(false),
                }
            }
        }
    }

    unsafe fn receive_event(&mut self, packet: &COPYDATASTRUCT) -> bool {
        if packet.dwData != IPC_MAGIC
            || packet.cbData == 0
            || packet.cbData as usize > MAXIMUM_EVENT_BYTES
            || packet.lpData.is_null()
        {
            return false;
        }
        let bytes = std::slice::from_raw_parts(packet.lpData as *const u8, packet.cbData as usize);
        let Ok(event) = serde_json::from_slice::<HookEvent>(bytes) else {
            return false;
        };
        if event.requests_attention() {
            self.end_round();
        } else if event.starts_new_work() && self.settings.auto_start_on_agent_work {
            self.arm();
        }
        true
    }
}

unsafe fn inside_ring(hwnd: HWND) -> Option<bool> {
    let mut point = POINT::default();
    if GetCursorPos(&mut point) == 0 || ScreenToClient(hwnd, &mut point) == 0 {
        return None;
    }
    let dx = point.x as i64 - 40;
    let dy = point.y as i64 - 40;
    Some(dx * dx + dy * dy <= 28 * 28)
}

fn dot_rect(point: AimPoint) -> RECT {
    area(point, 10)
}

fn area(point: AimPoint, radius: i32) -> RECT {
    let x = point.x.round() as i32;
    let y = point.y.round() as i32;
    RECT {
        left: x - radius,
        top: y - radius,
        right: x + radius,
        bottom: y + radius,
    }
}

fn target_rect(target: agentaim_core::AimTarget) -> RECT {
    area(target.center, target.radius().ceil() as i32 + 2)
}

pub fn run() -> Result<(), String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(null());
        if instance.is_null() {
            return Err("Cannot resolve module handle".to_owned());
        }
        register_class(instance, WINDOW_CLASS, Some(overlay_proc))?;
        register_class(instance, SETTINGS_CLASS, Some(settings_proc))?;
        register_class(instance, HISTORY_CLASS, Some(history::procedure))?;
        let class_name = wide(WINDOW_CLASS);
        let title = wide("AgentAim");
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            80,
            80,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if hwnd.is_null() {
            return Err(format!("Cannot create overlay window: {}", GetLastError()));
        }
        SetLayeredWindowAttributes(hwnd, COLOR_KEY, 0, LWA_COLORKEY);
        APP = Some(AppState::new(hwnd, Settings::load()));
        add_tray_icon()?;
        if let Some(app) = APP.as_mut() {
            app.arm();
        }

        let mut message: MSG = zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            let panels = APP
                .as_ref()
                .map(|a| [a.settings_hwnd, a.history_hwnd])
                .unwrap_or_default();
            if panels
                .iter()
                .any(|&hwnd| !hwnd.is_null() && IsDialogMessageW(hwnd, &message) != 0)
            {
                continue;
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        Ok(())
    }
}

pub fn show_fatal_error(error: &str) {
    unsafe {
        let title = wide("AgentAim failed to start");
        let message = wide(error);
        MessageBoxW(
            null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_ICONERROR | MB_OK,
        );
    }
}

unsafe extern "system" fn overlay_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_INPUT => {
            if let Some(app) = APP.as_mut() {
                app.process_raw_input(lparam);
            }
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
        WM_KEYDOWN => {
            if let Some(app) = APP.as_mut().filter(|a| a.is_playing()) {
                let key = wparam as u32;
                if key == VK_ESCAPE as u32 || key == 0x51 {
                    app.end_round();
                } else if lparam & (1 << 30) == 0 {
                    match key {
                        0x43 => {
                            app.dot = !app.dot;
                            InvalidateRect(hwnd, &dot_rect(app.crosshair), 0);
                        }
                        0x54 if app.round_avatar.is_none() => {
                            app.cool = !app.cool;
                            for i in 0..TARGET_COUNT {
                                if let Some(t) = app.field.target(i) {
                                    InvalidateRect(hwnd, &target_rect(t), 0);
                                }
                            }
                        }
                        0x42 => {
                            app.solid = !app.solid;
                            InvalidateRect(hwnd, null(), 0);
                        }
                        _ => {}
                    }
                }
            }
            0
        }
        WM_TIMER if wparam == MARKER_TIMER => {
            if let Some(app) = APP.as_mut() {
                app.clear_marker();
            }
            0
        }
        WM_TIMER if wparam == TIMER_ID => {
            if let Some(app) = APP.as_mut() {
                app.tick();
            }
            0
        }
        WM_COPYDATA => {
            if lparam == 0 {
                return 0;
            }
            let packet = &*(lparam as *const COPYDATASTRUCT);
            APP.as_mut().is_some_and(|app| app.receive_event(packet)) as LRESULT
        }
        TRAY_MESSAGE => {
            handle_tray(hwnd, lparam as u32);
            0
        }
        WM_COMMAND => {
            handle_command(wparam & 0xffff);
            0
        }
        WM_DESTROY => {
            remove_tray_icon();
            if let Some(app) = APP.as_mut() {
                app.end_round();
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut paint: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(hwnd, &mut paint);
    let mut client: RECT = zeroed();
    GetClientRect(hwnd, &mut client);
    let brush = GetStockObject(DC_BRUSH);
    let old_brush = SelectObject(dc, brush);
    let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
    let solid = APP.as_ref().is_some_and(|a| a.solid && a.is_playing());
    SetDCBrushColor(dc, if solid { rgb(26, 32, 41) } else { COLOR_KEY });
    FillRect(dc, &paint.rcPaint, brush);
    if let Some(app) = APP.as_ref() {
        match &app.mode {
            Mode::Idle => {}
            Mode::Armed(ring) => {
                disk(dc, 40, 40, 28, INK);
                disk(dc, 40, 40, 26, rgb(81, 88, 101));
                disk(dc, 40, 40, 23, INK);
                arcs(dc, 40, 40, 10, WHITE, 2);
                disk(dc, 40, 40, 4, CORAL);
                if let Some(progress) = ring.progress(Instant::now()) {
                    let pen = CreatePen(PS_SOLID, 3, MINT);
                    let old = SelectObject(dc, pen);
                    MoveToEx(dc, 40, 15, null_mut());
                    AngleArc(dc, 40, 40, 25, 90.0, -360.0 * progress as f32);
                    SelectObject(dc, old);
                    DeleteObject(pen);
                }
            }
            Mode::Playing => paint_game(dc, &client, app),
        }
    }
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
    EndPaint(hwnd, &paint);
}

unsafe fn disk(dc: HDC, x: i32, y: i32, radius: i32, color: COLORREF) {
    SetDCBrushColor(dc, color);
    Ellipse(dc, x - radius, y - radius, x + radius, y + radius);
}

unsafe fn arcs(dc: HDC, x: i32, y: i32, radius: u32, color: COLORREF, width: i32) {
    let pen = CreatePen(PS_SOLID, width, color);
    let old = SelectObject(dc, pen);
    for i in 0..4 {
        let angle = (i * 90 + 18) as f32;
        let (sin, cos) = angle.to_radians().sin_cos();
        MoveToEx(
            dc,
            x + (cos * radius as f32).round() as i32,
            y - (sin * radius as f32).round() as i32,
            null_mut(),
        );
        AngleArc(dc, x, y, radius, angle, 54.0);
    }
    SelectObject(dc, old);
    DeleteObject(pen);
}

unsafe fn paint_target(dc: HDC, x: i32, y: i32, r: i32, cool: bool, avatar: Option<&Avatar>) {
    if let Some(avatar) = avatar {
        avatar.draw(dc, x, y, r);
        return;
    }
    let edge = (r / 14).max(1);
    disk(dc, x, y, r, INK);
    disk(dc, x, y, r - edge, WHITE);
    disk(
        dc,
        x,
        y,
        (r - 2 * edge).max(1),
        if cool { rgb(8, 209, 245) } else { CORAL },
    );
    disk(
        dc,
        x,
        y,
        (r / 6).max(1),
        if cool {
            rgb(10, 150, 182)
        } else {
            rgb(185, 50, 47)
        },
    );
}

unsafe fn paint_sight(dc: HDC, x: i32, y: i32, dot: bool) {
    if dot {
        disk(dc, x, y, 3, INK);
        disk(dc, x, y, 2, WHITE);
    } else {
        for (edge, color) in [(1, INK), (0, WHITE)] {
            SetDCBrushColor(dc, color);
            for (l, t, r, b) in [
                (3, -1, 8, 1),
                (-8, -1, -3, 1),
                (-1, 3, 1, 8),
                (-1, -8, 1, -3),
            ] {
                let rect = RECT {
                    left: x + l - edge,
                    top: y + t - edge,
                    right: x + r + edge,
                    bottom: y + b + edge,
                };
                FillRect(dc, &rect, GetStockObject(DC_BRUSH));
            }
        }
    }
}

unsafe fn paint_game(dc: HDC, client: &RECT, app: &AppState) {
    for index in 0..TARGET_COUNT {
        let Some(target) = app.field.target(index) else {
            continue;
        };
        if RectVisible(dc, &target_rect(target)) == 0 {
            continue;
        }
        let x = target.center.x.round() as i32;
        let y = target.center.y.round() as i32;
        let r = target.radius().round() as i32;
        paint_target(dc, x, y, r, app.cool, app.round_avatar.as_ref());
    }
    if let Some((point, hit)) = app.marker {
        if RectVisible(dc, &area(point, 18)) != 0 {
            let x = point.x.round() as i32;
            let y = point.y.round() as i32;
            for (width, color) in [(4, INK), (2, if hit { MINT } else { rgb(255, 173, 74) })] {
                if hit {
                    arcs(dc, x, y, 13, color, width);
                } else {
                    let pen = CreatePen(PS_SOLID, width, color);
                    let old = SelectObject(dc, pen);
                    for (u, v) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                        MoveToEx(dc, x + u * 5, y + v * 5, null_mut());
                        LineTo(dc, x + u * 9, y + v * 9);
                    }
                    SelectObject(dc, old);
                    DeleteObject(pen);
                }
            }
        }
    }
    if RectVisible(dc, &dot_rect(app.crosshair)) != 0 {
        let x = app.crosshair.x.round() as i32;
        let y = app.crosshair.y.round() as i32;
        paint_sight(dc, x, y, app.dot);
    }
    let y = client.bottom - 46;
    let clock = RECT {
        left: 24,
        top: y,
        right: 96,
        bottom: y + 28,
    };
    let rate = RECT {
        left: 99,
        top: y,
        right: 256,
        bottom: y + 28,
    };
    let exit = RECT {
        left: client.right - 130,
        top: y,
        right: client.right - 24,
        bottom: y + 28,
    };
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, WHITE);
    SetDCBrushColor(dc, INK);
    if RectVisible(dc, &clock) != 0 {
        let elapsed = app.round_started.elapsed().as_secs();
        draw_text(dc, &format!("{}:{:02}", elapsed / 60, elapsed % 60), clock);
    }
    if RectVisible(dc, &rate) != 0 {
        let text = if app.stats.board.shots() == 0 {
            "0/0   —".to_owned()
        } else {
            format!(
                "{}/{}   {:.0}%",
                app.stats.board.hits(),
                app.stats.board.shots(),
                app.stats.board.accuracy() * 100.0
            )
        };
        draw_text(dc, &text, rate);
    }
    if RectVisible(dc, &exit) != 0 {
        draw_text(dc, "Esc  Exit", exit);
    }
}

unsafe fn draw_text(dc: HDC, text: &str, mut rect: RECT) {
    FillRect(dc, &rect, GetStockObject(DC_BRUSH));
    DrawTextW(
        dc,
        wide(text).as_ptr(),
        -1,
        &mut rect,
        DT_CENTER | DT_SINGLELINE | DT_VCENTER,
    );
}

unsafe fn add_tray_icon() -> Result<(), String> {
    let Some(app) = APP.as_mut() else {
        return Err("app state missing".to_owned());
    };
    let mut icon = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: app.hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: TRAY_MESSAGE,
        hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
        ..Default::default()
    };
    copy_wide(&mut icon.szTip, "AgentAim — right click for menu");
    if Shell_NotifyIconW(NIM_ADD, &icon) == 0 {
        return Err("Cannot create notification area icon".to_owned());
    }
    icon.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    Shell_NotifyIconW(NIM_SETVERSION, &icon);
    app.tray_icon = icon;
    Ok(())
}

unsafe fn remove_tray_icon() {
    if let Some(app) = APP.as_ref() {
        Shell_NotifyIconW(NIM_DELETE, &app.tray_icon);
    }
}

unsafe fn handle_tray(hwnd: HWND, message: u32) {
    let message = message & 0xffff;
    if matches!(message, WM_RBUTTONUP | WM_CONTEXTMENU) {
        show_tray_menu(hwnd);
    } else if message == WM_LBUTTONDBLCLK {
        if let Some(app) = APP.as_mut() {
            app.begin_round(false);
        }
    }
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    if let Some((stats, _)) = APP.as_ref().and_then(|app| app.history.rounds().front()) {
        append_menu(menu, MF_STRING | MF_GRAYED, 0, &history::summary(stats));
        append_menu(menu, MF_SEPARATOR, 0, "");
    }
    append_menu(menu, MF_STRING, ID_START, "Start training");
    append_menu(menu, MF_STRING, ID_MICRO, "Micro flicks");
    append_menu(menu, MF_STRING, ID_HISTORY, "Training history…");
    append_menu(menu, MF_STRING, ID_SETTINGS, "Settings…");
    append_menu(menu, MF_SEPARATOR, 0, "");
    let checked = APP
        .as_ref()
        .is_some_and(|app| app.settings.auto_start_on_agent_work);
    append_menu(
        menu,
        MF_STRING | if checked { MF_CHECKED } else { 0 },
        ID_AUTOSTART,
        "Start when an agent works",
    );
    append_menu(menu, MF_SEPARATOR, 0, "");
    append_menu(menu, MF_STRING, ID_QUIT, "Quit AgentAim");
    let mut point = POINT { x: 0, y: 0 };
    GetCursorPos(&mut point);
    SetForegroundWindow(hwnd);
    let command = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(menu);
    if command != 0 {
        handle_command(command as usize);
    }
}

unsafe fn handle_command(command: usize) {
    match command {
        ID_START | ID_MICRO => {
            if let Some(app) = APP.as_mut() {
                app.begin_round(command == ID_MICRO);
            }
        }
        ID_HISTORY => history::show(),
        ID_SETTINGS => show_settings(),
        ID_AUTOSTART => {
            if let Some(app) = APP.as_mut() {
                app.settings.auto_start_on_agent_work = !app.settings.auto_start_on_agent_work;
                let _ = app.settings.save();
            }
        }
        ID_QUIT => {
            if let Some(app) = APP.as_ref() {
                DestroyWindow(app.hwnd);
            }
        }
        _ => {}
    }
}

unsafe fn create_panel(class: &str, title: &str, width: i32, height: i32) -> HWND {
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let mut bounds = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    AdjustWindowRectEx(&mut bounds, style, 0, WS_EX_DLGMODALFRAME);
    CreateWindowExW(
        WS_EX_DLGMODALFRAME,
        wide(class).as_ptr(),
        wide(title).as_ptr(),
        style,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        bounds.right - bounds.left,
        bounds.bottom - bounds.top,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null()),
        null_mut(),
    )
}

unsafe fn show_settings() {
    let Some(app) = APP.as_mut() else { return };
    if !app.settings_hwnd.is_null() {
        SetForegroundWindow(app.settings_hwnd);
        return;
    }
    app.draft_avatar = app.saved_avatar.clone();
    let hwnd = create_panel(SETTINGS_CLASS, "AgentAim Settings", 480, 464);
    if !hwnd.is_null() {
        if let Some(app) = APP.as_mut() {
            app.settings_hwnd = hwnd;
        }
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
}

unsafe extern "system" fn settings_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CREATE => {
            create_settings_controls(hwnd);
            populate_settings_controls(hwnd);
            refresh_preview(hwnd);
            0
        }
        WM_COMMAND => {
            let control_id = wparam & 0xffff;
            let notification = ((wparam >> 16) & 0xffff) as u32;
            if control_id == ID_PROFILE as usize && notification == CBN_SELCHANGE {
                convert_profile_in_settings(hwnd);
                update_conversion(hwnd);
                return 0;
            }
            if notification == EN_CHANGE && [ID_SENSITIVITY, ID_DPI].contains(&(control_id as i32))
            {
                update_conversion(hwnd);
                return 0;
            }
            match control_id {
                ID_IMPORT => match Avatar::choose(hwnd) {
                    Ok(Some(avatar)) => {
                        if let Some(app) = APP.as_mut() {
                            app.draft_avatar = Some(avatar);
                        }
                        refresh_preview(hwnd);
                    }
                    Ok(None) => {}
                    Err(error) => settings_error(hwnd, &error),
                },
                ID_RESTORE => {
                    if let Some(app) = APP.as_mut() {
                        app.draft_avatar = None;
                    }
                    refresh_preview(hwnd);
                }
                id if [ID_DOT, ID_COOL, ID_SOLID].contains(&(id as i32)) => refresh_preview(hwnd),
                ID_SAVE => save_settings_controls(hwnd),
                ID_CANCEL => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_PAINT => {
            paint_preview(hwnd);
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            if let Some(app) = APP.as_mut() {
                app.settings_hwnd = null_mut();
                app.draft_avatar = None;
            }
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe fn convert_profile_in_settings(hwnd: HWND) {
    let value = get_control_text(hwnd, ID_SENSITIVITY).parse::<f64>();
    let selected = SendDlgItemMessageW(hwnd, ID_PROFILE, CB_GETCURSEL, 0, 0);
    let new_profile = if selected == 1 {
        GameProfile::CounterStrike2
    } else {
        GameProfile::Valorant
    };
    let old_profile = if GetWindowLongPtrW(hwnd, GWLP_USERDATA) == 1 {
        GameProfile::CounterStrike2
    } else {
        GameProfile::Valorant
    };
    if new_profile == old_profile {
        return;
    }
    if let Some(current) = value
        .ok()
        .and_then(|v| Sensitivity::new(old_profile, v, None))
    {
        let equivalent = current.degrees_per_count() / new_profile.yaw_degrees_per_count();
        if equivalent.is_finite() && equivalent > 0.0 {
            set_control_text(hwnd, ID_SENSITIVITY, &format!("{equivalent:.9}"));
        }
    }
    SetWindowLongPtrW(
        hwnd,
        GWLP_USERDATA,
        if new_profile == GameProfile::CounterStrike2 {
            1
        } else {
            0
        },
    );
}

const PREVIEW: RECT = RECT {
    left: 270,
    top: 264,
    right: 456,
    bottom: 354,
};

unsafe fn checked(hwnd: HWND, id: i32) -> bool {
    SendDlgItemMessageW(hwnd, id, BM_GETCHECK, 0, 0) == BST_CHECKED as isize
}

unsafe fn refresh_preview(hwnd: HWND) {
    let has_avatar = APP.as_ref().is_some_and(|app| app.draft_avatar.is_some());
    EnableWindow(GetDlgItem(hwnd, ID_COOL), (!has_avatar) as i32);
    EnableWindow(GetDlgItem(hwnd, ID_RESTORE as i32), has_avatar as i32);
    InvalidateRect(hwnd, &PREVIEW, 0);
}

unsafe fn paint_preview(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let old_brush = SelectObject(dc, GetStockObject(DC_BRUSH));
    let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
    let surface = if checked(hwnd, ID_SOLID) {
        rgb(26, 32, 41)
    } else {
        rgb(205, 218, 228)
    };
    SetDCBrushColor(dc, surface);
    FillRect(dc, &PREVIEW, GetStockObject(DC_BRUSH));
    let avatar = APP.as_ref().and_then(|app| app.draft_avatar.as_ref());
    paint_target(dc, 324, 309, 32, checked(hwnd, ID_COOL), avatar);
    paint_sight(dc, 404, 309, checked(hwnd, ID_DOT));
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
    EndPaint(hwnd, &ps);
}

unsafe fn create_settings_controls(hwnd: HWND) {
    let base = WS_CHILD | WS_VISIBLE | WS_TABSTOP;
    for (i, (title, id)) in [
        ("Game", ID_PROFILE),
        ("Display", ID_DISPLAY),
        ("In-game sensitivity", ID_SENSITIVITY),
        ("Mouse DPI (optional)", ID_DPI),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 18 + i as i32 * 39;
        label(hwnd, title, 24, y + 4, 178, 24);
        if i < 2 {
            control(
                hwnd,
                "COMBOBOX",
                "",
                base | CBS_DROPDOWNLIST as u32,
                206,
                y,
                250,
                160,
                id,
            );
        } else {
            control(
                hwnd,
                "EDIT",
                "",
                base | WS_BORDER | ES_AUTOHSCROLL as u32,
                206,
                y,
                250,
                26,
                id,
            );
        }
    }
    control(
        hwnd,
        "STATIC",
        "",
        WS_CHILD | WS_VISIBLE,
        24,
        171,
        432,
        24,
        ID_CONVERSION,
    );
    for (i, (title, id)) in [
        ("Start when an agent works", ID_AUTO_CHECK),
        ("Launch at sign-in", ID_LOGIN_CHECK),
        ("Dot sight", ID_DOT),
        ("Cyan targets", ID_COOL),
        ("Dark background", ID_SOLID),
    ]
    .into_iter()
    .enumerate()
    {
        control(
            hwnd,
            "BUTTON",
            title,
            base | BS_AUTOCHECKBOX as u32,
            24,
            201 + i as i32 * 31,
            232,
            26,
            id,
        );
    }
    for (id, title, x, y, w) in [
        (ID_IMPORT, "Import image…", 24, 366, 154),
        (ID_RESTORE, "Restore default", 190, 366, 154),
        (ID_SAVE, "Save", 262, 416, 90),
        (ID_CANCEL, "Cancel", 366, 416, 90),
    ] {
        let style = if id == ID_SAVE {
            BS_DEFPUSHBUTTON
        } else {
            BS_PUSHBUTTON
        };
        control(
            hwnd,
            "BUTTON",
            title,
            base | style as u32,
            x,
            y,
            w,
            30,
            id as i32,
        );
    }
}

unsafe fn update_conversion(hwnd: HWND) {
    let cs2 = SendDlgItemMessageW(hwnd, ID_PROFILE, CB_GETCURSEL, 0, 0) == 1;
    EnableWindow(GetDlgItem(hwnd, ID_DISPLAY), cs2 as i32);
    let (profile, other, name) = if cs2 {
        (
            GameProfile::CounterStrike2,
            GameProfile::Valorant,
            "VALORANT",
        )
    } else {
        (GameProfile::Valorant, GameProfile::CounterStrike2, "CS2")
    };
    let value = get_control_text(hwnd, ID_SENSITIVITY)
        .parse()
        .unwrap_or(0.0);
    let dpi = get_control_text(hwnd, ID_DPI).parse().ok();
    let mut line = String::new();
    if let Some(current) = Sensitivity::new(profile, value, dpi) {
        let equivalent = current.degrees_per_count() / other.yaw_degrees_per_count();
        line = format!("Equivalent {name}   {equivalent:.9}");
        if let Some(distance) = current.centimeters_per_360() {
            line.push_str(&format!("    ·    {distance:.1} cm/360"));
        }
    }
    set_control_text(hwnd, ID_CONVERSION, &line);
}

unsafe fn populate_settings_controls(hwnd: HWND) {
    let Some(app) = APP.as_ref() else { return };
    combo_add(hwnd, ID_PROFILE, "VALORANT");
    combo_add(hwnd, ID_PROFILE, "Counter-Strike 2");
    SendDlgItemMessageW(
        hwnd,
        ID_PROFILE,
        CB_SETCURSEL,
        (app.settings.profile == "cs2") as usize,
        0,
    );
    SetWindowLongPtrW(
        hwnd,
        GWLP_USERDATA,
        if app.settings.profile == "cs2" { 1 } else { 0 },
    );
    combo_add(hwnd, ID_DISPLAY, "16:9");
    combo_add(hwnd, ID_DISPLAY, "4:3 stretched");
    SendDlgItemMessageW(
        hwnd,
        ID_DISPLAY,
        CB_SETCURSEL,
        (app.settings.display_mode == "4:3") as usize,
        0,
    );
    set_control_text(
        hwnd,
        ID_SENSITIVITY,
        &format!("{:.9}", app.settings.sensitivity),
    );
    set_control_text(
        hwnd,
        ID_DPI,
        &app.settings
            .dpi
            .map(|value| format!("{value:.0}"))
            .unwrap_or_default(),
    );
    for (id, enabled) in [
        (ID_AUTO_CHECK, app.settings.auto_start_on_agent_work),
        (ID_LOGIN_CHECK, app.settings.launch_at_login),
        (ID_DOT, app.settings.dot),
        (ID_COOL, app.settings.cool),
        (ID_SOLID, app.settings.solid),
    ] {
        SendDlgItemMessageW(
            hwnd,
            id,
            BM_SETCHECK,
            if enabled { BST_CHECKED } else { BST_UNCHECKED } as usize,
            0,
        );
    }
    update_conversion(hwnd);
}

unsafe fn save_settings_controls(hwnd: HWND) {
    let sensitivity = get_control_text(hwnd, ID_SENSITIVITY).parse::<f64>().ok();
    let dpi_text = get_control_text(hwnd, ID_DPI);
    let dpi = if dpi_text.trim().is_empty() {
        Some(None)
    } else {
        dpi_text.parse::<f64>().ok().map(Some)
    };
    let Some(sensitivity) = sensitivity else {
        settings_error(hwnd, "Sensitivity must be a positive number.");
        return;
    };
    let Some(dpi) = dpi else {
        settings_error(hwnd, "DPI must be empty or a positive number.");
        return;
    };
    if sensitivity <= 0.0
        || !sensitivity.is_finite()
        || dpi.is_some_and(|value| value <= 0.0 || !value.is_finite())
    {
        settings_error(hwnd, "Sensitivity and DPI must be positive finite numbers.");
        return;
    }
    let Some(app) = APP.as_mut() else { return };
    let settings = Settings {
        profile: if SendDlgItemMessageW(hwnd, ID_PROFILE, CB_GETCURSEL, 0, 0) == 1 {
            "cs2"
        } else {
            "valorant"
        }
        .to_owned(),
        display_mode: if SendDlgItemMessageW(hwnd, ID_DISPLAY, CB_GETCURSEL, 0, 0) == 1 {
            "4:3"
        } else {
            "16:9"
        }
        .to_owned(),
        sensitivity,
        dpi,
        auto_start_on_agent_work: checked(hwnd, ID_AUTO_CHECK),
        launch_at_login: checked(hwnd, ID_LOGIN_CHECK),
        dot: checked(hwnd, ID_DOT),
        cool: checked(hwnd, ID_COOL),
        solid: checked(hwnd, ID_SOLID),
        avatar: app.draft_avatar.as_ref().map(Avatar::encode),
    };
    match settings.save() {
        Ok(()) => {
            app.settings = settings;
            app.saved_avatar = app.draft_avatar.take();
            DestroyWindow(hwnd);
        }
        Err(error) => settings_error(hwnd, &format!("Could not save settings: {error}")),
    }
}

unsafe fn label(hwnd: HWND, text: &str, x: i32, y: i32, width: i32, height: i32) {
    control(
        hwnd,
        "STATIC",
        text,
        WS_CHILD | WS_VISIBLE,
        x,
        y,
        width,
        height,
        0,
    );
}

#[allow(clippy::too_many_arguments)]
unsafe fn control(
    hwnd: HWND,
    class: &str,
    text: &str,
    style: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    id: i32,
) -> HWND {
    let class = wide(class);
    let text = wide(text);
    let child = CreateWindowExW(
        0,
        class.as_ptr(),
        text.as_ptr(),
        style,
        x,
        y,
        width,
        height,
        hwnd,
        id as usize as _,
        GetModuleHandleW(null()),
        null_mut(),
    );
    if !child.is_null() {
        SendMessageW(
            child,
            WM_SETFONT,
            GetStockObject(windows_sys::Win32::Graphics::Gdi::DEFAULT_GUI_FONT) as usize,
            0,
        );
    }
    child
}

unsafe fn combo_add(hwnd: HWND, id: i32, value: &str) {
    let value = wide(value);
    SendDlgItemMessageW(hwnd, id, CB_ADDSTRING, 0, value.as_ptr() as isize);
}

unsafe fn set_control_text(hwnd: HWND, id: i32, value: &str) {
    let value = wide(value);
    SetDlgItemTextW(hwnd, id, value.as_ptr());
}

unsafe fn get_control_text(hwnd: HWND, id: i32) -> String {
    let control = GetDlgItem(hwnd, id);
    let length = GetWindowTextLengthW(control).max(0) as usize;
    let mut buffer = vec![0u16; length + 1];
    GetWindowTextW(control, buffer.as_mut_ptr(), buffer.len() as i32);
    String::from_utf16_lossy(&buffer[..length])
}

unsafe fn settings_error(hwnd: HWND, message: &str) {
    let message = wide(message);
    let title = wide("AgentAim Settings");
    MessageBoxW(
        hwnd,
        message.as_ptr(),
        title.as_ptr(),
        MB_OK | MB_ICONWARNING,
    );
}

unsafe fn register_class(
    instance: *mut c_void,
    name: &str,
    procedure: WNDPROC,
) -> Result<(), String> {
    let class_name = wide(name);
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: procedure,
        hInstance: instance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: GetStockObject(WHITE_BRUSH) as HBRUSH,
        lpszClassName: class_name.as_ptr(),
        ..Default::default()
    };
    if RegisterClassExW(&class) == 0 {
        return Err(format!("Cannot register {name}: {}", GetLastError()));
    }
    Ok(())
}

unsafe fn register_raw_input(hwnd: HWND) -> Result<(), String> {
    let device = RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: 0x02,
        dwFlags: if hwnd.is_null() {
            RIDEV_REMOVE
        } else {
            RIDEV_INPUTSINK | RIDEV_NOLEGACY
        },
        hwndTarget: hwnd,
    };
    if RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) == 0 {
        return Err(format!("Cannot register Raw Input: {}", GetLastError()));
    }
    Ok(())
}

unsafe fn append_menu(menu: HMENU, flags: u32, id: usize, title: &str) {
    let title = wide(title);
    AppendMenuW(menu, flags, id, title.as_ptr());
}

fn settings_path() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("AgentAim")
        .join("settings.json")
}

fn startup_path() -> Result<PathBuf, String> {
    let app_data = std::env::var_os("APPDATA").ok_or("APPDATA is unavailable")?;
    Ok(PathBuf::from(app_data)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Startup")
        .join("AgentAim.cmd"))
}

fn set_startup(enabled: bool) -> Result<(), String> {
    let path = startup_path()?;
    if enabled {
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        std::fs::write(
            &path,
            format!("@start \"\" \"{}\"\r\n", executable.display()),
        )
        .map_err(|error| error.to_string())
    } else if path.exists() {
        std::fs::remove_file(path).map_err(|error| error.to_string())
    } else {
        Ok(())
    }
}

fn seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0x4141_494D)
}

const fn rgb(red: u8, green: u8, blue: u8) -> COLORREF {
    red as u32 | ((green as u32) << 8) | ((blue as u32) << 16)
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_wide<const N: usize>(destination: &mut [u16; N], value: &str) {
    let value = wide(value);
    let count = value.len().min(N);
    destination[..count].copy_from_slice(&value[..count]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_settings_keep_sensitivity_and_default_to_circular_targets() {
        let settings: Settings = serde_json::from_str(
            r#"{"profile":"cs2","sensitivity":1.25,"display_mode":"4:3","dpi":800}"#,
        )
        .unwrap();
        assert!(settings.is_valid());
        assert_eq!(settings.sensitivity().value, 1.25);
        assert_eq!(settings.display_mode(), DisplayMode::Stretched4x3);
        assert!(!settings.dot && !settings.cool && !settings.solid);
        assert!(settings.avatar.is_none());
        assert!(!settings.launch_at_login && !settings.auto_start_on_agent_work);
    }

    // Instantiate the actual controls without capturing input or touching user settings.
    #[test]
    fn settings_panel_converts_both_ways_and_cancel_discards_target_changes() {
        unsafe {
            let instance = GetModuleHandleW(null());
            register_class(instance, SETTINGS_CLASS, Some(settings_proc)).unwrap();
            let image = format!("bgra-v1:{}", "112233ff".repeat(256 * 256));
            let settings = Settings {
                avatar: Some(image),
                dpi: Some(800.0),
                ..Default::default()
            };
            APP = Some(AppState::new(null_mut(), settings));
            APP.as_mut().unwrap().draft_avatar = APP.as_ref().unwrap().saved_avatar.clone();
            let panel = create_panel(SETTINGS_CLASS, "Settings test", 480, 464);
            assert!(!panel.is_null());
            assert!(APP.as_ref().unwrap().draft_avatar.is_some());
            for (index, value) in [(1, "1.040454545"), (0, "0.327000000")] {
                SendDlgItemMessageW(panel, ID_PROFILE, CB_SETCURSEL, index, 0);
                SendMessageW(
                    panel,
                    WM_COMMAND,
                    ID_PROFILE as usize | ((CBN_SELCHANGE as usize) << 16),
                    0,
                );
                assert_eq!(get_control_text(panel, ID_SENSITIVITY), value);
                assert!(get_control_text(panel, ID_CONVERSION).contains("49.9 cm/360"));
            }
            SendMessageW(panel, WM_COMMAND, ID_RESTORE, 0);
            assert!(APP.as_ref().unwrap().draft_avatar.is_none());
            SendMessageW(panel, WM_COMMAND, ID_CANCEL, 0);
            assert!(APP.as_ref().unwrap().saved_avatar.is_some());
            APP = None;
        }
    }
}
