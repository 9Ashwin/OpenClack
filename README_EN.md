<div align="right">
  <a href="./README.md">简体中文</a> · <strong>English</strong>
</div>

<div align="center">
  <img src="./assets/app-icon.png" alt="OpenClack" width="96" height="96" />
  <h1>OpenClack</h1>
  <p><strong>Native macOS Keyboard & Mouse Synced Desktop Companion</strong><br/>
  Pure Rust + AppKit · Real-time Typing & Left/Right Click Sync · Realistic Cats & Codex Pets Ecosystem · Handover Duel & Multi-Voice Audio</p>
  <p>
    <img src="https://img.shields.io/badge/macOS-13%2B_Apple_Silicon-18181B?style=flat-square&logo=apple&logoColor=white" alt="macOS 13+" />
    <img src="https://img.shields.io/badge/Rust-Native_AppKit-DEA584?style=flat-square&logo=rust&logoColor=18181B" alt="Rust Native AppKit" />
    <img src="https://img.shields.io/badge/Binary-~895KB-16A34A?style=flat-square" alt="Binary Size" />
    <img src="https://img.shields.io/badge/License-MIT-2563EB?style=flat-square" alt="MIT License" />
  </p>
  <p>
    <a href="https://github.com/9Ashwin/OpenClack/releases">Download Release (.dmg)</a> · <a href="https://github.com/9Ashwin/OpenClack/releases/latest/download/OpenClack-demo.mp4">1080p Demo Video (with Audio)</a> · <a href="https://codex-pets.net/">Codex Pets Gallery ↗</a>
  </p>
</div>

<p align="center">
  <img src="./docs/images/demo-preview.gif" alt="OpenClack live typing, mouse click sync, and handover duel demo" width="760" />
  <br/>
  <sub>▲ <strong>Rendered directly by the OpenClack engine</strong>: realistic cats typing with floating key bubbles · 16-direction cursor tracking & left/right click highlights · two-companion handover duel with palette cross-fade · custom RGB keyboard (<a href="https://github.com/9Ashwin/OpenClack/releases/latest/download/OpenClack-demo.mp4">Watch full 1080p MP4 with audio</a>)</sub>
</p>

> **Why OpenClack?** — Built with pure Rust + native macOS AppKit (zero Electron, zero WebView), OpenClack pairs lively companionship with calm focus: defaults to a natural **user-facing desk perspective** (upright keyboard + right-hand mouse, with 1-click flip to companion view), tracks your cursor across 16 directions, plays a crisp duck-out & paw-wave handover when switching companions, and rests quietly still with minimal CPU whenever your hands are off the desk.

---

## Highlights

