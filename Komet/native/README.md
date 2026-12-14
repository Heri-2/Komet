# Komet for Windows, native Rust edition

The Windows x64 executable is produced at `dist/Komet.exe`. Run it from a permanent folder on a normal Windows desktop and tap the Windows key. Komet reuses the existing Nexo profile for preferences and launch history. The gear opens appearance, startup, and administrator options. Volume and power are on the search bar. The existing launcher configuration determines the hotkey and language. The launcher opens on the monitor under the pointer. If no installed app matches, choose the Google search result to open the default browser.

Quit an older Nexo or Komet instance before running the Rust release. The **Shortcut** row in Appearance captures a new hotkey and saves it to `%APPDATA%\Nexo\launcher.ini`, so a restart is not needed; press Escape while capturing to keep the old binding. The same file holds `language=en`, `es`, or `vi` for English, Spanish, and Vietnamese. `shortcut=Win` opens Komet on a lone Windows-key tap. A chord such as `shortcut=Ctrl+Alt+Space` can open it instead. Set `replaceStart=true` to keep Windows-key and Explorer Start-button replacement with a separate chord. `showTaskbar=true` asks PixelPerch to restore its dock whenever the launcher opens.

PixelPerch starts Komet with `komet.exe --open`, or `--toggle` when it owns the Start button. If Komet is already running, the second process broadcasts the registered message `PixelPerchKometOpen` (WPARAM 0 shows the launcher, WPARAM 1 toggles it) and exits.

Use the chevron on an app result to expand its actions for administrator launch, file location, and uninstall. The launcher uses the app's Windows Shell action where available. Uninstall falls back to Windows Settings, which handles confirmation.

The appearance menu offers System, Light, Dark, Graphite, Porcelain, Linen, Pixel, Material UI, Coder, and Gay Mode independently of Glassmorphism. Material UI uses lavender surfaces and a violet accent. Coder adds a monospace search field with a mint prompt. Gay Mode adds a rainbow border to a dark plum background. System and Pixel follow Windows light and dark mode. The other palettes stay fixed.

The search bar shows the local time (`HH:mm`, 24-hour) above the date (`dd/mm/yyyy`). Turn off **Show clock** in Appearance to reclaim the space for search.

**Meteor speed** and **Meteor duration** in Appearance control how fast the opening effect travels and how long it lasts. Komet previews the effect after a slider adjustment when border meteors and Windows animations are enabled.

Search includes Windows Settings pages and installed Control Panel items. Exact names rank first. Among matches at the start of any word, Komet prioritizes apps you launch more often through Komet. For example, typing `c` can put Google Chrome above Camera. When launch counts tie, a match at the start of the name wins. An empty query keeps the search bar collapsed.

Apps rank ahead of settings at the same match quality. With seven or more matching apps, at most one settings result appears. With three to six apps the limit is two, and with one or two apps it is three. When no apps match, settings can fill the list. Komet also indexes individual Control Panel actions from Windows All Tasks. Type `envi` or `biến môi trường` to find **Edit the system environment variables**. It opens the Advanced tab of System Properties, where you can select **Environment Variables**.

