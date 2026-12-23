# Hardware baseline

Measured on 2026-12-23 in this session with PowerShell CIM queries
(`Win32_Processor`, `Win32_VideoController`, `Win32_ComputerSystem`,
`Win32_OperatingSystem`, `Get-PSDrive`). This host matches the target
configuration established for Octavius, so it is used as the hardware baseline.

| Item | Measured value |
|---|---|
| Machine | ASUSTeK COMPUTER INC. ASUS TUF Gaming F15 FX506LH |
| CPU | Intel Core i5-10300H @ 2.50 GHz - 4 cores / 8 logical processors |
| Discrete GPU | NVIDIA GeForce GTX 1650 - driver 32.0.16.1091 |
| Discrete VRAM | 4,293,918,720 bytes (~4.00 GiB), driver-reported via `AdapterRAM` |
| Integrated GPU | Intel UHD Graphics - driver 30.0.100.9805, 1,073,741,824 bytes reported |
| RAM | 8,419,024,896 bytes (~7.84 GiB) |
| OS | Windows 11 Home Single Language, 10.0.26300, 64-bit |
| Storage | C: 24.7 GB free / 134.5 GB used · D: 28.5 GB free / 264.4 GB used |
| WebView2 runtime | 159.0.4402.72 (installed) |
| ffmpeg | 8.1.2 essentials (`C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin\ffmpeg.exe`) |
| Rust toolchain | cargo 1.97.1, rustc 1.97.1 |
| Node toolchain | node v24.12.0, npm 11.14.1 |

## Notes and limits

- VRAM is the driver-reported WMI value; it will be cross-checked against a
  live GPU counter at the first GPU workstream run before any VRAM figure is
  reported as measured.
- ~7.84 GiB usable RAM is the real budget: the ES stress workstreams must keep
  other applications closed.
- Free disk is modest (D: 28.5 GB): large media fixtures are generated, reused
  and cleaned per run rather than accumulated.
- The OS build and GPU driver version must be repeated in every run record so a
  later result can never be silently attributed to different hardware.
