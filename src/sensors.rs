use std::ffi::{c_void, CStr};
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use std::time::Instant;
use windows_sys::Win32::Foundation::{FILETIME, HANDLE, SYSTEMTIME};
use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::SystemInformation::{
    GetLocalTime, GetSystemFirmwareTable, GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows_sys::Win32::System::Threading::GetSystemTimes;

/// The signed PawnIO `IntelMSR.bin` module is NOT bundled in this repository (licensing).
/// Place it next to the executable (see README) to enable CPU temp / clock / power.
fn load_intel_msr_blob() -> Result<Vec<u8>, String> {
    let path = crate::config::exe_dir().join("IntelMSR.bin");
    std::fs::read(&path).map_err(|_| format!("IntelMSR.bin not found next to the exe ({})", path.display()))
}

#[derive(Debug, Clone, Default)]
pub struct SensorMetrics {
    pub cpu_name: String,
    pub gpu_name: String,
    pub cpu_status: String,
    pub gpu_status: String,
    pub pawnio_ok: bool,
    pub gpu_ok: bool,
    pub cpu_temp_c: i32,
    pub cpu_mhz: i32,
    pub cpu_power_w: i32,
    pub cpu_load_pct: i32,
    pub gpu_temp_c: i32,
    pub gpu_hotspot_c: i32,
    pub gpu_vram_c: i32,
    pub gpu_load_pct: i32,
    pub gpu_mhz: i32,
    pub gpu_vram_mhz: i32,
    pub gpu_power_w: i32,
    pub gpu_vram_used_gb: i32,
    pub gpu_vram_total_gb: i32,
    pub gpu_vram_pct: i32,
    pub ram_mhz: i32,
    pub ram_load_pct: i32,
    pub ram_used_gb: i32,
    pub ram_free_gb: i32,
    pub ram_used_mb: i32,
    pub ram_total_gb: i32,
    pub net_down_mbps: i32,
    pub net_up_mbps: i32,
    pub uptime_mins: i32,
    pub uptime_hours: i32,
    pub clock_hhmm: i32,
}

#[derive(Debug, Clone)]
pub struct ProbeDiagnostics {
    pub cpu_name: String,
    pub gpu_name: String,
    pub ram_mhz: i32,
    pub pawnio_msr_status: String,
    pub pawnio_lpc_status: String,
    pub nvml_status: String,
    pub nvapi_status: String,
    pub nvapi_raw_temps: Vec<(usize, f32)>,
}

fn wide_literal(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        hkey: usize,
        lp_sub_key: *const u16,
        lp_value: *const u16,
        dw_flags: u32,
        pdw_type: *mut u32,
        pv_data: *mut c_void,
        pcb_data: *mut u32,
    ) -> i32;
}

fn read_cpu_name() -> String {
    const HKEY_LOCAL_MACHINE: usize = 0x8000_0002;
    const RRF_RT_REG_SZ: u32 = 0x0000_0002;
    let subkey = wide_literal(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0");
    let value = wide_literal("ProcessorNameString");
    let mut buf = [0u16; 128];
    let mut size = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr() as *mut c_void,
            &mut size,
        )
    };
    if rc != 0 || size < 2 {
        return "CPU".into();
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let raw = String::from_utf16_lossy(&buf[..len]);
    let mut clean = raw
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace(" CPU", "")
        .trim()
        .to_string();
    if let Some(at_idx) = clean.find(" @") {
        clean.truncate(at_idx);
    }
    while clean.contains("  ") {
        clean = clean.replace("  ", " ");
    }
    if clean.is_empty() {
        "CPU".into()
    } else {
        clean
    }
}