### 1. Curated Realistic Cats & Codex Pets Ecosystem
- Ships with 8 curated realistic cat presets fetched on-demand from [codex-pets.net](https://codex-pets.net/): **Fluffy Gray Tuxedo, Black Cat, Golden Shaded, Dragon Li Tabby, Ragdoll, Orange Tabby, Calico, and Silver Chinchilla**.
- Full support for **Codex Pets V1 / V2 spritesheets** (including smooth V2 16-direction cursor tracking), static transparent images, and local ZIP/folder imports via URL, pet ID, or `npx` command.

| Realistic Gray Tuxedo · Live Typing & Bubbles | Quick Shift Handover · Paw-Wave Greeting (Interruptible) |
| :---: | :---: |
| <img src="./docs/images/01-kesha-typing.png" alt="Realistic cat typing sync" width="100%" /> | <img src="./docs/images/04-handover-duel.png" alt="Black cat paw-wave handover greeting" width="100%" /> |

### 2. Distinct Left/Right Mouse Clicks & Companion-Matched Keyboards
- Cleanly distinguishes **Left, Right, and Middle clicks** (including Mac Trackpad two-finger click & `Control + Click`) with crisp clipped button highlights and floating bubbles.
- **3 keyboard styles** (Classic 60% Mechanical, Slim Magic Keyboard, Custom RGB Mechanical) and **7 color themes** — defaults to **Auto-Match Companion**, extracting the active companion's real palette and cross-fading smoothly during handovers.

| Left Click (Left Button Lights Up) | Right Click (Right Button Lights Up) |
| :---: | :---: |
| <img src="./docs/images/02a-xiaohei-left-click.png" alt="Mouse left click highlight" width="100%" /> | <img src="./docs/images/02b-xiaohei-right-click.png" alt="Mouse right click highlight" width="100%" /> |

| Golden Shaded · Auto-Matched Palette | Ragdoll · Custom RGB Mechanical |
| :---: | :---: |
| <img src="./docs/images/03-golden-typing.png" alt="Golden Shaded adaptive keyboard" width="100%" /> | <img src="./docs/images/05-ragdoll-rgb.png" alt="Ragdoll RGB keyboard" width="100%" /> |

### 3. Apple Frosted-Glass Settings & Pet Right-Click Menu
- Native `NSVisualEffectView` sidebar with 4 focused tabs (**Companion & Look · Input & Sound · Window & Privacy · Preferences**), live companion preview, and full `⌘V` paste support.
- **Right-click directly on the desktop pet** (or click the fixed menu bar icon) to switch companions, pause sync, toggle privacy/click-through, or recenter.

| Companion & Look | Input & Sound |
| :---: | :---: |
| <img src="./docs/images/settings-companion.png" alt="Companion settings" width="100%" /> | <img src="./docs/images/settings-input.png" alt="Input and sound settings" width="100%" /> |

### 4. Realistic CC0 Cat Handover Audio & Tactile Mechanical Acoustics
- Synthesized mechanical switches (**MX Clear, Linear Red, Clicky Blue, Topre Thock**) and mouse microswitches, plus custom `.wav` packs.
- Built-in realistic CC0 cat banter (**Cat Banter, Cute Meow**) for cat companions (automatically falls back to **Soft Chime** for custom non-cat companions), plus **macOS Glass, macOS Hero, Playful Arcade Duel** with instant preview in Settings and per-pet overrides via `sounds/voices/<pet-id>.wav`.

---

## Architecture & Privacy

- **Pure Native Rust + AppKit**: ~895 KB stripped arm64 binary, zero `Contents/Frameworks`, zero Electron/WebView overhead.
- **Ultra-Low Idle CPU**: 2× Retina cached keyboard base (1 blit per frame, zero repeated CoreText legend shaping) + serene still idle mode.
- **Privacy First**: Listen-only `CGEventTap`, in-memory only, zero keystroke logging or telemetry; automatically hides key feedback during macOS Secure Input (`IsSecureEventInputEnabled`).

---

## Build & Install

```bash
# Check formatting, lints, and tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Build signed release/OpenClack.app and verified DMG
sh tools/bundle.sh
sh tools/dmg.sh

# Install to /Applications/OpenClack.app
sh tools/install.sh
```

### Create a Custom Companion from Your Own Photo with AI
Want your own real cat or character on your desktop?
1. **Quick Single-Image Mode**: Ask any image-capable AI to turn your pet photo into a clean **front-facing sitting PNG on a transparent background**, then import it via **Local File…** (keyboard colors auto-adapt!).
2. **Full 16-Direction Animated Sheet (Codex Pets V2)**: Generate directly on [codex-pets.net](https://codex-pets.net/), or expand the prompt below to generate a V2 spritesheet and import it via `--import-cat`:

<details>
<summary>Expand: Prompt template to turn a pet photo into an OpenClack companion</summary>

```text
Using my uploaded pet/character photo, create a transparent-background desktop companion asset for OpenClack (do NOT draw a desk, monitor, or keyboard):
1. Quick static version: 512x512 transparent PNG, front-facing sitting pose, clean edges.
2. Full animated spritesheet (Codex Pets V2): 1536x2288 transparent WebP/PNG (8 cols x 11 rows, 192x208 per cell):
   - Row 0: Idle & blink; Row 1/2: Walk right/left; Row 3: Paw tap; Row 4: Happy hop;
   - Row 5: Sleep; Row 6: Seated typing taps; Row 7: Curious tilt; Row 8: Duel stance;
   - Row 9-10: 16 clockwise cursor-tracking directions.
Import with: /Applications/OpenClack.app/Contents/MacOS/OpenClack --import-cat "/path/to/image-or-folder"
```

</details>

---

## Inspiration, Third-Party Assets & Attribution

- **Inspiration**: The desktop keyboard & mouse companion concept is inspired by **[Chingyim/Clack-Clack](https://github.com/Chingyim/Clack-Clack)** — thanks to the original author for the delightful idea. OpenClack is an independent clean-room MIT-licensed implementation built from scratch in pure Rust + native AppKit.
- **Source Code License**: OpenClack's source code is open source under the [MIT License](./LICENSE).
- **Third-Party Companion Spritesheets (codex-pets.net)**:
  - The curated companion presets and online URL importer reference community spritesheets hosted on **[codex-pets.net](https://codex-pets.net/)**. Copyright and licensing for all companion artwork remain with their **respective creators and codex-pets.net**.
  - OpenClack **does not bundle, host, or redistribute** third-party spritesheet files in this repository or in release binaries (`.app` / `.dmg`). Spritesheets are fetched directly from the upstream source on demand into the user's local cache (`~/Library/Application Support/OpenClack/cats/`).
  - Preview screenshots and demo clips are shown solely to demonstrate compatibility. If you are a creator and would like your preset reference removed, please open a GitHub Issue and we will remove it promptly.
- **Bundled Cat Handover Audio (CC0)**:
  - The built-in cute cat handover clips (`assets/cat-banter.wav`, `assets/cat-meow.wav`) are edited from **CC0 1.0 Public Domain** audio on Freesound (Sounds #448084 and #813113). Mechanical keyboard and mouse click sounds are synthesized locally in Rust.
