# OpenClack

Native macOS keyboard & mouse synced desktop cat companion written in Rust + AppKit (`objc2`).

## Architecture Boundaries

- `src/model.rs`: settings schema, JSON persistence, built-in and user-extensible cat themes (`cats/*.json`) and sound packs (`sounds/`).
- `src/keymap.rs`: macOS virtual keycode to mini-keyboard geometry, display labels, and paw assignment.
- `src/animation.rs`: pure deterministic 60fps animation and 4-phase handover duel state machine (no AppKit dependency; fully unit-tested).
- `src/audio.rs`: pure Rust 16-bit PCM WAV synthesis for mechanical switches, mouse microswitches, and duel vocalizations, plus `NSSound` polyphonic playback.
- `src/render.rs`: CoreGraphics / `NSBezierPath` 2D vector illustration renderer for sitting/walking/dueling cats, mini keyboard, mouse, floating key bubbles, and menu bar icon.
- `src/platform.rs`: macOS `CGEventTap` listener, Input Monitoring / Accessibility checks, secure input detection, fullscreen target detection, and LaunchAgent management.
- `src/ui/`: AppKit main-thread UI (`pet_window.rs`, `settings.rs`, `menu.rs`).

## Verification Commands

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
sh tools/bundle.sh
```

Visual regression preview (renders offline PNG frames for all breeds & poses):

```sh
cargo run -- --render-preview build/preview
```