fn read_smbios_ram_mhz() -> i32 {
    unsafe {
        let sig = u32::from_be_bytes(*b"RSMB");
        let needed = GetSystemFirmwareTable(sig, 0, null_mut(), 0);
        if needed < 12 {
            return 0;
        }
        let mut buf = vec![0u8; needed as usize];
        let got = GetSystemFirmwareTable(sig, 0, buf.as_mut_ptr(), needed);
        if got < 12 {
            return 0;
        }
        let data_len = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]) as usize;
        let end = (8 + data_len).min(got as usize);
        let mut i = 8usize;
        let mut max_mhz = 0i32;

        while i + 4 <= end {
            let rec_type = buf[i];
            let rec_len = buf[i + 1] as usize;
            if rec_len < 4 || i + rec_len > end {
                break;
            }
            if rec_type == 17 {
                // Type 17 Memory Device: size @ 0x0C, Speed @ 0x15, ConfiguredMemoryClockSpeed @ 0x20
                let size_field = if rec_len >= 0x0E {
                    u16::from_le_bytes([buf[i + 0x0C], buf[i + 0x0D]])
                } else {
                    0
                };
                if size_field != 0 && size_field != 0xFFFF {
                    let mut speed = 0i32;
                    if rec_len >= 0x22 {
                        let cfg_clk = u16::from_le_bytes([buf[i + 0x20], buf[i + 0x21]]) as i32;
                        if cfg_clk > 0 && cfg_clk < 0xFFFF {
                            speed = cfg_clk;
                        }
                    }
                    if speed == 0 && rec_len >= 0x17 {
                        let std_clk = u16::from_le_bytes([buf[i + 0x15], buf[i + 0x16]]) as i32;
                        if std_clk > 0 && std_clk < 0xFFFF {
                            speed = std_clk;
                        }
                    }
                    if speed > max_mhz {
                        max_mhz = speed;
                    }
                }
            } else if rec_type == 127 {
                break;
            }

            // Advance past formatted area and unformatted double-null string table.
            let mut j = i + rec_len;
            while j + 1 < end {
                if buf[j] == 0 && buf[j + 1] == 0 {
                    j += 2;
                    break;
                }
                j += 1;
            }
            if j == i + rec_len {
                break;
            }
            i = j;
        }
        max_mhz
    }
}

type FnPawnOpen = unsafe extern "system" fn(*mut HANDLE) -> i32;
type FnPawnLoad = unsafe extern "system" fn(HANDLE, *const u8, usize) -> i32;
type FnPawnExec = unsafe extern "system" fn(
    HANDLE,
    *const i8,
    *const u64,
    usize,
    *mut u64,
    usize,
    *mut usize,
) -> i32;
type FnPawnClose = unsafe extern "system" fn(HANDLE) -> i32;

struct PawnIoLib {
    open: FnPawnOpen,
    load: FnPawnLoad,
    execute: FnPawnExec,
    close: FnPawnClose,
}

impl PawnIoLib {
    fn load_dll() -> Option<Self> {
        unsafe {
            let path = wide_literal(r"C:\Program Files\PawnIO\PawnIOLib.dll");
            let hmod = LoadLibraryW(path.as_ptr());
            if hmod.is_null() {
                return None;
            }
            let open = GetProcAddress(hmod, b"pawnio_open\0".as_ptr())?;
            let load = GetProcAddress(hmod, b"pawnio_load\0".as_ptr())?;
            let execute = GetProcAddress(hmod, b"pawnio_execute\0".as_ptr())?;
            let close = GetProcAddress(hmod, b"pawnio_close\0".as_ptr())?;
            Some(Self {
                open: std::mem::transmute(open),
                load: std::mem::transmute(load),
                execute: std::mem::transmute(execute),
                close: std::mem::transmute(close),
            })
        }
    }

    fn open_blob(&self, blob: &[u8]) -> Result<HANDLE, i32> {
        unsafe {
            let mut handle: HANDLE = null_mut();
            let hr = (self.open)(&mut handle);
            if hr < 0 || handle.is_null() {
                return Err(hr);
            }
            let hr2 = (self.load)(handle, blob.as_ptr(), blob.len());
            if hr2 < 0 {
                (self.close)(handle);
                return Err(hr2);
            }
            Ok(handle)
        }
    }

    fn exec(&self, handle: HANDLE, name: &CStr, input: &[u64], output: &mut [u64]) -> Result<usize, i32> {
        unsafe {
            let mut ret_size = 0usize;
            let hr = (self.execute)(
                handle,
                name.as_ptr(),
                input.as_ptr(),
                input.len(),
                output.as_mut_ptr(),
                output.len(),
                &mut ret_size,
            );
            if hr < 0 {
                Err(hr)
            } else {
                Ok(ret_size)
            }
        }
    }
}

struct IntelCpuReader {
    lib: *const PawnIoLib,
    handle: HANDLE,
    tj_max: i32,
    energy_unit: f64,
    prev_energy: Option<(u32, Instant)>,
    last_power_w: i32,
}

