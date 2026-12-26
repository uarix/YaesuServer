# Yaesu Server

**English** | [简体中文](README.zh-CN.md) | [日本語](README.ja.md)

Yaesu Server is an independent Rust implementation of the server side of the Yaesu SCU-LAN10 protocol. It connects to a real transceiver through CAT, USB audio and a spectrum interface, then exposes SCU-LAN10-compatible UDP endpoints to official and third-party clients. It runs on Windows, Linux, or a low-cost 64-bit ARM single-board computer such as a Raspberry Pi.

![Yaesu Server settings window](docs/imgs/windows.png)

## Why this project exists

The SCU-LAN10 ecosystem lets you operate a Yaesu transceiver remotely, but the original setup cannot fully utilize the hardware you already have. This project provides a lightweight, cross-platform server implementation that makes better use of existing hardware — from an inexpensive SoC or Raspberry Pi to a Windows or Linux computer — while remaining compatible with existing SCU-LAN10 clients.

Highlights:

- SCU-LAN10-compatible control, CAT, bidirectional audio and spectrum channels.
- CAT over a serial port, receive/transmit audio through the host sound devices, and a spectrum feed.
- Spectrum support for the FT-710's built-in interface and for the BG6HFD external ACC adapter used with the FTDX10/FTDX101 series.
- Multiple clients can share one radio. Transmit permission is granted to one session at a time, with revocation on disconnect, audio timeout or output-device failure.
- Argon2id password hashing, GUI/tray settings, terminal wizard and headless `RadioService` mode.
- Windows x64, Linux x64 and Linux ARM64 packages, plus English, Japanese, Simplified Chinese and Traditional Chinese UI strings.

## Supported radios and spectrum

