use crate::config::{
    exe_dir, load_settings, save_settings, settings_path, status_path, DisplaySettings,
    FourDigitSource, TwoDigitSource,
};
use crate::hid::{build_wire_packet, format_hex_prefix, HidDevice, TARGET_PID, TARGET_VID};
use crate::sensors::{SensorHub, SensorMetrics};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const WM_APP_SNAPSHOT: u32 = 0x8001; // WM_APP + 1
pub const WM_APP_SETTINGS_RELOADED: u32 = 0x8002; // WM_APP + 2

#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct TelemetrySnapshot {
    pub metrics: SensorMetrics,
    pub device_connected: bool,
    pub write_ok: bool,
    pub last_win32_err: u32,
    pub sent_top: i32,
    pub sent_bottom_left: i32,
    pub sent_bottom_right: i32,
    pub hex_packet: String,
    pub cycle_step: usize,
    pub conflict: bool,
    pub tx_ok_count: u64,
    pub tx_err_count: u64,
    pub overheat_alert: bool,
    pub segment_test_active: bool,
}

pub struct SharedState {
    pub settings: DisplaySettings,
    pub latest: TelemetrySnapshot,
    pub ui_hwnd: isize,
    pub segment_test_until: Option<Instant>,
    pub last_self_write: Option<SystemTime>,
}

pub struct WorkerController {
    pub state: Arc<Mutex<SharedState>>,
    pub wake: Arc<Condvar>,
    pub stop: Arc<AtomicBool>,
}

impl WorkerController {
    pub fn get_settings(&self) -> DisplaySettings {
        self.state.lock().unwrap().settings.clone()
    }

    pub fn update_settings(&self, mut updated: DisplaySettings) {
        updated.refresh_ms = updated.refresh_ms.clamp(500, 2000);
        updated.cycle_secs = updated.cycle_secs.clamp(2, 10);
        save_settings(&updated);
        let mtime = fs::metadata(settings_path()).and_then(|m| m.modified()).ok();
        {
            let mut guard = self.state.lock().unwrap();
            guard.settings = updated;
            guard.last_self_write = mtime;
        }
        self.wake.notify_one();
    }

    pub fn trigger_segment_test(&self) {
        {
            let mut guard = self.state.lock().unwrap();
            guard.segment_test_until = Some(Instant::now() + Duration::from_secs(4));
        }
        self.wake.notify_one();
    }

    pub fn set_ui_hwnd(&self, hwnd: isize) {
        self.state.lock().unwrap().ui_hwnd = hwnd;
    }

    pub fn get_snapshot(&self) -> TelemetrySnapshot {
        self.state.lock().unwrap().latest.clone()
    }

    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.wake.notify_all();
    }
}

pub fn eval_two_digit(
    src: TwoDigitSource,
    m: &SensorMetrics,
    custom_val: u8,
    fahrenheit: bool,
    cycle_step: usize,
) -> i32 {
    let raw = match src {
        TwoDigitSource::CpuTemp => m.cpu_temp_c,
        TwoDigitSource::GpuCoreTemp => m.gpu_temp_c,
        TwoDigitSource::GpuVramTemp => m.gpu_vram_c,
        TwoDigitSource::GpuHotSpotTemp => m.gpu_hotspot_c,
        TwoDigitSource::GpuMaxTemp => m.gpu_temp_c.max(m.gpu_vram_c).max(m.gpu_hotspot_c),
        TwoDigitSource::CpuUsagePct => m.cpu_load_pct,
        TwoDigitSource::GpuUsagePct => m.gpu_load_pct,
        TwoDigitSource::GpuVramPct => m.gpu_vram_pct,
        TwoDigitSource::RamUsagePct => m.ram_load_pct,
        TwoDigitSource::RamUsedGb => m.ram_used_gb,
        TwoDigitSource::RamFreeGb => m.ram_free_gb,
        TwoDigitSource::GpuVramUsedGb => m.gpu_vram_used_gb,
        TwoDigitSource::CpuPowerW => m.cpu_power_w,
        TwoDigitSource::NetDownMbps => m.net_down_mbps.clamp(0, 99),
        TwoDigitSource::NetUpMbps => m.net_up_mbps.clamp(0, 99),
        TwoDigitSource::UptimeHours => m.uptime_hours.clamp(0, 99),
        TwoDigitSource::AutoCycleTemps => match cycle_step % 3 {
            0 => m.gpu_temp_c,
            1 => m.gpu_vram_c,
            _ => m.cpu_temp_c,
        },
        TwoDigitSource::AutoCycleGpu => match cycle_step % 3 {
            0 => m.gpu_temp_c,
            1 => m.gpu_vram_c,
            _ => m.gpu_hotspot_c,
        },
        TwoDigitSource::AutoCycleUsage => match cycle_step % 3 {
            0 => m.cpu_load_pct,
            1 => m.gpu_load_pct,
            _ => m.ram_load_pct,
        },
        TwoDigitSource::Custom => custom_val as i32,
        TwoDigitSource::Off => 0,
    };

    if fahrenheit && src.is_temperature() && src != TwoDigitSource::Off {
        ((raw as f64) * 9.0 / 5.0 + 32.0).round() as i32
    } else {
        raw
    }
}

