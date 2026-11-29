//! Pure 60fps animation and handover duel state machine (no AppKit dependencies).
use crate::keymap::{extra_key_label, lookup_key, PawSide};
use std::collections::HashMap;

pub const HANDOVER_APPROACH_SECS: f64 = 1.15;
pub const HANDOVER_DUEL_SECS: f64 = 3.00;
pub const HANDOVER_RETREAT_SECS: f64 = 1.15;
pub const HANDOVER_SETTLE_SECS: f64 = 0.85;
pub const HANDOVER_TOTAL_SECS: f64 =
    HANDOVER_APPROACH_SECS + HANDOVER_DUEL_SECS + HANDOVER_RETREAT_SECS + HANDOVER_SETTLE_SECS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

impl MouseButton {
    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "左键",
            Self::Right => "右键",
            Self::Middle => "中键",
        }
    }
}

#[derive(Debug, Clone)]
pub struct KeyBubble {
    pub label: String,
    /// Horizontal anchor in scene coordinates (0.0..1.0 relative to keyboard/mouse area).
    pub anchor_x: f64,
    /// True if anchored over the mouse rather than the keyboard.
    pub over_mouse: bool,
    pub age: f64,
    pub lifetime: f64,
}

impl KeyBubble {
    pub fn progress(&self) -> f64 {
        (self.age / self.lifetime).clamp(0.0, 1.0)
    }

