use crate::config::DisplaySettings;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{HidD_GetAttributes, HidD_GetHidGuid, HIDD_ATTRIBUTES};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, WriteFile, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;

pub const TARGET_VID: u16 = 0x5131;
pub const TARGET_PID: u16 = 0x2007;

pub struct HidDevice {
    handle: HANDLE,
}

unsafe impl Send for HidDevice {}

impl HidDevice {
    pub fn open(vid: u16, pid: u16) -> Option<Self> {
        unsafe {
            let mut hid_guid = std::mem::zeroed();
            HidD_GetHidGuid(&mut hid_guid);

            let info_set = SetupDiGetClassDevsW(
                &hid_guid,
                null(),
                null_mut(),
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            );
            if info_set == 0 || info_set == -1 {
                return None;
            }

            let mut if_data: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            if_data.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;

            let mut idx = 0u32;
            while SetupDiEnumDeviceInterfaces(info_set, null(), &hid_guid, idx, &mut if_data) != 0 {
                idx += 1;
                let mut req_size = 0u32;
                SetupDiGetDeviceInterfaceDetailW(
                    info_set,
                    &if_data,
                    null_mut(),
                    0,
                    &mut req_size,
                    null_mut(),
                );
                if req_size < 6 {
                    continue;
                }

                let mut buf = vec![0u8; req_size as usize];
                let cb_size: u32 = if std::mem::size_of::<usize>() == 8 { 8 } else { 6 };
                buf[0..4].copy_from_slice(&cb_size.to_ne_bytes());

                if SetupDiGetDeviceInterfaceDetailW(
                    info_set,
                    &if_data,
                    buf.as_mut_ptr() as *mut _,
                    req_size,
                    null_mut(),
                    null_mut(),
                ) == 0
                {
                    continue;
                }

                let path_ptr = buf.as_ptr().add(4) as *const u16;
                let mut handle = CreateFileW(
                    path_ptr,
                    GENERIC_READ | GENERIC_WRITE,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    null(),
                    OPEN_EXISTING,
                    0,
                    null_mut(),
                );
                if handle == INVALID_HANDLE_VALUE {
                    handle = CreateFileW(
                        path_ptr,
                        GENERIC_WRITE,
                        FILE_SHARE_READ | FILE_SHARE_WRITE,
                        null(),
                        OPEN_EXISTING,
                        0,
                        null_mut(),
                    );
                }
                if handle == INVALID_HANDLE_VALUE {
                    continue;
                }

                let mut attrs: HIDD_ATTRIBUTES = std::mem::zeroed();
                attrs.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
                if HidD_GetAttributes(handle, &mut attrs) != 0
                    && attrs.VendorID == vid
                    && attrs.ProductID == pid
                {
                    SetupDiDestroyDeviceInfoList(info_set);
                    return Some(Self { handle });
                }

                CloseHandle(handle);
            }

            SetupDiDestroyDeviceInfoList(info_set);
            None
        }
    }

    pub fn write_report(&self, wire: &[u8; 65]) -> Result<(), u32> {
        unsafe {
            let mut written = 0u32;
            let ok = WriteFile(
                self.handle,
                wire.as_ptr(),
                wire.len() as u32,
                &mut written,
                null_mut(),
            );
            if ok != 0 && written as usize == wire.len() {
                Ok(())
            } else {
                Err(GetLastError())
            }
        }
    }
}

impl Drop for HidDevice {
    fn drop(&mut self) {
        if self.handle != INVALID_HANDLE_VALUE && !self.handle.is_null() {
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }
}

pub fn build_wire_packet(
    cfg: &DisplaySettings,
    top_val: i32,
    bot_left_val: i32,
    bot_right_val: i32,
    cpu_mhz: i32,
    cpu_power_w: i32,
    gpu_power_w: i32,
) -> [u8; 65] {
    let top_byte = top_val.clamp(0, 255) as u8;
    let bot_right_byte = bot_right_val.clamp(0, 255) as u8;
    let bot_left_u16 = bot_left_val.clamp(0, 9999) as u16;
    let cpu_mhz_u16 = cpu_mhz.clamp(0, 65535) as u16;
    let cpu_pow_byte = cpu_power_w.clamp(0, 255) as u8;
    let gpu_pow_byte = gpu_power_w.clamp(0, 255) as u8;

    let mut wire = [0u8; 65];
    wire[0] = 0x00;
    wire[1] = cfg.header_byte;
    wire[2] = top_byte;
    wire[3] = (cpu_mhz_u16 & 0xFF) as u8;
    wire[4] = ((cpu_mhz_u16 >> 8) & 0xFF) as u8;
    wire[5] = cfg.byte5;
    wire[6] = ((bot_left_u16 >> 8) & 0xFF) as u8;
    wire[7] = (bot_left_u16 & 0xFF) as u8;
    wire[8] = cfg.byte8;
    wire[9] = cpu_pow_byte;
    wire[10] = bot_right_byte;
    wire[11] = wire[3];
    wire[12] = wire[4];
    wire[13] = cfg.byte13;
    wire[14] = cfg.byte14;
    wire[15] = cfg.byte15;
    wire[16] = cfg.byte16;
    wire[17] = gpu_pow_byte;
    wire
}

pub fn format_hex_prefix(wire: &[u8; 65]) -> String {
    let mut s = String::with_capacity(18 * 3);
    for (i, b) in wire[..18].iter().enumerate() {
        if i > 0 {
            s.push('-');
        }
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02X}");
    }
    s
}
