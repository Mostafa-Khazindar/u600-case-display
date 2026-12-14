use crate::config::{
    exe_dir, DisplaySettings, FourDigitSource, TwoDigitSource, ALERT_CHOICES_C, CYCLE_CHOICES_SECS,
    REFRESH_CHOICES_MS,
};
use crate::theme::{rgb, AppTheme, ThemePalette};
use crate::worker::{WorkerController, WM_APP_SETTINGS_RELOADED, WM_APP_SNAPSHOT};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::os::windows::process::CommandExt;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use windows_sys::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect, FrameRect,
    InvalidateRect, LineTo, MoveToEx, RedrawWindow, RoundRect, SelectObject, SetBkColor,
    SetBkMode, SetTextColor, CLEARTYPE_QUALITY, DEFAULT_CHARSET, DT_CENTER, DT_LEFT, DT_RIGHT,
    DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, HBRUSH, HDC, HFONT, HGDIOBJ, PAINTSTRUCT, PS_SOLID,
    RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_SELECTED};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, BringWindowToTop, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW,
    GetWindowLongPtrW, GetWindowTextW, IsIconic, LoadCursorW, LoadIconW, PostQuitMessage,
    RegisterClassExW, RegisterWindowMessageW, SendMessageW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, TrackPopupMenu, TranslateMessage,
    BS_OWNERDRAW, CBN_SELCHANGE, CBS_DROPDOWNLIST, CBS_HASSTRINGS, CBS_OWNERDRAWFIXED,
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, ES_CENTER,
    ES_NUMBER, ES_UPPERCASE, GWLP_USERDATA, HICON, HMENU, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW,
    IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MSG, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SW_HIDE, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP, WM_CLOSE, WM_COMMAND,
    WM_CREATE, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM,
    WM_ERASEBKGND, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_MEASUREITEM, WM_PAINT, WM_RBUTTONUP,
    WM_SETFONT, WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_MINIMIZEBOX,
    WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const ODT_COMBOBOX_U32: u32 = 3;
const ODT_BUTTON_U32: u32 = 4;

const WIN_W: i32 = 820;
const WIN_H: i32 = 656;

const WM_TRAYICON: u32 = WM_APP + 10;

static APP_ICO_BYTES: &[u8] = include_bytes!("../assets/app.ico");

#[link(name = "user32")]
extern "system" {
    fn CreateIconFromResourceEx(
        presbits: *const u8,
        dw_res_size: u32,
        f_icon: i32,
        dw_ver: u32,
        cx_desired: i32,
        cy_desired: i32,
        flags: u32,
    ) -> HICON;
}

// Navigation tabs
const ID_TAB_DASH: u16 = 50;
const ID_TAB_CTRL: u16 = 51;
const ID_TAB_THEMES: u16 = 52;
const ID_TAB_GUIDE: u16 = 53;

// Tab 0 (Dashboard) controls
const ID_BTN_PRESET_ACCURATE: u16 = 201;
const ID_BTN_PRESET_RAM_GPU: u16 = 202;
const ID_BTN_PRESET_MULTI: u16 = 203;
const ID_BTN_PRESET_CYCLE: u16 = 204;
const ID_BTN_TOGGLE_BLANK: u16 = 210;
const ID_BTN_TEST_SEG_DASH: u16 = 211;
const ID_BTN_OPEN_FOLDER: u16 = 212;
const ID_BTN_QUIT_APP: u16 = 213;

// Tab 1 (Display & Control) controls
const ID_CMB_TOP: u16 = 101;
const ID_CMB_BOTLEFT: u16 = 102;
const ID_CMB_BOTRIGHT: u16 = 103;
const ID_CMB_REFRESH: u16 = 104;
const ID_CMB_CYCLE: u16 = 105;
const ID_CMB_ALERT: u16 = 106;
const ID_EDIT_CUSTOM_TOP: u16 = 401;
const ID_EDIT_CUSTOM_BL: u16 = 402;
const ID_EDIT_CUSTOM_BR: u16 = 403;
const ID_BTN_APPLY_CUSTOM: u16 = 404;
const ID_TGL_FAHRENHEIT: u16 = 301;
const ID_TGL_ENABLED: u16 = 302;
const ID_TGL_STARTUP: u16 = 303;
const ID_BTN_RESET_DEFAULTS: u16 = 405;
const ID_BTN_TEST_SEG_CTRL: u16 = 406;
const ID_BTN_OPEN_CFG_CTRL: u16 = 407;

// Tab 2 (Themes & Lab) controls
const ID_BTN_THEME_BASE: u16 = 500; // 500..505
const ID_EDIT_HEX_BASE: u16 = 600; // 600..606 (hdr, b5, b8, b13, b14, b15, b16)
const ID_BTN_APPLY_HEX: u16 = 610;
const ID_BTN_RESET_HEX: u16 = 611;
const ID_BTN_TEST_SEG_LAB: u16 = 612;

// Tray menu IDs
const IDM_OPEN: usize = 1001;
const IDM_PRESET_ACCURATE: usize = 1002;
const IDM_PRESET_RAM_GPU: usize = 1003;
const IDM_PRESET_MULTI: usize = 1004;
const IDM_PRESET_CYCLE: usize = 1005;
const IDM_TOGGLE_DISPLAY: usize = 1006;
const IDM_EXIT: usize = 1099;

static WM_BRING_TO_FRONT: AtomicU32 = AtomicU32::new(0);
static GLOBAL_STATE: OnceLock<usize> = OnceLock::new();

