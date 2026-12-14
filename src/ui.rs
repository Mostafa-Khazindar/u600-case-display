use crate::config::{DisplaySettings, FourDigitSource, TwoDigitSource};
use crate::worker::{WorkerController, WM_APP_SNAPSHOT};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use windows_sys::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, FrameRect,
    GetSysColorBrush, InvalidateRect, LineTo, MoveToEx, RoundRect, SelectObject, SetBkColor,
    SetBkMode, SetTextColor, CLEARTYPE_QUALITY, COLOR_WINDOW, DEFAULT_CHARSET, DT_CENTER, DT_LEFT,
    DT_SINGLELINE, DT_VCENTER, HBRUSH, HDC, HFONT, HGDIOBJ, PAINTSTRUCT, PS_SOLID, SRCCOPY,
    TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_SELECTED};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW, GetWindowLongPtrW,
    GetWindowTextW, LoadCursorW, LoadIconW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW,
    ShowWindow, TrackPopupMenu, TranslateMessage, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX,
    BS_OWNERDRAW, CBN_SELCHANGE, CBS_DROPDOWNLIST, CBS_HASSTRINGS, CBS_OWNERDRAWFIXED,
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, ES_CENTER,
    ES_NUMBER, GWLP_USERDATA, HICON, HMENU, IDC_ARROW, IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MSG, SW_HIDE, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, WM_APP, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORBTN, WM_CTLCOLOREDIT,
    WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM, WM_ERASEBKGND,
    WM_LBUTTONDBLCLK, WM_MEASUREITEM, WM_PAINT, WM_RBUTTONUP, WM_SETFONT, WNDCLASSEXW,
    WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
    WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const ODT_COMBOBOX_U32: u32 = 3;
const ODT_BUTTON_U32: u32 = 4;

// Colors (COLORREF = 0x00BBGGRR)
const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const C_BG: COLORREF = rgb(15, 23, 42);         // #0F172A
const C_CARD: COLORREF = rgb(30, 41, 59);       // #1E293B
const C_GLASS: COLORREF = rgb(7, 11, 20);       // #070B14
const C_INPUT_BG: COLORREF = rgb(15, 23, 42);   // #0F172A
const C_HOVER: COLORREF = rgb(51, 65, 85);      // #334155
const C_BORDER: COLORREF = rgb(51, 65, 85);     // #334155
const C_BORDER_HI: COLORREF = rgb(59, 130, 246);// #3B82F6
const C_TEXT: COLORREF = rgb(248, 250, 252);    // #F8FAFC
const C_TEXT_MUTED: COLORREF = rgb(148, 163, 184); // #94A3B8
const C_LED_BLUE: COLORREF = rgb(56, 189, 248); // #38BDF8
const C_GREEN: COLORREF = rgb(34, 197, 94);     // #22C55E
const C_AMBER: COLORREF = rgb(250, 204, 21);    // #FACC15
const C_PURPLE: COLORREF = rgb(167, 139, 250);  // #A78BFA
const C_ORANGE: COLORREF = rgb(251, 146, 60);   // #FB923C
const C_PINK: COLORREF = rgb(244, 114, 182);    // #F472B6
const C_RED: COLORREF = rgb(239, 68, 68);       // #EF4444
const C_BTN_BLUE: COLORREF = rgb(37, 99, 235);  // #2563EB
const C_BTN_PURPLE: COLORREF = rgb(124, 58, 237);
const C_BTN_TEAL: COLORREF = rgb(15, 118, 110);
const C_BTN_AMBER: COLORREF = rgb(180, 83, 9);
const C_BTN_GRAY: COLORREF = rgb(51, 65, 85);

const WIN_W: i32 = 776;
const WIN_H: i32 = 768;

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

const WM_TRAYICON: u32 = WM_APP + 10;

// Control IDs
const ID_CMB_TOP: u16 = 101;
const ID_CMB_BOTLEFT: u16 = 102;
const ID_CMB_BOTRIGHT: u16 = 103;
const ID_BTN_PRESET_RAM_GPU: u16 = 201;
const ID_BTN_PRESET_ACCURATE: u16 = 202;
const ID_BTN_PRESET_MULTI: u16 = 203;
const ID_BTN_PRESET_CYCLE: u16 = 204;
const ID_CHK_FAHRENHEIT: u16 = 301;
const ID_CHK_ENABLED: u16 = 302;
const ID_CHK_STARTUP: u16 = 303;
const ID_EDIT_CUSTOM_TOP: u16 = 401;
const ID_EDIT_CUSTOM_BL: u16 = 402;
const ID_EDIT_CUSTOM_BR: u16 = 403;
const ID_BTN_APPLY_CUSTOM: u16 = 404;