| Radio | Spectrum source | Notes |
| --- | --- | --- |
| FT-710 | Built-in spectrum over FT4222 USB | Enable the **SCU-LAN10** option in the radio's settings menu. The Windows installer can offer the FTDI driver; portable users must install the FTDI CDM driver themselves. |
| FTDX10 / FTDX101 series | BG6HFD external ACC adapter (SPI to USB) | Requires the adapter board described in [FTDX10_WF_HUB](https://github.com/SLTPLAN/FTDX10_WF_HUB). The FTDX101 series has not yet been verified on real hardware. |
| Other Yaesu radios | Disabled | CAT and USB audio can still be used with `scope=off`. |

**CAT:** select the radio's **Enhanced** COM port, not the Standard port. The baud rate must match the radio.

**Spectrum with FT-710:** in the radio menu, enable **SCU-LAN10** so the built-in spectrum data is available.

**Spectrum with FTDX10 / FTDX101:** connect the BG6HFD SPI-to-USB adapter board between the radio ACC connector and the computer USB port, following the [FTDX10_WF_HUB](https://github.com/SLTPLAN/FTDX10_WF_HUB) instructions. In the server choose **BG6HFD external ACC adapter**, refresh devices and select the adapter's serial port — do not share it with the CAT port. Its baud rate is fixed at 115200, and the board firmware handles the radio heartbeat. Select spectrum source 2 in the terminal wizard, which corresponds to `scope=hub` and a separate `hub_port=COM8` line (replace `COM8` with the actual port) in `server.conf`.

## Client software

This server works with the following clients (all are separate projects):

- **Official Yaesu SCU-LAN10 client** for SSB operation. Install the official client from Yaesu's `SCU-LAN10_Firmware_Software.zip` package. For background, see [QST in Depth: Yaesu SCU-LAN10](https://www.arrl.org/files/file/QST%20Binaries/2021%20QST/05%20May%202021/QST%20in%20Depth%20-%20May%202021%20issue%20-%20Yaesu%20SCU-LAN10.pdf).
- **TX-5DR** ([https://tx5dr.com/](https://tx5dr.com/)) for digital FT8, FT4 and RTTY, and analog SSB, SSTV and other modes. For those interested in the client-side implementation, see the SCU-LAN10 client PR I submitted to TX-5DR: [commit b1ecdd12](https://github.com/boybook/tx-5dr/commit/b1ecdd120dfe169bff00c2142ed38d8baf82e138).
- **Android:** [SCU-LAN FTDX10](https://play.google.com/store/apps/details?id=com.michele.sculanftdx10) and similar third-party apps.
- **Apple:** [FT Control for Yaesu](https://ham-radio-apps.com/ft-control-for-yaesu/).

The SCU-LAN10 protocol does not encrypt traffic. Use the server only on a trusted LAN or through a VPN.

This project has no affiliation with or endorsement from Yaesu, and no relationship with the client applications listed above.

## Download

Prebuilt release packages are published at:

**https://cnb.cool/cnb-org/YaesuServer/-/releases**

Release assets include:

- `YaesuServer-Windows-x64-Setup.exe` and `YaesuServer-Windows-x64.zip`
- `YaesuServer-Linux-x64.tar.gz` and `YaesuServer-Linux-x64.deb`
- `YaesuServer-Linux-arm64.tar.gz` and `YaesuServer-Linux-arm64.deb`
- `SHA256SUMS.txt`

## Quick start

1. Download a package for your platform from the releases page above.
2. Install or extract it:
   - **Windows:** run `Setup.exe`, or extract the portable ZIP to a writable directory. The executable is `YaesuServer.exe`; the background service is `RadioService.exe`.
   - **Linux (Debian/Ubuntu):** run `sudo apt install ./YaesuServer-Linux-x64.deb` (or `YaesuServer-Linux-arm64.deb` on ARM64), or extract the tarball to a writable directory. Keep `locales` and `libft4222.so` beside the executables. A 64-bit glibc system is required; Debian 12 or equivalent is recommended.
3. Start the server:
   - **Graphical settings / tray:** `YaesuServer` (`YaesuServer.exe` on Windows).
   - **Terminal wizard:** `YaesuServer --cli`.
   - **Headless service:** `RadioService run` (`RadioService.exe run` on Windows). For a Raspberry Pi or other SBC, run this under systemd; a desktop environment is not required.
4. In the wizard or settings, select the CAT port and baud rate, receive/transmit audio devices and spectrum source; select the network interface or enter an IP address; create a user account. Usernames are 4–32 characters and passwords are 10–32 characters from the allowed half-width set. Then save and start.
5. Configure the client with the server's IP address. Default UDP ports are:

   | Channel | Default port |
   | --- | ---: |
   | Control | 50000 |
   | CAT | 50001 |
   | Audio | 50002 |
   | Spectrum | 50003 |

   The four ports must be unique and within 49990–50009.

6. When running on a remote network, use a VPN or forward the four UDP ports and TCP/UDP connectivity as needed. Do not expose the service directly to the public Internet without protection.

Configuration files:

- Windows installed: `%APPDATA%\yaesu-server`
- Linux installed: `$XDG_CONFIG_HOME/yaesu-server` (default `~/.config/yaesu-server`)
- Portable: `server.conf` beside the executable

Logs are written under the configuration directory's `logs` folder when logging is enabled. The release packages contain no user configuration.

### Radio setup checklist

- CAT uses the **Enhanced** COM port.
- FT-710 spectrum: turn on **SCU-LAN10** in the radio settings menu.
- FTDX10 / FTDX101 spectrum: connect the BG6HFD SPI-to-USB adapter board, set `scope=hub`, and use a `hub_port` that is different from the CAT port.
- Configure the radio's own transmit timeout as a safety net. If the serial port blocks or the host crashes, software alone cannot guarantee immediate PTT release.

## Command-line tools

```powershell
YaesuServer.exe                    # configure and start from the GUI
YaesuServer.exe --cli              # terminal configuration wizard
RadioService.exe devices           # list serial and audio devices
RadioService.exe validate          # validate the saved configuration
RadioService.exe run               # run the background service
RadioService.exe demo --debug      # simulated radio for tests (demo / demo-radio, test / test-radio)
RadioService.exe offline           # offline spectrum frame check
RadioService.exe probe             # check an FT4222 spectrum device
```

On Linux and macOS, omit the `.exe` suffix. `RadioService run` also accepts `--config PATH`, `--no-config`, `--ip`, `--interfaces`, `--scope`, `--cat`, `--baud`, `--input`, `--output`, port options and logging options. Run `RadioService --help` for the full list. `RadioService run --no-config --user NAME --password-stdin` creates a temporary no-config instance with the password supplied from stdin; never pass a plaintext password on the command line. Stop the default tray instance before using `demo` to avoid UDP port conflicts.

## Build and release

Releases are built and published by the CNB pipeline at:

**https://cnb.cool/cnb-org/YaesuServer/-/releases**

- Pushing to `main` builds and verifies Linux x64, Linux ARM64 and Windows x64, and uploads Windows ZIP and Setup.exe as commit attachments.
- Pushing a version tag such as `v0.2.0` builds and verifies all six packages, generates `SHA256SUMS.txt`, creates a release, and uploads the six packages plus the checksum file.
- A GitHub Actions release workflow is included as an alternative.

Local build requirements are Rust 1.93.1 and Python 3.10 or later. Windows builds need Visual Studio 2022 C++ tools and the Windows SDK; Linux builds need the native development libraries listed in the workflow. See [docs/release.md](docs/release.md) for the complete build, driver and release instructions (currently written in Chinese).

## Project structure

| Path | Contents |
| --- | --- |
| `src` | `RadioService` backend and shared account, language, network and state modules |
| `desktop/src` | `YaesuServer` entry point, terminal wizard, settings and tray |
| `desktop/ui`, `desktop/assets` | Slint views and icons |
| `desktop/vendor` | Slint core with on-demand glyph rendering patch |
| `locales` | English, Japanese, Simplified Chinese and Traditional Chinese JSON |
| `drivers` | Platform-specific FTDI runtime libraries and checksums |
| `scripts`, `tests` | Build, packaging and protocol loopback tests |
| `docs` | User guide, Linux notes, screenshots and release notes |
| `.cnb.yml` | CNB Windows x64, Linux x64 and ARM64 build and tag release pipeline |
| `.github/workflows` | GitHub Actions release workflow |

## Documentation

- [User guide](docs/guide.md) (Chinese)
- [Linux quick start](docs/linux.md) (Chinese)
- [Build and release](docs/release.md) (Chinese)

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
