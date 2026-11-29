//! macOS virtual keycode mapping to compact 60% keyboard layout, display labels, and paw sides.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PawSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy)]
pub struct KeyDef {
    pub code: u16,
    /// Display label on keycap (short).
    pub cap: &'static str,
    /// Display label in floating bubble (readable).
    pub bubble: &'static str,
    /// Row index from top of keyboard (0 = number row, 4 = bottom modifier/space row).
    /// Note: from the viewer's perspective (cat sits behind keyboard facing viewer),
    /// row 0 is closest to the cat, row 4 is closest to the viewer.
    pub row: u8,
    /// Horizontal offset in key units from left of keyboard (0.0..15.0).
    pub x: f64,
    /// Width in key units.
    pub w: f64,
    /// Accent color key (Esc / Enter).
    pub accent: bool,
}

impl KeyDef {
    /// Visual horizontal span (0.0..15.0) when keyboard is rotated 180° to face the cat sitting behind it.
    pub fn visual_span(&self) -> (f64, f64) {
        (
            KEYBOARD_UNITS_W - (self.x + self.w),
            KEYBOARD_UNITS_W - self.x,
        )
    }

    /// Visual row index from top (0 = spacebar row closest to cat, 4 = Esc/number row closest to viewer).
    pub fn visual_row(&self) -> u8 {
        (KEYBOARD_ROWS as u8 - 1) - self.row
    }

    /// Center X normalized in 0.0..1.0 on the 180°-rotated keyboard (viewer-left = 0.0, viewer-right = 1.0).
    pub fn norm_x(&self) -> f64 {
        let (x0, x1) = self.visual_span();
        (((x0 + x1) * 0.5) / KEYBOARD_UNITS_W).clamp(0.03, 0.97)
    }

    /// Center Y normalized in 0.0..1.0 across the 5 visual rows (0 = spacebar near cat, 1 = number row front).
    pub fn norm_y(&self) -> f64 {
        (self.visual_row() as f64 + 0.5) / KEYBOARD_ROWS as f64
    }

    /// Viewer-side paw that presses this key: viewer-left paw (cat's right paw) hits visual x < 0.50.
    pub fn paw(&self) -> PawSide {
        if self.norm_x() < 0.50 {
            PawSide::Left
        } else {
            PawSide::Right
        }
    }
}

pub const KEYBOARD_UNITS_W: f64 = 15.0;
pub const KEYBOARD_ROWS: usize = 5;