impl IntelCpuReader {
    fn open(lib: &PawnIoLib) -> Result<Self, String> {
        let handle = lib
            .open_blob(&load_intel_msr_blob()?)
            .map_err(|hr| format!("pawnio_load(IntelMSR) failed hr=0x{hr:08X}"))?;

        let mut reader = Self {
            lib: lib as *const PawnIoLib,
            handle,
            tj_max: 100,
            energy_unit: 0.00006103515625,
            prev_energy: None,
            last_power_w: 0,
        };

        if let Ok(val) = reader.read_msr(0x1A2) {
            let tj = ((val >> 16) & 0xFF) as i32;
            if (50..=125).contains(&tj) {
                reader.tj_max = tj;
            }
        }
        if let Ok(val) = reader.read_msr(0x606) {
            let e_exp = ((val >> 8) & 0x1F) as i32;
            reader.energy_unit = 0.5_f64.powi(e_exp);
        }
        if let Ok(val) = reader.read_msr(0x611) {
            reader.prev_energy = Some(((val & 0xFFFF_FFFF) as u32, Instant::now()));
        }

        Ok(reader)
    }

    fn read_msr(&self, msr: u32) -> Result<u64, i32> {
        let mut out = [0u64; 1];
        let fn_name = unsafe { CStr::from_bytes_with_nul_unchecked(b"ioctl_read_msr\0") };
        unsafe { &*self.lib }.exec(self.handle, fn_name, &[msr as u64], &mut out)?;
        Ok(out[0])
    }

    fn sample(&mut self) -> (i32, i32, i32) {
        let mut temp_c = 0i32;
        if let Ok(pkg) = self.read_msr(0x1B1) {
            if (pkg & (1 << 31)) != 0 {
                let dts = ((pkg >> 16) & 0x7F) as i32;
                temp_c = (self.tj_max - dts).clamp(0, 125);
            }
        }
        if temp_c == 0 {
            if let Ok(core0) = self.read_msr(0x19C) {
                if (core0 & (1 << 31)) != 0 {
                    let dts = ((core0 >> 16) & 0x7F) as i32;
                    temp_c = (self.tj_max - dts).clamp(0, 125);
                }
            }
        }

        let mut cpu_mhz = 0i32;
        if let Ok(perf) = self.read_msr(0x198) {
            let ratio = ((perf >> 8) & 0xFF) as i32;
            if ratio > 0 && ratio < 100 {
                cpu_mhz = ratio * 100;
            }
        }

        if let Ok(energy) = self.read_msr(0x611) {
            let cur = (energy & 0xFFFF_FFFF) as u32;
            let now = Instant::now();
            if let Some((prev, prev_t)) = self.prev_energy {
                let dt = now.duration_since(prev_t).as_secs_f64();
                if dt >= 0.05 {
                    let delta = cur.wrapping_sub(prev) as f64;
                    let watts = (delta * self.energy_unit) / dt;
                    if watts >= 0.0 && watts < 500.0 {
                        self.last_power_w = watts.round() as i32;
                    }
                    self.prev_energy = Some((cur, now));
                }
            } else {
                self.prev_energy = Some((cur, now));
            }
        }

        (temp_c, cpu_mhz, self.last_power_w)
    }
}

impl Drop for IntelCpuReader {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { ((*self.lib).close)(self.handle); }
        }
    }
}

