<p align="center">
  <img src="assets/voyager-logo.png" width="80" height="80" alt="">
</p>

<h1 align="center">Voyager Control V2</h1>

<p align="center"><strong>English</strong> · <a href="README.es.md" lang="es">Español</a></p>

<p align="center">
  An independent iCUE alternative for the <strong>Corsair Voyager a1600</strong>. Control thermal modes, the central LCD, S keys, and RGB keyboard lighting on Windows and Linux without installing iCUE.
</p>

<p align="center">
  <code>Windows x64</code> &nbsp; <code>Linux x64 (beta)</code> &nbsp; <code>Rust</code> &nbsp; <code>Active development</code> &nbsp; <a href="#license"><code>Free redistribution only</code></a>
</p>

<p align="center">
  <a href="#compatibility">Compatibility</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#features">Features</a> ·
  <a href="#thermal-modes">Thermal modes</a> ·
  <a href="#hardware-guide">Hardware guide</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#support">Support</a>
</p>

<p align="center">
  <a href="assets/screenshots/overview.png"><img src="assets/screenshots/overview.png" width="100%" alt="Status view with Chill enabled, live sensor readings, and a system summary"></a>
  <br>
  <em>Status · Thermal modes, central display, and system summary</em>
</p>

## Why I built Voyager Control

I built Voyager Control after trying iCUE on my a1600. I ran into bugs and performance issues, and the customization options for the display and S keys felt too limited. I wanted to design my own LCD pages and choose how to balance temperature, fan noise, and performance.

## Compatibility

Voyager Control is an independent project with no affiliation with Corsair. It is designed for the **Corsair Voyager a1600**. The Windows version is the stable one; the Linux version is a beta with the same sections.