pub const KEYS: &[KeyDef] = &[
    // Row 0: Esc/Backtick + 1..0 + - = Backspace (total 15.0)
    KeyDef {
        code: 53,
        cap: "Esc",
        bubble: "Esc",
        row: 0,
        x: 0.0,
        w: 1.0,
        accent: true,
    },
    KeyDef {
        code: 18,
        cap: "1",
        bubble: "1",
        row: 0,
        x: 1.0,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 19,
        cap: "2",
        bubble: "2",
        row: 0,
        x: 2.0,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 20,
        cap: "3",
        bubble: "3",
        row: 0,
        x: 3.0,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 21,
        cap: "4",
        bubble: "4",
        row: 0,
        x: 4.0,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 23,
        cap: "5",
        bubble: "5",
        row: 0,
        x: 5.0,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 22,
        cap: "6",
        bubble: "6",
        row: 0,
        x: 6.0,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 26,
        cap: "7",
        bubble: "7",
        row: 0,
        x: 7.0,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 28,
        cap: "8",
        bubble: "8",
        row: 0,
        x: 8.0,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 25,
        cap: "9",
        bubble: "9",
        row: 0,
        x: 9.0,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 29,
        cap: "0",
        bubble: "0",
        row: 0,
        x: 10.0,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 27,
        cap: "-",
        bubble: "-",
        row: 0,
        x: 11.0,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 24,
        cap: "=",
        bubble: "=",
        row: 0,
        x: 12.0,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 51,
        cap: "⌫",
        bubble: "退格",
        row: 0,
        x: 13.0,
        w: 2.0,
        accent: false,
    },
    // Row 1: Tab + Q..P + [ ] \ (total 15.0)
    KeyDef {
        code: 48,
        cap: "Tab",
        bubble: "Tab",
        row: 1,
        x: 0.0,
        w: 1.5,
        accent: false,
    },
    KeyDef {
        code: 12,
        cap: "Q",
        bubble: "Q",
        row: 1,
        x: 1.5,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 13,
        cap: "W",
        bubble: "W",
        row: 1,
        x: 2.5,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 14,
        cap: "E",
        bubble: "E",
        row: 1,
        x: 3.5,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 15,
        cap: "R",
        bubble: "R",
        row: 1,
        x: 4.5,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 17,
        cap: "T",
        bubble: "T",
        row: 1,
        x: 5.5,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 16,
        cap: "Y",
        bubble: "Y",
        row: 1,
        x: 6.5,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 32,
        cap: "U",
        bubble: "U",
        row: 1,
        x: 7.5,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 34,
        cap: "I",
        bubble: "I",
        row: 1,
        x: 8.5,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 31,
        cap: "O",
        bubble: "O",
        row: 1,
        x: 9.5,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 35,
        cap: "P",
        bubble: "P",
        row: 1,
        x: 10.5,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 33,
        cap: "[",
        bubble: "[",
        row: 1,
        x: 11.5,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 30,
        cap: "]",
        bubble: "]",
        row: 1,
        x: 12.5,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 42,
        cap: "\\",
        bubble: "\\",
        row: 1,
        x: 13.5,
        w: 1.5,
        accent: false,
    },
    // Row 2: Caps + A..L + ; ' + Enter (total 15.0)
    KeyDef {
        code: 57,
        cap: "⇪",
        bubble: "Caps",
        row: 2,
        x: 0.0,
        w: 1.75,
        accent: false,
    },
    KeyDef {
        code: 0,
        cap: "A",
        bubble: "A",
        row: 2,
        x: 1.75,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 1,
        cap: "S",
        bubble: "S",
        row: 2,
        x: 2.75,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 2,
        cap: "D",
        bubble: "D",
        row: 2,
        x: 3.75,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 3,
        cap: "F",
        bubble: "F",
        row: 2,
        x: 4.75,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 5,
        cap: "G",
        bubble: "G",
        row: 2,
        x: 5.75,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 4,
        cap: "H",
        bubble: "H",
        row: 2,
        x: 6.75,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 38,
        cap: "J",
        bubble: "J",
        row: 2,
        x: 7.75,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 40,
        cap: "K",
        bubble: "K",
        row: 2,
        x: 8.75,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 37,
        cap: "L",
        bubble: "L",
        row: 2,
        x: 9.75,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 41,
        cap: ";",
        bubble: ";",
        row: 2,
        x: 10.75,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 39,
        cap: "'",
        bubble: "'",
        row: 2,
        x: 11.75,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 36,
        cap: "↵",
        bubble: "回车",
        row: 2,
        x: 12.75,
        w: 2.25,
        accent: true,
    },
    // Row 3: LShift + Z..M + , . / + RShift (total 15.0)
    KeyDef {
        code: 56,
        cap: "⇧",
        bubble: "Shift",
        row: 3,
        x: 0.0,
        w: 2.25,
        accent: false,
    },
    KeyDef {
        code: 6,
        cap: "Z",
        bubble: "Z",
        row: 3,
        x: 2.25,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 7,
        cap: "X",
        bubble: "X",
        row: 3,
        x: 3.25,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 8,
        cap: "C",
        bubble: "C",
        row: 3,
        x: 4.25,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 9,
        cap: "V",
        bubble: "V",
        row: 3,
        x: 5.25,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 11,
        cap: "B",
        bubble: "B",
        row: 3,
        x: 6.25,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 45,
        cap: "N",
        bubble: "N",
        row: 3,
        x: 7.25,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 46,
        cap: "M",
        bubble: "M",
        row: 3,
        x: 8.25,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 43,
        cap: ",",
        bubble: ",",
        row: 3,
        x: 9.25,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 47,
        cap: ".",
        bubble: ".",
        row: 3,
        x: 10.25,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 44,
        cap: "/",
        bubble: "/",
        row: 3,
        x: 11.25,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 60,
        cap: "⇧",
        bubble: "Shift",
        row: 3,
        x: 12.25,
        w: 2.75,
        accent: false,
    },
    // Row 4: Ctrl Opt Cmd Space Cmd Opt Fn Ctrl (total 15.0)
    KeyDef {
        code: 59,
        cap: "⌃",
        bubble: "Ctrl",
        row: 4,
        x: 0.0,
        w: 1.25,
        accent: false,
    },
    KeyDef {
        code: 58,
        cap: "⌥",
        bubble: "Opt",
        row: 4,
        x: 1.25,
        w: 1.25,
        accent: false,
    },
    KeyDef {
        code: 55,
        cap: "⌘",
        bubble: "⌘",
        row: 4,
        x: 2.5,
        w: 1.5,
        accent: false,
    },
    KeyDef {
        code: 49,
        cap: "",
        bubble: "空格",
        row: 4,
        x: 4.0,
        w: 6.25,
        accent: false,
    },
    KeyDef {
        code: 54,
        cap: "⌘",
        bubble: "⌘",
        row: 4,
        x: 10.25,
        w: 1.5,
        accent: false,
    },
    KeyDef {
        code: 61,
        cap: "⌥",
        bubble: "Opt",
        row: 4,
        x: 11.75,
        w: 1.25,
        accent: false,
    },
    KeyDef {
        code: 63,
        cap: "fn",
        bubble: "Fn",
        row: 4,
        x: 13.0,
        w: 1.0,
        accent: false,
    },
    KeyDef {
        code: 62,
        cap: "⌃",
        bubble: "Ctrl",
        row: 4,
        x: 14.0,
        w: 1.0,
        accent: false,
    },
];