// NVML bindings
#[repr(C)]
#[derive(Default)]
struct NvmlUtilization {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
#[derive(Default)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

type FnNvmlInit = unsafe extern "C" fn() -> i32;
type FnNvmlShutdown = unsafe extern "C" fn() -> i32;
type FnNvmlGetHandle = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type FnNvmlGetName = unsafe extern "C" fn(*mut c_void, *mut u8, u32) -> i32;
type FnNvmlGetTemp = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
type FnNvmlGetClock = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
type FnNvmlGetPower = unsafe extern "C" fn(*mut c_void, *mut u32) -> i32;
type FnNvmlGetUtil = unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> i32;
type FnNvmlGetMem = unsafe extern "C" fn(*mut c_void, *mut NvmlMemory) -> i32;

struct NvmlReader {
    dev: *mut c_void,
    name: String,
    total_vram_gb: i32,
    shutdown: FnNvmlShutdown,
    get_temp: FnNvmlGetTemp,
    get_clock: FnNvmlGetClock,
    get_power: FnNvmlGetPower,
    get_util: FnNvmlGetUtil,
    get_mem: FnNvmlGetMem,
}

unsafe impl Send for NvmlReader {}

impl NvmlReader {
    fn open() -> Result<Self, String> {
        unsafe {
            let name = wide_literal("nvml.dll");
            let h = LoadLibraryW(name.as_ptr());
            if h.is_null() {
                return Err("nvml.dll not found".into());
            }
            let init: FnNvmlInit = std::mem::transmute(
                GetProcAddress(h, b"nvmlInit_v2\0".as_ptr()).ok_or("missing nvmlInit_v2")?,
            );
            let shutdown: FnNvmlShutdown = std::mem::transmute(
                GetProcAddress(h, b"nvmlShutdown\0".as_ptr()).ok_or("missing nvmlShutdown")?,
            );
            let get_handle: FnNvmlGetHandle = std::mem::transmute(
                GetProcAddress(h, b"nvmlDeviceGetHandleByIndex_v2\0".as_ptr())
                    .ok_or("missing nvmlDeviceGetHandleByIndex_v2")?,
            );
            let get_name: Option<FnNvmlGetName> =
                GetProcAddress(h, b"nvmlDeviceGetName\0".as_ptr()).map(|p| std::mem::transmute(p));
            let get_temp: FnNvmlGetTemp = std::mem::transmute(
                GetProcAddress(h, b"nvmlDeviceGetTemperature\0".as_ptr())
                    .ok_or("missing nvmlDeviceGetTemperature")?,
            );
            let get_clock: FnNvmlGetClock = std::mem::transmute(
                GetProcAddress(h, b"nvmlDeviceGetClockInfo\0".as_ptr())
                    .ok_or("missing nvmlDeviceGetClockInfo")?,
            );
            let get_power: FnNvmlGetPower = std::mem::transmute(
                GetProcAddress(h, b"nvmlDeviceGetPowerUsage\0".as_ptr())
                    .ok_or("missing nvmlDeviceGetPowerUsage")?,
            );
            let get_util: FnNvmlGetUtil = std::mem::transmute(
                GetProcAddress(h, b"nvmlDeviceGetUtilizationRates\0".as_ptr())
                    .ok_or("missing nvmlDeviceGetUtilizationRates")?,
            );
            let get_mem: FnNvmlGetMem = std::mem::transmute(
                GetProcAddress(h, b"nvmlDeviceGetMemoryInfo\0".as_ptr())
                    .ok_or("missing nvmlDeviceGetMemoryInfo")?,
            );

            let rc = init();
            if rc != 0 {
                return Err(format!("nvmlInit_v2 returned {rc}"));
            }
            let mut dev = null_mut();
            let rc2 = get_handle(0, &mut dev);
            if rc2 != 0 || dev.is_null() {
                shutdown();
                return Err(format!("nvmlDeviceGetHandleByIndex_v2 returned {rc2}"));
            }

            let mut gpu_name = String::from("NVIDIA GPU");
            if let Some(f) = get_name {
                let mut nbuf = [0u8; 96];
                if f(dev, nbuf.as_mut_ptr(), nbuf.len() as u32) == 0 {
                    let nlen = nbuf.iter().position(|&c| c == 0).unwrap_or(nbuf.len());
                    let s = String::from_utf8_lossy(&nbuf[..nlen])
                        .replace("NVIDIA GeForce ", "")
                        .trim()
                        .to_string();
                    if !s.is_empty() {
                        gpu_name = s;
                    }
                }
            }

            let mut mem = NvmlMemory::default();
            (get_mem)(dev, &mut mem);
            let total_vram_gb = ((mem.total as f64) / (1024.0 * 1024.0 * 1024.0)).round() as i32;

            Ok(Self {
                dev,
                name: gpu_name,
                total_vram_gb,
                shutdown,
                get_temp,
                get_clock,
                get_power,
                get_util,
                get_mem,
            })
        }
    }

