#![windows_subsystem = "windows"]

mod config;
mod hid;
mod sensors;
mod theme;
mod ui;
mod worker;

use config::{load_settings, probe_path};
use hid::{build_wire_packet, format_hex_prefix, HidDevice, TARGET_PID, TARGET_VID};
use sensors::SensorHub;
use std::fmt::Write as _;
use std::fs;
use std::ptr::null;
use std::time::Duration;
use ui::{get_bring_to_front_msg, run_ui};
use std::os::windows::process::CommandExt;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, FindWindowW, PostMessageW};
use worker::{eval_four_digit, eval_two_digit, spawn_worker};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn run_probe() {
    let mut hub = SensorHub::new();
    std::thread::sleep(Duration::from_millis(550));
    let m = hub.sample();
    let cfg = load_settings();

    let top = eval_two_digit(cfg.top_slot, &m, cfg.custom_top, cfg.fahrenheit, 0);
    let bl = eval_four_digit(cfg.bottom_left_slot, &m, cfg.custom_bottom_left, 0);
    let br = eval_two_digit(cfg.bottom_right_slot, &m, cfg.custom_bottom_right, cfg.fahrenheit, 0);
    let wire = build_wire_packet(&cfg, top, bl, br, m.cpu_mhz, m.cpu_power_w, m.gpu_power_w);

    let (hid_found, hid_write_ok, hid_err) = match HidDevice::open(TARGET_VID, TARGET_PID) {
        Some(dev) => match dev.write_report(&wire) {
            Ok(()) => (true, true, 0),
            Err(e) => (true, false, e),
        },
        None => (false, false, 0),
    };

    let mut report = String::new();
    let _ = writeln!(&mut report, "=== U600 RUST SENSOR PROBE ===");
    let _ = writeln!(&mut report, "cpu_name = {}", hub.diagnostics.cpu_name);
    let _ = writeln!(&mut report, "gpu_name = {}", hub.diagnostics.gpu_name);
    let _ = writeln!(&mut report, "smbios_ram_mhz = {}", hub.diagnostics.ram_mhz);
    let _ = writeln!(&mut report, "pawnio_msr = {}", hub.diagnostics.pawnio_msr_status);
    let _ = writeln!(&mut report, "pawnio_lpc = {}", hub.diagnostics.pawnio_lpc_status);
    let _ = writeln!(&mut report, "nvml = {}", hub.diagnostics.nvml_status);
    let _ = writeln!(&mut report, "nvapi = {}", hub.diagnostics.nvapi_status);
    let _ = writeln!(&mut report, "nvapi_raw_temps = {:?}", hub.diagnostics.nvapi_raw_temps);
    let _ = writeln!(&mut report, "--- Live Sample ---");
    let _ = writeln!(&mut report, "cpu_temp_c = {}", m.cpu_temp_c);
    let _ = writeln!(&mut report, "cpu_mhz = {}", m.cpu_mhz);
    let _ = writeln!(&mut report, "cpu_power_w = {}", m.cpu_power_w);
    let _ = writeln!(&mut report, "cpu_load_pct = {}", m.cpu_load_pct);
    let _ = writeln!(&mut report, "gpu_core_c = {}", m.gpu_temp_c);
    let _ = writeln!(&mut report, "gpu_hotspot_c = {}", m.gpu_hotspot_c);
    let _ = writeln!(&mut report, "gpu_vram_c = {}", m.gpu_vram_c);
    let _ = writeln!(&mut report, "gpu_load_pct = {}", m.gpu_load_pct);
    let _ = writeln!(&mut report, "gpu_mhz = {}", m.gpu_mhz);
    let _ = writeln!(&mut report, "gpu_vram_mhz = {}", m.gpu_vram_mhz);
    let _ = writeln!(&mut report, "gpu_power_w = {}", m.gpu_power_w);
    let _ = writeln!(&mut report, "gpu_vram_gb = {} / {} GB ({}%)", m.gpu_vram_used_gb, m.gpu_vram_total_gb, m.gpu_vram_pct);
    let _ = writeln!(&mut report, "ram_mhz = {}", m.ram_mhz);
    let _ = writeln!(&mut report, "ram_load_pct = {}", m.ram_load_pct);
    let _ = writeln!(&mut report, "ram_used_gb = {} / {} GB ({} MB, {} GB free)", m.ram_used_gb, m.ram_total_gb, m.ram_used_mb, m.ram_free_gb);
    let _ = writeln!(&mut report, "net_down_mbps = {}, net_up_mbps = {}", m.net_down_mbps, m.net_up_mbps);
    let _ = writeln!(&mut report, "clock_hhmm = {:04}, uptime_mins = {}, uptime_hours = {}", m.clock_hhmm, m.uptime_mins, m.uptime_hours);
    let _ = writeln!(&mut report, "--- HID Write ---");
    let _ = writeln!(&mut report, "hid_found = {hid_found}");
    let _ = writeln!(&mut report, "hid_write_ok = {hid_write_ok}");
    let _ = writeln!(&mut report, "err = {hid_err}");
    let _ = writeln!(&mut report, "sent = ({top}, {bl}, {br}) hex = {}", format_hex_prefix(&wire));

    let _ = fs::write(probe_path(), report);
}

fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elev: TOKEN_ELEVATION = std::mem::zeroed();
        let mut ret = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elev as *mut _ as *mut std::ffi::c_void,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret,
        );
        CloseHandle(token);
        ok != 0 && elev.TokenIsElevated != 0
    }
}

/// Finds the running instance's (possibly hidden) main window and asks it to show itself.
fn bring_existing_to_front(timeout_ms: u64) {
    let show_marker = config::exe_dir().join(".show");
    let _ = fs::write(&show_marker, b"1");

    let cls = wide("U600DisplayMainClass");
    let msg = get_bring_to_front_msg();
    let start = std::time::Instant::now();
    loop {
        let hwnd = unsafe { FindWindowW(cls.as_ptr(), null()) };
        if !hwnd.is_null() {
            unsafe {
                AllowSetForegroundWindow(u32::MAX);
                PostMessageW(hwnd, msg, 0, 0);
            }
            return;
        }
        if start.elapsed().as_millis() as u64 >= timeout_ms {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a.eq_ignore_ascii_case("--probe")) {
        run_probe();
        return;
    }

    let start_minimized = args.iter().any(|a| a.eq_ignore_ascii_case("--minimized"));

    let mutex_name = wide(r"Global\U600Display_Rust_SingleInstance");
    let mut mutex = unsafe { CreateMutexW(null(), 1, mutex_name.as_ptr()) };
    let last_err = unsafe { GetLastError() };
    // ERROR_ACCESS_DENIED (5) means an elevated instance owns the mutex and we are a
    // non-elevated launch (e.g. Desktop or pinned taskbar shortcut). Treat it like "already running"
    // so two writers never fight over the case display.
    let already_running = last_err == ERROR_ALREADY_EXISTS || (mutex.is_null() && last_err == 5);
    if already_running {
        if !mutex.is_null() {
            unsafe { CloseHandle(mutex); }
        }
        bring_existing_to_front(1500);
        return;
    }

    // Sensors (PawnIO CPU MSRs) need admin. If an elevated scheduled task exists, prefer starting it
    // and bringing its window forward; otherwise fall through so first-time users still get the GUI.
    if !is_elevated() {
        if !mutex.is_null() {
            unsafe { CloseHandle(mutex); }
            mutex = std::ptr::null_mut();
        }
        let task_ok = std::process::Command::new("schtasks.exe")
            .args(["/Run", "/TN", "U600Display"])
            .creation_flags(0x0800_0000)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if task_ok {
            bring_existing_to_front(8000);
            return;
        }
        mutex = unsafe { CreateMutexW(null(), 1, mutex_name.as_ptr()) };
    }

    let settings = load_settings();
    let ctrl = spawn_worker(settings);
    run_ui(ctrl.clone(), start_minimized);
    ctrl.shutdown();

    if !mutex.is_null() {
        unsafe { CloseHandle(mutex); }
    }
}