pub fn get_bring_to_front_msg() -> u32 {
    let cur = WM_BRING_TO_FRONT.load(Ordering::Relaxed);
    if cur != 0 {
        return cur;
    }
    let name = wide("U600Display_BringToFront_v2");
    let msg = unsafe { RegisterWindowMessageW(name.as_ptr()) };
    WM_BRING_TO_FRONT.store(msg, Ordering::Relaxed);
    msg
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct UiState {
    ctrl: Arc<WorkerController>,
    hwnd: HWND,
    active_tab: usize,
    palette: ThemePalette,
    active_theme: AppTheme,
    // Tab buttons
    tabs: [HWND; 4],
    // Tab 0
    dash_btns: [HWND; 8],
    // Tab 1
    cmb_top: HWND,
    cmb_bl: HWND,
    cmb_br: HWND,
    cmb_refresh: HWND,
    cmb_cycle: HWND,
    cmb_alert: HWND,
    edt_top: HWND,
    edt_bl: HWND,
    edt_br: HWND,
    btn_apply_custom: HWND,
    tgl_f: HWND,
    tgl_en: HWND,
    tgl_startup: HWND,
    btn_reset_def: HWND,
    btn_test_ctrl: HWND,
    btn_open_ctrl: HWND,
    // Tab 2
    theme_btns: [HWND; 6],
    hex_edits: [HWND; 7],
    btn_apply_hex: HWND,
    btn_reset_hex: HWND,
    btn_test_lab: HWND,
    // Resources
    br_bg: HBRUSH,
    br_card: HBRUSH,
    br_input: HBRUSH,
    f_title: HFONT,
    f_ui: HFONT,
    f_bold: HFONT,
    f_small: HFONT,
    f_mono: HFONT,
    f_seg_big: HFONT,
    f_seg_med: HFONT,
    tray_icon: HICON,
    startup_cached: bool,
    initializing: bool,
    exiting: bool,
}

impl UiState {
    unsafe fn apply_theme_resources(&mut self, theme: AppTheme) {
        self.active_theme = theme;
        self.palette = theme.palette();

        if !self.br_bg.is_null() {
            DeleteObject(self.br_bg as HGDIOBJ);
        }
        if !self.br_card.is_null() {
            DeleteObject(self.br_card as HGDIOBJ);
        }
        if !self.br_input.is_null() {
            DeleteObject(self.br_input as HGDIOBJ);
        }
        self.br_bg = CreateSolidBrush(self.palette.bg);
        self.br_card = CreateSolidBrush(self.palette.card);
        self.br_input = CreateSolidBrush(self.palette.input_bg);

        if !self.hwnd.is_null() {
            let dark: u32 = if self.palette.is_dark { 1 } else { 0 };
            DwmSetWindowAttribute(self.hwnd, 20, &dark as *const u32 as *const c_void, 4);
            RedrawWindow(
                self.hwnd,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
            );
        }
    }

    unsafe fn show_tab(&mut self, tab: usize) {
        self.active_tab = tab.min(3);
        let s0 = if self.active_tab == 0 { SW_SHOW } else { SW_HIDE };
        let s1 = if self.active_tab == 1 { SW_SHOW } else { SW_HIDE };
        let s2 = if self.active_tab == 2 { SW_SHOW } else { SW_HIDE };

        for h in self.dash_btns {
            ShowWindow(h, s0);
        }
        for h in [
            self.cmb_top,
            self.cmb_bl,
            self.cmb_br,
            self.cmb_refresh,
            self.cmb_cycle,
            self.cmb_alert,
            self.edt_top,
            self.edt_bl,
            self.edt_br,
            self.btn_apply_custom,
            self.tgl_f,
            self.tgl_en,
            self.tgl_startup,
            self.btn_reset_def,
            self.btn_test_ctrl,
            self.btn_open_ctrl,
        ] {
            ShowWindow(h, s1);
        }
        for h in self.theme_btns {
            ShowWindow(h, s2);
        }
        for h in self.hex_edits {
            ShowWindow(h, s2);
        }
        for h in [self.btn_apply_hex, self.btn_reset_hex, self.btn_test_lab] {
            ShowWindow(h, s2);
        }

        RedrawWindow(
            self.hwnd,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
        );
    }

    fn sync_controls_from_settings(&mut self, s: &DisplaySettings) {
        self.initializing = true;
        unsafe {
            SendMessageW(self.cmb_top, CB_SETCURSEL, s.top_slot.to_index(), 0);
            SendMessageW(self.cmb_bl, CB_SETCURSEL, s.bottom_left_slot.to_index(), 0);
            SendMessageW(self.cmb_br, CB_SETCURSEL, s.bottom_right_slot.to_index(), 0);

            let ref_idx = REFRESH_CHOICES_MS
                .iter()
                .position(|&x| x == s.refresh_ms)
                .unwrap_or(1);
            SendMessageW(self.cmb_refresh, CB_SETCURSEL, ref_idx, 0);

            let cyc_idx = CYCLE_CHOICES_SECS
                .iter()
                .position(|&x| x == s.cycle_secs)
                .unwrap_or(1);
            SendMessageW(self.cmb_cycle, CB_SETCURSEL, cyc_idx, 0);

            let al_idx = ALERT_CHOICES_C
                .iter()
                .position(|&x| x == s.alert_temp_c)
                .unwrap_or(0);
            SendMessageW(self.cmb_alert, CB_SETCURSEL, al_idx, 0);

            SetWindowTextW(self.edt_top, wide(&s.custom_top.to_string()).as_ptr());
            SetWindowTextW(self.edt_bl, wide(&s.custom_bottom_left.to_string()).as_ptr());
            SetWindowTextW(self.edt_br, wide(&s.custom_bottom_right.to_string()).as_ptr());

            let hex_vals = [
                s.header_byte,
                s.byte5,
                s.byte8,
                s.byte13,
                s.byte14,
                s.byte15,
                s.byte16,
            ];
            for (i, val) in hex_vals.iter().enumerate() {
                SetWindowTextW(self.hex_edits[i], wide(&format!("{val:02X}")).as_ptr());
            }

            if s.theme != self.active_theme {
                self.apply_theme_resources(s.theme);
            }
            RedrawWindow(
                self.hwnd,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ALLCHILDREN,
            );
        }
        self.initializing = false;
    }

    fn save_from_controls(&mut self) {
        if self.initializing {
            return;
        }
        let mut s = self.ctrl.get_settings();
        unsafe {
            let i_top = SendMessageW(self.cmb_top, CB_GETCURSEL, 0, 0);
            let i_bl = SendMessageW(self.cmb_bl, CB_GETCURSEL, 0, 0);
            let i_br = SendMessageW(self.cmb_br, CB_GETCURSEL, 0, 0);
            if i_top >= 0 {
                s.top_slot = TwoDigitSource::from_index(i_top as usize);
            }
            if i_bl >= 0 {
                s.bottom_left_slot = FourDigitSource::from_index(i_bl as usize);
            }
            if i_br >= 0 {
                s.bottom_right_slot = TwoDigitSource::from_index(i_br as usize);
            }

            let ir = SendMessageW(self.cmb_refresh, CB_GETCURSEL, 0, 0);
            if let Some(&v) = REFRESH_CHOICES_MS.get(ir as usize) {
                s.refresh_ms = v;
            }
            let ic = SendMessageW(self.cmb_cycle, CB_GETCURSEL, 0, 0);
            if let Some(&v) = CYCLE_CHOICES_SECS.get(ic as usize) {
                s.cycle_secs = v;
            }
            let ia = SendMessageW(self.cmb_alert, CB_GETCURSEL, 0, 0);
            if let Some(&v) = ALERT_CHOICES_C.get(ia as usize) {
                s.alert_temp_c = v;
            }

            s.custom_top = read_edit_u16(self.edt_top, s.custom_top as u16).min(99) as u8;
            s.custom_bottom_left = read_edit_u16(self.edt_bl, s.custom_bottom_left).min(9999);
            s.custom_bottom_right =
                read_edit_u16(self.edt_br, s.custom_bottom_right as u16).min(99) as u8;

            s.header_byte = read_edit_hex(self.hex_edits[0], s.header_byte);
            s.byte5 = read_edit_hex(self.hex_edits[1], s.byte5);
            s.byte8 = read_edit_hex(self.hex_edits[2], s.byte8);
            s.byte13 = read_edit_hex(self.hex_edits[3], s.byte13);
            s.byte14 = read_edit_hex(self.hex_edits[4], s.byte14);
            s.byte15 = read_edit_hex(self.hex_edits[5], s.byte15);
            s.byte16 = read_edit_hex(self.hex_edits[6], s.byte16);
        }
        self.ctrl.update_settings(s);
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    fn apply_preset(&mut self, top: TwoDigitSource, bl: FourDigitSource, br: TwoDigitSource) {
        let mut s = self.ctrl.get_settings();
        s.top_slot = top;
        s.bottom_left_slot = bl;
        s.bottom_right_slot = br;
        s.display_enabled = true;
        self.ctrl.update_settings(s.clone());
        self.sync_controls_from_settings(&s);
    }

    fn toggle_fahrenheit(&mut self) {
        let mut s = self.ctrl.get_settings();
        s.fahrenheit = !s.fahrenheit;
        self.ctrl.update_settings(s);
        unsafe {
            InvalidateRect(self.tgl_f, null(), 0);
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    fn toggle_display_enabled(&mut self) {
        let mut s = self.ctrl.get_settings();
        s.display_enabled = !s.display_enabled;
        self.ctrl.update_settings(s);
        unsafe {
            InvalidateRect(self.tgl_en, null(), 0);
            InvalidateRect(self.dash_btns[4], null(), 0);
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    fn toggle_startup(&mut self) {
        let want = !self.startup_cached;
        let _ = set_startup_enabled(want);
        self.startup_cached = is_startup_enabled();
        unsafe {
            InvalidateRect(self.tgl_startup, null(), 0);
        }
    }
}

unsafe fn read_edit_u16(hwnd: HWND, fallback: u16) -> u16 {
    let mut buf = [0u16; 32];
    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if len <= 0 {
        return fallback;
    }
    String::from_utf16_lossy(&buf[..len as usize])
        .trim()
        .parse::<u16>()
        .unwrap_or(fallback)
}

unsafe fn read_edit_hex(hwnd: HWND, fallback: u8) -> u8 {
    let mut buf = [0u16; 16];
    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if len <= 0 {
        return fallback;
    }
    let s = String::from_utf16_lossy(&buf[..len as usize]);
    u8::from_str_radix(s.trim(), 16).unwrap_or(fallback)
}

unsafe fn create_font(height: i32, weight: i32, face: &str) -> HFONT {
    let name = wide(face);
    CreateFontW(
        height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        CLEARTYPE_QUALITY as u32,
        0,
        name.as_ptr(),
    )
}

unsafe fn set_font(hwnd: HWND, font: HFONT) {
    SendMessageW(hwnd, WM_SETFONT, font as WPARAM, 1);
}

unsafe fn create_combo(parent: HWND, hinst: HINSTANCE, id: u16, x: i32, y: i32, w: i32, font: HFONT) -> HWND {
    let cls = wide("COMBOBOX");
    let hwnd = CreateWindowExW(
        0,
        cls.as_ptr(),
        null(),
        WS_CHILD
            | WS_TABSTOP
            | WS_VSCROLL
            | CBS_DROPDOWNLIST as u32
            | CBS_OWNERDRAWFIXED as u32
            | CBS_HASSTRINGS as u32,
        x,
        y,
        w,
        320,
        parent,
        id as usize as HMENU,
        hinst,
        null(),
    );
    set_font(hwnd, font);
    hwnd
}

unsafe fn create_owner_btn(
    parent: HWND,
    hinst: HINSTANCE,
    id: u16,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    font: HFONT,
    visible: bool,
) -> HWND {
    let cls = wide("BUTTON");
    let vis = if visible { WS_VISIBLE } else { 0 };
    let hwnd = CreateWindowExW(
        0,
        cls.as_ptr(),
        null(),
        WS_CHILD | vis | WS_TABSTOP | BS_OWNERDRAW as u32,
        x,
        y,
        w,
        h,
        parent,
        id as usize as HMENU,
        hinst,
        null(),
    );
    set_font(hwnd, font);
    hwnd
}

unsafe fn draw_round_box(
    hdc: HDC,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: COLORREF,
    border: COLORREF,
    radius: i32,
) {
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_b = SelectObject(hdc, brush as HGDIOBJ);
    let old_p = SelectObject(hdc, pen as HGDIOBJ);
    RoundRect(hdc, x, y, x + w, y + h, radius, radius);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush as HGDIOBJ);
    DeleteObject(pen as HGDIOBJ);
}

unsafe fn draw_progress_bar(hdc: HDC, x: i32, y: i32, w: i32, h: i32, pct: i32, fill: COLORREF, track: COLORREF) {
    draw_round_box(hdc, x, y, w, h, track, track, 4);
    let clamped = pct.clamp(0, 100);
    let fw = (w * clamped) / 100;
    if fw >= 4 {
        draw_round_box(hdc, x, y, fw, h, fill, fill, 4);
    }
}

unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: COLORREF,
    font: HFONT,
    flags: u32,
) {
    let mut rc = RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    };
    let old_f = SelectObject(hdc, font as HGDIOBJ);
    SetTextColor(hdc, color);
    let wt = wide(text);
    DrawTextW(hdc, wt.as_ptr(), (wt.len() - 1) as i32, &mut rc, flags);
    SelectObject(hdc, old_f);
}

unsafe fn draw_line_text(hdc: HDC, text: &str, x: i32, y: i32, w: i32, h: i32, color: COLORREF, font: HFONT, align: u32) {
    draw_text(hdc, text, x, y, w, h, color, font, align | DT_SINGLELINE | DT_VCENTER);
}

unsafe fn draw_dashboard(hdc_win: HDC, state: &UiState, client: RECT) {
    let w = client.right - client.left;
    let h = client.bottom - client.top;
    if w <= 0 || h <= 0 {
        return;
    }

    let p = state.palette;
    let mem_dc = CreateCompatibleDC(hdc_win);
    let bmp = CreateCompatibleBitmap(hdc_win, w, h);
    let old_bmp = SelectObject(mem_dc, bmp as HGDIOBJ);

    FillRect(mem_dc, &client, state.br_bg);
    SetBkMode(mem_dc, TRANSPARENT as i32);

    let snap = state.ctrl.get_snapshot();
    let cfg = state.ctrl.get_settings();

    // HEADER
    draw_line_text(mem_dc, "U600 Case Display Control", 20, 8, 360, 26, p.text, state.f_title, DT_LEFT);
    draw_round_box(mem_dc, 286, 12, 54, 20, p.card_alt, p.accent, 10);
    draw_line_text(mem_dc, "v2.1.1", 286, 12, 54, 20, p.accent, state.f_small, DT_CENTER);
    draw_line_text(
        mem_dc,
        "Native Rust · USB HID 5131:2007 · Multi-Theme Telemetry Controller",
        20,
        34,
        520,
        16,
        p.text_muted,
        state.f_small,
        DT_LEFT,
    );

    // Status Pill
    let (pill_text, pill_col, pill_bg) = if snap.segment_test_active {
        ("SEGMENT TEST (88)", p.accent, p.card)
    } else if snap.conflict {
        ("Official App Also Active", p.warn, p.card)
    } else if snap.overheat_alert {
        ("OVERHEAT ALERT!", p.danger, p.card)
    } else if snap.device_connected && snap.write_ok {
        ("HID 5131:2007 Connected", p.good, p.card)
    } else if snap.device_connected {
        ("HID Write Retry...", p.warn, p.card)
    } else {
        ("Searching for 5131:2007...", p.danger, p.card)
    };
    draw_round_box(mem_dc, 558, 12, 226, 36, pill_bg, pill_col, 16);
    draw_line_text(mem_dc, pill_text, 558, 12, 226, 36, pill_col, state.f_bold, DT_CENTER);

    // Active tab underline indicator above content
    let tx = 20 + (state.active_tab as i32) * 193;
    draw_round_box(mem_dc, tx + 24, 96, 137, 3, p.accent, p.accent, 2);

    match state.active_tab {
        0 => draw_tab_dashboard(mem_dc, state, &snap, &cfg),
        1 => draw_tab_controls(mem_dc, state),
        2 => draw_tab_themes_lab(mem_dc, state, &snap),
        _ => draw_tab_guide(mem_dc, state, &snap),
    }

    BitBlt(hdc_win, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(bmp as HGDIOBJ);
    DeleteDC(mem_dc);
}

unsafe fn draw_tab_dashboard(
    mem_dc: HDC,
    state: &UiState,
    snap: &crate::worker::TelemetrySnapshot,
    cfg: &DisplaySettings,
) {
    let p = state.palette;
    let m = &snap.metrics;
    let led_blue = rgb(56, 189, 248);

    // LEFT MIRROR CARD (x=20..296, y=104..430)
    draw_round_box(mem_dc, 20, 104, 276, 326, p.card, p.border, 12);
    draw_line_text(mem_dc, "CASE DISPLAY LIVE MIRROR", 34, 110, 248, 18, p.text_muted, state.f_small, DT_LEFT);

    draw_round_box(mem_dc, 34, 132, 248, 258, p.glass, p.glass_border, 10);
    draw_line_text(mem_dc, "CPU TEMP (Fixed Label)", 34, 140, 248, 16, led_blue, state.f_small, DT_CENTER);

    let top_unit = if snap.segment_test_active {
        ""
    } else if cfg.fahrenheit && cfg.top_slot.is_temperature() {
        "\u{00B0}F"
    } else if cfg.top_slot.is_temperature() {
        "\u{00B0}C"
    } else {
        ""
    };
    let top_disp = if cfg.display_enabled || snap.segment_test_active {
        format!("{:02}{top_unit}", snap.sent_top)
    } else {
        "--".into()
    };
    draw_line_text(mem_dc, &top_disp, 34, 158, 248, 64, led_blue, state.f_seg_big, DT_CENTER);
    let top_sub = if snap.segment_test_active {
        "SEGMENT TEST".into()
    } else {
        format!("Mapped: {}", cfg.top_slot.short_label())
    };
    draw_line_text(mem_dc, &top_sub, 34, 224, 248, 16, p.text_muted, state.f_small, DT_CENTER);

    let pen_div = CreatePen(PS_SOLID, 1, p.glass_border);
    let old_pen = SelectObject(mem_dc, pen_div as HGDIOBJ);
    MoveToEx(mem_dc, 46, 246, null_mut());
    LineTo(mem_dc, 270, 246);
    SelectObject(mem_dc, old_pen);
    DeleteObject(pen_div as HGDIOBJ);

    draw_line_text(mem_dc, "CPU SPEED / RPM", 40, 254, 124, 16, led_blue, state.f_small, DT_CENTER);
    let bl_disp = if cfg.display_enabled || snap.segment_test_active {
        format!("{:04}", snap.sent_bottom_left)
    } else {
        "----".into()
    };
    draw_line_text(mem_dc, &bl_disp, 40, 272, 124, 42, led_blue, state.f_seg_med, DT_CENTER);
    draw_line_text(
        mem_dc,
        if snap.segment_test_active { "TEST" } else { cfg.bottom_left_slot.short_label() },
        40,
        316,
        124,
        16,
        p.text_muted,
        state.f_small,
        DT_CENTER,
    );

    draw_line_text(mem_dc, "GPU TEMP", 168, 254, 108, 16, led_blue, state.f_small, DT_CENTER);
    let br_unit = if snap.segment_test_active {
        ""
    } else if cfg.fahrenheit && cfg.bottom_right_slot.is_temperature() {
        "\u{00B0}F"
    } else if cfg.bottom_right_slot.is_temperature() {
        "\u{00B0}C"
    } else {
        ""
    };
    let br_disp = if cfg.display_enabled || snap.segment_test_active {
        format!("{:02}{br_unit}", snap.sent_bottom_right)
    } else {
        "--".into()
    };
    draw_line_text(mem_dc, &br_disp, 168, 272, 108, 42, led_blue, state.f_seg_med, DT_CENTER);
    draw_line_text(
        mem_dc,
        if snap.segment_test_active { "TEST" } else { cfg.bottom_right_slot.short_label() },
        168,
        316,
        108,
        16,
        p.text_muted,
        state.f_small,
        DT_CENTER,
    );

    draw_line_text(mem_dc, "HID 5131:2007 Segment Panel", 34, 366, 248, 16, led_blue, state.f_small, DT_CENTER);
    draw_line_text(
        mem_dc,
        "Glass text is etched; digits update live",
        34,
        398,
        248,
        22,
        p.text_muted,
        state.f_small,
        DT_CENTER,
    );

    // RIGHT TELEMETRY GRID (x=310..784, y=104..430)
    let cw = 231;
    let ch = 102;
    let gx = 12;
    let gy = 10;
    let x1 = 310;
    let x2 = x1 + cw + gx;
    let y1 = 104;
    let y2 = y1 + ch + gy;
    let y3 = y2 + ch + gy;

    // Card 1: CPU
    let cpu_title = if m.cpu_name.is_empty() { "CPU" } else { &m.cpu_name };
    draw_round_box(mem_dc, x1, y1, cw, ch, p.card, p.border, 12);
    draw_line_text(mem_dc, cpu_title, x1 + 14, y1 + 8, cw - 28, 16, p.text_muted, state.f_small, DT_LEFT);
    if m.pawnio_ok {
        let t_col = if m.cpu_temp_c >= 80 { p.danger } else if m.cpu_temp_c >= 70 { p.warn } else { p.accent };
        draw_line_text(mem_dc, &format!("{} \u{00B0}C  ({}%)", m.cpu_temp_c, m.cpu_load_pct), x1 + 14, y1 + 28, cw - 28, 28, t_col, state.f_title, DT_LEFT);
        draw_line_text(mem_dc, &format!("{} MHz  |  {} W", m.cpu_mhz, m.cpu_power_w), x1 + 14, y1 + 58, cw - 28, 18, p.text_muted, state.f_small, DT_LEFT);
    } else {
        draw_line_text(mem_dc, &format!("Load {}%", m.cpu_load_pct), x1 + 14, y1 + 28, cw - 28, 28, p.warn, state.f_title, DT_LEFT);
        draw_line_text(mem_dc, "Run Admin + PawnIO for temp", x1 + 14, y1 + 58, cw - 28, 18, p.text_muted, state.f_small, DT_LEFT);
    }
    draw_progress_bar(mem_dc, x1 + 14, y1 + 84, cw - 28, 6, m.cpu_load_pct, p.accent, p.bar_track);

    // Card 2: Memory
    draw_round_box(mem_dc, x2, y1, cw, ch, p.card, p.border, 12);
    draw_line_text(mem_dc, "SYSTEM MEMORY", x2 + 14, y1 + 8, cw - 28, 16, p.text_muted, state.f_small, DT_LEFT);
    let r_title = if m.ram_mhz > 0 {
        format!("{} MHz  ({}%)", m.ram_mhz, m.ram_load_pct)
    } else {
        format!("{}% Used", m.ram_load_pct)
    };
    draw_line_text(mem_dc, &r_title, x2 + 14, y1 + 28, cw - 28, 28, p.good, state.f_title, DT_LEFT);
    draw_line_text(mem_dc, &format!("{} / {} GB  ({} GB Free)", m.ram_used_gb, m.ram_total_gb, m.ram_free_gb), x2 + 14, y1 + 58, cw - 28, 18, p.text_muted, state.f_small, DT_LEFT);
    draw_progress_bar(mem_dc, x2 + 14, y1 + 84, cw - 28, 6, m.ram_load_pct, p.good, p.bar_track);

    // Card 3: GPU Core
    let gpu_title = if m.gpu_name.is_empty() { "GPU" } else { &m.gpu_name };
    draw_round_box(mem_dc, x1, y2, cw, ch, p.card, p.border, 12);
    draw_line_text(mem_dc, gpu_title, x1 + 14, y2 + 8, cw - 28, 16, p.text_muted, state.f_small, DT_LEFT);
    if m.gpu_ok {
        let g_col = if m.gpu_temp_c >= 80 { p.danger } else if m.gpu_temp_c >= 70 { p.warn } else { p.accent_alt };
        draw_line_text(mem_dc, &format!("{} \u{00B0}C  ({}%)", m.gpu_temp_c, m.gpu_load_pct), x1 + 14, y2 + 28, cw - 28, 28, g_col, state.f_title, DT_LEFT);
        draw_line_text(mem_dc, &format!("{} MHz  |  {} W", m.gpu_mhz, m.gpu_power_w), x1 + 14, y2 + 58, cw - 28, 18, p.text_muted, state.f_small, DT_LEFT);
    } else {
        draw_line_text(mem_dc, "N/A", x1 + 14, y2 + 28, cw - 28, 28, p.text_muted, state.f_title, DT_LEFT);
        draw_line_text(mem_dc, "NVIDIA driver not found", x1 + 14, y2 + 58, cw - 28, 18, p.text_muted, state.f_small, DT_LEFT);
    }
    draw_progress_bar(mem_dc, x1 + 14, y2 + 84, cw - 28, 6, m.gpu_load_pct, p.accent_alt, p.bar_track);

    // Card 4: GPU VRAM & Hot Spot
    draw_round_box(mem_dc, x2, y2, cw, ch, p.card, p.border, 12);
    draw_line_text(mem_dc, "GPU VRAM & HOT SPOT", x2 + 14, y2 + 8, cw - 28, 16, p.text_muted, state.f_small, DT_LEFT);
    let v_col = if m.gpu_vram_c >= 95 { p.danger } else if m.gpu_vram_c >= 85 { p.warn } else { p.warn };
    draw_line_text(mem_dc, &format!("VRAM {} \u{00B0}C | Hot {} \u{00B0}C", m.gpu_vram_c, m.gpu_hotspot_c), x2 + 14, y2 + 28, cw - 28, 28, v_col, state.f_bold, DT_LEFT);
    draw_line_text(mem_dc, &format!("Mem {} MHz  |  {}/{} GB ({}%)", m.gpu_vram_mhz, m.gpu_vram_used_gb, m.gpu_vram_total_gb, m.gpu_vram_pct), x2 + 14, y2 + 58, cw - 28, 18, p.text_muted, state.f_small, DT_LEFT);
    draw_progress_bar(mem_dc, x2 + 14, y2 + 84, cw - 28, 6, m.gpu_vram_pct, p.warn, p.bar_track);

    // Card 5: Network & Clock
    draw_round_box(mem_dc, x1, y3, cw, ch, p.card, p.border, 12);
    draw_line_text(mem_dc, "NETWORK & TIME", x1 + 14, y3 + 8, cw - 28, 16, p.text_muted, state.f_small, DT_LEFT);
    draw_line_text(mem_dc, &format!("{} Mbps Down  |  {} Up", m.net_down_mbps, m.net_up_mbps), x1 + 14, y3 + 28, cw - 28, 28, p.accent, state.f_bold, DT_LEFT);
    draw_line_text(
        mem_dc,
        &format!("Time {:02}:{:02}  |  Up {}h ({}m)", m.clock_hhmm / 100, m.clock_hhmm % 100, m.uptime_hours, m.uptime_mins),
        x1 + 14,
        y3 + 58,
        cw - 28,
        18,
        p.text_muted,
        state.f_small,
        DT_LEFT,
    );
    draw_progress_bar(mem_dc, x1 + 14, y3 + 84, cw - 28, 6, m.net_down_mbps.min(100), p.accent, p.bar_track);

    // Card 6: Sent to Case
    draw_round_box(mem_dc, x2, y3, cw, ch, p.card, p.border, 12);
    draw_line_text(mem_dc, "ACTIVE CASE PACKET", x2 + 14, y3 + 8, cw - 28, 16, p.text_muted, state.f_small, DT_LEFT);
    draw_line_text(
        mem_dc,
        &format!("{}  |  {}  |  {}", snap.sent_top, snap.sent_bottom_left, snap.sent_bottom_right),
        x2 + 14,
        y3 + 28,
        cw - 28,
        28,
        p.good,
        state.f_title,
        DT_LEFT,
    );
    let al_str = if cfg.alert_temp_c == 0 {
        "Alert Off".into()
    } else {
        format!("Alert {}\u{00B0}C", cfg.alert_temp_c)
    };
    draw_line_text(
        mem_dc,
        &format!("Poll {}ms  |  {}  |  TX {}", cfg.refresh_ms, al_str, snap.tx_ok_count),
        x2 + 14,
        y3 + 58,
        cw - 28,
        18,
        p.text_muted,
        state.f_small,
        DT_LEFT,
    );
    draw_progress_bar(mem_dc, x2 + 14, y3 + 84, cw - 28, 6, if snap.write_ok { 100 } else { 0 }, p.good, p.bar_track);

    // BOTTOM QUICK ACTIONS CARD (x=20..784, y=442..590)
    draw_round_box(mem_dc, 20, 442, 764, 148, p.card, p.border, 12);
    draw_line_text(mem_dc, "1-CLICK PRESETS", 34, 448, 260, 18, p.text_muted, state.f_bold, DT_LEFT);
    draw_line_text(mem_dc, "QUICK ACTIONS", 34, 514, 260, 18, p.text_muted, state.f_bold, DT_LEFT);
}

unsafe fn draw_tab_controls(mem_dc: HDC, state: &UiState) {
    let p = state.palette;

    // Card 1: Slot Mapping (x=20..784, y=104..340)
    draw_round_box(mem_dc, 20, 104, 764, 236, p.card, p.border, 12);
    draw_line_text(mem_dc, "CASE DISPLAY SLOT MAPPING (APPLIES INSTANTLY)", 36, 114, 520, 20, p.text, state.f_bold, DT_LEFT);

    draw_line_text(mem_dc, "Top Big 2-Digit (CPU TEMP label):", 36, 146, 250, 28, p.text, state.f_ui, DT_LEFT);
    draw_line_text(mem_dc, "Bottom-Left 4-Digit (CPU SPEED label):", 36, 188, 250, 28, p.text, state.f_ui, DT_LEFT);
    draw_line_text(mem_dc, "Bottom-Right 2-Digit (GPU TEMP label):", 36, 230, 250, 28, p.text, state.f_ui, DT_LEFT);

    draw_line_text(mem_dc, "Custom Static Values:", 36, 280, 200, 26, p.text_muted, state.f_small, DT_LEFT);
    draw_line_text(mem_dc, "Top:", 260, 280, 36, 26, p.text_muted, state.f_small, DT_LEFT);
    draw_line_text(mem_dc, "Bot-L:", 364, 280, 44, 26, p.text_muted, state.f_small, DT_LEFT);
    draw_line_text(mem_dc, "Bot-R:", 502, 280, 44, 26, p.text_muted, state.f_small, DT_LEFT);

    // Card 2: Timing & Overheat Safety (x=20..396, y=352..518)
    draw_round_box(mem_dc, 20, 352, 376, 166, p.card, p.border, 12);
    draw_line_text(mem_dc, "TIMING & OVERHEAT ALERT", 36, 362, 340, 20, p.text, state.f_bold, DT_LEFT);
    draw_line_text(mem_dc, "Refresh Rate:", 36, 392, 130, 28, p.text, state.f_ui, DT_LEFT);
    draw_line_text(mem_dc, "Auto-Cycle Interval:", 36, 434, 130, 28, p.text, state.f_ui, DT_LEFT);
    draw_line_text(mem_dc, "Blink Overheat Alert:", 36, 476, 130, 28, p.text, state.f_ui, DT_LEFT);

    // Card 3: Toggles & Startup (x=408..784, y=352..518)
    draw_round_box(mem_dc, 408, 352, 376, 166, p.card, p.border, 12);
    draw_line_text(mem_dc, "BEHAVIOR & WINDOWS STARTUP", 424, 362, 340, 20, p.text, state.f_bold, DT_LEFT);

    // Bottom hint strip
    draw_line_text(
        mem_dc,
        "Tip: settings.json hot-reloads automatically if edited on disk.",
        34,
        578,
        740,
        18,
        p.text_muted,
        state.f_small,
        DT_LEFT,
    );
}

unsafe fn draw_tab_themes_lab(mem_dc: HDC, state: &UiState, snap: &crate::worker::TelemetrySnapshot) {
    let p = state.palette;
    let m = &snap.metrics;

    // Card 1: Themes (x=20..784, y=104..318)
    draw_round_box(mem_dc, 20, 104, 764, 214, p.card, p.border, 12);
    draw_line_text(mem_dc, "APPEARANCE THEME (SAVED AUTOMATICALLY)", 36, 114, 520, 20, p.text, state.f_bold, DT_LEFT);

    // Card 2: Protocol Lab & Diagnostics (x=20..784, y=330..590)
    draw_round_box(mem_dc, 20, 330, 764, 260, p.card, p.border, 12);
    draw_line_text(mem_dc, "HID PROTOCOL LAB & LIVE DIAGNOSTICS", 36, 340, 520, 20, p.text, state.f_bold, DT_LEFT);
    draw_line_text(
        mem_dc,
        "Test custom hex bytes (00-FF) on reserved HID report offsets. Default Header=40, reserved=00.",
        36,
        362,
        720,
        18,
        p.text_muted,
        state.f_small,
        DT_LEFT,
    );

    let hex_labels = ["Header[1]", "Byte[5]", "Byte[8]", "Byte[13]", "Byte[14]", "Byte[15]", "Byte[16]"];
    for (i, lbl) in hex_labels.iter().enumerate() {
        let hx = 36 + (i as i32) * 102;
        draw_line_text(mem_dc, lbl, hx, 384, 88, 16, p.text_muted, state.f_small, DT_LEFT);
    }

    draw_line_text(mem_dc, &format!("TX Report: {}", snap.hex_packet), 36, 486, 720, 20, p.accent, state.f_mono, DT_LEFT);
    draw_line_text(
        mem_dc,
        &format!(
            "HID Connected: {}   |   Packets OK: {}   |   Errors: {} (Last Win32: {})",
            snap.device_connected, snap.tx_ok_count, snap.tx_err_count, snap.last_win32_err
        ),
        36,
        512,
        720,
        20,
        p.text,
        state.f_small,
        DT_LEFT,
    );
    draw_line_text(mem_dc, &format!("CPU Backend: {}", m.cpu_status), 36, 536, 720, 20, p.text_muted, state.f_small, DT_LEFT);
    draw_line_text(mem_dc, &format!("GPU Backend: {}", m.gpu_status), 36, 558, 720, 20, p.text_muted, state.f_small, DT_LEFT);
}

unsafe fn draw_tab_guide(mem_dc: HDC, state: &UiState, snap: &crate::worker::TelemetrySnapshot) {
    let p = state.palette;
    let m = &snap.metrics;

    let cards = [
        (
            104,
            114,
            "1. HARDWARE DISPLAY LIMITATIONS (CASE PCB)",
            "The text labels on the glass (CPU TEMP, CPU SPEED, RPM, GPU TEMP, \u{00B0}C) are permanently etched and backlit — software cannot rename, move, or recolor them. Each 2-digit zone displays 00\u{2013}99 (values above 99 clamp to 99, so Celsius is strongly recommended over Fahrenheit). Custom images and animations are not supported by the HID 5131:2007 controller.",
            p.accent,
        ),
        (
            226,
            114,
            "2. CPU & MEMORY TELEMETRY REQUIREMENTS",
            "Intel CPU Temperature, Clock MHz, and Package Power read hardware MSRs through signed PawnIO (C:\\Program Files\\PawnIO\\PawnIOLib.dll). This requires Administrator privileges AND placing IntelMSR.bin next to u600-display.exe. Without those (or on AMD CPUs), CPU Temp shows 0 while CPU %, RAM Speed/Usage, GPU, Network, and Clock still work.",
            p.good,
        ),
        (
            348,
            114,
            "3. GPU TELEMETRY & SENSOR DIFFERENCES",
            "NVIDIA GPU Core Temp, Clocks, Power, and VRAM Usage come from NVML. Hot Spot and GDDR6X Memory Junction come from NVAPI. Cards with GDDR6 memory (e.g., RTX 3060) do not have a dedicated VRAM Junction sensor — switch Bottom-Right to GPU Core Temp or Hot Spot when using those cards.",
            p.accent_alt,
        ),
        (
            470,
            118,
            "4. USING WITH THE OFFICIAL UTILITY & SYSTEM TRAY",
            "This open-source controller is an optional lightweight alternative to the official Acer / Soeyi display utility (SOEYISMG.exe). Because USB HID displays accept one active controller at a time, simply keep only one of the two open so updates stay smooth. Closing this window (X) hides it to the System Tray (~11 MB RAM); click the tray icon once to reopen anytime.",
            p.warn,
        ),
    ];

    for (y, h, title, body, title_col) in cards {
        draw_round_box(mem_dc, 20, y, 764, h, p.card, p.border, 12);
        draw_line_text(mem_dc, title, 36, y + 10, 730, 20, title_col, state.f_bold, DT_LEFT);
        draw_text(
            mem_dc,
            body,
            36,
            y + 34,
            730,
            h - 42,
            p.text,
            state.f_small,
            DT_LEFT | DT_WORDBREAK,
        );
    }

    let _ = m;
}

unsafe fn draw_owner_combobox(dis: &DRAWITEMSTRUCT, state: &UiState) {
    let p = state.palette;
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let selected = (dis.itemState & ODS_SELECTED) != 0;
    let is_combo_box_edit = (dis.itemState & 0x1000) != 0;

    let bg = if selected && !is_combo_box_edit {
        p.accent
    } else if selected {
        p.card_alt
    } else {
        p.input_bg
    };
    let text_col = if selected && !is_combo_box_edit {
        p.btn_text
    } else {
        p.text
    };

    let brush = CreateSolidBrush(bg);
    FillRect(hdc, &rc, brush);
    DeleteObject(brush as HGDIOBJ);

    if is_combo_box_edit || rc.bottom - rc.top >= 27 {
        let b_brush = CreateSolidBrush(if selected { p.accent } else { p.border });
        FrameRect(hdc, &rc, b_brush);
        DeleteObject(b_brush as HGDIOBJ);
    }

    let idx = dis.itemID as usize;
    let text: String = if (dis.itemID as i32) < 0 {
        String::new()
    } else {
        match dis.CtlID as u16 {
            ID_CMB_TOP | ID_CMB_BOTRIGHT => TwoDigitSource::from_index(idx).label().into(),
            ID_CMB_BOTLEFT => FourDigitSource::from_index(idx).label().into(),
            ID_CMB_REFRESH => match REFRESH_CHOICES_MS.get(idx).copied().unwrap_or(1000) {
                500 => "500 ms (Fast)".into(),
                1000 => "1000 ms (Balanced)".into(),
                _ => "2000 ms (Eco / Ultra-Low CPU)".into(),
            },
            ID_CMB_CYCLE => {
                let s = CYCLE_CHOICES_SECS.get(idx).copied().unwrap_or(4);
                format!("Every {s} seconds")
            }
            ID_CMB_ALERT => match ALERT_CHOICES_C.get(idx).copied().unwrap_or(0) {
                0 => "Disabled".into(),
                t => format!("Blink if any temp >= {t} \u{00B0}C"),
            },
            _ => String::new(),
        }
    };

    if !text.is_empty() {
        SetBkMode(hdc, TRANSPARENT as i32);
        let mut trc = rc;
        trc.left += 10;
        trc.right -= 22;
        draw_line_text(
            hdc,
            &text,
            trc.left,
            trc.top,
            trc.right - trc.left,
            trc.bottom - trc.top,
            text_col,
            state.f_ui,
            DT_LEFT,
        );
    }

    if is_combo_box_edit {
        draw_line_text(
            hdc,
            "\u{25BC}",
            rc.right - 22,
            rc.top,
            18,
            rc.bottom - rc.top,
            p.text_muted,
            state.f_small,
            DT_CENTER,
        );
    }
}

unsafe fn draw_owner_button(dis: &DRAWITEMSTRUCT, state: &UiState) {
    let p = state.palette;
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let id = dis.CtlID as u16;
    let pressed = (dis.itemState & ODS_SELECTED) != 0;
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;

    // 1. Top Navigation Tabs
    if (ID_TAB_DASH..=ID_TAB_GUIDE).contains(&id) {
        let tab_idx = (id - ID_TAB_DASH) as usize;
        let is_active = state.active_tab == tab_idx;
        let fill = if is_active {
            p.card
        } else if pressed {
            p.card_alt
        } else {
            p.bg
        };
        let border = if is_active { p.accent } else { p.border };
        let t_col = if is_active { p.accent } else { p.text_muted };
        draw_round_box(hdc, rc.left, rc.top, w, h, fill, border, 10);
        let label = match id {
            ID_TAB_DASH => "Dashboard",
            ID_TAB_CTRL => "Display & Control",
            ID_TAB_THEMES => "Themes & Lab",
            _ => "Guide & Limits",
        };
        SetBkMode(hdc, TRANSPARENT as i32);
        draw_line_text(hdc, label, rc.left, rc.top, w, h, t_col, state.f_bold, DT_CENTER);
        return;
    }

    // 2. Owner-Drawn Pill Toggle Switches
    if (ID_TGL_FAHRENHEIT..=ID_TGL_STARTUP).contains(&id) {
        let cfg = state.ctrl.get_settings();
        let (label, checked) = match id {
            ID_TGL_FAHRENHEIT => ("Temps in \u{00B0}F (Caps at 99)", cfg.fahrenheit),
            ID_TGL_ENABLED => ("Case Display Output Enabled", cfg.display_enabled),
            _ => ("Run at Windows Startup (Tray)", state.startup_cached),
        };
        let bg = if pressed { p.card_alt } else { p.card };
        let b_brush = CreateSolidBrush(bg);
        FillRect(hdc, &rc, b_brush);
        DeleteObject(b_brush as HGDIOBJ);
        SetBkMode(hdc, TRANSPARENT as i32);

        // Label on left
        draw_line_text(hdc, label, rc.left + 2, rc.top, w - 58, h, p.text, state.f_ui, DT_LEFT);

        // Pill track on right
        let px = rc.right - 46;
        let py = rc.top + (h - 22) / 2;
        let track_col = if checked { p.good } else { p.card_alt };
        draw_round_box(hdc, px, py, 44, 22, track_col, p.border, 22);

        let kx = if checked { px + 24 } else { px + 3 };
        let ky = py + 3;
        let kbrush = CreateSolidBrush(p.btn_text);
        let kpen = CreatePen(PS_SOLID, 1, p.btn_text);
        let ob = SelectObject(hdc, kbrush as HGDIOBJ);
        let op = SelectObject(hdc, kpen as HGDIOBJ);
        Ellipse(hdc, kx, ky, kx + 16, ky + 16);
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
        DeleteObject(kbrush as HGDIOBJ);
        DeleteObject(kpen as HGDIOBJ);
        return;
    }

    // 3. Theme Swatch Cards (ID_BTN_THEME_BASE..+5)
    if (ID_BTN_THEME_BASE..ID_BTN_THEME_BASE + 6).contains(&id) {
        let idx = (id - ID_BTN_THEME_BASE) as usize;
        let theme = AppTheme::ALL[idx];
        let tp = theme.palette();
        let is_active = state.active_theme == theme;
        let border = if is_active { p.accent } else { p.border };
        let fill = if pressed { p.card_alt } else { tp.bg };
        draw_round_box(hdc, rc.left, rc.top, w, h, fill, border, 10);
        if is_active {
            // Double border accent ring
            draw_round_box(hdc, rc.left + 1, rc.top + 1, w - 2, h - 2, fill, p.accent, 9);
        }
        SetBkMode(hdc, TRANSPARENT as i32);
        // 3 color swatch dots
        let dots = [tp.card, tp.accent, tp.good];
        for (di, dc) in dots.iter().enumerate() {
            let dx = rc.left + 14 + (di as i32) * 18;
            let dy = rc.top + 14;
            let b = CreateSolidBrush(*dc);
            let pen = CreatePen(PS_SOLID, 1, tp.border);
            let ob = SelectObject(hdc, b as HGDIOBJ);
            let op = SelectObject(hdc, pen as HGDIOBJ);
            Ellipse(hdc, dx, dy, dx + 14, dy + 14);
            SelectObject(hdc, ob);
            SelectObject(hdc, op);
            DeleteObject(b as HGDIOBJ);
            DeleteObject(pen as HGDIOBJ);
        }
        let tag = if is_active { "ACTIVE" } else { "" };
        draw_line_text(hdc, tag, rc.right - 74, rc.top + 12, 62, 18, tp.accent, state.f_bold, DT_RIGHT);
        draw_line_text(hdc, theme.label(), rc.left + 14, rc.top + 34, w - 28, 18, tp.text, state.f_bold, DT_LEFT);
        draw_line_text(hdc, theme.subtitle(), rc.left + 14, rc.top + 52, w - 28, 16, tp.text_muted, state.f_small, DT_LEFT);
        return;
    }

    // 4. Normal Flat Action / Preset Buttons
    let cfg = state.ctrl.get_settings();
    let (label, base_col) = match id {
        ID_BTN_PRESET_ACCURATE => ("Match Labels (CPU/GPU)", rgb(37, 99, 235)),
        ID_BTN_PRESET_RAM_GPU => ("GPU + RAM + VRAM", rgb(124, 58, 237)),
        ID_BTN_PRESET_MULTI => ("Multitasking (RAM %)", rgb(15, 118, 110)),
        ID_BTN_PRESET_CYCLE => ("Auto-Cycle All", rgb(180, 83, 9)),
        ID_BTN_TOGGLE_BLANK => (
            if cfg.display_enabled { "Blank Display" } else { "Resume Display" },
            p.card_alt,
        ),
        ID_BTN_TEST_SEG_DASH | ID_BTN_TEST_SEG_CTRL | ID_BTN_TEST_SEG_LAB => {
            ("Test Segments (88)", rgb(37, 99, 235))
        }
        ID_BTN_OPEN_FOLDER | ID_BTN_OPEN_CFG_CTRL => ("Open App Folder", p.card_alt),
        ID_BTN_QUIT_APP => ("Quit App", rgb(185, 28, 28)),
        ID_BTN_APPLY_CUSTOM => ("Apply Custom", rgb(37, 99, 235)),
        ID_BTN_RESET_DEFAULTS => ("Reset Defaults", p.card_alt),
        ID_BTN_APPLY_HEX => ("Apply Hex Bytes", rgb(37, 99, 235)),
        ID_BTN_RESET_HEX => ("Reset (40 / 00)", p.card_alt),
        _ => ("Action", p.card_alt),
    };

    let fill = if pressed { p.accent } else { base_col };
    let text_col = if fill == p.card_alt { p.text } else { p.btn_text };
    draw_round_box(hdc, rc.left, rc.top, w, h, fill, p.border, 8);
    SetBkMode(hdc, TRANSPARENT as i32);
    draw_line_text(hdc, label, rc.left + 4, rc.top, w - 8, h, text_col, state.f_bold, DT_CENTER);
}

unsafe fn show_tray_menu(hwnd: HWND, state: &UiState) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let cfg = state.ctrl.get_settings();
    let toggle_lbl = if cfg.display_enabled {
        "Turn Off Case Display"
    } else {
        "Turn On Case Display"
    };
    let _ = AppendMenuW(menu, MF_STRING, IDM_OPEN, wide("Open U600 Control").as_ptr());
    let _ = AppendMenuW(menu, MF_STRING, IDM_TOGGLE_DISPLAY, wide(toggle_lbl).as_ptr());
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, null());
    let _ = AppendMenuW(menu, MF_STRING, IDM_PRESET_ACCURATE, wide("Preset: Match Labels (CPU + MHz + GPU)").as_ptr());
    let _ = AppendMenuW(menu, MF_STRING, IDM_PRESET_RAM_GPU, wide("Preset: GPU + RAM MHz + VRAM").as_ptr());
    let _ = AppendMenuW(menu, MF_STRING, IDM_PRESET_MULTI, wide("Preset: Multitasking (RAM %)").as_ptr());
    let _ = AppendMenuW(menu, MF_STRING, IDM_PRESET_CYCLE, wide("Preset: Auto-Cycle All").as_ptr());
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, null());
    let _ = AppendMenuW(menu, MF_STRING, IDM_EXIT, wide("Exit").as_ptr());

    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, null());
    DestroyMenu(menu);
}