    fn sample(&self) -> (i32, i32, i32, i32, i32, i32, i32) {
        unsafe {
            let mut core_t = 0u32;
            (self.get_temp)(self.dev, 0, &mut core_t);

            let mut gfx_clk = 0u32;
            (self.get_clock)(self.dev, 0, &mut gfx_clk);

            let mut mem_clk = 0u32;
            (self.get_clock)(self.dev, 2, &mut mem_clk);

            let mut power_mw = 0u32;
            (self.get_power)(self.dev, &mut power_mw);

            let mut util = NvmlUtilization::default();
            (self.get_util)(self.dev, &mut util);

            let mut mem = NvmlMemory::default();
            (self.get_mem)(self.dev, &mut mem);
            let vram_used_gb = ((mem.used as f64) / (1024.0 * 1024.0 * 1024.0)).round() as i32;
            let vram_pct = if mem.total > 0 {
                (((mem.used as f64) / (mem.total as f64)) * 100.0).round().clamp(0.0, 100.0) as i32
            } else {
                0
            };

            (
                core_t as i32,
                util.gpu as i32,
                gfx_clk as i32,
                mem_clk as i32,
                (power_mw as f64 / 1000.0).round() as i32,
                vram_used_gb,
                vram_pct,
            )
        }
    }
}

impl Drop for NvmlReader {
    fn drop(&mut self) {
        unsafe {
            (self.shutdown)();
        }
    }
}

// NVAPI bindings for GDDR6X VRAM Junction + Hot Spot (168-byte layout, Version = 0x000200A8)
#[repr(C)]
struct NvThermalSensors {
    version: u32,
    mask: u32,
    unknown: [i32; 8],
    temperatures: [i32; 32],
}

type FnNvApiQuery = unsafe extern "C" fn(u32) -> *const c_void;
type FnNvApiInit = unsafe extern "C" fn() -> i32;
type FnNvApiEnumGpus = unsafe extern "C" fn(*mut *mut c_void, *mut u32) -> i32;
type FnNvApiThermalSensors = unsafe extern "C" fn(*mut c_void, *mut NvThermalSensors) -> i32;

struct NvApiReader {
    gpu_handle: *mut c_void,
    thermal_sensors: FnNvApiThermalSensors,
    struct_ver: u32,
    valid_mask: u32,
    hotspot_idx: Option<usize>,
    vram_idx: Option<usize>,
}

unsafe impl Send for NvApiReader {}

impl NvApiReader {
    fn open() -> Result<(Self, Vec<(usize, f32)>), String> {
        unsafe {
            let dll = wide_literal("nvapi64.dll");
            let h = LoadLibraryW(dll.as_ptr());
            if h.is_null() {
                return Err("nvapi64.dll not found".into());
            }
            let query_ptr = GetProcAddress(h, b"nvapi_QueryInterface\0".as_ptr())
                .ok_or("missing nvapi_QueryInterface")?;
            let query: FnNvApiQuery = std::mem::transmute(query_ptr);

            let init_ptr = query(0x0150E828);
            let enum_ptr = query(0xE5AC921F);
            let therm_ptr = query(0x65FE3AAD);
            if init_ptr.is_null() || enum_ptr.is_null() || therm_ptr.is_null() {
                return Err(format!(
                    "missing NvAPI function IDs (init={} enum={} therm={})",
                    !init_ptr.is_null(),
                    !enum_ptr.is_null(),
                    !therm_ptr.is_null()
                ));
            }

            let init: FnNvApiInit = std::mem::transmute(init_ptr);
            let enum_gpus: FnNvApiEnumGpus = std::mem::transmute(enum_ptr);
            let thermal_sensors: FnNvApiThermalSensors = std::mem::transmute(therm_ptr);

            let rc = init();
            if rc != 0 {
                return Err(format!("NvAPI_Initialize failed rc={rc}"));
            }

            let mut handles = [null_mut(); 64];
            let mut count = 0u32;
            let rc2 = enum_gpus(handles.as_mut_ptr(), &mut count);
            if rc2 != 0 || count == 0 || handles[0].is_null() {
                return Err(format!("NvAPI_EnumPhysicalGPUs failed rc={rc2} count={count}"));
            }

            let mut chosen_ver = 0u32;
            let mut valid_mask = 0u32;
            let mut last_err = 0i32;

            for v in [2u32, 1u32] {
                let ver = (size_of::<NvThermalSensors>() as u32) | (v << 16);
                let mut probe_mask = 0u32;
                for bit in 0..32u32 {
                    let mut s: NvThermalSensors = zeroed();
                    s.version = ver;
                    s.mask = 1u32 << bit;
                    let rc_s = thermal_sensors(handles[0], &mut s);
                    if rc_s == 0 {
                        probe_mask |= 1u32 << bit;
                    } else if bit == 0 {
                        last_err = rc_s;
                    }
                }
                if probe_mask != 0 {
                    chosen_ver = ver;
                    valid_mask = probe_mask;
                    break;
                }
            }

            if chosen_ver == 0 || valid_mask == 0 {
                return Err(format!(
                    "NvAPI_GPU_ThermalGetSensors rejected 168-byte struct (bit0 rc={last_err})"
                ));
            }

            let mut s: NvThermalSensors = zeroed();
            s.version = chosen_ver;
            s.mask = valid_mask;
            let rc_full = thermal_sensors(handles[0], &mut s);
            if rc_full != 0 {
                return Err(format!("NvAPI_GPU_ThermalGetSensors full call failed rc={rc_full}"));
            }

            let mut raw_temps = Vec::new();
            for (idx, &val) in s.temperatures.iter().enumerate() {
                let deg = val as f32 / 256.0;
                if deg > 0.0 && deg < 140.0 {
                    raw_temps.push((idx, deg));
                }
            }

            // On GA102 Ampere (RTX 3090): idx 0=Core, idx 1=Hot Spot, idx 9=GDDR6X Memory Junction.
            let hotspot_idx = if raw_temps.iter().any(|(i, _)| *i == 1) {
                Some(1)
            } else {
                None
            };
            let vram_idx = if raw_temps.iter().any(|(i, _)| *i == 9) {
                Some(9)
            } else if raw_temps.iter().any(|(i, _)| *i == 7) {
                Some(7)
            } else {
                raw_temps.iter().find(|(i, _)| *i >= 2).map(|(i, _)| *i)
            };

            Ok((
                Self {
                    gpu_handle: handles[0],
                    thermal_sensors,
                    struct_ver: chosen_ver,
                    valid_mask,
                    hotspot_idx,
                    vram_idx,
                },
                raw_temps,
            ))
        }
    }

