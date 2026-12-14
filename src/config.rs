use crate::theme::AppTheme;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum TwoDigitSource {
    CpuTemp,
    GpuCoreTemp,
    GpuVramTemp,
    GpuHotSpotTemp,
    GpuMaxTemp,
    CpuUsagePct,
    GpuUsagePct,
    GpuVramPct,
    RamUsagePct,
    RamUsedGb,
    RamFreeGb,
    GpuVramUsedGb,
    CpuPowerW,
    NetDownMbps,
    NetUpMbps,
    UptimeHours,
    AutoCycleTemps,
    AutoCycleGpu,
    AutoCycleUsage,
    Custom,
    #[serde(other)]
    Off,
}

impl TwoDigitSource {
    pub const ALL: &'static [TwoDigitSource] = &[
        TwoDigitSource::CpuTemp,
        TwoDigitSource::GpuCoreTemp,
        TwoDigitSource::GpuVramTemp,
        TwoDigitSource::GpuHotSpotTemp,
        TwoDigitSource::GpuMaxTemp,
        TwoDigitSource::CpuUsagePct,
        TwoDigitSource::GpuUsagePct,
        TwoDigitSource::GpuVramPct,
        TwoDigitSource::RamUsagePct,
        TwoDigitSource::RamUsedGb,
        TwoDigitSource::RamFreeGb,
        TwoDigitSource::GpuVramUsedGb,
        TwoDigitSource::CpuPowerW,
        TwoDigitSource::NetDownMbps,
        TwoDigitSource::NetUpMbps,
        TwoDigitSource::UptimeHours,
        TwoDigitSource::AutoCycleTemps,
        TwoDigitSource::AutoCycleGpu,
        TwoDigitSource::AutoCycleUsage,
        TwoDigitSource::Custom,
        TwoDigitSource::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::CpuTemp => "CPU Package Temp (\u{00B0}C)",
            Self::GpuCoreTemp => "GPU Core Temp (\u{00B0}C)",
            Self::GpuVramTemp => "GPU VRAM Junction Temp (\u{00B0}C)",
            Self::GpuHotSpotTemp => "GPU Hot Spot Temp (\u{00B0}C)",
            Self::GpuMaxTemp => "GPU Max Temp (Core / VRAM / Hot)",
            Self::CpuUsagePct => "CPU Usage (%)",
            Self::GpuUsagePct => "GPU Usage (%)",
            Self::GpuVramPct => "GPU VRAM Usage (%)",
            Self::RamUsagePct => "RAM Usage (%)",
            Self::RamUsedGb => "RAM Used (GB)",
            Self::RamFreeGb => "RAM Free (GB)",
            Self::GpuVramUsedGb => "GPU VRAM Used (GB)",
            Self::CpuPowerW => "CPU Power (W)",
            Self::NetDownMbps => "Net Download (Mbps)",
            Self::NetUpMbps => "Net Upload (Mbps)",
            Self::UptimeHours => "System Uptime (Hours)",
            Self::AutoCycleTemps => "Auto-Cycle: GPU / VRAM / CPU",
            Self::AutoCycleGpu => "Auto-Cycle: GPU Core / VRAM / Hot",
            Self::AutoCycleUsage => "Auto-Cycle: CPU% / GPU% / RAM%",
            Self::Custom => "Custom Number (0-99)",
            Self::Off => "Off (00)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::CpuTemp => "CPU TEMP",
            Self::GpuCoreTemp => "GPU CORE",
            Self::GpuVramTemp => "VRAM TEMP",
            Self::GpuHotSpotTemp => "HOT SPOT",
            Self::GpuMaxTemp => "GPU MAX",
            Self::CpuUsagePct => "CPU LOAD %",
            Self::GpuUsagePct => "GPU LOAD %",
            Self::GpuVramPct => "VRAM %",
            Self::RamUsagePct => "RAM USED %",
            Self::RamUsedGb => "RAM USED",
            Self::RamFreeGb => "RAM FREE",
            Self::GpuVramUsedGb => "VRAM GB",
            Self::CpuPowerW => "CPU WATTS",
            Self::NetDownMbps => "NET DOWN",
            Self::NetUpMbps => "NET UP",
            Self::UptimeHours => "UPTIME HR",
            Self::AutoCycleTemps => "CYCLE TEMP",
            Self::AutoCycleGpu => "CYCLE GPU",
            Self::AutoCycleUsage => "CYCLE %",
            Self::Custom => "CUSTOM",
            Self::Off => "OFF",
        }
    }

    pub fn is_temperature(self) -> bool {
        matches!(
            self,
            Self::CpuTemp
                | Self::GpuCoreTemp
                | Self::GpuVramTemp
                | Self::GpuHotSpotTemp
                | Self::GpuMaxTemp
                | Self::AutoCycleTemps
                | Self::AutoCycleGpu
        )
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(Self::CpuTemp)
    }

    pub fn to_index(self) -> usize {
        Self::ALL.iter().position(|&x| x == self).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum FourDigitSource {
    RamMhz,
    CpuMhz,
    GpuCoreMhz,
    GpuVramMhz,
    GpuPowerW,
    CpuPowerW,
    RamUsedMb,
    NetDownMbps,
    NetUpMbps,
    ClockTime,
    UptimeMins,
    AutoCycleClocks,
    Custom,
    #[serde(other)]
    Off,
}

impl FourDigitSource {
    pub const ALL: &'static [FourDigitSource] = &[
        FourDigitSource::RamMhz,
        FourDigitSource::CpuMhz,
        FourDigitSource::GpuCoreMhz,
        FourDigitSource::GpuVramMhz,
        FourDigitSource::GpuPowerW,
        FourDigitSource::CpuPowerW,
        FourDigitSource::RamUsedMb,
        FourDigitSource::NetDownMbps,
        FourDigitSource::NetUpMbps,
        FourDigitSource::ClockTime,
        FourDigitSource::UptimeMins,
        FourDigitSource::AutoCycleClocks,
        FourDigitSource::Custom,
        FourDigitSource::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::RamMhz => "RAM Speed (MHz)",
            Self::CpuMhz => "CPU Clock (MHz)",
            Self::GpuCoreMhz => "GPU Core Clock (MHz)",
            Self::GpuVramMhz => "GPU Memory Clock (MHz)",
            Self::GpuPowerW => "GPU Power (W)",
            Self::CpuPowerW => "CPU Power (W)",
            Self::RamUsedMb => "RAM Used (MB)",
            Self::NetDownMbps => "Net Download (Mbps)",
            Self::NetUpMbps => "Net Upload (Mbps)",
            Self::ClockTime => "System Clock (24h HHMM)",
            Self::UptimeMins => "System Uptime (Minutes)",
            Self::AutoCycleClocks => "Auto-Cycle: RAM / CPU MHz / GPU W",
            Self::Custom => "Custom Number (0-9999)",
            Self::Off => "Off (0000)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::RamMhz => "RAM MHZ",
            Self::CpuMhz => "CPU MHZ",
            Self::GpuCoreMhz => "GPU MHZ",
            Self::GpuVramMhz => "VRAM MHZ",
            Self::GpuPowerW => "GPU WATTS",
            Self::CpuPowerW => "CPU WATTS",
            Self::RamUsedMb => "RAM MB",
            Self::NetDownMbps => "NET DOWN",
            Self::NetUpMbps => "NET UP",
            Self::ClockTime => "24H CLOCK",
            Self::UptimeMins => "UPTIME MIN",
            Self::AutoCycleClocks => "CYCLE CLK",
            Self::Custom => "CUSTOM",
            Self::Off => "OFF",
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(Self::CpuMhz)
    }

    pub fn to_index(self) -> usize {
        Self::ALL.iter().position(|&x| x == self).unwrap_or(0)
    }
}