| Operating system | Status |
| :--- | :--- |
| Windows 11 (64-bit) | Tested on the a1600 |
| Windows 10 (64-bit) | Compatibility unverified |
| Linux (64-bit) | [Beta](#linux-beta), not yet tested on an a1600 |

## Installation

Thermal modes require the Uniwill ACPI driver, available from the [Corsair Voyager driver download page](https://help.corsair.com/hc/en-us/articles/28092964925453-Voyager-Gaming-Laptop-Drivers).

Download the **Windows x64 ZIP** from [GitHub Releases](https://github.com/poncho-ajmv/voyager-control/releases/latest), extract it, and run `VoyagerControlV2.exe`. To verify the archive, compare its SHA-256 hash with `SHA256SUMS.txt` from the same release.

<details>
<summary><strong>Build from source on Windows</strong></summary>

GitHub Actions builds the Windows ZIP from the matching version tag. To rebuild a specific release, check out its tag before running these commands. For example, `git switch --detach v0.1.0` selects the source for v0.1.0.

Install [Rust via rustup](https://www.rust-lang.org/tools/install/) (Rust 1.95 or later) and the Visual Studio C++ Build Tools with the Windows SDK. Open PowerShell in the repository root and run the following commands.

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
cargo +stable-x86_64-pc-windows-msvc build --release --locked
.\target\release\voyager-control.exe
```

</details>

## Features

### Central display

<p align="center">
  <a href="assets/screenshots/lcd.png"><img src="assets/screenshots/lcd.png" width="100%" alt="LCD editor showing three pages and a preview of memory usage, CPU load, and temperature"></a>
  <br>
  <em>160 × 80 pixel LCD · Up to 8 pages with 6 widgets per page</em>
</p>

Open **Display → + Widget** to add clocks, sensor readings, or charts. Drag widgets to move or resize them. Choose a still image or animated GIF as the background and enable automatic page rotation. Select **Save to LCD** to send the layout to the display.

| RGB keyboard | S keys |
| :--- | :--- |
| [![Keyboard preview and lighting effects](assets/screenshots/keyboard.png)](assets/screenshots/keyboard.png) | [![Top bar actions and color assignments](assets/screenshots/s-keys.png)](assets/screenshots/s-keys.png) |
| Choose from 14 lighting options, including effects that respond to typing. Changes are saved automatically. | Assign applications, media controls, or thermal modes to S1–S10. Customize the bar colors and select **Save keys** to apply your changes. |

### System and profiles

<p align="center">
  <a href="assets/screenshots/system.png"><img src="assets/screenshots/system.png" width="61%" alt="System settings for appearance, language, and device connections"></a>
  <a href="assets/screenshots/profiles.png"><img src="assets/screenshots/profiles.png" width="35%" alt="New profile panel showing the default settings"></a>
</p>

- **System** — Choose English or Spanish, switch themes, and set Voyager to start in the system tray when Windows starts.
- **Switch profile** — Save the LCD layout, S key assignments, keyboard lighting, and thermal mode together. Use **System → Profile backup** to import or export `.voyager` files with their backgrounds included.

## Thermal modes

[![Six thermal modes in the Status view with Chill selected and the current temperature displayed](assets/screenshots/status.png)](assets/screenshots/status.png)

In my tests, switching from Quiet to Extreme doubled the fan speed. CPU performance improved, but the steady temperature dropped by just one degree, from 90 °C to 89 °C. I added two modes that disable CPU boost to give users more control over that trade-off. **Cooling** prioritizes lower temperatures. **Chill** favors quieter fans and allows the laptop to run warmer.

### Thermal modes under load

S1–S5 are the default shortcuts. You can assign Chill to any S key. Temperatures refer to the embedded controller (EC) thermal zone.

| Mode | Key | Fan profile | EC temperature | RPM | Basis |
| :--- | :---: | :--- | ---: | ---: | :--- |
| Quiet | S1 | Low | 90 °C | 2,710 | Measured |
| Balanced | S2 | Intermediate | 89–90 °C | ≈4,100 | Estimate |
| Extreme | S3 | High | 89–95 °C | 5,440 | Steady to peak |
| **Cooling** | S4 | Extreme curve | **61 °C** | **3,670** | Measured |
| Extra | S5 | BIOS User profile | 89–95 °C | 2,710–5,440 | Comparison only |
| **Chill** | Assignable | Quiet curve | **69 °C** | **2,310** | At 4 minutes |

**Test conditions.** I ran all 16 threads of a Ryzen 9 6900HS at 100% on a Voyager a1600 for 3–4 minutes per tested mode. Cooling stabilized at 61 °C with the maximum processor state at 100%. Chill was still warming up by about 2 °C per minute at the end of the test.

**Balanced and Extra** were not tested. The Balanced estimate uses the steady temperatures and average fan speed of Quiet and Extreme. The Extra row shows the full span of those two tests for comparison only. Actual behavior depends on the BIOS User profile. With the 230 W adapter, [Corsair lists](https://www.corsair.com/us/en/explorer/gamer/gaming-laptops/corsair-voyager/) 130 W for Balanced and up to 155 W for Extra.

<details>
<summary>When Voyager limits CPU performance</summary>

Every two seconds, Voyager checks the EC temperature and adjusts the maximum processor state in the Windows power plan. For example, at 69 °C in Chill mode, a limit of 100% stays at 100%. The laptop can remain below 80 °C.

| Maximum processor state adjustment | Cooling | Chill |
| :--- | ---: | ---: |
| Raise by 5 percentage points, up to 100% | Below 62 °C | Below 80 °C |
| Keep the current limit | 62–66 °C | 80–85 °C |
| Lower by 5 percentage points if above 85% | 67–69 °C | 86–89 °C |
| Immediately set the limit to 50% | 70 °C or above | 90 °C or above |

After an emergency reduction, gradual recovery begins below 62 °C in Cooling mode or below 80 °C in Chill mode. When you leave either mode, Voyager attempts to restore the original settings.

</details>

## Hardware guide

Open **System → Device connection** and check that **Bar and LCD** and **RGB keyboard** are connected. Voyager tries to reconnect both devices when Windows resumes from sleep. If either device stops responding, select **Reconnect**.

| Component | How to check it |
| :--- | :--- |
| LCD | Save a page with a clock and compare it with the preview. When the LCD reconnects, it displays the saved layout while any unsaved draft remains in the editor. |
| S keys and arrows | Test an action and a color on each key. If a key also triggers a Windows shortcut, note which key and shortcut were involved. |
| RGB keyboard | Try a solid color, then **Typing ripple**. Each ripple should start at the key you press. |
| Thermal modes | Check the Uniwill ACPI driver if the temperature is missing or you cannot switch modes. |
| GPU sensors | GPU activity and temperature are available only when the AMD driver exposes those readings. |

<details>
<summary>PowerShell diagnostics and recovery</summary>

Open PowerShell in the folder containing the executable. If you built from source, use `target\release` and replace `VoyagerControlV2.exe` with `voyager-control.exe` in the commands below.

```powershell
.\VoyagerControlV2.exe --lcd-info
.\VoyagerControlV2.exe --thermal
```

The first command should report **160 × 80 pixels**. The second compares the EC thermal zone with the Windows reading. The EC reading can differ from the CPU package temperature.

If the bar stays in software mode after an unexpected shutdown, exit Voyager completely from the system tray and run this command to return control to the firmware.

```powershell
.\VoyagerControlV2.exe --restore-bar-mode
```

</details>

## Privacy and storage

Voyager stores profiles, preferences, and key assignments in `%APPDATA%\VoyagerControl`. To open this folder, press **Win + R**, paste the path, and press **Enter**.

Before sharing a `.voyager` file, review its background images and the application paths assigned to the S keys. The backup may include personal images and your Windows username.

### Linux (beta)

On Linux the app includes the LCD, S keys, RGB keyboard, profiles, sensors and thermal modes. **It has not been tested on a Voyager a1600 running Linux yet.** Tests cover the window, tray, permissions and packages on Ubuntu 22.04 and 24.04 with simulated hardware.

Download a package from [Releases](https://github.com/poncho-ajmv/voyager-control/releases). It needs glibc 2.35 or later (Ubuntu 22.04, Debian 12 and newer systems), X11 or XWayland, and OpenGL.

```sh
# Debian, Ubuntu and derivatives
sudo apt install ./voyager-control_*_amd64.deb

# Other distributions: --setup installs the permissions once
chmod +x VoyagerControl-*-linux-x86_64.AppImage
sudo ./VoyagerControl-*-linux-x86_64.AppImage --setup
./VoyagerControl-*-linux-x86_64.AppImage
```

To remove the AppImage permissions, run it with `sudo` and `--remove-setup`. Always open the app itself without `sudo`.

| Feature | What it needs on Linux |
| :--- | :--- |
| LCD, S keys, RGB keyboard | The permissions from the `.deb` or `--setup` |
| Thermal modes | Also the `acpi_call` module: `sudo apt install acpi-call-dkms` on Debian and Ubuntu, `acpi_call-dkms` on Arch. Secure Boot requires signing the module; the Ubuntu installer guides you |
| Reactive keyboard effect | Reading key presses: `sudo usermod -aG input $USER`, then log in again. It is optional because it lets your programs read what you type |
| Tray icon | KDE, Xfce, Cinnamon or Ubuntu. On GNOME without the AppIndicator extension the window always stays visible |
| Choosing files | `zenity` or `kdialog` |

The app does not run as administrator. A separate process, authorized through polkit, accepts only the four thermal modes and the processor limit, and checks that the computer is a Voyager a1600. If the app closes unexpectedly, that process restores the processor.

**Debugging.** If something fails, save a report with `voyager-control --report > report.txt` (or the AppImage with `--report`) and attach it to an issue. The report is read-only. It lists drivers, permissions, sensors and CPU settings, and leaves out serial numbers, host and user names.

<details>
<summary><strong>Build on Linux</strong></summary>

On Debian and Ubuntu, this command installs the tools and the `acpi_call` module, runs the tests, builds the packages, installs the `.deb` and saves a report in `dist/report.txt`:

```sh
bash packaging/linux/dev.sh
```

The [first test guide](packaging/linux/PRUEBAS.md) (in Spanish) lists the checks to run on the laptop.

On other distributions, use a current stable Rust toolchain and a C linker. `packaging/linux/build.sh` creates both packages in `dist/` and needs `dpkg-deb`, `mksquashfs`, `objdump`, `curl` and `libxkbcommon-x11-0`.

```sh
cargo test --locked
cargo run --release --locked
bash packaging/linux/build.sh
```

</details>

## Roadmap

- Test the Linux beta on a Voyager a1600 and fix what comes up.
- Publish the stable Linux version.

## Architecture

Voyager Control is a desktop application built with Rust and `eframe`. The three C4 views below show how the application interacts with the laptop, stores data, and coordinates its internal components.

### Level 1 · System context

Voyager uses Windows or Linux interfaces to receive key events, read sensors, and manage power settings. It sends display frames and lighting commands to the S key bar, LCD, and keyboard over USB HID.

```mermaid
flowchart TB
    User(["Voyager a1600 user"])
    App["Voyager Control V2"]
    OS["Windows or Linux and device drivers"]
    Bar["S key bar and LCD"]
    Keys["RGB keyboard"]
    User -->|Configures the laptop| App
    App -->|Reads sensors and adjusts power settings| OS
    OS -->|Reports key presses and resume events| App
    App -->|Sends images and colors over USB HID| Bar
    App -->|Sends lighting effects over USB HID| Keys
```

### Level 2 · Containers and storage

A single executable provides the graphical interface and command-line diagnostics. Voyager stores settings locally and uses `.voyager` files to transfer profiles between installations.

```mermaid
flowchart TB
    subgraph Local["Voyager Control on Windows or Linux"]
        Exe["voyager-control · Rust and eframe"]
        Data[("Local files · Profiles and preferences")]
        Exe -->|Reads and saves settings| Data
    end
    File["Portable profile · .voyager"]
    Exe -->|Imports and exports profiles with backgrounds| File
```

### Level 3 · Application components

`VoyagerApp` manages the interface and application state. Three worker threads handle physical input, HID communication, and thermal readings. They exchange commands and events with the main thread through Rust channels.

```mermaid
flowchart LR
    subgraph App["Voyager Control · Modules in src/"]
        Main["app.rs · Startup and diagnostics"]
        Input["platform/…/raw_input.rs · Physical input"]
        UI["gui.rs · VoyagerApp"]
        Store["profiles.rs · Profiles"]
        Managed["gui/managed_mode.rs · Thermal control"]
        LCD["gui/lcd_render.rs · LCD rendering"]
        RGB["gui/keyboard_effects.rs · Lighting"]
        HID["gui/hid.rs · Devices and EC sensors"]
        Main -->|Starts| UI
        Input -->|Reports key presses| UI
        UI -->|Loads and saves profiles| Store
        UI -->|Applies thermal mode| Managed
        UI -->|Renders pages| LCD
        UI -->|Generates effects| RGB
        UI -->|Sends images and colors| HID
        HID -->|Reports connection and temperature| UI
    end
```

## Support

To report a problem, open **Issues → New issue → Report a bug** on GitHub. Include your Windows version or Linux distribution, the steps you took, and what happened. Hide personal information in any screenshots you attach.

## License

Copyright © 2026 poncho-ajmv.

Voyager Control is distributed under the [Voyager Control License, version 1.0](LICENSE). You may use, study, modify, and redistribute the software and its documentation free of charge.

You may not sell the software or its derivatives, or charge for downloads, access, licenses, or use. Redistribution must preserve the license, copyright notice, and requirement to distribute the software free of charge. Modified versions must identify the changes made.

Third-party components are subject to their respective licenses.