    fn sample(&self) -> (i32, i32) {
        if self.valid_mask == 0 || self.struct_ver == 0 {
            return (0, 0);
        }
        unsafe {
            let mut s: NvThermalSensors = zeroed();
            s.version = self.struct_ver;
            s.mask = self.valid_mask;
            if (self.thermal_sensors)(self.gpu_handle, &mut s) != 0 {
                return (0, 0);
            }
            let hotspot = self
                .hotspot_idx
                .map(|idx| (s.temperatures[idx] as f32 / 256.0).round() as i32)
                .unwrap_or(0);
            let vram = self
                .vram_idx
                .map(|idx| (s.temperatures[idx] as f32 / 256.0).round() as i32)
                .unwrap_or(0);
            (hotspot, vram)
        }
    }
}

pub struct SensorHub {
    cpu_name: String,
    gpu_name: String,
    gpu_vram_total_gb: i32,
    ram_mhz: i32,
    _pawnio_lib: Option<Box<PawnIoLib>>,
    intel_cpu: Option<IntelCpuReader>,
    nvml: Option<NvmlReader>,
    nvapi: Option<NvApiReader>,
    prev_cpu_times: Option<(u64, u64, u64)>,
    prev_net: Option<(u64, u64, Instant)>,
    last_gpu_retry: Instant,
    pub diagnostics: ProbeDiagnostics,
}

impl SensorHub {
    pub fn new() -> Self {
        let cpu_name = read_cpu_name();
        let ram_mhz = read_smbios_ram_mhz();

        let pawnio_box = PawnIoLib::load_dll().map(Box::new);
        let (intel_cpu, msr_status) = match pawnio_box.as_ref() {
            Some(lib) => match IntelCpuReader::open(lib) {
                Ok(r) => {
                    let msg = format!("OK (TjMax={} EnergyUnit={:.6})", r.tj_max, r.energy_unit);
                    (Some(r), msg)
                }
                Err(e) => (None, e),
            },
            None => (None, "PawnIOLib.dll missing".into()),
        };

        let lpc_status = "Skipped (prevents SuperIO contention with FanControl)".into();

        let (nvml, nvml_status) = match NvmlReader::open() {
            Ok(r) => (Some(r), "OK".into()),
            Err(e) => (None, e),
        };

        let gpu_name = nvml
            .as_ref()
            .map(|n| n.name.clone())
            .unwrap_or_else(|| "NVIDIA GPU (not found)".into());
        let gpu_vram_total_gb = nvml.as_ref().map(|n| n.total_vram_gb).unwrap_or(0);

        let (nvapi, nvapi_status, nvapi_raw_temps) = match NvApiReader::open() {
            Ok((r, raw)) => {
                let msg = format!(
                    "OK (mask=0x{:08X} hot={:?} vram={:?})",
                    r.valid_mask, r.hotspot_idx, r.vram_idx
                );
                (Some(r), msg, raw)
            }
            Err(e) => (None, e, Vec::new()),
        };

        let mut hub = Self {
            cpu_name: cpu_name.clone(),
            gpu_name: gpu_name.clone(),
            gpu_vram_total_gb,
            ram_mhz,
            _pawnio_lib: pawnio_box,
            intel_cpu,
            nvml,
            nvapi,
            prev_cpu_times: Self::read_cpu_times(),
            prev_net: Self::read_net_octets().map(|(rx, tx)| (rx, tx, Instant::now())),
            last_gpu_retry: Instant::now(),
            diagnostics: ProbeDiagnostics {
                cpu_name,
                gpu_name,
                ram_mhz,
                pawnio_msr_status: msr_status,
                pawnio_lpc_status: lpc_status,
                nvml_status,
                nvapi_status,
                nvapi_raw_temps,
            },
        };
        // Prime initial reads
        let _ = hub.sample();
        hub
    }

