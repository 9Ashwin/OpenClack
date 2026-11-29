<div align="right">
  <a href="./README.md">简体中文</a> · <strong>English</strong>
</div>

<div align="center">
  <img src="./assets/app-icon.png" alt="OpenClack" width="96" height="96" />
  <h1>OpenClack</h1>
  <p><strong>Lightweight Native macOS & Windows Keyboard & Mouse Synced Desktop Companion</strong><br/>
  100% Native Rust (macOS AppKit · Windows Win32 + Direct2D) · Real-time Key & Click Sync · Realistic Cats & Codex Pets Ecosystem</p>
  <p>
    <img src="https://img.shields.io/badge/macOS-13%2B_Universal_(Apple_Silicon_%26_Intel)-18181B?style=flat-square&logo=apple&logoColor=white" alt="macOS 13+ Universal" />
    <img src="https://img.shields.io/badge/Windows-10%2F11_x64-0078D4?style=flat-square&logo=windows&logoColor=white" alt="Windows 10/11" />
    <img src="https://img.shields.io/badge/Rust-100%25_Native-DEA584?style=flat-square&logo=rust&logoColor=18181B" alt="Rust Native" />
    <img src="https://img.shields.io/badge/License-MIT-2563EB?style=flat-square" alt="MIT License" />
  </p>
  <p>
    <a href="https://github.com/9Ashwin/OpenClack/releases">Download Release (macOS .dmg / Windows .exe)</a> · <a href="https://github.com/9Ashwin/homebrew-tap">Homebrew Tap</a> · <a href="https://codex-pets.net/">Codex Pets Gallery ↗</a>
  </p>
</div>

<p align="center">
  <img src="./docs/images/demo-preview.gif" alt="OpenClack realistic gray tuxedo cat typing and mouse click sync demo" width="680" />
  <br/>
  <sub>▲ Fluffy Gray Tuxedo · Real-time typing & key bubbles · 16-direction cursor tracking · Left/Right click highlights · Window drag-lift pose</sub>
</p>

> **Why OpenClack?** — Built with 100% native Rust (macOS AppKit & Windows Win32/Direct2D — zero Electron, zero WebView), OpenClack pairs lively companionship with calm focus: defaults to a natural **user-facing desk perspective** (upright keyboard + right-hand mouse, with 1-click flip to companion view), plays calm complete-cycle animations so fast typing never feels frantic, tracks your cursor across 16 directions, plays a crisp duck-out & paw-wave handover when switching companions, and rests quietly still with minimal CPU whenever your hands are off the desk.

---

## Highlights

