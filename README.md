# Komet

<img src="native/assets/komet.png" alt="Komet logo" width="96">

Komet is a keyboard-first launcher for Windows 11 x64, built in Rust. Tap the **Windows key** to find apps and system settings, then press **Enter** to open a result.

## Features

- Search installed apps, Windows Settings, and Control Panel actions. Frequently launched apps move up among similar matches.
- Adjust volume for active apps and Windows notification sounds.
- Customize the look with themes such as Material UI, Coder, and Gay Mode.
- Enable **Start with Windows** to launch Komet at sign-in.

## Getting started

Run `Komet.exe` from a folder you plan to keep. Use **↑** and **↓** to choose a result, or **Esc** to close the launcher. The gear icon opens appearance and startup settings.

If you’re upgrading from Nexo, quit it before opening Komet. Your preferences and launch history carry over.

## Build from source

From the repository root in PowerShell, with the toolchain installed, run the build script.

```powershell
powershell -ExecutionPolicy Bypass -File .\build-native.ps1
```

The executable is written to `dist/Komet.exe`. See the [Windows launcher guide](native/README.md) for toolchain setup and configuration.

Komet is a fork of Nexo. See [LICENSE](LICENSE) for licensing details.