pub fn eval_four_digit(
    src: FourDigitSource,
    m: &SensorMetrics,
    custom_val: u16,
    cycle_step: usize,
) -> i32 {
    match src {
        FourDigitSource::RamMhz => m.ram_mhz,
        FourDigitSource::CpuMhz => m.cpu_mhz,
        FourDigitSource::GpuCoreMhz => m.gpu_mhz,
        FourDigitSource::GpuVramMhz => m.gpu_vram_mhz,
        FourDigitSource::GpuPowerW => m.gpu_power_w,
        FourDigitSource::CpuPowerW => m.cpu_power_w,
        FourDigitSource::RamUsedMb => m.ram_used_mb.clamp(0, 9999),
        FourDigitSource::NetDownMbps => m.net_down_mbps.clamp(0, 9999),
        FourDigitSource::NetUpMbps => m.net_up_mbps.clamp(0, 9999),
        FourDigitSource::ClockTime => m.clock_hhmm.clamp(0, 2359),
        FourDigitSource::UptimeMins => m.uptime_mins.clamp(0, 9999),
        FourDigitSource::AutoCycleClocks => match cycle_step % 3 {
            0 => m.ram_mhz,
            1 => m.cpu_mhz,
            _ => m.gpu_power_w,
        },
        FourDigitSource::Custom => custom_val as i32,
        FourDigitSource::Off => 0,
    }
}

pub fn spawn_worker(initial_settings: DisplaySettings) -> Arc<WorkerController> {
    let mtime = fs::metadata(settings_path()).and_then(|m| m.modified()).ok();
    let ctrl = Arc::new(WorkerController {
        state: Arc::new(Mutex::new(SharedState {
            settings: initial_settings,
            latest: TelemetrySnapshot::default(),
            ui_hwnd: 0,
            segment_test_until: None,
            last_self_write: mtime,
        })),
        wake: Arc::new(Condvar::new()),
        stop: Arc::new(AtomicBool::new(false)),
    });

    let thread_ctrl = Arc::clone(&ctrl);
    std::thread::Builder::new()
        .name("u600-worker".into())
        .spawn(move || run_worker_loop(thread_ctrl))
        .expect("failed to spawn worker thread");

    ctrl
}