unsafe fn tray_add(hwnd: HWND, icon: HICON) {
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAYICON;
    nid.hIcon = icon;
    let tip = "U600 Case Display Control (v2.1.1)";
    for (i, ch) in tip.encode_utf16().take(127).enumerate() {
        nid.szTip[i] = ch;
    }
    Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn tray_remove(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

fn is_startup_enabled() -> bool {
    std::process::Command::new("schtasks.exe")
        .args(["/Query", "/TN", "U600Display"])
        .creation_flags(0x0800_0000)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn set_startup_enabled(enable: bool) -> bool {
    if enable {
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "u600-display.exe".into());
        let tr = format!("\"{exe}\" --minimized");
        std::process::Command::new("schtasks.exe")
            .args([
                "/Create",
                "/TN",
                "U600Display",
                "/TR",
                &tr,
                "/SC",
                "ONLOGON",
                "/RL",
                "HIGHEST",
                "/F",
            ])
            .creation_flags(0x0800_0000)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    } else {
        std::process::Command::new("schtasks.exe")
            .args(["/Delete", "/TN", "U600Display", "/F"])
            .creation_flags(0x0800_0000)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

unsafe fn open_app_folder(hwnd: HWND) {
    let dir = exe_dir();
    let dir_w = wide(&dir.to_string_lossy());
    let verb = wide("open");
    ShellExecuteW(hwnd, verb.as_ptr(), dir_w.as_ptr(), null(), null(), SW_SHOW);
}

unsafe fn load_app_icon() -> HICON {
    if APP_ICO_BYTES.len() > 22 {
        let png_slice = &APP_ICO_BYTES[22..];
        let h = CreateIconFromResourceEx(
            png_slice.as_ptr(),
            png_slice.len() as u32,
            1,
            0x0003_0000,
            32,
            32,
            0,
        );
        if !h.is_null() {
            return h;
        }
    }
    LoadIconW(null_mut(), IDI_APPLICATION)
}

unsafe fn show_and_focus(hwnd: HWND) {
    ShowWindow(hwnd, SW_SHOW);
    if IsIconic(hwnd) != 0 {
        ShowWindow(hwnd, SW_RESTORE);
    }
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
    );
    SetWindowPos(
        hwnd,
        HWND_NOTOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
    );
    BringWindowToTop(hwnd);
    SetForegroundWindow(hwnd);
    RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg != 0 && msg == get_bring_to_front_msg() {
        show_and_focus(hwnd);
        return 0;
    }

    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut UiState;

    match msg {
        WM_CREATE => {
            if let Some(&addr) = GLOBAL_STATE.get() {
                let ptr = addr as *mut UiState;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, addr as isize);
                let state = &mut *ptr;
                state.hwnd = hwnd;

                let cfg = state.ctrl.get_settings();
                state.apply_theme_resources(cfg.theme);

                let hinst = GetModuleHandleW(null());

                // Navigation Tabs (visible always)
                for i in 0..4usize {
                    let tx = 20 + (i as i32) * 193;
                    state.tabs[i] = create_owner_btn(
                        hwnd,
                        hinst,
                        ID_TAB_DASH + i as u16,
                        tx,
                        58,
                        185,
                        34,
                        state.f_bold,
                        true,
                    );
                }

                // Tab 0: 4 Presets + 4 Quick Actions
                let p_ids = [
                    ID_BTN_PRESET_ACCURATE,
                    ID_BTN_PRESET_RAM_GPU,
                    ID_BTN_PRESET_MULTI,
                    ID_BTN_PRESET_CYCLE,
                ];
                for (i, id) in p_ids.iter().enumerate() {
                    let bx = 34 + (i as i32) * 186;
                    state.dash_btns[i] = create_owner_btn(hwnd, hinst, *id, bx, 472, 178, 34, state.f_bold, true);
                }
                let q_ids = [
                    ID_BTN_TOGGLE_BLANK,
                    ID_BTN_TEST_SEG_DASH,
                    ID_BTN_OPEN_FOLDER,
                    ID_BTN_QUIT_APP,
                ];
                for (i, id) in q_ids.iter().enumerate() {
                    let bx = 34 + (i as i32) * 186;
                    state.dash_btns[4 + i] = create_owner_btn(hwnd, hinst, *id, bx, 538, 178, 34, state.f_bold, true);
                }

                // Tab 1: Display & Control
                state.cmb_top = create_combo(hwnd, hinst, ID_CMB_TOP, 300, 144, 464, state.f_ui);
                for src in TwoDigitSource::ALL {
                    let wt = wide(src.label());
                    SendMessageW(state.cmb_top, CB_ADDSTRING, 0, wt.as_ptr() as LPARAM);
                }
                state.cmb_bl = create_combo(hwnd, hinst, ID_CMB_BOTLEFT, 300, 186, 464, state.f_ui);
                for src in FourDigitSource::ALL {
                    let wt = wide(src.label());
                    SendMessageW(state.cmb_bl, CB_ADDSTRING, 0, wt.as_ptr() as LPARAM);
                }
                state.cmb_br = create_combo(hwnd, hinst, ID_CMB_BOTRIGHT, 300, 228, 464, state.f_ui);
                for src in TwoDigitSource::ALL {
                    let wt = wide(src.label());
                    SendMessageW(state.cmb_br, CB_ADDSTRING, 0, wt.as_ptr() as LPARAM);
                }

                let edit_cls = wide("EDIT");
                state.edt_top = CreateWindowExW(
                    0,
                    edit_cls.as_ptr(),
                    null(),
                    WS_CHILD | WS_BORDER | WS_TABSTOP | ES_NUMBER as u32 | ES_CENTER as u32,
                    300,
                    280,
                    50,
                    26,
                    hwnd,
                    ID_EDIT_CUSTOM_TOP as usize as HMENU,
                    hinst,
                    null(),
                );
                set_font(state.edt_top, state.f_ui);

                state.edt_bl = CreateWindowExW(
                    0,
                    edit_cls.as_ptr(),
                    null(),
                    WS_CHILD | WS_BORDER | WS_TABSTOP | ES_NUMBER as u32 | ES_CENTER as u32,
                    412,
                    280,
                    74,
                    26,
                    hwnd,
                    ID_EDIT_CUSTOM_BL as usize as HMENU,
                    hinst,
                    null(),
                );
                set_font(state.edt_bl, state.f_ui);

                state.edt_br = CreateWindowExW(
                    0,
                    edit_cls.as_ptr(),
                    null(),
                    WS_CHILD | WS_BORDER | WS_TABSTOP | ES_NUMBER as u32 | ES_CENTER as u32,
                    550,
                    280,
                    50,
                    26,
                    hwnd,
                    ID_EDIT_CUSTOM_BR as usize as HMENU,
                    hinst,
                    null(),
                );
                set_font(state.edt_br, state.f_ui);

                state.btn_apply_custom = create_owner_btn(hwnd, hinst, ID_BTN_APPLY_CUSTOM, 624, 278, 140, 30, state.f_bold, false);

                // Timing & Safety Combos
                state.cmb_refresh = create_combo(hwnd, hinst, ID_CMB_REFRESH, 174, 390, 206, state.f_ui);
                for lbl in ["500 ms (Fast)", "1000 ms (Balanced)", "2000 ms (Eco / Ultra-Low CPU)"] {
                    let wt = wide(lbl);
                    SendMessageW(state.cmb_refresh, CB_ADDSTRING, 0, wt.as_ptr() as LPARAM);
                }
                state.cmb_cycle = create_combo(hwnd, hinst, ID_CMB_CYCLE, 174, 432, 206, state.f_ui);
                for s in CYCLE_CHOICES_SECS {
                    let wt = wide(&format!("Every {s} seconds"));
                    SendMessageW(state.cmb_cycle, CB_ADDSTRING, 0, wt.as_ptr() as LPARAM);
                }
                state.cmb_alert = create_combo(hwnd, hinst, ID_CMB_ALERT, 174, 474, 206, state.f_ui);
                for &t in ALERT_CHOICES_C {
                    let wt = if t == 0 {
                        wide("Disabled")
                    } else {
                        wide(&format!("Blink if >= {t} \u{00B0}C"))
                    };
                    SendMessageW(state.cmb_alert, CB_ADDSTRING, 0, wt.as_ptr() as LPARAM);
                }

                // Pill toggles
                state.tgl_f = create_owner_btn(hwnd, hinst, ID_TGL_FAHRENHEIT, 424, 390, 344, 32, state.f_ui, false);
                state.tgl_en = create_owner_btn(hwnd, hinst, ID_TGL_ENABLED, 424, 430, 344, 32, state.f_ui, false);
                state.tgl_startup = create_owner_btn(hwnd, hinst, ID_TGL_STARTUP, 424, 470, 344, 32, state.f_ui, false);

                state.btn_reset_def = create_owner_btn(hwnd, hinst, ID_BTN_RESET_DEFAULTS, 20, 532, 180, 36, state.f_bold, false);
                state.btn_test_ctrl = create_owner_btn(hwnd, hinst, ID_BTN_TEST_SEG_CTRL, 212, 532, 180, 36, state.f_bold, false);
                state.btn_open_ctrl = create_owner_btn(hwnd, hinst, ID_BTN_OPEN_CFG_CTRL, 404, 532, 180, 36, state.f_bold, false);

                // Tab 2: Theme Swatches (3x2 grid)
                for i in 0..6usize {
                    let col = (i % 3) as i32;
                    let row = (i / 3) as i32;
                    let tx = 36 + col * 246;
                    let ty = 144 + row * 82;
                    state.theme_btns[i] = create_owner_btn(
                        hwnd,
                        hinst,
                        ID_BTN_THEME_BASE + i as u16,
                        tx,
                        ty,
                        236,
                        74,
                        state.f_bold,
                        false,
                    );
                }

                // Tab 2: Hex Lab Edits & Buttons
                for i in 0..7usize {
                    let hx = 36 + (i as i32) * 102;
                    let he = CreateWindowExW(
                        0,
                        edit_cls.as_ptr(),
                        null(),
                        WS_CHILD | WS_BORDER | WS_TABSTOP | ES_CENTER as u32 | ES_UPPERCASE as u32,
                        hx,
                        402,
                        88,
                        26,
                        hwnd,
                        (ID_EDIT_HEX_BASE + i as u16) as usize as HMENU,
                        hinst,
                        null(),
                    );
                    set_font(he, state.f_mono);
                    state.hex_edits[i] = he;
                }
                state.btn_apply_hex = create_owner_btn(hwnd, hinst, ID_BTN_APPLY_HEX, 36, 440, 170, 32, state.f_bold, false);
                state.btn_reset_hex = create_owner_btn(hwnd, hinst, ID_BTN_RESET_HEX, 218, 440, 170, 32, state.f_bold, false);
                state.btn_test_lab = create_owner_btn(hwnd, hinst, ID_BTN_TEST_SEG_LAB, 400, 440, 180, 32, state.f_bold, false);

                state.sync_controls_from_settings(&cfg);
                state.show_tab(0);
                state.ctrl.set_ui_hwnd(hwnd as isize);

                windows_sys::Win32::UI::WindowsAndMessaging::ChangeWindowMessageFilterEx(
                    hwnd,
                    get_bring_to_front_msg(),
                    windows_sys::Win32::UI::WindowsAndMessaging::MSGFLT_ALLOW,
                    null_mut(),
                );
                tray_add(hwnd, state.tray_icon);
            }
            0
        }
        WM_MEASUREITEM => {
            let mis = &mut *(lparam as *mut MEASUREITEMSTRUCT);
            if mis.CtlType == ODT_COMBOBOX_U32 {
                mis.itemHeight = 25;
                return 1;
            }
            0
        }
        WM_DRAWITEM => {
            if !state_ptr.is_null() {
                let state = &*state_ptr;
                let dis = &*(lparam as *const DRAWITEMSTRUCT);
                if dis.CtlType == ODT_COMBOBOX_U32 {
                    draw_owner_combobox(dis, state);
                    return 1;
                }
                if dis.CtlType == ODT_BUTTON_U32 {
                    draw_owner_button(dis, state);
                    return 1;
                }
            }
            0
        }
        WM_CTLCOLORSTATIC => {
            if !state_ptr.is_null() {
                let state = &*state_ptr;
                let hdc = wparam as HDC;
                SetTextColor(hdc, state.palette.text);
                SetBkColor(hdc, state.palette.card);
                return state.br_card as LRESULT;
            }
            0
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            if !state_ptr.is_null() {
                let state = &*state_ptr;
                let hdc = wparam as HDC;
                SetTextColor(hdc, state.palette.text);
                SetBkColor(hdc, state.palette.input_bg);
                return state.br_input as LRESULT;
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            if !state_ptr.is_null() {
                let state = &*state_ptr;
                let mut ps: PAINTSTRUCT = zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut client: RECT = zeroed();
                GetClientRect(hwnd, &mut client);
                draw_dashboard(hdc, state, client);
                EndPaint(hwnd, &ps);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_APP_SNAPSHOT => {
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_APP_SETTINGS_RELOADED => {
            if !state_ptr.is_null() {
                let state = &mut *state_ptr;
                let cfg = state.ctrl.get_settings();
                state.sync_controls_from_settings(&cfg);
            }
            0
        }
        WM_COMMAND => {
            if !state_ptr.is_null() {
                let state = &mut *state_ptr;
                let id = (wparam & 0xFFFF) as u16;
                let code = ((wparam >> 16) & 0xFFFF) as u32;

                if (ID_CMB_TOP..=ID_CMB_ALERT).contains(&id) && code == CBN_SELCHANGE {
                    state.save_from_controls();
                    return 0;
                }

                if (ID_TAB_DASH..=ID_TAB_GUIDE).contains(&id) {
                    state.show_tab((id - ID_TAB_DASH) as usize);
                    return 0;
                }

                if (ID_BTN_THEME_BASE..ID_BTN_THEME_BASE + 6).contains(&id) {
                    let chosen = AppTheme::ALL[(id - ID_BTN_THEME_BASE) as usize];
                    let mut s = state.ctrl.get_settings();
                    s.theme = chosen;
                    state.ctrl.update_settings(s);
                    state.apply_theme_resources(chosen);
                    return 0;
                }

                match id {
                    ID_BTN_APPLY_CUSTOM | ID_BTN_APPLY_HEX => state.save_from_controls(),
                    ID_BTN_RESET_HEX => {
                        let defaults = ["40", "00", "00", "00", "00", "00", "00"];
                        for (i, val) in defaults.iter().enumerate() {
                            SetWindowTextW(state.hex_edits[i], wide(val).as_ptr());
                        }
                        state.save_from_controls();
                    }
                    ID_BTN_RESET_DEFAULTS => {
                        let mut def = DisplaySettings::default();
                        def.theme = state.active_theme;
                        state.ctrl.update_settings(def.clone());
                        state.sync_controls_from_settings(&def);
                    }
                    ID_TGL_FAHRENHEIT => state.toggle_fahrenheit(),
                    ID_TGL_ENABLED | ID_BTN_TOGGLE_BLANK => state.toggle_display_enabled(),
                    ID_TGL_STARTUP => state.toggle_startup(),
                    ID_BTN_TEST_SEG_DASH | ID_BTN_TEST_SEG_CTRL | ID_BTN_TEST_SEG_LAB => {
                        state.ctrl.trigger_segment_test();
                    }
                    ID_BTN_OPEN_FOLDER | ID_BTN_OPEN_CFG_CTRL => open_app_folder(hwnd),
                    ID_BTN_QUIT_APP => {
                        state.exiting = true;
                        DestroyWindow(hwnd);
                    }
                    _ => match id as usize {
                        x if x == ID_BTN_PRESET_ACCURATE as usize || x == IDM_PRESET_ACCURATE => {
                            state.apply_preset(TwoDigitSource::CpuTemp, FourDigitSource::CpuMhz, TwoDigitSource::GpuCoreTemp);
                        }
                        x if x == ID_BTN_PRESET_RAM_GPU as usize || x == IDM_PRESET_RAM_GPU => {
                            state.apply_preset(TwoDigitSource::GpuCoreTemp, FourDigitSource::RamMhz, TwoDigitSource::GpuVramTemp);
                        }
                        x if x == ID_BTN_PRESET_MULTI as usize || x == IDM_PRESET_MULTI => {
                            state.apply_preset(TwoDigitSource::CpuTemp, FourDigitSource::RamMhz, TwoDigitSource::RamUsagePct);
                        }
                        x if x == ID_BTN_PRESET_CYCLE as usize || x == IDM_PRESET_CYCLE => {
                            state.apply_preset(TwoDigitSource::AutoCycleTemps, FourDigitSource::AutoCycleClocks, TwoDigitSource::AutoCycleUsage);
                        }
                        IDM_OPEN => {
                            show_and_focus(hwnd);
                        }
                        IDM_TOGGLE_DISPLAY => state.toggle_display_enabled(),
                        IDM_EXIT => {
                            state.exiting = true;
                            DestroyWindow(hwnd);
                        }
                        _ => {}
                    },
                }
            }
            0
        }
        WM_TRAYICON => {
            if !state_ptr.is_null() {
                let state = &*state_ptr;
                let event = (lparam & 0xFFFF) as u32;
                if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                    show_and_focus(hwnd);
                } else if event == WM_RBUTTONUP {
                    show_tray_menu(hwnd, state);
                }
            }
            0
        }
        WM_CLOSE => {
            if !state_ptr.is_null() {
                let state = &*state_ptr;
                if !state.exiting {
                    ShowWindow(hwnd, SW_HIDE);
                    return 0;
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DESTROY => {
            if !state_ptr.is_null() {
                let state = &mut *state_ptr;
                state.ctrl.set_ui_hwnd(0);
                tray_remove(hwnd);
                DeleteObject(state.br_bg as HGDIOBJ);
                DeleteObject(state.br_card as HGDIOBJ);
                DeleteObject(state.br_input as HGDIOBJ);
                DeleteObject(state.f_title as HGDIOBJ);
                DeleteObject(state.f_ui as HGDIOBJ);
                DeleteObject(state.f_bold as HGDIOBJ);
                DeleteObject(state.f_small as HGDIOBJ);
                DeleteObject(state.f_mono as HGDIOBJ);
                DeleteObject(state.f_seg_big as HGDIOBJ);
                DeleteObject(state.f_seg_med as HGDIOBJ);
                DestroyIcon(state.tray_icon);
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run_ui(ctrl: Arc<WorkerController>, start_minimized: bool) {
    unsafe {
        let _ = get_bring_to_front_msg();
        let hinst = GetModuleHandleW(null());
        let icon = load_app_icon();
        let init_cfg = ctrl.get_settings();
        let palette = init_cfg.theme.palette();

        let ui = Box::new(UiState {
            ctrl,
            hwnd: null_mut(),
            active_tab: 0,
            palette,
            active_theme: init_cfg.theme,
            tabs: [null_mut(); 4],
            dash_btns: [null_mut(); 8],
            cmb_top: null_mut(),
            cmb_bl: null_mut(),
            cmb_br: null_mut(),
            cmb_refresh: null_mut(),
            cmb_cycle: null_mut(),
            cmb_alert: null_mut(),
            edt_top: null_mut(),
            edt_bl: null_mut(),
            edt_br: null_mut(),
            btn_apply_custom: null_mut(),
            tgl_f: null_mut(),
            tgl_en: null_mut(),
            tgl_startup: null_mut(),
            btn_reset_def: null_mut(),
            btn_test_ctrl: null_mut(),
            btn_open_ctrl: null_mut(),
            theme_btns: [null_mut(); 6],
            hex_edits: [null_mut(); 7],
            btn_apply_hex: null_mut(),
            btn_reset_hex: null_mut(),
            btn_test_lab: null_mut(),
            br_bg: CreateSolidBrush(palette.bg),
            br_card: CreateSolidBrush(palette.card),
            br_input: CreateSolidBrush(palette.input_bg),
            f_title: create_font(-20, 700, "Segoe UI"),
            f_ui: create_font(-14, 400, "Segoe UI"),
            f_bold: create_font(-13, 700, "Segoe UI"),
            f_small: create_font(-12, 400, "Segoe UI"),
            f_mono: create_font(-12, 400, "Consolas"),
            f_seg_big: create_font(-54, 700, "Consolas"),
            f_seg_med: create_font(-30, 700, "Consolas"),
            tray_icon: icon,
            startup_cached: is_startup_enabled(),
            initializing: true,
            exiting: false,
        });

        let ui_ptr = Box::into_raw(ui);
        let _ = GLOBAL_STATE.set(ui_ptr as usize);

        let cls_name = wide("U600DisplayMainClass");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: CreateSolidBrush(palette.bg),
            lpszMenuName: null(),
            lpszClassName: cls_name.as_ptr(),
            hIconSm: icon,
        };
        RegisterClassExW(&wc);

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            wide("U600 Case Display Control").as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            WIN_W,
            WIN_H,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );

        if !start_minimized {
            ShowWindow(hwnd, SW_SHOW);
        } else {
            ShowWindow(hwnd, SW_HIDE);
        }

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
