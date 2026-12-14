# U600 Case Display Control (Rust)

An unofficial, open-source, ultra-lightweight Windows telemetry controller written in pure Rust + Win32 for PC cases equipped with the **USB HID `VID 0x5131 / PID 0x2007`** digital segment display (commonly sold as **Acer Gadget U600** / **Soeyi** digital-tube cases).

> **Disclaimer:** This is an independent open-source interoperability project. It is not affiliated with, endorsed by, or sponsored by Acer Inc., Acer Gadget, or Dongguan Soeyi Technology. All original code is MIT-licensed and contains zero OEM binaries or artwork.

---

## What's New in v2.1.1

- **Single-Click Tray & Taskbar Fix:** Single left-clicking the System Tray icon or launching from a pinned taskbar/Desktop shortcut now reliably brings the window straight to the front (including across UAC elevation) and safely falls back to launching directly if no startup task is configured.
- **Friendly Documentation:** Clarifies interoperability alongside the official Acer / Soeyi software as an optional lightweight alternative.

## What's New in v2.1.0

- **4-Tab Native UI (`Dashboard`, `Display & Control`, `Themes & Lab`, `Guide & Limits`):** Clean cards with live utilization bars, smoked-glass display mirror, quick blank/resume, **Segment Test (`88 | 8888 | 88`)**, and built-in documentation.
- **6 Live-Switchable UI Themes:** Midnight Slate, Pure OLED Black, Clean Daylight (Light), Cyber Neon, Emerald Terminal, and Sunset Amber — saved automatically with dark/light titlebar support.
- **More Telemetry Sources:** Added **24h System Clock (`HHMM`)**, **System Uptime (Hours / Minutes)**, **GPU Max Temp**, **GPU VRAM %**, **RAM Free GB**, **Network Upload Mbps**, and **Auto-Cycle GPU (`Core / VRAM / Hot Spot`)**.
- **Configurable Polling, Cycle Speed & Overheat Alert:** Choose 500ms / 1000ms / 2000ms refresh rate, 2–10s auto-cycle interval, and an optional overheat threshold (`75–95 °C`) that blinks the display if crossed.
- **`settings.json` Hot-Reload & Tray Control:** Editing `settings.json` on disk reloads automatically without restarting; closing the window hides cleanly to the System Tray.

---

## Hardware & Software Limitations

Please read these physical constraints before opening issues:

1. **Fixed Case Glass Labels & LED Color:** The printed text on the case panel (`CPU TEMP`, `CPU SPEED`, `RPM`, `GPU TEMP`, `°C`) and its blue LED color are physically fixed on the PCB/glass. Software can change which metric renders in each digit group, **not** rename the labels, change colors, or draw images.
2. **2-Digit Cap (`00–99`):** The top and bottom-right zones only have 2 digits. Because temperatures above `99` clamp to `99`, Celsius (`°C`) is strongly recommended over Fahrenheit (`°F`).
3. **Intel CPU Temp / Clock / Power (`PawnIO`):** Reading Intel CPU MSRs requires [PawnIO](https://pawnio.eu/) installed (`C:\Program Files\PawnIO\PawnIOLib.dll`), `IntelMSR.bin` next to `u600-display.exe`, and Administrator privileges. Without them (or on AMD CPUs), CPU %, RAM Speed/Usage, Clock, Uptime, Network, and NVIDIA GPU sensors still work.
4. **GPU Sensors (NVIDIA):** Core Temp, Clocks, Power, and VRAM GB use `nvml.dll`; Hot Spot and GDDR6X Memory Junction use `nvapi64.dll`. Non-GDDR6X cards (e.g. RTX 3060) do not expose a separate GDDR6X VRAM Junction sensor.
5. **One Controller at a Time:** This app is an optional, lightweight open-source alternative to the official Acer / Soeyi display utility (`SOEYISMG.exe`). Because USB HID displays accept one active controller at a time, simply keep only one of the two open so updates stay smooth (this app alerts you if `SOEYISMG.exe` is also running).

---

## Prerequisites (Windows)

1. Internal USB header connected to your case's **`HID\VID_5131&PID_2007`** digital display.
2. *(Optional for Intel CPU Temp / Clock / Power)* Install **[PawnIO](https://pawnio.eu/)** (`winget install namazso.PawnIO`), place `IntelMSR.bin` from [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules) releases next to `u600-display.exe`, and run as Administrator.
3. If using the official display software (`SOEYISMG.exe`), close it when running this controller so only one program drives the HID screen at a time.

---

## Building from Source

Requires the Rust MSVC toolchain (`x86_64-pc-windows-msvc`):

```powershell
cargo build --release
```

Output binary: `target\release\u600-display.exe`.

### CLI Flags
- `--minimized` — Starts hidden directly in the System Tray (used for Windows logon startup).
- `--probe` — Samples all sensors + HID device once and writes `probe.txt` next to the executable.

---

## USB HID Protocol (`VID 0x5131`, `PID 0x2007`)

65-byte HID output report (Report ID `0x00`):

| Byte Offset | Description |
|---|---|
| `0` | Report ID (`0x00`) |
| `1` | Magic header (`0x40`) |
| `2` | Top Big 2-Digit value (`uint8`, `0–99`) |
| `3..4` | CPU clock MHz (little-endian `uint16`) |
| `6..7` | Bottom-Left 4-Digit value (**big-endian** `uint16`, `0–9999`) |
| `9` | CPU power W (`uint8`) |
| `10` | Bottom-Right 2-Digit value (`uint8`, `0–99`) |
| `11..12` | Clock echo (`uint16` LE) |
| `17` | GPU power W (`uint8`) |

---

## License

MIT License — see [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
