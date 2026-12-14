use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::COLORREF;

pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum AppTheme {
    MidnightSlate,
    PureOled,
    CleanLight,
    CyberNeon,
    EmeraldTerminal,
    SunsetAmber,
    #[serde(other)]
    Unknown,
}

impl Default for AppTheme {
    fn default() -> Self {
        Self::MidnightSlate
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub bg: COLORREF,
    pub card: COLORREF,
    pub card_alt: COLORREF,
    pub glass: COLORREF,
    pub glass_border: COLORREF,
    pub input_bg: COLORREF,
    pub border: COLORREF,
    pub text: COLORREF,
    pub text_muted: COLORREF,
    pub accent: COLORREF,
    pub accent_alt: COLORREF,
    pub good: COLORREF,
    pub warn: COLORREF,
    pub danger: COLORREF,
    pub btn_text: COLORREF,
    pub bar_track: COLORREF,
    pub is_dark: bool,
}

impl AppTheme {
    pub const ALL: &'static [AppTheme] = &[
        AppTheme::MidnightSlate,
        AppTheme::PureOled,
        AppTheme::CleanLight,
        AppTheme::CyberNeon,
        AppTheme::EmeraldTerminal,
        AppTheme::SunsetAmber,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::MidnightSlate | Self::Unknown => "Midnight Slate",
            Self::PureOled => "Pure OLED Black",
            Self::CleanLight => "Clean Daylight",
            Self::CyberNeon => "Cyber Neon",
            Self::EmeraldTerminal => "Emerald Terminal",
            Self::SunsetAmber => "Sunset Amber",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::MidnightSlate | Self::Unknown => "Deep slate · Cyan LED",
            Self::PureOled => "True black · Electric blue",
            Self::CleanLight => "Daylight · High-contrast",
            Self::CyberNeon => "Deep violet · Neon glow",
            Self::EmeraldTerminal => "Dark forest · Matrix green",
            Self::SunsetAmber => "Warm charcoal · Amber",
        }
    }

    pub fn palette(self) -> ThemePalette {
        match self {
            Self::MidnightSlate | Self::Unknown => ThemePalette {
                bg: rgb(15, 23, 42),
                card: rgb(30, 41, 59),
                card_alt: rgb(51, 65, 85),
                glass: rgb(7, 11, 20),
                glass_border: rgb(30, 58, 138),
                input_bg: rgb(15, 23, 42),
                border: rgb(51, 65, 85),
                text: rgb(248, 250, 252),
                text_muted: rgb(148, 163, 184),
                accent: rgb(56, 189, 248),
                accent_alt: rgb(167, 139, 250),
                good: rgb(34, 197, 94),
                warn: rgb(250, 204, 21),
                danger: rgb(239, 68, 68),
                btn_text: rgb(255, 255, 255),
                bar_track: rgb(15, 23, 42),
                is_dark: true,
            },
            Self::PureOled => ThemePalette {
                bg: rgb(0, 0, 0),
                card: rgb(15, 17, 23),
                card_alt: rgb(30, 34, 46),
                glass: rgb(4, 6, 12),
                glass_border: rgb(37, 99, 235),
                input_bg: rgb(8, 10, 15),
                border: rgb(39, 44, 58),
                text: rgb(248, 250, 252),
                text_muted: rgb(156, 163, 175),
                accent: rgb(59, 130, 246),
                accent_alt: rgb(96, 165, 250),
                good: rgb(34, 197, 94),
                warn: rgb(245, 158, 11),
                danger: rgb(239, 68, 68),
                btn_text: rgb(255, 255, 255),
                bar_track: rgb(22, 26, 36),
                is_dark: true,
            },
            Self::CleanLight => ThemePalette {
                bg: rgb(241, 245, 249),
                card: rgb(255, 255, 255),
                card_alt: rgb(226, 232, 240),
                glass: rgb(15, 23, 42),
                glass_border: rgb(37, 99, 235),
                input_bg: rgb(248, 250, 252),
                border: rgb(203, 213, 225),
                text: rgb(15, 23, 42),
                text_muted: rgb(100, 116, 139),
                accent: rgb(37, 99, 235),
                accent_alt: rgb(124, 58, 237),
                good: rgb(22, 163, 74),
                warn: rgb(217, 119, 6),
                danger: rgb(220, 38, 38),
                btn_text: rgb(255, 255, 255),
                bar_track: rgb(226, 232, 240),
                is_dark: false,
            },
            Self::CyberNeon => ThemePalette {
                bg: rgb(13, 10, 26),
                card: rgb(27, 20, 51),
                card_alt: rgb(46, 34, 82),
                glass: rgb(8, 5, 18),
                glass_border: rgb(168, 85, 247),
                input_bg: rgb(16, 12, 34),
                border: rgb(76, 53, 117),
                text: rgb(245, 243, 255),
                text_muted: rgb(167, 139, 250),
                accent: rgb(34, 211, 238),
                accent_alt: rgb(232, 121, 249),
                good: rgb(52, 211, 153),
                warn: rgb(251, 191, 36),
                danger: rgb(244, 63, 94),
                btn_text: rgb(255, 255, 255),
                bar_track: rgb(16, 12, 34),
                is_dark: true,
            },
            Self::EmeraldTerminal => ThemePalette {
                bg: rgb(7, 19, 15),
                card: rgb(15, 36, 29),
                card_alt: rgb(22, 54, 43),
                glass: rgb(4, 12, 9),
                glass_border: rgb(16, 185, 129),
                input_bg: rgb(8, 24, 18),
                border: rgb(30, 74, 58),
                text: rgb(236, 253, 245),
                text_muted: rgb(110, 231, 183),
                accent: rgb(16, 185, 129),
                accent_alt: rgb(52, 211, 153),
                good: rgb(34, 197, 94),
                warn: rgb(250, 204, 21),
                danger: rgb(248, 113, 113),
                btn_text: rgb(255, 255, 255),
                bar_track: rgb(8, 24, 18),
                is_dark: true,
            },
            Self::SunsetAmber => ThemePalette {
                bg: rgb(23, 16, 12),
                card: rgb(38, 26, 20),
                card_alt: rgb(62, 42, 32),
                glass: rgb(14, 9, 6),
                glass_border: rgb(217, 119, 6),
                input_bg: rgb(26, 18, 13),
                border: rgb(87, 56, 38),
                text: rgb(255, 247, 237),
                text_muted: rgb(253, 186, 116),
                accent: rgb(245, 158, 11),
                accent_alt: rgb(251, 113, 133),
                good: rgb(74, 222, 128),
                warn: rgb(251, 191, 36),
                danger: rgb(248, 113, 113),
                btn_text: rgb(255, 255, 255),
                bar_track: rgb(26, 18, 13),
                is_dark: true,
            },
        }
    }
}