Open **Volume** from the speaker icon to adjust the default output, system notification sounds, and individual apps. The mixer measures audio while the panel is open and allows brief pauses between sounds. System sounds and apps muted or set to zero stay adjustable when you reopen the mixer, as long as their Windows audio sessions still exist. [Windows Core Audio sessions](https://learn.microsoft.com/en-us/windows/win32/coreaudio/core-audio-interfaces)

Turn on **Start with Windows** in Appearance or the tray menu to open Komet at sign-in. Regular startup uses the current user's Run key. Administrator mode uses a per-account Task Scheduler logon task that works on battery power. Both modes also create a **Nexo** shortcut in `shell:startup`. It runs `%APPDATA%\Nexo\Startup\Nexo.cmd`, which waits six seconds and launches the adjacent shortcut with normal user permissions. Komet keeps only one instance. If the elevated task fails, the backup can still open Komet without administrator privileges.

After moving or renaming Komet, launch the new copy once to update the startup targets. Turn off **Start with Windows** in Komet to remove both registrations and the backup files. Disabling one Startup entry in Windows only affects that entry. Test profiles using `KOMET_DATA` leave sign-in settings untouched. [Windows Startup apps](https://support.microsoft.com/en-us/windows/experience/startup-boot/configure-startup-applications-in-windows) · [Task Scheduler security contexts](https://learn.microsoft.com/en-us/windows/win32/taskschd/security-contexts-for-running-tasks)

Appearance uses the current monitor's work area. When the settings extend beyond the available height, use the mouse wheel, Page Up, Page Down, or Tab to reach the remaining controls. The search bar stays fixed.

## Build

Run these commands from the repository root in Windows PowerShell.

```powershell
powershell -ExecutionPolicy Bypass -File .\build-native.ps1 -InstallToolchain
powershell -ExecutionPolicy Bypass -File .\build-native.ps1 -Test
powershell -ExecutionPolicy Bypass -File .\tests\VerifyNative.ps1
```

Toolchain setup installs stable Rust and the Windows GNU LLVM target through rustup and uses LLVM MinGW for linking and resources. The installation is local to `dist/rust-toolchain`. Build dependencies are locked in Cargo.lock. The application uses Windows system libraries at runtime.

With other Komet instances closed, run `powershell -ExecutionPolicy Bypass -File .\tests\VerifyNative.ps1 -WinKeyOnly` on the interactive desktop. It simulates left and right Windows-key taps through the keyboard hook with `shortcut=Win`, checks focus in the search field, and verifies that a second tap closes Komet and releases Win.

![Native Rust glass mode and appearance settings](../docs/screenshots/rust-glass.png)

## Architecture

Win32 handles the window, monitor placement, hotkeys, tray icon, and native text editing. The custom controls expose Microsoft Active Accessibility roles, names, values, selection, and actions. Direct2D and DirectWrite draw into a DirectComposition surface backed by D3D11. The graphics device and text formats initialize on a worker thread. The window thread attaches the prepared resources when they are ready. The catalog worker owns app discovery and icon extraction. A separate command worker handles launches, preferences, volume, and autostart, so a slow Shell scan or icon provider cannot delay commands in that queue. Both threads initialize their own COM apartment and block for work when idle. Successful launches are reported before usage history is written. [Windows COM threading](https://learn.microsoft.com/en-us/windows/win32/com/processes--threads--and-apartments)

During animation, a one-shot timer schedules successive deadlines at the display's configured refresh interval and skips deadlines that have passed. The timer stops after the final frame. Outside animation, rendering responds to invalidation. An icon arriving for a previous search stays cached for reuse. Windows-key replacement also handles Explorer Start buttons. A separate UI Automation worker refreshes the hit areas in response to taskbar changes and skips hidden taskbars. [Windows UI Automation threading](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading)

The in-repository GPUI prototype covers shortcut search only. GPUI would still require bespoke taskbar, accessibility, focus, and backdrop integration in this app. WinUI would add framework and package initialization. PixelPerch's native renderer uses D3D11, Direct2D, and DirectWrite with a Windows Composition drawing surface. Komet uses the same graphics APIs with a DirectComposition surface for content and a clipped Windows Composition visual for glass. DirectComposition updates only the painted panel and clears its previous footprint when it shrinks. [PixelPerch graphics device](https://github.com/Rover1218/PixelPerch/blob/main/src/render/device.rs) · [DirectComposition surface documentation](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositionsurface-begindraw)

Glassmorphism uses a pill silhouette for the collapsed search bar and keeps the same outer radius during expansion. Roundness still applies to the search field, buttons, and rows. A Windows Composition backdrop and the Direct2D panel share the pixel-aligned bounds and radius. Glass adds a translucent tint and directional rim highlights. **Backdrop blur** sets the Gaussian blur strength, with zero leaving the desktop sharp. **Tint opacity** controls the tint independently. The launcher follows the Windows transparency setting. [Windows Composition backdrop effects](https://learn.microsoft.com/en-us/uwp/api/windows.ui.composition.compositor.createbackdropbrush)

Windows contrast themes use the system's paired window and selection colors. The search field, selected text, result rows, and focus outlines follow those colors. The launcher refreshes them on `WM_SYSCOLORCHANGE`. When Windows disables transparency or overlapping content, the panel uses an opaque surface. [Windows contrast settings](https://learn.microsoft.com/en-us/windows/win32/winauto/high-contrast-parameter) · [Windows system colors](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getsyscolor)

Opening and closing combine an opacity fade with a 97.8–100% scale transition anchored at the top center. The window region, backdrop, Direct2D content, and pointer coordinates share the current scale. The rendering surface keeps its steady-size allocation throughout the transition and clears only the current and previous footprint. Reopening reverses the transition from its current value. Reduced motion settles the interface directly. [Direct2D transforms](https://learn.microsoft.com/en-us/windows/win32/learnwin32/applying-transforms-in-direct2d)

Appearance preferences, launch counts, language, and shortcut configuration load from the existing Komet profile. Roundness accepts 0–100% and converts the C# slider's 0–50 scale while continuing to write a C#-compatible radius. Native icon cache entries use their own directory. The launcher compiles its English, Spanish, and Vietnamese labels, prompts, and accessibility text from [one resource file](src/strings.rs). Windows supplies installed application names and native error details.

During an administrator restart, the current instance remains responsible for completing the settings write. The replacement waits for that process to exit before reading the profile. Duplicate starts exit before reading settings or requesting elevation. The instance marker uses a named mutex with synchronization access. [Windows named mutex access](https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-createmutexexw)


## Windows desktop verification

The release smoke test drove the registered Ctrl+Alt+F11 chord in a temporary profile and entered a live Shell search. It followed Tab from search to Volume and Appearance, used Space to select Glassmorphism without changing the query, and verified the persisted mode. It checked the rounded window region, the volume panel, power confirmation and cancellation, screen-reader names for search and results, five repeated show/hide cycles, and clean process exit. Run the smoke test with `-Accessibility -Language es` or `-Accessibility -Language vi` for translated search, settings, and confirmation checks. The optional launch check opened Character Map and the Microsoft Store Calculator and observed the launcher dismiss. Rendered window captures show icons, results, sliders, the two border beam heads and the inline power controls.

The Rust tests check Windows-key tap versus chord classification, legacy shortcut names and preferences, accented app search, Google query encoding, and the meteor geometry, half-perimeter separation, travel, fade and endpoint.

Run `VerifyNative.ps1 -Gpu` to record an idle GPU Engine sample. Add `-Capture` for window captures, `-LaunchApps` to exercise application launching, `-Accessibility` to check the native accessibility provider, `-BackdropProbe` to check real desktop blur and corner pixels against a striped test pattern, or `-OutsideClick -Monitors` to check click-through and physical monitor placement. Use `-Motion` with Windows animations enabled to observe opening, closing, and reversal at the window's real dimensions. `-Desktop` checks the taskbars, work areas, and visible PixelPerch windows through show, hide, and exit. It also checks that a borderless fullscreen fixture retains focus and geometry. The smoke profile uses Ctrl+Alt+F11 so the OS can deliver a test hotkey without opening the Windows Start menu.

Use `-ReducedMotion` with Windows animations disabled to check that the launcher opens at its final size on every repeat. An isolated executable exercised both light and dark contrast palettes and reduced motion independently. Pixel samples confirmed opaque contrast backgrounds and the expected background and text colors in the selection. The reduced-motion run with transparency enabled still blurred the striped background. These checks used temporary test palettes and left the desktop's Windows settings intact.

The `-Handoff -PostedHotkey -Accessibility -Language vi` check stages a change from a 512-pixel Spanish profile to a 620-pixel Vietnamese profile while the replacement is waiting. It verifies the updated window and translated search label after the predecessor exits, then checks that a duplicate exits cleanly. In a separate timeout check, the replacement exited after about five seconds while its predecessor remained active and the temporary profile stayed unwritten. The consent dialog and sign-in task require interactive account testing.

### Measurements

Single-machine observations. Startup means process start to discovery of the launcher HWND. Activation means the test trigger to visibility plus DwmFlush. These application-side measurements include harness overhead and do not measure physical input-to-photon latency.

| Measurement | Rust release | Current C# release |
| --- | ---: | ---: |
| Startup to HWND | 80.3 ms | 653.4 ms |
| First registered hotkey to visibility plus DwmFlush | 199.7 ms | Unmeasured |
| Five warm shows, median plus DwmFlush | 22.8 ms | Unmeasured |
| Hidden working set / private bytes | 80.46 / 70.16 MiB | 110.5 / 103.91 MiB |
| Hidden process CPU over 5 s | 15.625 ms | 0 ms |
| Process-attributed GPU engine use, hidden | 0% | Unmeasured |

The table records a regular Rust launch without a waiting predecessor. The run exercised search, rapid expansion changes, animation reversal, multi-monitor placement, and coexistence with PixelPerch. The first activation used the registered chord. The warm samples used posted hotkey messages. The C# sample stayed hidden because its fullscreen guard excluded the maximized foreground window and the test fixture could not take foreground. The GPU sample excludes work attributed to Desktop Window Manager. Idle process counters are sampled and include scheduler quantization.

Two throwaway executables added the same three-second delay before app enumeration. With Notepad already present in the test profile's index, the original queue took 3,458 ms from Enter to launcher dismissal and dismissed after the index refresh. With the catalog in a separate worker, dismissal took 330 ms while the scan was still pending. Both runs observed a real Notepad window. A separate run of the published executable opened Notepad and dismissed in 300 ms. These times include application launch and the dismissal animation on this machine.

### GPU workload

A separate off-screen D3D11 compute process completed 44,480 dispatches over approximately 15 seconds. A process-attributed GPU Engine sample immediately before the launcher test reported 75.5% for the load process. The Rust release recorded 186.3 ms to first show and a 32.0 ms median across five warm shows, including DwmFlush. After rapid query changes, the final clear took 109.7 ms to reach the collapsed height. Opening, closing, and reversal passed. Windows granted foreground and Escape restored the preceding window. The GPU counter did not return a valid idle sample during this run. An in-game frame-rate comparison remains unmeasured.

### Remaining validation

Two physical displays passed placement checks at 96 DPI, including the display above the primary. The non-activating click fixture received the mouse event while Komet dismissed, and Escape restored the preceding foreground window. The launcher can rise above a borderless fullscreen window on explicit activation. The fullscreen window keeps its bounds and regains focus on dismissal. With Windows taskbar auto-hide enabled and PixelPerch running, the test observed stable work areas, taskbar geometry and visibility, and two visible PixelPerch windows through show, hide, and exit. The Explorer taskbars stayed hidden throughout that configuration, so mouse-edge reveal and a live Start-button click still need interactive validation. Physical Windows-key delivery, mixed-DPI placement, exclusive fullscreen, and activation in an actual game also remain unverified. Autostart and administrator settings need a separate live account test. A controlled striped-window test measured red-channel contrast of 3 with the host backdrop and 31 with the translucent fallback. The desktop samples at all four corners matched before and after overlaying the launcher, at both 620 × 62 and 620 × 417 pixels. Presented-frame timing remains unmeasured.