    pub fn alpha(&self) -> f64 {
        let p = self.progress();
        if p < 0.14 {
            p / 0.14
        } else if p > 0.65 {
            1.0 - (p - 0.65) / 0.35
        } else {
            1.0
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
#[allow(dead_code)]
pub struct PawStrike {
    /// 0.0 = resting, 1.0 = fully pressed onto key.
    pub strength: f64,
    /// Target normalized keyboard coordinate (0..1, 0..1).
    pub target_x: f64,
    pub target_y: f64,
    pub age: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandoverPhase {
    Approach,
    Duel,
    Retreat,
    Settle,
}

#[derive(Debug, Clone)]
pub struct HandoverState {
    pub outgoing_breed: String,
    pub incoming_breed: String,
    pub elapsed: f64,
    pub duel_sound_fired: bool,
}

impl HandoverState {
    pub fn phase(&self) -> (HandoverPhase, f64) {
        let t = self.elapsed;
        if t < HANDOVER_APPROACH_SECS {
            (
                HandoverPhase::Approach,
                (t / HANDOVER_APPROACH_SECS).clamp(0.0, 1.0),
            )
        } else if t < HANDOVER_APPROACH_SECS + HANDOVER_DUEL_SECS {
            let local = t - HANDOVER_APPROACH_SECS;
            (
                HandoverPhase::Duel,
                (local / HANDOVER_DUEL_SECS).clamp(0.0, 1.0),
            )
        } else if t < HANDOVER_APPROACH_SECS + HANDOVER_DUEL_SECS + HANDOVER_RETREAT_SECS {
            let local = t - HANDOVER_APPROACH_SECS - HANDOVER_DUEL_SECS;
            (
                HandoverPhase::Retreat,
                (local / HANDOVER_RETREAT_SECS).clamp(0.0, 1.0),
            )
        } else {
            let local = t - HANDOVER_APPROACH_SECS - HANDOVER_DUEL_SECS - HANDOVER_RETREAT_SECS;
            (
                HandoverPhase::Settle,
                (local / HANDOVER_SETTLE_SECS).clamp(0.0, 1.0),
            )
        }
    }

    pub fn is_done(&self) -> bool {
        self.elapsed >= HANDOVER_TOTAL_SECS
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TickEvents {
    pub play_duel_sound: bool,
    pub handover_finished: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpriteClipKind {
    Idle,
    Typing,
    ClickLeft,
    ClickRight,
    ClickMiddle,
}

#[derive(Debug, Clone)]
pub struct AnimationState {
    pub active_breed: String,
    pub time: f64,
    pub blink_timer: f64,
    pub blink_amount: f64,
    /// Gaze offset (-1..1, -1..1).
    pub gaze_x: f64,
    pub gaze_y: f64,
    pub gaze_target_x: f64,
    pub gaze_target_y: f64,
    pub left_paw: PawStrike,
    pub right_paw: PawStrike,
    pub next_privacy_paw: PawSide,
    /// Keycode -> highlight intensity (0..1).
    pub pressed_keys: HashMap<u16, f64>,
    pub bubbles: Vec<KeyBubble>,
    /// Mouse mode blend: 0.0 = keyboard resting, 1.0 = leaning over holding mouse.
    pub mouse_blend: f64,
    pub mouse_idle_timer: f64,
    /// Mouse pad offset (-1..1, -1..1).
    pub mouse_x: f64,
    pub mouse_y: f64,
    pub mouse_target_x: f64,
    pub mouse_target_y: f64,
    /// Relative vector from pet window center to cursor in screen space (used for smooth 16-direction sprites & head parallax).
    pub cursor_dx: f64,
    pub cursor_dy: f64,
    pub smooth_cursor_dx: f64,
    pub smooth_cursor_dy: f64,
    pub mouse_speed: f64,
    /// Coherent sprite clip state machine (prevents fast flashing or mid-clip snapping on Codex Pets).
    pub sprite_clip: SpriteClipKind,
    pub sprite_clip_time: f64,
    pub typing_hold_timer: f64,
    pub typing_step: usize,
    /// Seconds since last keyboard or mouse activity (triggers cozy Row 5 auto-nap after 45s!).
    pub idle_seconds: f64,
    /// Fast-typing burst meter (0..16); crossing 12 triggers a joyful Row 4 flow-state hop!
    pub typing_combo: f64,
    pub last_screen_mouse: Option<(f64, f64)>,
    pub mouse_click_flash: Option<(MouseButton, f64)>,
    pub body_bob: f64,
    pub handover: Option<HandoverState>,
}

impl AnimationState {
    pub fn new(breed: impl Into<String>) -> Self {
        Self {
            active_breed: breed.into(),
            time: 0.0,
            blink_timer: 2.8,
            blink_amount: 0.0,
            gaze_x: 0.0,
            gaze_y: 0.0,
            gaze_target_x: 0.0,
            gaze_target_y: 0.0,
            left_paw: PawStrike {
                strength: 0.0,
                target_x: 0.30,
                target_y: 0.50,
                age: 1.0,
            },
            right_paw: PawStrike {
                strength: 0.0,
                target_x: 0.70,
                target_y: 0.50,
                age: 1.0,
            },
            next_privacy_paw: PawSide::Left,
            pressed_keys: HashMap::new(),
            bubbles: Vec::new(),
            mouse_blend: 0.0,
            mouse_idle_timer: 10.0,
            mouse_x: 0.0,
            mouse_y: 0.0,
            mouse_target_x: 0.0,
            mouse_target_y: 0.0,
            cursor_dx: 0.0,
            cursor_dy: 0.0,
            smooth_cursor_dx: 0.0,
            smooth_cursor_dy: 0.0,
            mouse_speed: 0.0,
            sprite_clip: SpriteClipKind::Idle,
            sprite_clip_time: 0.0,
            typing_hold_timer: 0.0,
            typing_step: 0,
            idle_seconds: 0.0,
            typing_combo: 0.0,
            last_screen_mouse: None,
            mouse_click_flash: None,
            body_bob: 0.0,
            handover: None,
        }
    }

    pub fn request_breed_change(&mut self, next_breed: &str, animate: bool) {
        if self.active_breed == next_breed && self.handover.is_none() {
            return;
        }
        if !animate {
            self.handover = None;
            self.active_breed = next_breed.to_string();
            return;
        }
        let outgoing = self
            .handover
            .as_ref()
            .map(|h| h.incoming_breed.clone())
            .unwrap_or_else(|| self.active_breed.clone());
        if outgoing == next_breed {
            return;
        }
        self.mouse_idle_timer = 10.0;
        self.mouse_blend = 0.0;
        self.bubbles.clear();
        self.pressed_keys.clear();
        self.handover = Some(HandoverState {
            outgoing_breed: outgoing,
            incoming_breed: next_breed.to_string(),
            elapsed: 0.0,
            duel_sound_fired: false,
        });
    }

    pub fn on_key_down(&mut self, keycode: u16, privacy_mode: bool, show_bubbles: bool) {
        if self.handover.is_some() {
            return;
        }
        // Typing pulls the cat back from mouse to keyboard immediately.
        self.mouse_idle_timer = 5.0;

        if privacy_mode {
            let side = self.next_privacy_paw;
            self.next_privacy_paw = match side {
                PawSide::Left => PawSide::Right,
                PawSide::Right => PawSide::Left,
            };
            let strike = PawStrike {
                strength: 0.85,
                target_x: if side == PawSide::Left { 0.34 } else { 0.66 },
                target_y: 0.55,
                age: 0.0,
            };
            match side {
                PawSide::Left => self.left_paw = strike,
                PawSide::Right => self.right_paw = strike,
            }
            self.gaze_target_x = 0.0;
            self.gaze_target_y = 0.35;
            self.body_bob = 1.0;
            return;
        }

        let (label, nx, ny, side) = if let Some(def) = lookup_key(keycode) {
            self.pressed_keys.insert(def.code, 1.0);
            (def.bubble, def.norm_x(), def.norm_y(), def.paw())
        } else if let Some((lbl, nx, ny, side)) = extra_key_label(keycode) {
            (lbl, nx, ny, side)
        } else {
            let side = self.next_privacy_paw;
            self.next_privacy_paw = match side {
                PawSide::Left => PawSide::Right,
                PawSide::Right => PawSide::Left,
            };
            let nx = if side == PawSide::Left { 0.35 } else { 0.65 };
            ("•", nx, 0.50, side)
        };

        let strike = PawStrike {
            strength: 1.0,
            target_x: nx,
            target_y: ny,
            age: 0.0,
        };
        match side {
            PawSide::Left => self.left_paw = strike,
            PawSide::Right => self.right_paw = strike,
        }
        self.gaze_target_x = ((nx - 0.5) * 1.4).clamp(-0.9, 0.9);
        self.gaze_target_y = 0.42;
        self.body_bob = 0.65;
        self.idle_seconds = 0.0;
        self.typing_step = self.typing_step.wrapping_add(1);
        self.typing_hold_timer = 0.50;
        if self.sprite_clip == SpriteClipKind::Idle {
            self.sprite_clip = SpriteClipKind::Typing;
            self.sprite_clip_time = 0.0;
        }

        if show_bubbles && label != "•" {
            self.push_bubble(label, nx, false);
        }
    }

    pub fn on_mouse_move(&mut self, screen_x: f64, screen_y: f64, pet_center: Option<(f64, f64)>) {
        if self.handover.is_some() {
            return;
        }
        if let Some((pcx, pcy)) = pet_center {
            self.cursor_dx = screen_x - pcx;
            self.cursor_dy = screen_y - pcy;
        }
        if let Some((lx, ly)) = self.last_screen_mouse {
            let raw_dx = screen_x - lx;
            let raw_dy = screen_y - ly;
            let dist = raw_dx.hypot(raw_dy);
            // Ignore tiny trackpad micro-jitter (< 2.5px) so the companion stays calm instead of twitching.
            if dist > 2.5 {
                let dx = raw_dx / 185.0;
                let dy = raw_dy / 160.0;
                self.mouse_target_x = (self.mouse_target_x + dx).clamp(-1.0, 1.0);
                self.mouse_target_y = (self.mouse_target_y + dy).clamp(-1.0, 1.0);
                self.mouse_speed = (self.mouse_speed + dist * 0.018).clamp(0.0, 1.4);
                self.mouse_idle_timer = 0.0;
                self.idle_seconds = 0.0;
                if pet_center.is_some() {
                    self.gaze_target_x = (self.cursor_dx / 320.0).clamp(-1.0, 1.0);
                    self.gaze_target_y = (self.cursor_dy / 260.0).clamp(-0.7, 0.9);
                } else {
                    self.gaze_target_x = (-0.55 + self.mouse_target_x * 0.45).clamp(-1.0, 0.6);
                    self.gaze_target_y = (0.30 + self.mouse_target_y * 0.40).clamp(-0.4, 0.85);
                }
            }
        }
        self.last_screen_mouse = Some((screen_x, screen_y));
    }

    pub fn on_mouse_click(&mut self, button: MouseButton, privacy_mode: bool, show_bubbles: bool) {
        if self.handover.is_some() {
            return;
        }
        self.mouse_idle_timer = 0.0;
        self.idle_seconds = 0.0;
        self.mouse_click_flash = Some((button, 1.0));
        self.gaze_target_x = -0.68;
        self.gaze_target_y = 0.45;
        self.body_bob = 0.7;
        // Start a complete, smooth one-shot sprite clip for each mouse button!
        self.sprite_clip = match button {
            MouseButton::Left => SpriteClipKind::ClickLeft,
            MouseButton::Right => SpriteClipKind::ClickRight,
            MouseButton::Middle => SpriteClipKind::ClickMiddle,
        };
        self.sprite_clip_time = 0.0;
        if show_bubbles && !privacy_mode {
            self.push_bubble(button.label(), 0.0, true);
        }
    }

    fn push_bubble(&mut self, label: &str, anchor_x: f64, over_mouse: bool) {
        if self.bubbles.len() >= 10 {
            self.bubbles.remove(0);
        }
        self.bubbles.push(KeyBubble {
            label: label.to_string(),
            anchor_x,
            over_mouse,
            age: 0.0,
            lifetime: 0.78,
        });
    }

    pub fn tick(&mut self, dt: f64, reduced_motion: bool) -> TickEvents {
        let dt = dt.clamp(0.0, 0.1);
        self.time += dt;
        let mut events = TickEvents::default();

        // Blink cycle
        self.blink_timer -= dt;
        if self.blink_timer <= 0.0 {
            self.blink_timer = 3.2 + ((self.time * 1.73).sin().abs() * 2.8);
        }
        self.blink_amount = if self.blink_timer < 0.14 {
            let p = self.blink_timer / 0.14;
            (p * std::f64::consts::PI).sin()
        } else {
            0.0
        };

        // Handover duel progression
        if let Some(handover) = self.handover.as_mut() {
            handover.elapsed += dt;
            let (phase, _) = handover.phase();
            if phase == HandoverPhase::Duel && !handover.duel_sound_fired {
                handover.duel_sound_fired = true;
                events.play_duel_sound = true;
            }
            if handover.is_done() {
                self.active_breed = handover.incoming_breed.clone();
                self.handover = None;
                events.handover_finished = true;
            }
            return events;
        }

        // Smooth mouse engagement & auto-return to keyboard after ~1.1s idle
        self.mouse_idle_timer += dt;
        let want_mouse = if self.mouse_idle_timer < 1.1 {
            1.0
        } else {
            0.0
        };
        let mouse_rate = if reduced_motion { 14.0 } else { 9.5 };
        self.mouse_blend += (want_mouse - self.mouse_blend) * (dt * mouse_rate).min(1.0);
        if want_mouse < 0.5 {
            self.mouse_target_x *= (1.0 - dt * 4.0).max(0.0);
            self.mouse_target_y *= (1.0 - dt * 4.0).max(0.0);
        }
        self.mouse_x += (self.mouse_target_x - self.mouse_x) * (dt * 9.0).min(1.0);
        self.mouse_y += (self.mouse_target_y - self.mouse_y) * (dt * 9.0).min(1.0);
        // Gentle cursor damping so Codex V2 16-direction sprites turn smoothly without darting!
        self.smooth_cursor_dx += (self.cursor_dx - self.smooth_cursor_dx) * (dt * 5.2).min(1.0);
        self.smooth_cursor_dy += (self.cursor_dy - self.smooth_cursor_dy) * (dt * 5.2).min(1.0);
        self.mouse_speed = (self.mouse_speed - dt * 3.2).max(0.0);

        // Coherent, calm sprite clip progression + auto-nap idle tracking
        self.idle_seconds += dt;
        self.typing_combo = (self.typing_combo - dt * 2.2).max(0.0);
        self.sprite_clip_time += dt;
        self.typing_hold_timer = (self.typing_hold_timer - dt).max(0.0);
        match self.sprite_clip {
            SpriteClipKind::Typing => {
                if self.typing_hold_timer <= 0.0 {
                    self.sprite_clip = SpriteClipKind::Idle;
                    self.sprite_clip_time = 0.0;
                }
            }
            SpriteClipKind::ClickLeft => {
                // Complete smooth 4-frame paw-tap clip (~0.78s at 5.0 fps) before returning to Idle
                if self.sprite_clip_time >= 0.78 {
                    self.sprite_clip = SpriteClipKind::Idle;
                    self.sprite_clip_time = 0.0;
                }
            }
            SpriteClipKind::ClickRight => {
                // Complete smooth 4-frame curious-tilt clip (~0.78s at 5.0 fps) before returning to Idle
                if self.sprite_clip_time >= 0.78 {
                    self.sprite_clip = SpriteClipKind::Idle;
                    self.sprite_clip_time = 0.0;
                }
            }
            SpriteClipKind::ClickMiddle => {
                // Complete smooth 5-frame happy-hop clip (~0.90s at 5.5 fps) before returning to Idle
                if self.sprite_clip_time >= 0.90 {
                    self.sprite_clip = SpriteClipKind::Idle;
                    self.sprite_clip_time = 0.0;
                }
            }
            SpriteClipKind::Idle => {}
        }

        // Mouse click flash decay (~0.48s crisp visual feedback)
        if let Some((btn, val)) = self.mouse_click_flash {
            let next = val - dt * 2.1;
            self.mouse_click_flash = (next > 0.0).then_some((btn, next));
        }

        // Paw strike decay
        for paw in [&mut self.left_paw, &mut self.right_paw] {
            paw.age += dt;
            let decay = if reduced_motion { 7.5 } else { 5.8 };
            paw.strength = (paw.strength - dt * decay).max(0.0);
        }

        // Keycap highlight decay
        self.pressed_keys.retain(|_, val| {
            *val -= dt * 4.8;
            *val > 0.0
        });

        // Floating bubbles
        for bubble in &mut self.bubbles {
            bubble.age += dt;
        }
        self.bubbles.retain(|b| b.age < b.lifetime);

        // Gaze relax toward center when idle
        if self.left_paw.strength < 0.05 && self.right_paw.strength < 0.05 && want_mouse < 0.5 {
            self.gaze_target_x *= (1.0 - dt * 1.8).max(0.0);
            self.gaze_target_y *= (1.0 - dt * 1.8).max(0.0);
        }
        let gaze_rate = if reduced_motion { 12.0 } else { 8.5 };
        self.gaze_x += (self.gaze_target_x - self.gaze_x) * (dt * gaze_rate).min(1.0);
        self.gaze_y += (self.gaze_target_y - self.gaze_y) * (dt * gaze_rate).min(1.0);

        // Body bob decay
        self.body_bob = (self.body_bob - dt * 6.5).max(0.0);

        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handover_advances_through_all_four_phases_and_triggers_duel_sound_once() {
        let mut anim = AnimationState::new("black");
        anim.request_breed_change("siamese", true);
        assert!(anim.handover.is_some());

        let mut duel_sound_count = 0;
        let mut saw_phases = Vec::new();
        let mut finished = false;

        for _ in 0..420 {
            if let Some(h) = &anim.handover {
                let (p, _) = h.phase();
                if saw_phases.last().copied() != Some(p) {
                    saw_phases.push(p);
                }
            }
            let ev = anim.tick(1.0 / 60.0, false);
            if ev.play_duel_sound {
                duel_sound_count += 1;
            }
            if ev.handover_finished {
                finished = true;
            }
        }

        assert!(finished);
        assert_eq!(anim.active_breed, "siamese");
        assert!(anim.handover.is_none());
        assert_eq!(duel_sound_count, 1);
        assert_eq!(
            saw_phases,
            vec![
                HandoverPhase::Approach,
                HandoverPhase::Duel,
                HandoverPhase::Retreat,
                HandoverPhase::Settle
            ]
        );
    }

    #[test]
    fn privacy_mode_hides_keycap_highlights_and_bubbles() {
        let mut anim = AnimationState::new("black");
        anim.on_key_down(0, true, true);
        assert!(anim.pressed_keys.is_empty());
        assert!(anim.bubbles.is_empty());
        assert!(anim.left_paw.strength > 0.5);

        anim.on_key_down(0, false, true);
        assert!(anim.pressed_keys.contains_key(&0));
        assert_eq!(anim.bubbles.len(), 1);
        assert_eq!(anim.bubbles[0].label, "A");
    }

    #[test]
    fn mouse_click_creates_bubble_and_blends_to_mouse_pose() {
        let mut anim = AnimationState::new("siamese");
        anim.on_mouse_click(MouseButton::Right, false, true);
        anim.tick(0.1, false);
        assert!(anim.mouse_blend > 0.5);
        assert_eq!(anim.bubbles.len(), 1);
        assert_eq!(anim.bubbles[0].label, "右键");
        assert!(anim.bubbles[0].over_mouse);
    }
}