pub const REFRESH_CHOICES_MS: &[u32] = &[500, 1000, 2000];
pub const CYCLE_CHOICES_SECS: &[u32] = &[2, 4, 6, 10];
pub const ALERT_CHOICES_C: &[u8] = &[0, 75, 80, 85, 90, 95];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplaySettings {
    pub top_slot: TwoDigitSource,
    pub bottom_left_slot: FourDigitSource,
    pub bottom_right_slot: TwoDigitSource,
    pub custom_top: u8,
    pub custom_bottom_left: u16,
    pub custom_bottom_right: u8,
    pub fahrenheit: bool,
    pub display_enabled: bool,
    pub theme: AppTheme,
    pub refresh_ms: u32,
    pub cycle_secs: u32,
    pub alert_temp_c: u8,
    pub header_byte: u8,
    pub byte5: u8,
    pub byte8: u8,
    pub byte13: u8,
    pub byte14: u8,
    pub byte15: u8,
    pub byte16: u8,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            top_slot: TwoDigitSource::CpuTemp,
            bottom_left_slot: FourDigitSource::CpuMhz,
            bottom_right_slot: TwoDigitSource::GpuCoreTemp,
            custom_top: 88,
            custom_bottom_left: 2666,
            custom_bottom_right: 88,
            fahrenheit: false,
            display_enabled: true,
            theme: AppTheme::MidnightSlate,
            refresh_ms: 1000,
            cycle_secs: 4,
            alert_temp_c: 0,
            header_byte: 0x40,
            byte5: 0x00,
            byte8: 0x00,
            byte13: 0x00,
            byte14: 0x00,
            byte15: 0x00,
            byte16: 0x00,
        }
    }
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn settings_path() -> PathBuf {
    exe_dir().join("settings.json")
}

pub fn status_path() -> PathBuf {
    exe_dir().join("status.txt")
}

pub fn probe_path() -> PathBuf {
    exe_dir().join("probe.txt")
}

pub fn load_settings() -> DisplaySettings {
    let path = settings_path();
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<DisplaySettings>(&text) {
            cfg.refresh_ms = cfg.refresh_ms.clamp(500, 2000);
            cfg.cycle_secs = cfg.cycle_secs.clamp(2, 10);
            return cfg;
        }
    }
    let defaults = DisplaySettings::default();
    save_settings(&defaults);
    defaults
}

pub fn save_settings(cfg: &DisplaySettings) {
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(settings_path(), json);
    }
}