pub fn lookup_key(code: u16) -> Option<&'static KeyDef> {
    // Handle grave/tilde (50) -> Esc slot, keypad Enter (76) -> Enter, Delete (117) -> Backspace.
    let mapped = match code {
        50 => 53,
        76 => 36,
        117 => 51,
        other => other,
    };
    KEYS.iter().find(|k| k.code == mapped)
}

pub fn extra_key_label(code: u16) -> Option<(&'static str, f64, f64, PawSide)> {
    match code {
        123 => Some(("←", 0.84, 0.85, PawSide::Right)),
        124 => Some(("→", 0.94, 0.85, PawSide::Right)),
        125 => Some(("↓", 0.89, 0.85, PawSide::Right)),
        126 => Some(("↑", 0.89, 0.72, PawSide::Right)),
        122 => Some(("F1", 0.10, 0.10, PawSide::Left)),
        120 => Some(("F2", 0.17, 0.10, PawSide::Left)),
        99 => Some(("F3", 0.24, 0.10, PawSide::Left)),
        118 => Some(("F4", 0.31, 0.10, PawSide::Left)),
        96 => Some(("F5", 0.39, 0.10, PawSide::Left)),
        97 => Some(("F6", 0.46, 0.10, PawSide::Left)),
        98 => Some(("F7", 0.54, 0.10, PawSide::Right)),
        100 => Some(("F8", 0.61, 0.10, PawSide::Right)),
        101 => Some(("F9", 0.69, 0.10, PawSide::Right)),
        109 => Some(("F10", 0.76, 0.10, PawSide::Right)),
        103 => Some(("F11", 0.83, 0.10, PawSide::Right)),
        111 => Some(("F12", 0.90, 0.10, PawSide::Right)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_sums_to_fifteen_units() {
        for row in 0..KEYBOARD_ROWS as u8 {
            let sum: f64 = KEYS.iter().filter(|k| k.row == row).map(|k| k.w).sum();
            assert!(
                (sum - KEYBOARD_UNITS_W).abs() < 1e-6,
                "row {row} width sum is {sum}"
            );
        }
    }

    #[test]
    fn common_keys_resolve_cleanly() {
        let space = lookup_key(49).unwrap();
        assert_eq!(space.bubble, "空格");
        assert_eq!(space.visual_row(), 0, "spacebar must be closest to the cat");

        let esc = lookup_key(53).unwrap();
        assert_eq!(
            esc.visual_row(),
            4,
            "Esc row must be at front edge away from cat"
        );
        assert!(esc.norm_x() > 0.9, "Esc sits on viewer-right (cat's left)");

        // Cat sits behind keyboard facing viewer (180° rotated):
        // 'A' is on cat's left hand = viewer-right paw; 'L' is on cat's right hand = viewer-left paw.
        assert_eq!(lookup_key(0).unwrap().paw(), PawSide::Right);
        assert_eq!(lookup_key(37).unwrap().paw(), PawSide::Left);
    }
}