### 1. 8 Built-in Realistic Cats (Offline Ready) & Codex Pets Ecosystem
- Bundles 8 curated realistic cats (artwork from [codex-pets.net](https://codex-pets.net/) creators): **Fluffy Gray Tuxedo, Black Cat, Golden Shaded, Dragon Li Tabby, Ragdoll, Orange Tabby, Calico, and Silver Chinchilla** — **works instantaneously offline out-of-the-box with zero download or proxy required**.
- Also supports importing extra **Codex Pets V1 / V2 spritesheets** (including smooth V2 16-direction cursor tracking), static transparent images, and local ZIP/folder imports.

| Realistic Gray Tuxedo · Live Typing & Bubbles | Quick Shift Handover · Paw-Wave Greeting (Interruptible) |
| :---: | :---: |
| <img src="./docs/images/01-kesha-typing.png" alt="Realistic cat typing sync" width="100%" /> | <img src="./docs/images/04-handover-duel.png" alt="Black cat paw-wave handover greeting" width="100%" /> |

### 2. Distinct Left/Right Mouse Clicks & Companion-Matched Keyboards
- Cleanly distinguishes **Left, Right, and Middle clicks** (including Mac Trackpad two-finger click & `Control + Click`) with crisp clipped button highlights and floating bubbles.
- **3 keyboard styles** (Classic 60% Mechanical, Slim Magic Keyboard, Custom RGB Mechanical) and **7 color themes** — defaults to **Auto-Match Companion**, extracting the active companion's real palette and cross-fading smoothly during handovers. Also supports 1-click **Pure Pet Mode (Hide Keyboard & Mouse)** for desk-included V1 sprites or minimal desktop companionship.

| Left Click (Left Button Lights Up) | Right Click (Right Button Lights Up) |
| :---: | :---: |
| <img src="./docs/images/02a-xiaohei-left-click.png" alt="Mouse left click highlight" width="100%" /> | <img src="./docs/images/02b-xiaohei-right-click.png" alt="Mouse right click highlight" width="100%" /> |

| Golden Shaded · Auto-Matched Palette | Ragdoll · Custom RGB Mechanical |
| :---: | :---: |
| <img src="./docs/images/03-golden-typing.png" alt="Golden Shaded adaptive keyboard" width="100%" /> | <img src="./docs/images/05-ragdoll-rgb.png" alt="Ragdoll RGB keyboard" width="100%" /> |

### 3. Native Settings & Pet Right-Click Menu (macOS & Windows)
- **macOS**: Native `NSVisualEffectView` frosted-glass sidebar with 4 focused tabs (**Companion & Look · Input & Sound · Window & Privacy · Preferences**), live companion preview, and `⌘V` paste support.
- **Windows**: Native Win32 4-tab Settings window with Windows 11 rounded corners, Direct2D rendering, `Ctrl+V` import, and Per-Monitor DPI V2 scaling.
- **Right-click directly on the desktop pet** (or click the menu bar / system tray icon) to switch companions, pause sync, toggle privacy/click-through, or recenter.

| macOS Native Frosted-Glass Settings | Windows Native Direct2D Fluent Settings |
| :---: | :---: |
| <img src="./docs/images/settings-companion.png" alt="macOS Companion settings" width="100%" /> | <img src="./docs/images/win-settings-companion.png" alt="Windows Direct2D Fluent Companion settings" width="100%" /> |

| macOS Input & Sound | Windows Input & Sound |
| :---: | :---: |
| <img src="./docs/images/settings-input.png" alt="macOS Input and sound settings" width="100%" /> | <img src="./docs/images/win-settings-input.png" alt="Windows Direct2D Fluent Input and sound settings" width="100%" /> |

### 4. Cute Cat Handover Audio & Tactile Mechanical Acoustics
- **Keyboard & Mouse Acoustics**: Pure-Rust synthesized mechanical switches (**MX Clear, Linear Red, Clicky Blue, Topre Thock**) and mouse microswitches, plus custom `.wav` packs.
- **Cute Cat Handover Sound**: Cat companions play a cute kitten meow (automatically falling back to **Soft Chime** for non-cat companions), alongside chime, crisp tone, and playful arcade chord presets with instant audition and per-pet `sounds/voices/<pet-id>.wav` overrides.

---

## Architecture & Privacy

| Dimension | Implementation |
| --- | --- |
| **Dual-Platform Native** | Shared pure-Rust core (state machine / keymap / audio synthesis / spritesheet parser); macOS uses `objc2` AppKit (Universal `arm64 + x86_64`), Windows uses `windows-rs` Win32 + Direct2D + DirectWrite + WinMM — **zero Electron / zero WebView** |
| **Calm & Low CPU** | Cached static keyboard base + complete-cycle calm animation pacing + near-zero idle CPU when hands are off the desk |
| **Privacy First** | macOS listen-only `CGEventTap` / Windows read-only `Raw Input` (`RIDEV_INPUTSINK`); strictly in-memory, zero keystroke logging or telemetry; macOS auto-hides feedback during Secure Input |
| **Fullscreen Courtesy** | Both platforms auto-hide over fullscreen apps in your list; Click-Through mode resets on restart so the pet is never stuck |
| **Auto-Update** | Built-in background update checks against GitHub Releases plus 1-click verified download, atomic self-replace, and automatic restart on both macOS & Windows |

---

## Quick Install & Build

### Option 1: One-Line Install (Recommended)

**macOS (Homebrew — Apple Silicon & Intel Universal, clears quarantine automatically)**
```bash
brew install --cask 9Ashwin/tap/openclack
```

**Windows 10 / 11 (PowerShell — fetches latest release, verifies SHA-256, unblocks file & adds Start Menu shortcut)**
```powershell
irm https://raw.githubusercontent.com/9Ashwin/OpenClack/main/install.ps1 | iex
```

> Re-run the same command anytime to upgrade cleanly, or use the built-in 1-click auto-updater.

### Option 2: Download Prebuilt Release
Grab the latest release from [GitHub Releases](https://github.com/9Ashwin/OpenClack/releases):
- **macOS (Universal · Apple Silicon & Intel, macOS 13+)**: Download `OpenClack-macOS-Universal.dmg`, drag to `Applications`, and grant **Input Monitoring** on first launch.
- **Windows (Windows 10/11 x64)**: Download portable `OpenClack-Windows-x64.exe` (or `.zip`), double-click to run — no installer or admin rights required (if Windows SmartScreen prompts on first launch, click **More info → Run anyway**). Right-click the pet or taskbar tray icon for Settings.

### Option 3: Build from Source
```bash
# Check formatting, lints, and tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# macOS: Build signed Universal release/OpenClack.app + DMG and install
sh tools/bundle.sh && sh tools/dmg.sh && sh tools/install.sh

# Windows (MSVC): Build single-file native release EXE (with icon & PerMonitorV2 manifest)
cargo build --release
```

### Quick CLI Import
```bash
# macOS
/Applications/OpenClack.app/Contents/MacOS/OpenClack --import-cat 'https://codex-pets.net/#/pets/lihua-cat'

# Windows (PowerShell)
.\OpenClack-Windows-x64.exe --import-cat 'https://codex-pets.net/#/pets/lihua-cat'
```

### Custom Audio & Asset Directory
- **macOS**: `~/Library/Application Support/OpenClack/`
- **Windows**: `%APPDATA%\OpenClack\`
- `cats/` — Cached or imported companion spritesheets & extracted palettes
- `sounds/keyboard/*.wav` — Custom mechanical keyboard sound packs
- `sounds/mouse/*.wav` — Custom mouse click sounds
- `sounds/voices/<pet-id>.wav` — Per-companion handover voice (or `sounds/duel.wav` global override)

### Create a Custom Companion from Your Own Photo with AI
Want your own real cat or character on your desktop?
1. **Quick Single-Image Mode**: Ask any image-capable AI to turn your pet photo into a clean **front-facing sitting PNG on a transparent background**, then import it via **Local File…** (keyboard colors auto-adapt!).
2. **Full 16-Direction Animated Sheet (Codex Pets V2)**: Generate directly on [codex-pets.net](https://codex-pets.net/), or expand the prompt below to generate a V2 spritesheet and import it via `--import-cat`:

<details>
<summary>Expand: Prompt template to turn a pet photo into an OpenClack companion</summary>

```text
Using my uploaded pet/character photo, create a transparent-background desktop companion asset for OpenClack (macOS & Windows — do NOT draw a desk, monitor, or keyboard):
1. Quick static version: 512x512 transparent PNG, front-facing sitting pose, clean edges.
2. Full animated spritesheet (Codex Pets V2): 1536x2288 transparent WebP/PNG (8 cols x 11 rows, 192x208 per cell):
   - Row 0: Idle & blink; Row 1/2: Walk right/left; Row 3: Paw wave (left click); Row 4: Lifted/hop (window drag);
   - Row 5: Sleep; Row 6: Seated typing taps; Row 7: Curious/grooming (right click); Row 8: Alert pose (middle click);
   - Row 9-10: 16 clockwise cursor-tracking directions.
Import via Settings → Local File…, or CLI:
- macOS: /Applications/OpenClack.app/Contents/MacOS/OpenClack --import-cat "/path/to/image-or-folder"
- Windows: .\OpenClack-Windows-x64.exe --import-cat "C:\path\to\image-or-folder"
```

</details>

---

## Inspiration, Third-Party Assets & Attribution

- **Inspiration**: The desktop keyboard & mouse companion concept is inspired by **[Chingyim/Clack-Clack](https://github.com/Chingyim/Clack-Clack)** — thanks to the original author for the delightful idea. OpenClack is an independent clean-room MIT-licensed implementation built from scratch in pure Rust (native macOS AppKit & native Windows Win32/Direct2D).
- **Source Code License**: OpenClack's source code is open source under the [MIT License](./LICENSE).
- **Third-Party Companion Spritesheets (codex-pets.net)**:
  - The 8 bundled realistic cats and online URL importer originate from community artwork on **[codex-pets.net](https://codex-pets.net/)**. Copyright and licensing for all companion artwork remain with their **respective creators and codex-pets.net**.
  - If you are a creator and would like your artwork removed from the bundled presets, please open a GitHub Issue and we will remove it promptly.