// Tray menu IDs
const IDM_OPEN: usize = 1001;
const IDM_PRESET_RAM_GPU: usize = 1002;
const IDM_PRESET_ACCURATE: usize = 1003;
const IDM_PRESET_MULTI: usize = 1004;
const IDM_PRESET_CYCLE: usize = 1005;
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
    cmb_top: HWND,
    cmb_bl: HWND,
    cmb_br: HWND,
    chk_f: HWND,
    chk_en: HWND,
    chk_startup: HWND,
    edt_top: HWND,
    edt_bl: HWND,
    edt_br: HWND,
    btn_apply: HWND,
    btn_p1: HWND,
    btn_p2: HWND,
    btn_p3: HWND,
    btn_p4: HWND,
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
    initializing: bool,
    exiting: bool,
}

impl UiState {
    fn sync_controls_from_settings(&mut self, s: &DisplaySettings) {
        self.initializing = true;
        unsafe {
            SendMessageW(self.cmb_top, CB_SETCURSEL, s.top_slot.to_index(), 0);
            SendMessageW(self.cmb_bl, CB_SETCURSEL, s.bottom_left_slot.to_index(), 0);
            SendMessageW(self.cmb_br, CB_SETCURSEL, s.bottom_right_slot.to_index(), 0);
            SendMessageW(self.chk_f, BM_SETCHECK, if s.fahrenheit { 1 } else { 0 }, 0);
            SendMessageW(self.chk_en, BM_SETCHECK, if s.display_enabled { 1 } else { 0 }, 0);
            SendMessageW(self.chk_startup, BM_SETCHECK, if is_startup_enabled() { 1 } else { 0 }, 0);
            SetWindowTextW(self.edt_top, wide(&s.custom_top.to_string()).as_ptr());
            SetWindowTextW(self.edt_bl, wide(&s.custom_bottom_left.to_string()).as_ptr());
            SetWindowTextW(self.edt_br, wide(&s.custom_bottom_right.to_string()).as_ptr());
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
            s.fahrenheit = SendMessageW(self.chk_f, BM_GETCHECK, 0, 0) != 0;
            s.display_enabled = SendMessageW(self.chk_en, BM_GETCHECK, 0, 0) != 0;

            s.custom_top = read_edit_u16(self.edt_top, s.custom_top as u16).min(99) as u8;
            s.custom_bottom_left = read_edit_u16(self.edt_bl, s.custom_bottom_left).min(9999);
            s.custom_bottom_right = read_edit_u16(self.edt_br, s.custom_bottom_right as u16).min(99) as u8;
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
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }
}

unsafe fn read_edit_u16(hwnd: HWND, fallback: u16) -> u16 {
    let mut buf = [0u16; 32];
    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if len <= 0 {
        return fallback;
    }
    let text = String::from_utf16_lossy(&buf[..len as usize]);
    text.trim().parse::<u16>().unwrap_or(fallback)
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
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32 | CBS_OWNERDRAWFIXED as u32 | CBS_HASSTRINGS as u32,
        x,
        y,
        w,
        340, // Dropdown list height in Win32 COMBOBOX!
        parent,
        id as usize as HMENU,
        hinst,
        null(),
    );
    set_font(hwnd, font);
    hwnd
}