    fn read_cpu_times() -> Option<(u64, u64, u64)> {
        unsafe {
            let mut idle: FILETIME = zeroed();
            let mut kernel: FILETIME = zeroed();
            let mut user: FILETIME = zeroed();
            if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
                return None;
            }
            let to_u64 = |ft: FILETIME| ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
            Some((to_u64(idle), to_u64(kernel), to_u64(user)))
        }
    }

    fn read_net_octets() -> Option<(u64, u64)> {
        unsafe {
            let mut table: *mut MIB_IF_TABLE2 = null_mut();
            if GetIfTable2(&mut table) != 0 || table.is_null() {
                return None;
            }
            let num = (*table).NumEntries as usize;
            let rows = std::slice::from_raw_parts((*table).Table.as_ptr() as *const MIB_IF_ROW2, num);
            let mut rx_total = 0u64;
            let mut tx_total = 0u64;
            for r in rows {
                // IF_TYPE_ETHERNET_CSMACD = 6, IF_TYPE_IEEE80211 = 71, hardware interface bit (bit 0 of InterfaceAndOperStatusFlags)
                let is_hw = (r.InterfaceAndOperStatusFlags._bitfield & 1) != 0;
                if is_hw && r.OperStatus == IfOperStatusUp && (r.Type == 6 || r.Type == 71) {
                    rx_total = rx_total.saturating_add(r.InOctets);
                    tx_total = tx_total.saturating_add(r.OutOctets);
                }
            }
            FreeMibTable(table as *const c_void);
            Some((rx_total, tx_total))
        }
    }

