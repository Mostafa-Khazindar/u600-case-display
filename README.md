# U600 Case Display Control (Rust)

An unofficial, open-source, ultra-lightweight Windows telemetry controller written in pure Rust + Win32 for PC cases equipped with the **USB HID `VID 0x5131 / PID 0x2007`** digital segment display (commonly sold as **Acer Gadget U600** / **Soeyi** digital-tube cases).

> **Disclaimer:** This is an independent open-source interoperability project. It is not affiliated with, endorsed by, or sponsored by Acer Inc., Acer Gadget, or Dongguan Soeyi Technology. All original code is MIT-licensed and contains zero OEM binaries or artwork.

---

## Features

- **Tiny footprint:** Standalone ~250 KB native Windows binary (`no .NET / Electron runtime`), ~30 MB working set (mostly NVIDIA driver DLLs) and near-zero CPU usage.
- **Live Display Mirror:** Smoked-glass preview matching the physical 3 display zones (**Top 2-digit**, **Bottom-Left 4-digit**, **Bottom-Right 2-digit**).
- **Rich Sensor Sources:**
  - **Intel CPU** package temp, core clock (MHz), and package power (W) via signed **PawnIO** (`IntelMSR.bin`)
  - **NVIDIA GPU** Core temp, GDDR6X/memory junction temp, Hot Spot temp, clock, memory clock, usage %, power (W), and VRAM used (GB) via **NVML** + **NVAPI**
  - **System Memory** speed (MHz from SMBIOS Type 17), usage %, and used GB/MB
  - **Network** live download/upload throughput (Mbps)
  - **Auto-Cycle** modes (rotate temps, clocks, or usage every 4s) and **Custom numbers**
- **System Tray + Single Instance:** Closing the window minimizes cleanly to the tray; includes one-click presets, °C/°F toggle, and an in-app **Run at Windows Startup** toggle.
- **Conflict Guard:** Alerts you if the OEM app (`SOEYISMG.exe`) is running simultaneously and overwriting HID packets.

---

## Prerequisites (Windows)

1. **Acer U600 / Soeyi Case USB Header** connected to an internal motherboard USB 2.0 header (`HID\VID_5131&PID_2007`).
2. **Optional, for Intel CPU temp / clock / power:** install **[PawnIO](https://pawnio.eu/)** (`winget install namazso.PawnIO`), run the app as Administrator, and place the PawnIO `IntelMSR.bin` module next to `u600-display.exe` (it is not bundled here for licensing reasons; get it from the [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules) releases). GPU, RAM, CPU %, and network telemetry work without it.
3. Close/uninstall the stock OEM app (`SOEYISMG.exe`) so only one application writes to the HID display.

---

## Building from Source

Requires the Rust MSVC toolchain (`x86_64-pc-windows-msvc`):

```powershell
cargo build --release
```

The standalone executable will be generated at `target\release\u600-display.exe`.

### Command-line Flags
- `--minimized` — Starts hidden directly in the System Tray (used for Windows logon startup).
- `--probe` — Runs a quick diagnostic hardware + HID check and writes `probe.txt` next to the executable.

---

## USB HID Protocol (`VID 0x5131`, `PID 0x2007`)

Sends a 65-byte HID output report (Report ID `0x00`):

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

> Note: Physical labels (`CPU TEMP`, `CPU SPEED`, `RPM`, `GPU TEMP`, `°C`) are backlit glass etchings controlled by power on the PCB; software controls only the numeric segments.

---

## License

MIT License — see [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