unsafe fn create_owner_btn(parent: HWND, hinst: HINSTANCE, id: u16, text: &str, x: i32, y: i32, w: i32, h: i32, font: HFONT) -> HWND {
    let cls = wide("BUTTON");
    let title = wide(text);
    let hwnd = CreateWindowExW(
        0,
        cls.as_ptr(),
        title.as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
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

unsafe fn draw_card_box(hdc: HDC, x: i32, y: i32, w: i32, h: i32, fill: COLORREF, border: COLORREF) {
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_b = SelectObject(hdc, brush as HGDIOBJ);
    let old_p = SelectObject(hdc, pen as HGDIOBJ);
    RoundRect(hdc, x, y, x + w, y + h, 12, 12);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush as HGDIOBJ);
    DeleteObject(pen as HGDIOBJ);
}

unsafe fn draw_text_rect(hdc: HDC, text: &str, x: i32, y: i32, w: i32, h: i32, color: COLORREF, font: HFONT, align: u32) {
    let mut rc = RECT { left: x, top: y, right: x + w, bottom: y + h };
    let old_f = SelectObject(hdc, font as HGDIOBJ);
    SetTextColor(hdc, color);
    let wtext = wide(text);
    DrawTextW(hdc, wtext.as_ptr(), (wtext.len() - 1) as i32, &mut rc, align | DT_SINGLELINE | DT_VCENTER);
    SelectObject(hdc, old_f);
}

unsafe fn draw_dashboard(hdc_win: HDC, state: &UiState, client: RECT) {
    let w = client.right - client.left;
    let h = client.bottom - client.top;
    if w <= 0 || h <= 0 {
        return;
    }

    let mem_dc = CreateCompatibleDC(hdc_win);
    let bmp = CreateCompatibleBitmap(hdc_win, w, h);
    let old_bmp = SelectObject(mem_dc, bmp as HGDIOBJ);

    // Clear full background
    FillRect(mem_dc, &client, state.br_bg);
    SetBkMode(mem_dc, TRANSPARENT as i32);

    let snap = state.ctrl.get_snapshot();
    let cfg = state.ctrl.get_settings();
    let m = &snap.metrics;

    // Header
    draw_text_rect(mem_dc, "U600 Case Display Control", 20, 12, 460, 28, C_TEXT, state.f_title, DT_LEFT);
    draw_text_rect(mem_dc, "Open-Source Rust HID 5131:2007 Telemetry Controller", 20, 38, 460, 18, C_TEXT_MUTED, state.f_small, DT_LEFT);

    // Connection Status Pill
    let (pill_text, pill_col, pill_bg) = if snap.conflict {
        ("CONFLICT: close SOEYISMG", C_AMBER, rgb(113, 63, 18))
    } else if snap.device_connected && snap.write_ok {
        ("HID 5131:2007 Connected", C_GREEN, rgb(20, 83, 45))
    } else if snap.device_connected {
        ("HID Write Retry...", C_AMBER, rgb(113, 63, 18))
    } else {
        ("Searching 5131:2007...", C_RED, rgb(127, 29, 29))
    };
    draw_card_box(mem_dc, 535, 16, 205, 34, pill_bg, pill_col);
    draw_text_rect(mem_dc, pill_text, 535, 16, 205, 34, pill_col, state.f_bold, DT_CENTER);

    // LEFT CARD: Visual Case Mirror (x=20..300, y=68..318)
    draw_card_box(mem_dc, 20, 68, 280, 250, C_CARD, C_BORDER);
    draw_text_rect(mem_dc, "CASE DISPLAY LIVE MIRROR", 34, 76, 252, 18, C_TEXT_MUTED, state.f_small, DT_LEFT);

    // Simulated dark smoked glass screen inside card
    draw_card_box(mem_dc, 34, 98, 252, 206, C_GLASS, rgb(30, 58, 138));

    // Etched physical labels + dynamic mapped value
    draw_text_rect(mem_dc, "CPU TEMP (Label)", 34, 106, 252, 16, C_LED_BLUE, state.f_small, DT_CENTER);
    let top_unit = if cfg.fahrenheit && cfg.top_slot.is_temperature() { "\u{00B0}F" } else if cfg.top_slot.is_temperature() { "\u{00B0}C" } else { "" };
    let top_disp = if cfg.display_enabled {
        format!("{:02}{top_unit}", snap.sent_top)
    } else {
        "--".into()
    };
    draw_text_rect(mem_dc, &top_disp, 34, 122, 252, 68, C_LED_BLUE, state.f_seg_big, DT_CENTER);
    let top_map_lbl = format!("Showing: {}", cfg.top_slot.short_label());
    draw_text_rect(mem_dc, &top_map_lbl, 34, 188, 252, 16, C_TEXT_MUTED, state.f_small, DT_CENTER);

    // Divider line
    let pen_div = CreatePen(PS_SOLID, 1, rgb(30, 41, 59));
    let old_pen = SelectObject(mem_dc, pen_div as HGDIOBJ);
    MoveToEx(mem_dc, 46, 208, null_mut());
    LineTo(mem_dc, 274, 208);
    SelectObject(mem_dc, old_pen);
    DeleteObject(pen_div as HGDIOBJ);

    // Bottom-Left 4-digit mirror
    draw_text_rect(mem_dc, "CPU SPEED (Label)", 42, 214, 128, 16, C_LED_BLUE, state.f_small, DT_CENTER);
    let bl_disp = if cfg.display_enabled {
        format!("{:04}", snap.sent_bottom_left)
    } else {
        "----".into()
    };
    draw_text_rect(mem_dc, &bl_disp, 42, 230, 128, 38, C_LED_BLUE, state.f_seg_med, DT_CENTER);
    draw_text_rect(mem_dc, cfg.bottom_left_slot.short_label(), 42, 268, 128, 16, C_TEXT_MUTED, state.f_small, DT_CENTER);

    // Bottom-Right 2-digit mirror
    draw_text_rect(mem_dc, "GPU TEMP (Label)", 174, 214, 102, 16, C_LED_BLUE, state.f_small, DT_CENTER);
    let br_unit = if cfg.fahrenheit && cfg.bottom_right_slot.is_temperature() { "\u{00B0}F" } else if cfg.bottom_right_slot.is_temperature() { "\u{00B0}C" } else { "" };
    let br_disp = if cfg.display_enabled {
        format!("{:02}{br_unit}", snap.sent_bottom_right)
    } else {
        "--".into()
    };
    draw_text_rect(mem_dc, &br_disp, 174, 230, 102, 38, C_LED_BLUE, state.f_seg_med, DT_CENTER);
    draw_text_rect(mem_dc, cfg.bottom_right_slot.short_label(), 174, 268, 102, 16, C_TEXT_MUTED, state.f_small, DT_CENTER);

    draw_text_rect(mem_dc, "U600 / Soeyi Case Segment", 34, 286, 252, 14, rgb(56, 189, 248), state.f_small, DT_CENTER);

    // RIGHT SECTION: Live Hardware Telemetry Cards (x=314..740, y=68..318)
    let cw = 207;
    let ch = 78;
    let gx = 12;
    let gy = 8;

    let cpu_title = if m.cpu_name.is_empty() { "CPU" } else { &m.cpu_name };
    let gpu_title = if m.gpu_name.is_empty() { "GPU" } else { &m.gpu_name };

    // Card 1: CPU
    let x1 = 314;
    let y1 = 68;
    draw_card_box(mem_dc, x1, y1, cw, ch, C_CARD, C_BORDER);
    draw_text_rect(mem_dc, cpu_title, x1 + 12, y1 + 8, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);
    if m.pawnio_ok {
        draw_text_rect(mem_dc, &format!("{} \u{00B0}C  ({}%)", m.cpu_temp_c, m.cpu_load_pct), x1 + 12, y1 + 26, cw - 24, 28, C_LED_BLUE, state.f_title, DT_LEFT);
        draw_text_rect(mem_dc, &format!("{} MHz  |  {} W", m.cpu_mhz, m.cpu_power_w), x1 + 12, y1 + 54, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);
    } else {
        draw_text_rect(mem_dc, &format!("Load {}%", m.cpu_load_pct), x1 + 12, y1 + 26, cw - 24, 28, C_AMBER, state.f_title, DT_LEFT);
        draw_text_rect(mem_dc, "Needs PawnIO + Admin for MSRs", x1 + 12, y1 + 54, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);
    }

    // Card 2: RAM
    let x2 = x1 + cw + gx;
    draw_card_box(mem_dc, x2, y1, cw, ch, C_CARD, C_BORDER);
    draw_text_rect(mem_dc, "SYSTEM MEMORY", x2 + 12, y1 + 8, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);
    draw_text_rect(mem_dc, &format!("{} MHz  ({}%)", m.ram_mhz, m.ram_load_pct), x2 + 12, y1 + 26, cw - 24, 28, C_GREEN, state.f_title, DT_LEFT);
    draw_text_rect(mem_dc, &format!("Used: {} / {} GB ({} MB)", m.ram_used_gb, m.ram_total_gb, m.ram_used_mb), x2 + 12, y1 + 54, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);

    // Card 3: GPU Core
    let y2 = y1 + ch + gy;
    draw_card_box(mem_dc, x1, y2, cw, ch, C_CARD, C_BORDER);
    draw_text_rect(mem_dc, gpu_title, x1 + 12, y2 + 8, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);
    if m.gpu_ok {
        draw_text_rect(mem_dc, &format!("{} \u{00B0}C  ({}%)", m.gpu_temp_c, m.gpu_load_pct), x1 + 12, y2 + 26, cw - 24, 28, C_PURPLE, state.f_title, DT_LEFT);
        draw_text_rect(mem_dc, &format!("{} MHz  |  {} W", m.gpu_mhz, m.gpu_power_w), x1 + 12, y2 + 54, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);
    } else {
        draw_text_rect(mem_dc, "N/A", x1 + 12, y2 + 26, cw - 24, 28, C_TEXT_MUTED, state.f_title, DT_LEFT);
        draw_text_rect(mem_dc, "NVIDIA NVML not detected", x1 + 12, y2 + 54, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);
    }

    // Card 4: GPU VRAM & Hot Spot
    draw_card_box(mem_dc, x2, y2, cw, ch, C_CARD, C_BORDER);
    draw_text_rect(mem_dc, "GPU VRAM & HOT SPOT", x2 + 12, y2 + 8, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);
    draw_text_rect(mem_dc, &format!("VRAM {} \u{00B0}C | Hot {} \u{00B0}C", m.gpu_vram_c, m.gpu_hotspot_c), x2 + 12, y2 + 26, cw - 24, 28, C_ORANGE, state.f_bold, DT_LEFT);
    draw_text_rect(mem_dc, &format!("Mem {} MHz  |  {} / {} GB", m.gpu_vram_mhz, m.gpu_vram_used_gb, m.gpu_vram_total_gb), x2 + 12, y2 + 54, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);

    // Card 5: Network & IO
    let y3 = y2 + ch + gy;
    draw_card_box(mem_dc, x1, y3, cw, ch, C_CARD, C_BORDER);
    draw_text_rect(mem_dc, "NETWORK THROUGHPUT", x1 + 12, y3 + 8, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);
    draw_text_rect(mem_dc, &format!("{} Mbps Down", m.net_down_mbps), x1 + 12, y3 + 26, cw - 24, 28, C_PINK, state.f_bold, DT_LEFT);
    draw_text_rect(mem_dc, &format!("Upload: {} Mbps", m.net_up_mbps), x1 + 12, y3 + 54, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);

    // Card 6: Currently Sent Values
    draw_card_box(mem_dc, x2, y3, cw, ch, C_CARD, C_BORDER);
    draw_text_rect(mem_dc, "SENT TO U600 CASE", x2 + 12, y3 + 8, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);
    draw_text_rect(mem_dc, &format!("{}  |  {}  |  {}", snap.sent_top, snap.sent_bottom_left, snap.sent_bottom_right), x2 + 12, y3 + 26, cw - 24, 28, C_AMBER, state.f_bold, DT_LEFT);
    draw_text_rect(mem_dc, "Top  |  Bot-Left  |  Bot-Right", x2 + 12, y3 + 54, cw - 24, 16, C_TEXT_MUTED, state.f_small, DT_LEFT);

    // Section Label: 1-Click Presets
    draw_text_rect(mem_dc, "1-CLICK PRESETS", 20, 326, 300, 18, C_TEXT_MUTED, state.f_bold, DT_LEFT);

    // Card Background behind Slot Mapping Controls (x=20..740, y=402..614)
    draw_card_box(mem_dc, 20, 402, 720, 212, C_CARD, C_BORDER);
    draw_text_rect(mem_dc, "CASE DISPLAY SLOT MAPPING (LIVE)", 36, 412, 400, 20, C_TEXT, state.f_bold, DT_LEFT);

    draw_text_rect(mem_dc, "Top Big 2-Digit (CPU TEMP label):", 36, 444, 250, 28, C_TEXT, state.f_ui, DT_LEFT);
    draw_text_rect(mem_dc, "Bottom-Left 4-Digit (CPU SPEED label):", 36, 484, 250, 28, C_TEXT, state.f_ui, DT_LEFT);
    draw_text_rect(mem_dc, "Bottom-Right 2-Digit (GPU TEMP label):", 36, 524, 250, 28, C_TEXT, state.f_ui, DT_LEFT);

    // Custom values row
    draw_text_rect(mem_dc, "Custom Numbers (used when Slot = Custom):", 36, 568, 250, 24, C_TEXT_MUTED, state.f_small, DT_LEFT);
    draw_text_rect(mem_dc, "Top:", 292, 568, 34, 24, C_TEXT_MUTED, state.f_small, DT_LEFT);
    draw_text_rect(mem_dc, "Bot-L:", 374, 568, 42, 24, C_TEXT_MUTED, state.f_small, DT_LEFT);
    draw_text_rect(mem_dc, "Bot-R:", 478, 568, 42, 24, C_TEXT_MUTED, state.f_small, DT_LEFT);

    // Footer Options Card (x=20..740, y=624..710)
    draw_card_box(mem_dc, 20, 624, 720, 80, C_CARD, C_BORDER);
    draw_text_rect(mem_dc, &format!("TX: {}", snap.hex_packet), 36, 672, 460, 20, C_LED_BLUE, state.f_mono, DT_LEFT);
    draw_text_rect(mem_dc, "Tip: Closing window minimizes to Tray", 500, 672, 224, 20, C_TEXT_MUTED, state.f_small, DT_LEFT);

    BitBlt(hdc_win, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(bmp as HGDIOBJ);
    DeleteDC(mem_dc);
}

unsafe fn draw_owner_combobox(dis: &DRAWITEMSTRUCT, state: &UiState) {
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let selected = (dis.itemState & ODS_SELECTED) != 0;

    let bg = if selected { C_BTN_BLUE } else { C_INPUT_BG };
    let brush = CreateSolidBrush(bg);
    FillRect(hdc, &rc, brush);
    DeleteObject(brush as HGDIOBJ);

    // Subtle border on closed box (itemID == -1 or normal box area)
    if (dis.itemState & 0x1000) != 0 || rc.bottom - rc.top >= 26 {
        let b_brush = CreateSolidBrush(if selected { C_BORDER_HI } else { rgb(71, 85, 105) });
        FrameRect(hdc, &rc, b_brush);
        DeleteObject(b_brush as HGDIOBJ);
    }

    let text: String = match dis.CtlID as u16 {
        ID_CMB_TOP | ID_CMB_BOTRIGHT => {
            if (dis.itemID as i32) >= 0 {
                TwoDigitSource::from_index(dis.itemID as usize).label().into()
            } else {
                String::new()
            }
        }
        ID_CMB_BOTLEFT => {
            if (dis.itemID as i32) >= 0 {
                FourDigitSource::from_index(dis.itemID as usize).label().into()
            } else {
                String::new()
            }
        }
        _ => String::new(),
    };

    if !text.is_empty() {
        SetBkMode(hdc, TRANSPARENT as i32);
        let mut trc = rc;
        trc.left += 10;
        trc.right -= 20;
        let old_f = SelectObject(hdc, state.f_ui as HGDIOBJ);
        SetTextColor(hdc, C_TEXT);
        let wt = wide(&text);
        DrawTextW(hdc, wt.as_ptr(), (wt.len() - 1) as i32, &mut trc, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
        SelectObject(hdc, old_f);
    }
}

unsafe fn draw_owner_button(dis: &DRAWITEMSTRUCT, state: &UiState) {
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let pressed = (dis.itemState & ODS_SELECTED) != 0;

    let base_col = match dis.CtlID as u16 {
        ID_BTN_PRESET_RAM_GPU => C_BTN_BLUE,
        ID_BTN_PRESET_ACCURATE => C_BTN_PURPLE,
        ID_BTN_PRESET_MULTI => C_BTN_TEAL,
        ID_BTN_PRESET_CYCLE => C_BTN_AMBER,
        ID_BTN_APPLY_CUSTOM => C_BTN_GRAY,
        _ => C_BTN_BLUE,
    };
    let fill = if pressed { C_HOVER } else { base_col };
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;

    draw_card_box(hdc, rc.left, rc.top, w, h, fill, rgb(100, 116, 139));

    let label = match dis.CtlID as u16 {
        ID_BTN_PRESET_RAM_GPU => "RAM MHz + GPU + VRAM",
        ID_BTN_PRESET_ACCURATE => "Match Labels (CPU/GPU)",
        ID_BTN_PRESET_MULTI => "Multitasking (RAM %)",
        ID_BTN_PRESET_CYCLE => "Auto-Cycle All",
        ID_BTN_APPLY_CUSTOM => "Apply Custom",
        _ => "Button",
    };

    SetBkMode(hdc, TRANSPARENT as i32);
    let mut trc = rc;
    let old_f = SelectObject(hdc, state.f_bold as HGDIOBJ);
    SetTextColor(hdc, C_TEXT);
    let wt = wide(label);
    DrawTextW(hdc, wt.as_ptr(), (wt.len() - 1) as i32, &mut trc, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    SelectObject(hdc, old_f);
}

unsafe fn show_tray_menu(hwnd: HWND, _state: &UiState) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let _ = AppendMenuW(menu, MF_STRING, IDM_OPEN, wide("Open U600 Control").as_ptr());
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, null());
    let _ = AppendMenuW(menu, MF_STRING, IDM_PRESET_ACCURATE, wide("Preset: Match Labels (CPU + MHz + GPU)").as_ptr());
    let _ = AppendMenuW(menu, MF_STRING, IDM_PRESET_RAM_GPU, wide("Preset: RAM Speed + GPU + VRAM").as_ptr());
    let _ = AppendMenuW(menu, MF_STRING, IDM_PRESET_MULTI, wide("Preset: Multitasking (RAM %)").as_ptr());
    let _ = AppendMenuW(menu, MF_STRING, IDM_PRESET_CYCLE, wide("Preset: Auto-Cycle All").as_ptr());
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, null());
    let _ = AppendMenuW(menu, MF_STRING, IDM_EXIT, wide("Exit").as_ptr());

    let mut pt = zeroed();
    windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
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
    let tip = "U600 Case Display Control (HID 5131:2007)";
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
    use std::os::windows::process::CommandExt;
    std::process::Command::new("schtasks.exe")
        .args(["/Query", "/TN", "U600Display"])
        .creation_flags(0x0800_0000)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn set_startup_enabled(enable: bool) -> bool {
    use std::os::windows::process::CommandExt;
    if enable {
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "u600-display.exe".into());
        let tr = format!("\"{}\" --minimized", exe);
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

unsafe fn load_app_icon() -> HICON {
    // Embedded original 32x32 PNG-in-ICO header (ICONDIR 6 bytes + ICONDIRENTRY 16 bytes = 22 bytes)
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

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg != 0 && msg == get_bring_to_front_msg() {
        ShowWindow(hwnd, SW_SHOW);
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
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

                // Enable Windows dark titlebar (DWMWA_USE_IMMERSIVE_DARK_MODE = 20)
                let dark: u32 = 1;
                DwmSetWindowAttribute(hwnd, 20, &dark as *const u32 as *const c_void, 4);

                let hinst = GetModuleHandleW(null());

                // 4 Preset Buttons (y=350..384)
                state.btn_p1 = create_owner_btn(hwnd, hinst, ID_BTN_PRESET_RAM_GPU, "", 20, 350, 174, 36, state.f_bold);
                state.btn_p2 = create_owner_btn(hwnd, hinst, ID_BTN_PRESET_ACCURATE, "", 202, 350, 174, 36, state.f_bold);
                state.btn_p3 = create_owner_btn(hwnd, hinst, ID_BTN_PRESET_MULTI, "", 384, 350, 174, 36, state.f_bold);
                state.btn_p4 = create_owner_btn(hwnd, hinst, ID_BTN_PRESET_CYCLE, "", 566, 350, 174, 36, state.f_bold);

                // 3 Owner-Drawn Dark ComboBoxes
                state.cmb_top = create_combo(hwnd, hinst, ID_CMB_TOP, 294, 444, 428, state.f_ui);
                for src in TwoDigitSource::ALL {
                    let wt = wide(src.label());
                    SendMessageW(state.cmb_top, CB_ADDSTRING, 0, wt.as_ptr() as LPARAM);
                }

                state.cmb_bl = create_combo(hwnd, hinst, ID_CMB_BOTLEFT, 294, 484, 428, state.f_ui);
                for src in FourDigitSource::ALL {
                    let wt = wide(src.label());
                    SendMessageW(state.cmb_bl, CB_ADDSTRING, 0, wt.as_ptr() as LPARAM);
                }

                state.cmb_br = create_combo(hwnd, hinst, ID_CMB_BOTRIGHT, 294, 524, 428, state.f_ui);
                for src in TwoDigitSource::ALL {
                    let wt = wide(src.label());
                    SendMessageW(state.cmb_br, CB_ADDSTRING, 0, wt.as_ptr() as LPARAM);
                }

                // Custom Numeric Edit Boxes + Apply Button
                let edit_cls = wide("EDIT");
                state.edt_top = CreateWindowExW(
                    0, edit_cls.as_ptr(), null(),
                    WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_NUMBER as u32 | ES_CENTER as u32,
                    328, 567, 40, 24, hwnd, ID_EDIT_CUSTOM_TOP as usize as HMENU, hinst, null(),
                );
                set_font(state.edt_top, state.f_ui);

                state.edt_bl = CreateWindowExW(
                    0, edit_cls.as_ptr(), null(),
                    WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_NUMBER as u32 | ES_CENTER as u32,
                    416, 567, 56, 24, hwnd, ID_EDIT_CUSTOM_BL as usize as HMENU, hinst, null(),
                );
                set_font(state.edt_bl, state.f_ui);

                state.edt_br = CreateWindowExW(
                    0, edit_cls.as_ptr(), null(),
                    WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_NUMBER as u32 | ES_CENTER as u32,
                    520, 567, 40, 24, hwnd, ID_EDIT_CUSTOM_BR as usize as HMENU, hinst, null(),
                );
                set_font(state.edt_br, state.f_ui);

                state.btn_apply = create_owner_btn(hwnd, hinst, ID_BTN_APPLY_CUSTOM, "", 576, 565, 146, 28, state.f_bold);

                // Checkboxes
                let btn_cls = wide("BUTTON");
                state.chk_f = CreateWindowExW(
                    0, btn_cls.as_ptr(), wide("Temps in \u{00B0}F").as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
                    36, 636, 120, 22, hwnd, ID_CHK_FAHRENHEIT as usize as HMENU, hinst, null(),
                );
                set_font(state.chk_f, state.f_ui);

                state.chk_en = CreateWindowExW(
                    0, btn_cls.as_ptr(), wide("Display Output Enabled").as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
                    174, 636, 184, 22, hwnd, ID_CHK_ENABLED as usize as HMENU, hinst, null(),
                );
                set_font(state.chk_en, state.f_ui);

                state.chk_startup = CreateWindowExW(
                    0, btn_cls.as_ptr(), wide("Run at Windows Startup (Tray)").as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
                    374, 636, 250, 22, hwnd, ID_CHK_STARTUP as usize as HMENU, hinst, null(),
                );
                set_font(state.chk_startup, state.f_ui);

                let cfg = state.ctrl.get_settings();
                state.sync_controls_from_settings(&cfg);
                state.ctrl.set_ui_hwnd(hwnd as isize);
                // Allow the bring-to-front message from non-elevated launches (UIPI).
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
                mis.itemHeight = 24;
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
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            if !state_ptr.is_null() {
                let state = &*state_ptr;
                let hdc = wparam as HDC;
                SetTextColor(hdc, C_TEXT);
                SetBkColor(hdc, C_CARD);
                return state.br_card as LRESULT;
            }
            0
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            if !state_ptr.is_null() {
                let state = &*state_ptr;
                let hdc = wparam as HDC;
                SetTextColor(hdc, C_TEXT);
                SetBkColor(hdc, C_INPUT_BG);
                return state.br_input as LRESULT;
            }
            0
        }
        WM_ERASEBKGND => 1, // Handled cleanly in double-buffered WM_PAINT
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
        WM_COMMAND => {
            if !state_ptr.is_null() {
                let state = &mut *state_ptr;
                let id = (wparam & 0xFFFF) as usize;
                let code = ((wparam >> 16) & 0xFFFF) as u32;

                if (id == ID_CMB_TOP as usize || id == ID_CMB_BOTLEFT as usize || id == ID_CMB_BOTRIGHT as usize)
                    && code == CBN_SELCHANGE
                {
                    state.save_from_controls();
                    return 0;
                }

                match id {
                    x if x == ID_CHK_FAHRENHEIT as usize
                        || x == ID_CHK_ENABLED as usize
                        || x == ID_BTN_APPLY_CUSTOM as usize =>
                    {
                        state.save_from_controls();
                    }
                    x if x == ID_CHK_STARTUP as usize => {
                        let want = SendMessageW(state.chk_startup, BM_GETCHECK, 0, 0) != 0;
                        let _ = set_startup_enabled(want);
                        let actual = is_startup_enabled();
                        SendMessageW(state.chk_startup, BM_SETCHECK, if actual { 1 } else { 0 }, 0);
                    }
                    x if x == ID_BTN_PRESET_RAM_GPU as usize || x == IDM_PRESET_RAM_GPU => {
                        state.apply_preset(
                            TwoDigitSource::GpuCoreTemp,
                            FourDigitSource::RamMhz,
                            TwoDigitSource::GpuVramTemp,
                        );
                    }
                    x if x == ID_BTN_PRESET_ACCURATE as usize || x == IDM_PRESET_ACCURATE => {
                        state.apply_preset(
                            TwoDigitSource::CpuTemp,
                            FourDigitSource::CpuMhz,
                            TwoDigitSource::GpuCoreTemp,
                        );
                    }
                    x if x == ID_BTN_PRESET_MULTI as usize || x == IDM_PRESET_MULTI => {
                        state.apply_preset(
                            TwoDigitSource::CpuTemp,
                            FourDigitSource::RamMhz,
                            TwoDigitSource::RamUsagePct,
                        );
                    }
                    x if x == ID_BTN_PRESET_CYCLE as usize || x == IDM_PRESET_CYCLE => {
                        state.apply_preset(
                            TwoDigitSource::AutoCycleTemps,
                            FourDigitSource::AutoCycleClocks,
                            TwoDigitSource::AutoCycleUsage,
                        );
                    }
                    IDM_OPEN => {
                        ShowWindow(hwnd, SW_SHOW);
                        ShowWindow(hwnd, SW_RESTORE);
                        SetForegroundWindow(hwnd);
                    }
                    IDM_EXIT => {
                        state.exiting = true;
                        DestroyWindow(hwnd);
                    }
                    _ => {}
                }
            }
            0
        }
        WM_TRAYICON => {
            if !state_ptr.is_null() {
                let state = &*state_ptr;
                let event = (lparam & 0xFFFF) as u32;
                if event == WM_LBUTTONDBLCLK {
                    ShowWindow(hwnd, SW_SHOW);
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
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

        let br_bg = CreateSolidBrush(C_BG);
        let br_card = CreateSolidBrush(C_CARD);
        let br_input = CreateSolidBrush(C_INPUT_BG);

        let ui = Box::new(UiState {
            ctrl,
            hwnd: null_mut(),
            cmb_top: null_mut(),
            cmb_bl: null_mut(),
            cmb_br: null_mut(),
            chk_f: null_mut(),
            chk_en: null_mut(),
            chk_startup: null_mut(),
            edt_top: null_mut(),
            edt_bl: null_mut(),
            edt_br: null_mut(),
            btn_apply: null_mut(),
            btn_p1: null_mut(),
            btn_p2: null_mut(),
            btn_p3: null_mut(),
            btn_p4: null_mut(),
            br_bg,
            br_card,
            br_input,
            f_title: create_font(-20, 700, "Segoe UI"),
            f_ui: create_font(-14, 400, "Segoe UI"),
            f_bold: create_font(-13, 700, "Segoe UI"),
            f_small: create_font(-12, 400, "Segoe UI"),
            f_mono: create_font(-12, 400, "Consolas"),
            f_seg_big: create_font(-58, 700, "Consolas"),
            f_seg_med: create_font(-30, 700, "Consolas"),
            tray_icon: icon,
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
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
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