fn is_process_running(name_lower: &str) -> bool {
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap as isize == -1 {
            return false;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = false;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let exe = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                if exe == name_lower {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        windows_sys::Win32::Foundation::CloseHandle(snap);
        found
    }
}

fn run_worker_loop(ctrl: Arc<WorkerController>) {
    let mut hub = SensorHub::new();
    let mut hid: Option<HidDevice> = None;
    let start_time = Instant::now();
    let mut tick = 0u64;
    let mut conflict = false;
    let mut tx_ok_count = 0u64;
    let mut tx_err_count = 0u64;

    while !ctrl.stop.load(Ordering::Relaxed) {
        // Hot-reload settings.json if edited externally
        if tick % 2 == 1 {
            if let Ok(mtime) = fs::metadata(settings_path()).and_then(|m| m.modified()) {
                let (changed, hwnd) = {
                    let mut guard = ctrl.state.lock().unwrap();
                    let changed = guard.last_self_write.map(|t| t != mtime).unwrap_or(true);
                    if changed {
                        guard.settings = load_settings();
                        guard.last_self_write = Some(mtime);
                    }
                    (changed, guard.ui_hwnd)
                };
                if changed && hwnd != 0 {
                    unsafe {
                        PostMessageW(hwnd as HWND, WM_APP_SETTINGS_RELOADED, 0, 0);
                    }
                }
            }
        }

        if tick % 5 == 0 {
            conflict = is_process_running("soeyismg.exe");
        }
        if hid.is_none() {
            hid = HidDevice::open(TARGET_VID, TARGET_PID);
        }

        let metrics = hub.sample();
        let (cfg, test_active) = {
            let mut guard = ctrl.state.lock().unwrap();
            let active = guard
                .segment_test_until
                .map(|until| Instant::now() < until)
                .unwrap_or(false);
            if !active {
                guard.segment_test_until = None;
            }
            (guard.settings.clone(), active)
        };

        let cycle_secs = cfg.cycle_secs.clamp(2, 10) as u64;
        let cycle_step = (start_time.elapsed().as_secs() / cycle_secs) as usize;

        let overheat_alert = cfg.alert_temp_c > 0
            && (metrics.cpu_temp_c >= cfg.alert_temp_c as i32
                || metrics.gpu_temp_c >= cfg.alert_temp_c as i32
                || metrics.gpu_vram_c >= cfg.alert_temp_c as i32
                || metrics.gpu_hotspot_c >= cfg.alert_temp_c as i32);

        let blink_off = overheat_alert && (tick % 2 == 1) && !test_active;

        let (sent_top, sent_bl, sent_br) = if test_active {
            (88, 8888, 88)
        } else if !cfg.display_enabled || blink_off {
            (0, 0, 0)
        } else {
            (
                eval_two_digit(cfg.top_slot, &metrics, cfg.custom_top, cfg.fahrenheit, cycle_step)
                    .clamp(0, 99),
                eval_four_digit(
                    cfg.bottom_left_slot,
                    &metrics,
                    cfg.custom_bottom_left,
                    cycle_step,
                )
                .clamp(0, 9999),
                eval_two_digit(
                    cfg.bottom_right_slot,
                    &metrics,
                    cfg.custom_bottom_right,
                    cfg.fahrenheit,
                    cycle_step,
                )
                .clamp(0, 99),
            )
        };

        let wire = build_wire_packet(
            &cfg,
            sent_top,
            sent_bl,
            sent_br,
            metrics.cpu_mhz,
            metrics.cpu_power_w,
            metrics.gpu_power_w,
        );

        let connected = hid.is_some();
        let mut write_ok = false;
        let mut last_err = 0u32;

        if let Some(ref dev) = hid {
            match dev.write_report(&wire) {
                Ok(()) => {
                    write_ok = true;
                    tx_ok_count += 1;
                }
                Err(e) => {
                    last_err = e;
                    tx_err_count += 1;
                    hid = None;
                }
            }
        }

        let hex = format_hex_prefix(&wire);

        if tick == 0 || tick % 5 == 0 || !write_ok {
            let line = format!(
                "deviceFound={connected} writeOk={write_ok} err={last_err} top={sent_top} botLeft={sent_bl} botRight={sent_br} cpu={}C ram={}MHz/{}% gpu={}C vram={}C hot={}C hex={hex}\r\n",
                metrics.cpu_temp_c,
                metrics.ram_mhz,
                metrics.ram_load_pct,
                metrics.gpu_temp_c,
                metrics.gpu_vram_c,
                metrics.gpu_hotspot_c,
            );
            let _ = fs::write(status_path(), line);
        }

        let hwnd = {
            let mut guard = ctrl.state.lock().unwrap();
            guard.latest = TelemetrySnapshot {
                metrics,
                device_connected: connected,
                write_ok,
                last_win32_err: last_err,
                sent_top,
                sent_bottom_left: sent_bl,
                sent_bottom_right: sent_br,
                hex_packet: hex,
                cycle_step,
                conflict,
                tx_ok_count,
                tx_err_count,
                overheat_alert,
                segment_test_active: test_active,
            };
            guard.ui_hwnd
        };

        if hwnd != 0 {
            unsafe {
                PostMessageW(hwnd as HWND, WM_APP_SNAPSHOT, 0, 0);
            }
        }

        tick += 1;

        let wait_ms = cfg.refresh_ms.clamp(500, 2000) as u64;
        let show_marker = exe_dir().join(".show");
        let mut remaining = wait_ms;
        while remaining > 0 && !ctrl.stop.load(Ordering::Relaxed) {
            if show_marker.exists() {
                let _ = fs::remove_file(&show_marker);
                if hwnd != 0 {
                    unsafe {
                        PostMessageW(hwnd as HWND, crate::ui::get_bring_to_front_msg(), 0, 0);
                    }
                }
            }
            let slice = remaining.min(200);
            let guard = ctrl.state.lock().unwrap();
            let (_guard, res) = ctrl.wake.wait_timeout(guard, Duration::from_millis(slice)).unwrap();
            if !res.timed_out() {
                break;
            }
            remaining = remaining.saturating_sub(slice);
        }
    }
}