    pub fn sample(&mut self) -> SensorMetrics {
        if self.nvml.is_none() && self.last_gpu_retry.elapsed().as_secs() >= 10 {
            self.last_gpu_retry = Instant::now();
            if let Ok(r) = NvmlReader::open() {
                self.gpu_name = r.name.clone();
                self.gpu_vram_total_gb = r.total_vram_gb;
                self.nvml = Some(r);
            }
            if self.nvapi.is_none() {
                if let Ok((r, _)) = NvApiReader::open() {
                    self.nvapi = Some(r);
                }
            }
        }

        let mut m = SensorMetrics {
            cpu_name: self.cpu_name.clone(),
            gpu_name: self.gpu_name.clone(),
            cpu_status: if self.intel_cpu.is_some() {
                "PawnIO Intel MSR OK".into()
            } else {
                "Needs Admin + PawnIO + IntelMSR.bin".into()
            },
            gpu_status: match (self.nvml.is_some(), self.nvapi.is_some()) {
                (true, true) => "NVML + NVAPI OK".into(),
                (true, false) => "NVML Only (No HotSpot/VRAM)".into(),
                _ => "NVIDIA GPU not found".into(),
            },
            pawnio_ok: self.intel_cpu.is_some(),
            gpu_ok: self.nvml.is_some(),
            gpu_vram_total_gb: self.gpu_vram_total_gb,
            ram_mhz: self.ram_mhz,
            ..Default::default()
        };

        // Clock & System Uptime
        unsafe {
            let mut st: SYSTEMTIME = zeroed();
            GetLocalTime(&mut st);
            m.clock_hhmm = (st.wHour as i32) * 100 + (st.wMinute as i32);
            let mins = (GetTickCount64() / 60_000) as i32;
            m.uptime_mins = mins.clamp(0, 9999);
            m.uptime_hours = (mins / 60).clamp(0, 99);
        }

        // Memory usage
        unsafe {
            let mut mem: MEMORYSTATUSEX = zeroed();
            mem.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            if GlobalMemoryStatusEx(&mut mem) != 0 {
                m.ram_load_pct = mem.dwMemoryLoad as i32;
                let used_bytes = mem.ullTotalPhys.saturating_sub(mem.ullAvailPhys);
                m.ram_used_mb = (used_bytes / (1024 * 1024)) as i32;
                m.ram_used_gb = ((used_bytes as f64) / (1024.0 * 1024.0 * 1024.0)).round() as i32;
                m.ram_free_gb = ((mem.ullAvailPhys as f64) / (1024.0 * 1024.0 * 1024.0)).round() as i32;
                m.ram_total_gb = ((mem.ullTotalPhys as f64) / (1024.0 * 1024.0 * 1024.0)).round() as i32;
            }
        }

        // CPU % delta
        if let Some((idle, kernel, user)) = Self::read_cpu_times() {
            if let Some((pi, pk, pu)) = self.prev_cpu_times {
                let di = idle.saturating_sub(pi);
                let dk = kernel.saturating_sub(pk);
                let du = user.saturating_sub(pu);
                let total = dk.saturating_add(du);
                if total > 0 {
                    let busy = total.saturating_sub(di);
                    m.cpu_load_pct = (((busy as f64) / (total as f64)) * 100.0).round().clamp(0.0, 100.0) as i32;
                }
            }
            self.prev_cpu_times = Some((idle, kernel, user));
        }

        // Net Mbps delta
        if let Some((rx, tx)) = Self::read_net_octets() {
            let now = Instant::now();
            if let Some((prx, ptx, pt)) = self.prev_net {
                let dt = now.duration_since(pt).as_secs_f64();
                if dt >= 0.05 {
                    let drx = rx.saturating_sub(prx) as f64;
                    let dtx = tx.saturating_sub(ptx) as f64;
                    m.net_down_mbps = ((drx * 8.0) / (dt * 1_000_000.0)).round().clamp(0.0, 9999.0) as i32;
                    m.net_up_mbps = ((dtx * 8.0) / (dt * 1_000_000.0)).round().clamp(0.0, 9999.0) as i32;
                    self.prev_net = Some((rx, tx, now));
                }
            } else {
                self.prev_net = Some((rx, tx, now));
            }
        }

        // Intel CPU MSRs
        if let Some(cpu) = self.intel_cpu.as_mut() {
            let (temp_c, mhz, power_w) = cpu.sample();
            m.cpu_temp_c = temp_c;
            m.cpu_mhz = mhz;
            m.cpu_power_w = power_w;
        }

        // NVIDIA NVML
        if let Some(nvml) = self.nvml.as_ref() {
            let (temp, util, gclk, mclk, pwr, vram_gb, vram_pct) = nvml.sample();
            m.gpu_temp_c = temp;
            m.gpu_load_pct = util;
            m.gpu_mhz = gclk;
            m.gpu_vram_mhz = mclk;
            m.gpu_power_w = pwr;
            m.gpu_vram_used_gb = vram_gb;
            m.gpu_vram_pct = vram_pct;
        }

        // NVIDIA NVAPI (Hot Spot + GDDR6X VRAM Junction)
        if let Some(nvapi) = self.nvapi.as_ref() {
            let (hot, vram) = nvapi.sample();
            m.gpu_hotspot_c = hot;
            m.gpu_vram_c = vram;
        }

        m
    }
}
