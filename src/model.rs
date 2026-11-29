//! Persistent settings, built-in & user-extensible cat themes, AI/URL/file import, and sound packs.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const APP_NAME: &str = "OpenClack";
#[allow(dead_code)]
pub const BUNDLE_ID: &str = "com.openclack.desktop";
pub const REPO_URL: &str = "https://github.com/9Ashwin/OpenClack";
pub const DEFAULT_BREED_ID: &str = "kesha-gray-tuxedo";
pub const MIN_SCALE: f64 = 0.25;
pub const MAX_SCALE: f64 = 1.50;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl Default for Rgb {
    fn default() -> Self {
        Self::from_hex(0x6E6A63)
    }
}

impl Rgb {
    pub const fn from_hex(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xff) as f64 / 255.0,
            g: ((hex >> 8) & 0xff) as f64 / 255.0,
            b: (hex & 0xff) as f64 / 255.0,
        }
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VoiceKind {
    #[default]
    Auto,
    Cat,
    Knight,
    Dog,
    Chibi,
}

impl VoiceKind {
    pub fn infer(id: &str, name: &str) -> Self {
        let hay = format!("{} {}", id.to_ascii_lowercase(), name.to_ascii_lowercase());
        let knight_kw = [
            "knight", "sentinel", "aegis", "paladin", "mecha", "mech", "robot", "bot", "golem",
            "armor", "guard", "cyber", "warrior", "samurai", "iron", "steel", "骑士", "机甲",
            "守卫", "战士",
        ];
        if knight_kw.iter().any(|k| hay.contains(k)) {
            return Self::Knight;
        }
        let dog_kw = [
            "dog", "shiba", "corgi", "puppy", "pup", "wolf", "fox", "husky", "inu", "hound",
            "beagle", "poodle", "狗", "柴犬", "柯基", "狼", "狐",
        ];
        if dog_kw.iter().any(|k| hay.contains(k)) {
            return Self::Dog;
        }
        let cat_kw = [
            "cat",
            "kitty",
            "kitten",
            "neko",
            "meow",
            "miao",
            "tiao",
            "jiji",
            "xiaohei",
            "ragdoll",
            "tabby",
            "siamese",
            "calico",
            "tuxedo",
            "feline",
            "tiger",
            "lion",
            "nyan",
            "猫",
            "咪",
            "喵",
            "黑",
            "芝麻",
            "棉花糖",
        ];
        if cat_kw.iter().any(|k| hay.contains(k)) {
            return Self::Cat;
        }
        Self::Chibi
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpriteLayout {
    #[default]
    CodexV1,
    CodexV2,
    #[serde(other)]
    Static,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CatTheme {
    pub id: String,
    pub name: String,
    pub name_en: String,
    pub body: Rgb,
    pub belly: Rgb,
    pub points: Rgb,
    pub eye: Rgb,
    pub outline: Rgb,
    /// Cached Codex Pets spritesheet or static image filename stored in `cats/`.
    pub custom_image: Option<String>,
    pub sprite_layout: SpriteLayout,
    pub voice: VoiceKind,
    pub author: String,
    pub source_url: String,
}

impl Default for CatTheme {
    fn default() -> Self {
        Self {
            id: DEFAULT_BREED_ID.into(),
            name: "灰白长毛猫 · Kesha".into(),
            name_en: "Fluffy Gray Tuxedo (V2)".into(),
            body: Rgb::from_hex(0x45464A),
            belly: Rgb::from_hex(0xF5F5F7),
            points: Rgb::from_hex(0x6E8F64),
            eye: Rgb::from_hex(0xA6D86E),
            outline: Rgb::from_hex(0x232428),
            custom_image: None,
            sprite_layout: SpriteLayout::CodexV2,
            voice: VoiceKind::Cat,
            author: "denisshulgin".into(),
            source_url: "https://codex-pets.net/#/pets/kesha-gray-tuxedo".into(),
        }
    }
}

impl CatTheme {
    #[allow(dead_code)]
    pub fn effective_voice(&self) -> VoiceKind {
        match self.voice {
            VoiceKind::Auto => VoiceKind::infer(&self.id, &self.name),
            explicit => explicit,
        }
    }

    pub fn display_name(&self, english: bool) -> &str {
        if english && !self.name_en.trim().is_empty() {
            &self.name_en
        } else {
            &self.name
        }
    }

    /// Curated realistic cat templates sourced directly from `https://codex-pets.net`.
    /// Covers popular cat breeds (Fluffy Tuxedo, Black Cat, Golden Shaded, Dragon Li Tabby,
    /// Ragdoll, Orange Tabby, Calico, Silver Chinchilla) without duplicate desks or laptops.
    pub fn predefined_cats() -> Vec<Self> {
        vec![
            Self {
                id: "kesha-gray-tuxedo".into(),
                name: "灰白长毛猫 · Kesha".into(),
                name_en: "Fluffy Gray Tuxedo (V2)".into(),
                body: Rgb::from_hex(0x45464A),
                belly: Rgb::from_hex(0xF5F5F7),
                points: Rgb::from_hex(0x6E8F64),
                eye: Rgb::from_hex(0xA6D86E),
                outline: Rgb::from_hex(0x232428),
                custom_image: Some("kesha-gray-tuxedo.webp".into()),
                sprite_layout: SpriteLayout::CodexV2,
                voice: VoiceKind::Cat,
                author: "denisshulgin".into(),
                source_url: "https://codex-pets.net/#/pets/kesha-gray-tuxedo".into(),
            },
            Self {
                id: "xiaohei-cat".into(),
                name: "黑猫 · 小黑".into(),
                name_en: "Black Cat (V2)".into(),
                body: Rgb::from_hex(0x16171B),
                belly: Rgb::from_hex(0x23252C),
                points: Rgb::from_hex(0xE8AF4A),
                eye: Rgb::from_hex(0xF3D250),
                outline: Rgb::from_hex(0x0B0C0F),
                custom_image: Some("xiaohei-cat.webp".into()),
                sprite_layout: SpriteLayout::CodexV2,
                voice: VoiceKind::Cat,
                author: "showfom".into(),
                source_url: "https://codex-pets.net/#/pets/xiaohei-cat".into(),
            },
            Self {
                id: "lili-golden-kitten".into(),
                name: "金渐层 · 栗栗".into(),
                name_en: "Golden Shaded (V2)".into(),
                body: Rgb::from_hex(0xD8A262),
                belly: Rgb::from_hex(0xFBF3E6),
                points: Rgb::from_hex(0xC07D39),
                eye: Rgb::from_hex(0x69B878),
                outline: Rgb::from_hex(0x52361D),
                custom_image: Some("lili-golden-kitten.webp".into()),
                sprite_layout: SpriteLayout::CodexV2,
                voice: VoiceKind::Cat,
                author: "onemorebrick".into(),
                source_url: "https://codex-pets.net/#/pets/lili-golden-kitten".into(),
            },
            Self {
                id: "lihua-cat".into(),
                name: "中华狸花猫".into(),
                name_en: "Dragon Li Tabby (V2)".into(),
                body: Rgb::from_hex(0x8C735B),
                belly: Rgb::from_hex(0xF3ECE2),
                points: Rgb::from_hex(0xB57B48),
                eye: Rgb::from_hex(0xE5B54D),
                outline: Rgb::from_hex(0x36281D),
                custom_image: Some("lihua-cat.webp".into()),
                sprite_layout: SpriteLayout::CodexV2,
                voice: VoiceKind::Cat,
                author: "ooooo".into(),
                source_url: "https://codex-pets.net/#/pets/lihua-cat".into(),
            },
            Self {
                id: "kiki-ragdoll".into(),
                name: "海双布偶猫 · Kiki".into(),
                name_en: "Ragdoll Cat (V2)".into(),
                body: Rgb::from_hex(0xE9DFD6),
                belly: Rgb::from_hex(0xFFFFFF),
                points: Rgb::from_hex(0x4A98E8),
                eye: Rgb::from_hex(0x3BA6F7),
                outline: Rgb::from_hex(0x5B4A3F),
                custom_image: Some("kiki-ragdoll.webp".into()),
                sprite_layout: SpriteLayout::CodexV2,
                voice: VoiceKind::Cat,
                author: "kiki".into(),
                source_url: "https://codex-pets.net/#/pets/kiki-ragdoll".into(),
            },
            Self {
                id: "orange-tabby-cat".into(),
                name: "大橘猫".into(),
                name_en: "Orange Tabby".into(),
                body: Rgb::from_hex(0xD68C4E),
                belly: Rgb::from_hex(0xFAF1E4),
                points: Rgb::from_hex(0xC96E2D),
                eye: Rgb::from_hex(0xE8B43C),
                outline: Rgb::from_hex(0x4F2F18),
                custom_image: Some("orange-tabby-cat.webp".into()),
                sprite_layout: SpriteLayout::CodexV1,
                voice: VoiceKind::Cat,
                author: "monjjjjj".into(),
                source_url: "https://codex-pets.net/#/pets/orange-tabby-cat".into(),
            },
            Self {
                id: "huajuan-calico".into(),
                name: "三花猫 · 花卷".into(),
                name_en: "Calico Cat (V2)".into(),
                body: Rgb::from_hex(0xEFE8DE),
                belly: Rgb::from_hex(0xFFFFFF),
                points: Rgb::from_hex(0xD97D36),
                eye: Rgb::from_hex(0x88B852),
                outline: Rgb::from_hex(0x332A24),
                custom_image: Some("huajuan-calico.webp".into()),
                sprite_layout: SpriteLayout::CodexV2,
                voice: VoiceKind::Cat,
                author: "AllenW".into(),
                source_url: "https://codex-pets.net/#/pets/huajuan-calico".into(),
            },
            Self {
                id: "marshmallow-cat".into(),
                name: "银渐层 · 棉花糖".into(),
                name_en: "Silver Chinchilla".into(),
                body: Rgb::from_hex(0xD8DCE4),
                belly: Rgb::from_hex(0xFAFBFC),
                points: Rgb::from_hex(0x5BB996),
                eye: Rgb::from_hex(0x63D1A8),
                outline: Rgb::from_hex(0x4D5461),
                custom_image: Some("marshmallow-cat.webp".into()),
                sprite_layout: SpriteLayout::CodexV1,
                voice: VoiceKind::Cat,
                author: "zykyaka".into(),
                source_url: "https://codex-pets.net/#/pets/marshmallow-cat".into(),
            },
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundOption {
    pub id: String,
    pub label: String,
    pub label_en: String,
    pub custom_path: Option<PathBuf>,
}

impl SoundOption {
    pub fn display_label(&self, english: bool) -> &str {
        if english {
            &self.label_en
        } else {
            &self.label
        }
    }
}

pub fn builtin_keyboard_tones() -> Vec<SoundOption> {
    vec![
        SoundOption {
            id: "mx-clear".into(),
            label: "MX Clear · 段落轴".into(),
            label_en: "MX Clear · Tactile".into(),
            custom_path: None,
        },
        SoundOption {
            id: "linear-red".into(),
            label: "红轴 · 线性沉稳".into(),
            label_en: "Red · Smooth Linear".into(),
            custom_path: None,
        },
        SoundOption {
            id: "clicky-blue".into(),
            label: "青轴 · 清脆段落".into(),
            label_en: "Blue · Crisp Clicky".into(),
            custom_path: None,
        },
        SoundOption {
            id: "topre-thock".into(),
            label: "静电容 · 温润闷响".into(),
            label_en: "Topre · Warm Thock".into(),
            custom_path: None,
        },
    ]
}

pub fn builtin_mouse_tones() -> Vec<SoundOption> {
    vec![
        SoundOption {
            id: "crisp".into(),
            label: "清脆点击".into(),
            label_en: "Crisp Click".into(),
            custom_path: None,
        },
        SoundOption {
            id: "silent".into(),
            label: "静音微动".into(),
            label_en: "Silent Switch".into(),
            custom_path: None,
        },
        SoundOption {
            id: "mechanical".into(),
            label: "机械微动".into(),
            label_en: "Mechanical Micro".into(),
            custom_path: None,
        },
    ]
}

pub fn builtin_duel_tones() -> Vec<SoundOption> {
    vec![
        SoundOption {
            id: "cat-meow".into(),
            label: "呆萌喵叫 · 猫咪推荐".into(),
            label_en: "Cute Meow · Default".into(),
            custom_path: None,
        },
        SoundOption {
            id: "soft-chime".into(),
            label: "轻快风铃 · 全角色通用".into(),
            label_en: "Soft Chime · Universal".into(),
            custom_path: None,
        },
        SoundOption {
            id: "macos-glass".into(),
            label: "系统琉璃清音".into(),
            label_en: "System Glass Chime".into(),
            custom_path: None,
        },
        SoundOption {
            id: "macos-hero".into(),
            label: "系统跃动和弦".into(),
            label_en: "System Hero Chord".into(),
            custom_path: None,
        },
        SoundOption {
            id: "arcade-duel".into(),
            label: "趣味街机和弦".into(),
            label_en: "Playful Arcade Chime".into(),
            custom_path: None,
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetApp {
    pub bundle_id: String,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowPosition {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KeyboardStyle {
    #[default]
    Classic60,
    MacMagic,
    RetroRgb,
}

impl KeyboardStyle {
    pub const ALL: [Self; 3] = [Self::Classic60, Self::MacMagic, Self::RetroRgb];

    pub fn label(self, english: bool) -> &'static str {
        match (self, english) {
            (Self::Classic60, false) => "经典 60% 机械键盘",
            (Self::Classic60, true) => "Classic 60% Mechanical",
            (Self::MacMagic, false) => "Apple 妙控轻薄键盘",
            (Self::MacMagic, true) => "Slim Magic Keyboard",
            (Self::RetroRgb, false) => "客制化 RGB 机械键盘",
            (Self::RetroRgb, true) => "Custom RGB Mechanical",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KeyboardTheme {
    #[default]
    Auto,
    Classic,
    SilverWhite,
    ObsidianDark,
    MatchaCream,
    SakuraPink,
    CyberNeon,
}

impl KeyboardTheme {
    pub const ALL: [Self; 7] = [
        Self::Auto,
        Self::Classic,
        Self::SilverWhite,
        Self::ObsidianDark,
        Self::MatchaCream,
        Self::SakuraPink,
        Self::CyberNeon,
    ];

    pub fn label(self, english: bool) -> &'static str {
        match (self, english) {
            (Self::Auto, false) => "自适配角色配色",
            (Self::Auto, true) => "Auto-Match Companion",
            (Self::Classic, false) => "经典炭黑奶油",
            (Self::Classic, true) => "Classic Charcoal & Cream",
            (Self::SilverWhite, false) => "银白极简",
            (Self::SilverWhite, true) => "Silver & White",
            (Self::ObsidianDark, false) => "暗夜黑曜石",
            (Self::ObsidianDark, true) => "Obsidian Dark",
            (Self::MatchaCream, false) => "抹茶奶霜",
            (Self::MatchaCream, true) => "Matcha Cream",
            (Self::SakuraPink, false) => "樱花粉白",
            (Self::SakuraPink, true) => "Sakura Pink",
            (Self::CyberNeon, false) => "赛博霓虹",
            (Self::CyberNeon, true) => "Cyber Neon",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct KeyboardPalette {
    pub chassis: Rgb,
    pub lip: Rgb,
    pub keycap: Rgb,
    pub modifier: Rgb,
    pub accent: Rgb,
    pub pressed: Rgb,
    pub legend: Rgb,
    pub accent_legend: Rgb,
    pub mouse_wheel: Rgb,
}

impl KeyboardPalette {
    pub fn resolve(theme: KeyboardTheme, cat: &CatTheme) -> Self {
        match theme {
            KeyboardTheme::Auto => Self::from_companion(cat),
            KeyboardTheme::Classic => Self {
                chassis: Rgb::from_hex(0x2F323B),
                lip: Rgb::from_hex(0x1B1D24),
                keycap: Rgb::from_hex(0xF6F3EC),
                modifier: Rgb::from_hex(0xE8E4DA),
                accent: Rgb::from_hex(0xE8AF4A),
                pressed: Rgb::from_hex(0xFFCC4D),
                legend: Rgb::from_hex(0x474540),
                accent_legend: Rgb::from_hex(0x3D290F),
                mouse_wheel: Rgb::from_hex(0xBF9959),
            },
            KeyboardTheme::SilverWhite => Self {
                chassis: Rgb::from_hex(0xD4D7DD),
                lip: Rgb::from_hex(0xAEB3BC),
                keycap: Rgb::from_hex(0xFFFFFF),
                modifier: Rgb::from_hex(0xF0F2F5),
                accent: Rgb::from_hex(0x4B8BF5),
                pressed: Rgb::from_hex(0x74ADFF),
                legend: Rgb::from_hex(0x4A4D55),
                accent_legend: Rgb::from_hex(0xFFFFFF),
                mouse_wheel: Rgb::from_hex(0x8C93A0),
            },
            KeyboardTheme::ObsidianDark => Self {
                chassis: Rgb::from_hex(0x181A20),
                lip: Rgb::from_hex(0x0D0E12),
                keycap: Rgb::from_hex(0x2A2D36),
                modifier: Rgb::from_hex(0x22252D),
                accent: Rgb::from_hex(0x38BDF8),
                pressed: Rgb::from_hex(0x67E8F9),
                legend: Rgb::from_hex(0xDCE2EE),
                accent_legend: Rgb::from_hex(0x0A1924),
                mouse_wheel: Rgb::from_hex(0x38BDF8),
            },
            KeyboardTheme::MatchaCream => Self {
                chassis: Rgb::from_hex(0x6D8369),
                lip: Rgb::from_hex(0x4D604A),
                keycap: Rgb::from_hex(0xF8F6EE),
                modifier: Rgb::from_hex(0xCFE0C8),
                accent: Rgb::from_hex(0x87B27B),
                pressed: Rgb::from_hex(0xA6D497),
                legend: Rgb::from_hex(0x374734),
                accent_legend: Rgb::from_hex(0xFFFFFF),
                mouse_wheel: Rgb::from_hex(0x87B27B),
            },
            KeyboardTheme::SakuraPink => Self {
                chassis: Rgb::from_hex(0xE8B4C2),
                lip: Rgb::from_hex(0xC98D9F),
                keycap: Rgb::from_hex(0xFFF9FB),
                modifier: Rgb::from_hex(0xFADCE4),
                accent: Rgb::from_hex(0xEC6E93),
                pressed: Rgb::from_hex(0xFF93B3),
                legend: Rgb::from_hex(0x6B3B4A),
                accent_legend: Rgb::from_hex(0xFFFFFF),
                mouse_wheel: Rgb::from_hex(0xEC6E93),
            },
            KeyboardTheme::CyberNeon => Self {
                chassis: Rgb::from_hex(0x1E1833),
                lip: Rgb::from_hex(0x120D22),
                keycap: Rgb::from_hex(0x2D264A),
                modifier: Rgb::from_hex(0x3B2B63),
                accent: Rgb::from_hex(0xD946EF),
                pressed: Rgb::from_hex(0x22D3EE),
                legend: Rgb::from_hex(0xE9D5FF),
                accent_legend: Rgb::from_hex(0xFFFFFF),
                mouse_wheel: Rgb::from_hex(0x22D3EE),
            },
        }
    }

    /// Harmonize keyboard & mouse colors directly with the active cat or imported Codex Pets character!
    pub fn from_companion(cat: &CatTheme) -> Self {
        let body_lum = 0.299 * cat.body.r + 0.587 * cat.body.g + 0.114 * cat.body.b;
        let eye_lum = 0.299 * cat.eye.r + 0.587 * cat.eye.g + 0.114 * cat.eye.b;
        let accent = if cat.custom_image.is_some() {
            cat.points
        } else {
            cat.eye
        };
        let accent_lum = 0.299 * accent.r + 0.587 * accent.g + 0.114 * accent.b;

        if body_lum < 0.25 {
            // Dark companion (e.g. Black Cat): sleek dark chassis with warm light keycaps & bright eye accent!
            Self {
                chassis: cat.body.lerp(Rgb::from_hex(0x343844), 0.42),
                lip: cat.body.lerp(Rgb::from_hex(0x0B0C10), 0.55),
                keycap: Rgb::from_hex(0xF4F2EC),
                modifier: Rgb::from_hex(0xE1DFD8),
                accent: accent.lerp(Rgb::from_hex(0xE8AF4A), 0.25),
                pressed: if eye_lum > 0.4 {
                    cat.eye
                } else {
                    Rgb::from_hex(0xFFCC4D)
                },
                legend: Rgb::from_hex(0x3B3B40),
                accent_legend: Rgb::from_hex(0x1C1D22),
                mouse_wheel: accent,
            }
        } else {
            // Light / colorful companion (Siamese, Tabby, Ragdoll, Aegis Sentinel, etc.)
            let chassis = cat.points.lerp(cat.outline, 0.45);
            let lip = chassis.lerp(Rgb::from_hex(0x111114), 0.45);
            let keycap = cat.belly.lerp(Rgb::from_hex(0xFFFFFF), 0.55);
            let modifier = cat.body.lerp(Rgb::from_hex(0xFFFFFF), 0.45);
            Self {
                chassis,
                lip,
                keycap,
                modifier,
                accent,
                pressed: accent.lerp(Rgb::from_hex(0xFFFFFF), 0.22),
                legend: cat.outline.lerp(Rgb::from_hex(0x2A2A2E), 0.35),
                accent_legend: if accent_lum > 0.62 {
                    Rgb::from_hex(0x241B14)
                } else {
                    Rgb::from_hex(0xFFFFFF)
                },
                mouse_wheel: accent,
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub breed: String,
    pub keyboard_style: KeyboardStyle,
    pub keyboard_theme: KeyboardTheme,
    pub handover_animation: bool,
    pub duel_voice: bool,
    pub duel_tone: String,
    pub keyboard_sound: bool,
    pub mouse_sound: bool,
    pub keyboard_tone: String,
    pub mouse_tone: String,
    pub keyboard_volume: u8,
    pub mouse_volume: u8,
    pub scale: f64,
    pub show_key_labels: bool,
    pub show_key_bubbles: bool,
    /// Show virtual keyboard & mouse on desk (false = pure pet mode showing only the companion!).
    pub show_desk: bool,
    pub privacy_mode: bool,
    pub paused: bool,
    pub show_pet: bool,
    pub click_through: bool,
    pub always_on_top: bool,
    pub reduced_motion: bool,
    /// Desk perspective: false = user view (upright keyboard + right mouse, default),
    /// true = companion view (keyboard & mouse rotated 180° facing the cat).
    pub cat_perspective: bool,
    /// Auto-rotate to the next cat with handover duel every N minutes (0 = off).
    pub auto_rotate_minutes: u32,
    /// UI language: "auto", "zh", or "en".
    pub language: String,
    pub hide_in_fullscreen: bool,
    pub fullscreen_targets: Vec<TargetApp>,
    pub launch_at_login: bool,
    pub auto_check_updates: bool,
    pub position: Option<WindowPosition>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            breed: DEFAULT_BREED_ID.into(),
            keyboard_style: KeyboardStyle::Classic60,
            keyboard_theme: KeyboardTheme::Auto,
            handover_animation: true,
            duel_voice: true,
            duel_tone: "cat-meow".into(),
            keyboard_sound: true,
            mouse_sound: true,
            keyboard_tone: "mx-clear".into(),
            mouse_tone: "crisp".into(),
            keyboard_volume: 85,
            mouse_volume: 85,
            scale: 0.65,
            show_key_labels: true,
            show_key_bubbles: true,
            show_desk: true,
            privacy_mode: false,
            paused: false,
            show_pet: true,
            click_through: false,
            always_on_top: true,
            reduced_motion: false,
            cat_perspective: false,
            auto_rotate_minutes: 0,
            language: "auto".into(),
            hide_in_fullscreen: true,
            fullscreen_targets: Vec::new(),
            launch_at_login: false,
            auto_check_updates: true,
            position: None,
        }
    }
}

impl Settings {
    pub fn use_english(&self) -> bool {
        match self.language.as_str() {
            "en" => true,
            "zh" => false,
            _ => system_prefers_english(),
        }
    }

    pub fn normalize(&mut self) {
        self.scale = self.scale.clamp(MIN_SCALE, MAX_SCALE);
        self.keyboard_volume = self.keyboard_volume.min(100);
        self.mouse_volume = self.mouse_volume.min(100);
        if ![0, 15, 30, 60].contains(&self.auto_rotate_minutes) {
            self.auto_rotate_minutes = 0;
        }
        if !matches!(self.language.as_str(), "auto" | "zh" | "en") {
            self.language = "auto".into();
        }
        // Migrate legacy built-in vector breed IDs to curated realistic Codex Pets templates.
        self.breed = match self.breed.trim() {
            "" => DEFAULT_BREED_ID.into(),
            "black" => "xiaohei-cat".into(),
            "tabby" => "orange-tabby-cat".into(),
            "ragdoll" => "kiki-ragdoll".into(),
            "tuxedo" => "kesha-gray-tuxedo".into(),
            "calico" => "huajuan-calico".into(),
            "siamese" => "lihua-cat".into(),
            other => other.to_string(),
        };
        if self.keyboard_tone.trim().is_empty() {
            self.keyboard_tone = "mx-clear".into();
        }
        if self.mouse_tone.trim().is_empty() {
            self.mouse_tone = "crisp".into();
        }
        if self.duel_tone.trim().is_empty() || self.duel_tone == "cat-banter" {
            self.duel_tone = "cat-meow".into();
        }
    }

    pub fn load_from(path: &Path) -> Self {
        let mut settings = fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Settings>(&raw).ok())
            .unwrap_or_default();
        // Click-through resets on restart so users never get permanently locked out.
        settings.click_through = false;
        settings.normalize();
        settings
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create settings dir: {e}"))?;
        }
        let mut copy = self.clone();
        copy.normalize();
        let json =
            serde_json::to_string_pretty(&copy).map_err(|e| format!("serialize settings: {e}"))?;
        fs::write(path, json).map_err(|e| format!("write settings: {e}"))
    }
}

fn system_prefers_english() -> bool {
    #[cfg(target_os = "macos")]
    {
        let langs = objc2_foundation::NSLocale::preferredLanguages();
        if let Some(first) = langs.firstObject() {
            return !first.to_string().starts_with("zh");
        }
    }
    #[cfg(target_os = "windows")]
    {
        // Primary language ID 0x04 = LANG_CHINESE
        let lang_id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
        (lang_id & 0x03FF) != 0x04
    }
    #[cfg(not(target_os = "windows"))]
    {
        let lang = std::env::var("LANG").unwrap_or_default();
        !lang.is_empty() && !lang.starts_with("zh")
    }
}

pub fn app_support_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join(APP_NAME);
        }
        let profile = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into());
        PathBuf::from(profile)
            .join("AppData")
            .join("Roaming")
            .join(APP_NAME)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join(APP_NAME)
    }
}

pub fn settings_path() -> PathBuf {
    app_support_dir().join("settings.json")
}

const BUNDLED_CAT_WEBPS: &[(&str, &[u8])] = &[
    (
        "kesha-gray-tuxedo.webp",
        include_bytes!("../assets/cats/kesha-gray-tuxedo.webp"),
    ),
    (
        "xiaohei-cat.webp",
        include_bytes!("../assets/cats/xiaohei-cat.webp"),
    ),
    (
        "lili-golden-kitten.webp",
        include_bytes!("../assets/cats/lili-golden-kitten.webp"),
    ),
    (
        "lihua-cat.webp",
        include_bytes!("../assets/cats/lihua-cat.webp"),
    ),
    (
        "kiki-ragdoll.webp",
        include_bytes!("../assets/cats/kiki-ragdoll.webp"),
    ),
    (
        "orange-tabby-cat.webp",
        include_bytes!("../assets/cats/orange-tabby-cat.webp"),
    ),
    (
        "huajuan-calico.webp",
        include_bytes!("../assets/cats/huajuan-calico.webp"),
    ),
    (
        "marshmallow-cat.webp",
        include_bytes!("../assets/cats/marshmallow-cat.webp"),
    ),
];

pub fn ensure_extension_dirs(base: &Path) {
    let cats_dir = base.join("cats");
    let _ = fs::create_dir_all(&cats_dir);
    let _ = fs::create_dir_all(base.join("sounds").join("keyboard"));
    let _ = fs::create_dir_all(base.join("sounds").join("mouse"));
    let _ = fs::create_dir_all(base.join("sounds").join("voices"));
    let _ = fs::create_dir_all(base.join("import-requests"));

    // Unpack all 8 built-in realistic cat spritesheets once so both macOS and Windows work
    // instantaneously offline without needing proxy access to codex-pets.net.
    for &(filename, bytes) in BUNDLED_CAT_WEBPS {
        let dst = cats_dir.join(filename);
        if !dst.is_file() {
            let _ = fs::write(dst, bytes);
        }
    }
}

#[derive(Debug, Clone)]
pub struct Catalog {
    pub cats: Vec<CatTheme>,
    pub keyboard_tones: Vec<SoundOption>,
    pub mouse_tones: Vec<SoundOption>,
    pub duel_tones: Vec<SoundOption>,
    pub custom_duel_wav: Option<PathBuf>,
    pub custom_voices: std::collections::HashMap<String, PathBuf>,
    pub base_dir: PathBuf,
}

impl Catalog {
    pub fn load(base_dir: &Path) -> Self {
        let mut cats = CatTheme::predefined_cats();
        if let Ok(entries) = fs::read_dir(base_dir.join("cats")) {
            let mut paths: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
                .collect();
            paths.sort();
            for path in paths {
                if let Ok(raw) = fs::read_to_string(&path) {
                    if let Ok(mut theme) = serde_json::from_str::<CatTheme>(&raw) {
                        if !valid_id(&theme.id) {
                            continue;
                        }
                        if let Some(slot) = cats.iter_mut().find(|existing| existing.id == theme.id)
                        {
                            // Merge cached spritesheet & extracted palette into the predefined template while keeping curated bilingual display names.
                            if theme.name_en.trim().is_empty() || theme.name_en == theme.name {
                                theme.name_en = slot.name_en.clone();
                            }
                            if !slot.name.trim().is_empty() {
                                theme.name = slot.name.clone();
                            }
                            if theme.source_url.trim().is_empty() {
                                theme.source_url = slot.source_url.clone();
                            }
                            *slot = theme;
                        } else {
                            cats.push(theme);
                        }
                    }
                }
            }
        }

        let mut keyboard_tones = builtin_keyboard_tones();
        load_custom_wavs(
            &base_dir.join("sounds").join("keyboard"),
            "custom-kb:",
            &mut keyboard_tones,
        );

        let mut mouse_tones = builtin_mouse_tones();
        load_custom_wavs(
            &base_dir.join("sounds").join("mouse"),
            "custom-mouse:",
            &mut mouse_tones,
        );

        let duel_candidate = base_dir.join("sounds").join("duel.wav");
        let custom_duel_wav = duel_candidate.is_file().then_some(duel_candidate);
        let mut duel_tones = builtin_duel_tones();
        load_custom_wavs(
            &base_dir.join("sounds").join("voices"),
            "custom-duel:",
            &mut duel_tones,
        );

        let mut custom_voices = std::collections::HashMap::new();
        if let Ok(entries) = fs::read_dir(base_dir.join("sounds").join("voices")) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("wav"))
                {
                    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                        custom_voices.insert(sanitize_id(stem), p);
                    }
                }
            }
        }

        Self {
            cats,
            keyboard_tones,
            mouse_tones,
            duel_tones,
            custom_duel_wav,
            custom_voices,
            base_dir: base_dir.to_path_buf(),
        }
    }

    pub fn cat_by_id(&self, id: &str) -> &CatTheme {
        self.cats
            .iter()
            .find(|cat| cat.id == id)
            .unwrap_or(&self.cats[0])
    }

    pub fn next_breed_id(&self, current_id: &str) -> String {
        if self.cats.len() <= 1 {
            return current_id.to_string();
        }
        let idx = self
            .cats
            .iter()
            .position(|c| c.id == current_id)
            .unwrap_or(0);
        self.cats[(idx + 1) % self.cats.len()].id.clone()
    }

    pub fn custom_image_path(&self, cat: &CatTheme) -> Option<PathBuf> {
        let file = cat.custom_image.as_deref()?;
        if file.contains('/') || file.contains('\\') || file.contains("..") {
            return None;
        }
        let p = self.base_dir.join("cats").join(file);
        p.is_file().then_some(p)
    }
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn sanitize_id(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if (ch == '-' || ch == '_' || ch == ' ') && !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        format!("cat-{}", now_millis() % 100_000)
    } else {
        out.chars().take(40).collect()
    }
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Map a 2D pointer vector (dx, dy) in screen/view space to the 16 clockwise directional
/// frames (rows 9 and 10, 8 frames each) of a Codex Pets V2 spritesheet.
pub fn codex_look_frame(dx: f64, dy: f64) -> Option<(usize, usize)> {
    if !dx.is_finite() || !dy.is_finite() || dx.hypot(dy) < 8.0 {
        return None;
    }
    let direction = ((dy.atan2(dx) + std::f64::consts::FRAC_PI_2) / std::f64::consts::TAU * 16.0)
        .round()
        .rem_euclid(16.0) as usize;
    Some((9 + direction / 8, direction % 8))
}

/// Parse a Codex Pets website URL, `npx codex-pets add <id>` snippet, or bare pet ID.
pub fn parse_codex_pet_id(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("请输入 codex-pets.net 宠物链接、npx 命令或宠物 ID".into());
    }
    if let Some(after_add) = trimmed
        .strip_prefix("npx codex-pets add ")
        .or_else(|| trimmed.strip_prefix("codex-pets add "))
    {
        let id = after_add.split_whitespace().next().unwrap_or_default();
        if valid_id(id) {
            return Ok(id.to_string());
        }
        return Err("宠物 ID 格式无效".into());
    }
    if let Some(rest) = trimmed
        .strip_prefix("https://codex-pets.net/")
        .or_else(|| trimmed.strip_prefix("http://codex-pets.net/"))
    {
        let route = rest
            .strip_prefix("#/pets/")
            .or_else(|| rest.strip_prefix("pets/"))
            .ok_or_else(|| "链接需要指向 codex-pets.net 的具体宠物详情页".to_string())?;
        let id = route.split(['?', '#', '/']).next().unwrap_or_default();
        if valid_id(id) {
            return Ok(id.to_string());
        }
        return Err("宠物链接中的 ID 无效".into());
    }
    if valid_id(trimmed) && !trimmed.contains('.') {
        return Ok(trimmed.to_string());
    }
    Err("请粘贴 https://codex-pets.net/#/pets/<id>、npx codex-pets add <id> 或宠物 ID".into())
}

pub fn classify_spritesheet(width: u32, height: u32, version_hint: Option<u8>) -> SpriteLayout {
    match (width, height, version_hint) {
        (1536, 2288, _) => SpriteLayout::CodexV2,
        (1536, 1872, _) => SpriteLayout::CodexV1,
        (_, _, Some(2)) if width == 1536 && height >= 2080 => SpriteLayout::CodexV2,
        (_, _, Some(1)) if width == 1536 && height >= 1664 => SpriteLayout::CodexV1,
        _ => SpriteLayout::Static,
    }
}

/// Detect pixel dimensions of PNG/WebP bytes without external decoder crates.
pub fn detect_image_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        return Some((w, h));
    }
    if bytes.len() >= 30 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        let chunk = &bytes[12..16];
        if chunk == b"VP8X" {
            let w = 1 + (bytes[24] as u32 | ((bytes[25] as u32) << 8) | ((bytes[26] as u32) << 16));
            let h = 1 + (bytes[27] as u32 | ((bytes[28] as u32) << 8) | ((bytes[29] as u32) << 16));
            return Some((w, h));
        }
        if chunk == b"VP8L" && bytes[20] == 0x2f {
            let bits = u32::from_le_bytes([bytes[21], bytes[22], bytes[23], bytes[24]]);
            return Some(((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1));
        }
        if chunk == b"VP8 " && bytes[23] == 0x9d && bytes[24] == 0x01 && bytes[25] == 0x2a {
            let w = u16::from_le_bytes([bytes[26], bytes[27]]) as u32 & 0x3FFF;
            let h = u16::from_le_bytes([bytes[28], bytes[29]]) as u32 & 0x3FFF;
            return Some((w, h));
        }
    }
    None
}

pub fn detect_image_ext(bytes: &[u8]) -> &'static str {
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        "png"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "webp"
    } else {
        "png"
    }
}

pub fn install_codex_pet_bytes(
    base_dir: &Path,
    pet_id: &str,
    display_name: &str,
    author: &str,
    source_url: &str,
    version_hint: Option<u8>,
    image_bytes: &[u8],
) -> Result<CatTheme, String> {
    ensure_extension_dirs(base_dir);
    let id = sanitize_id(pet_id);
    let ext = detect_image_ext(image_bytes);
    let layout = detect_image_dimensions(image_bytes)
        .map(|(w, h)| classify_spritesheet(w, h, version_hint))
        .unwrap_or_else(|| match version_hint {
            Some(2) => SpriteLayout::CodexV2,
            Some(1) => SpriteLayout::CodexV1,
            _ => SpriteLayout::Static,
        });
    let img_name = format!("{id}.{ext}");
    fs::write(base_dir.join("cats").join(&img_name), image_bytes)
        .map_err(|e| format!("保存图集失败：{e}"))?;

    let mut theme = CatTheme::default();
    theme.id = id.clone();
    theme.name = if display_name.trim().is_empty() {
        id.clone()
    } else {
        display_name.trim().to_string()
    };
    theme.name_en = theme.name.clone();
    theme.custom_image = Some(img_name);
    theme.sprite_layout = layout;
    theme.voice = VoiceKind::infer(&id, &theme.name);
    theme.author = author.to_string();
    theme.source_url = source_url.to_string();
    // Auto-extract dominant & accent palette from the imported character's spritesheet!
    if let Some((dom, acc, bright)) = extract_image_palette(
        &base_dir
            .join("cats")
            .join(theme.custom_image.as_deref().unwrap_or("")),
        layout,
    ) {
        theme.body = dom;
        theme.belly = dom.lerp(Rgb::from_hex(0xFFFFFF), 0.55);
        theme.points = acc;
        theme.eye = bright;
        theme.outline = dom.lerp(Rgb::from_hex(0x1E1B18), 0.65);
    }

    let dest = base_dir.join("cats").join(format!("{id}.json"));
    let json = serde_json::to_string_pretty(&theme).map_err(|e| format!("序列化主题失败：{e}"))?;
    fs::write(&dest, json).map_err(|e| format!("写入主题失败：{e}"))?;
    Ok(theme)
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct CodexPetManifest {
    display_name: String,
    spritesheet_path: String,
    sprite_version_number: Option<u8>,
    owner_name: String,
}

/// Import a custom companion from a local Codex Pets folder, ZIP, pet.json, PNG/WebP, or vector `.json`.
pub fn import_cat_from_path(base_dir: &Path, source: &Path) -> Result<CatTheme, String> {
    ensure_extension_dirs(base_dir);
    if source.is_dir() {
        let manifest_path = source.join("pet.json");
        let raw = fs::read_to_string(&manifest_path)
            .map_err(|_| "所选文件夹缺少 Codex Pets 的 pet.json".to_string())?;
        let pet: CodexPetManifest =
            serde_json::from_str(&raw).map_err(|e| format!("解析 pet.json 失败：{e}"))?;
        let sheet_path = source.join(&pet.spritesheet_path);
        let bytes = fs::read(&sheet_path).map_err(|e| format!("读取图集失败：{e}"))?;
        let stem = source
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("codex-pet");
        return install_codex_pet_bytes(
            base_dir,
            stem,
            &pet.display_name,
            &pet.owner_name,
            "",
            pet.sprite_version_number,
            &bytes,
        );
    }
    if !source.is_file() {
        return Err(format!("文件不存在：{}", source.display()));
    }
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    match ext.as_str() {
        "zip" => import_codex_zip(base_dir, source),
        "json" => {
            if source.file_name().is_some_and(|n| n == "pet.json") {
                if let Some(parent) = source.parent() {
                    return import_cat_from_path(base_dir, parent);
                }
            }
            let raw = fs::read_to_string(source).map_err(|e| format!("读取 JSON 失败：{e}"))?;
            let mut theme: CatTheme =
                serde_json::from_str(&raw).map_err(|e| format!("解析主题 JSON 失败：{e}"))?;
            theme.id = sanitize_id(&theme.id);
            if theme.name.trim().is_empty() {
                theme.name = theme.id.clone();
            }
            if let Some(img_name) = theme.custom_image.clone() {
                let src_img = source
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .join(&img_name);
                if src_img.is_file() {
                    let bytes = fs::read(&src_img).map_err(|e| format!("读取角色图片失败：{e}"))?;
                    let target_img_name = format!(
                        "{}.{}",
                        theme.id,
                        src_img
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("png")
                    );
                    fs::write(base_dir.join("cats").join(&target_img_name), &bytes)
                        .map_err(|e| format!("复制角色图片失败：{e}"))?;
                    theme.custom_image = Some(target_img_name);
                    if let Some((w, h)) = detect_image_dimensions(&bytes) {
                        theme.sprite_layout = classify_spritesheet(w, h, None);
                    }
                } else {
                    theme.custom_image = None;
                }
            }
            let dest = base_dir.join("cats").join(format!("{}.json", theme.id));
            let json =
                serde_json::to_string_pretty(&theme).map_err(|e| format!("序列化主题失败：{e}"))?;
            fs::write(&dest, json).map_err(|e| format!("写入主题失败：{e}"))?;
            Ok(theme)
        }
        "png" | "webp" | "jpg" | "jpeg" => {
            let stem = source
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("custom-cat");
            let bytes = fs::read(source).map_err(|e| format!("读取图片失败：{e}"))?;
            install_codex_pet_bytes(base_dir, stem, stem, "Custom", "", None, &bytes)
        }
        _ => Err("仅支持 Codex Pets ZIP/文件夹、pet.json、主题 .json 或 .png/.webp 图片".into()),
    }
}

/// Sample non-transparent pixels from a PNG/WebP companion image using macOS native ImageIO/AppKit
/// to auto-extract `(dominant_body, vivid_accent, bright_highlight)` for adaptive keyboard theming.
#[cfg(target_os = "macos")]
pub fn extract_image_palette(path: &Path, layout: SpriteLayout) -> Option<(Rgb, Rgb, Rgb)> {
    use objc2::AnyThread;
    use objc2_app_kit::{NSBitmapImageRep, NSCompositingOperation, NSGraphicsContext, NSImage};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

    let img = NSImage::initWithContentsOfFile(
        NSImage::alloc(),
        &NSString::from_str(&path.to_string_lossy()),
    )?;
    let sample_w = 32isize;
    let sample_h = 32isize;
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            sample_w,
            sample_h,
            8,
            4,
            true,
            false,
            objc2_app_kit::NSCalibratedRGBColorSpace,
            0,
            0,
        )?
    };
    let ctx = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
    let prev = NSGraphicsContext::currentContext();
    NSGraphicsContext::setCurrentContext(Some(&ctx));

    let src_rect = match layout {
        SpriteLayout::CodexV1 | SpriteLayout::CodexV2 => {
            let rows = if layout == SpriteLayout::CodexV2 {
                11.0
            } else {
                9.0
            };
            let sh = rows * 208.0;
            img.setSize(NSSize::new(1536.0, sh));
            NSRect::new(NSPoint::new(0.0, sh - 208.0), NSSize::new(192.0, 208.0))
        }
        _ => NSRect::ZERO,
    };
    unsafe {
        img.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
            NSRect::new(NSPoint::ZERO, NSSize::new(sample_w as f64, sample_h as f64)),
            src_rect,
            NSCompositingOperation::Copy,
            1.0,
            false,
            None,
        );
    }
    NSGraphicsContext::setCurrentContext(prev.as_deref());

    let mut sum_r = 0.0;
    let mut sum_g = 0.0;
    let mut sum_b = 0.0;
    let mut count = 0.0;
    let mut best_accent = (0.0_f64, Rgb::from_hex(0xE8AF4A));
    let mut best_bright = (0.0_f64, Rgb::from_hex(0xFFCC4D));

    for y in 0..sample_h {
        for x in 0..sample_w {
            let Some(col) = rep.colorAtX_y(x, y) else {
                continue;
            };
            let a = col.alphaComponent();
            if a < 0.65 {
                continue;
            }
            let r = col.redComponent();
            let g = col.greenComponent();
            let b = col.blueComponent();
            sum_r += r;
            sum_g += g;
            sum_b += b;
            count += 1.0;

            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            let sat = if max_c > 0.01 {
                (max_c - min_c) / max_c
            } else {
                0.0
            };
            let lum = 0.299 * r + 0.587 * g + 0.114 * b;
            let accent_score = sat * (0.5 + lum * (1.0 - (lum - 0.55).abs()));
            if accent_score > best_accent.0 && lum > 0.18 && lum < 0.88 {
                best_accent = (accent_score, Rgb { r, g, b });
            }
            let bright_score = sat * 0.6 + lum * 0.4;
            if bright_score > best_bright.0 && lum > 0.35 {
                best_bright = (bright_score, Rgb { r, g, b });
            }
        }
    }
    if count < 8.0 {
        return None;
    }
    let dom = Rgb {
        r: (sum_r / count).clamp(0.0, 1.0),
        g: (sum_g / count).clamp(0.0, 1.0),
        b: (sum_b / count).clamp(0.0, 1.0),
    };
    Some((dom, best_accent.1, best_bright.1))
}

#[cfg(target_os = "windows")]
pub fn extract_image_palette(path: &Path, layout: SpriteLayout) -> Option<(Rgb, Rgb, Rgb)> {
    let img = image::open(path).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let (crop_w, crop_h) = match layout {
        SpriteLayout::CodexV1 | SpriteLayout::CodexV2 => (192.min(w), 208.min(h)),
        _ => (w, h),
    };
    let step_x = (crop_w / 32).max(1);
    let step_y = (crop_h / 32).max(1);
    let mut sum_r = 0.0;
    let mut sum_g = 0.0;
    let mut sum_b = 0.0;
    let mut count = 0.0;
    let mut best_accent = (0.0_f64, Rgb::from_hex(0xD97D36));
    let mut best_bright = (0.0_f64, Rgb::from_hex(0xF6F2EA));

    let mut y = 0;
    while y < crop_h {
        let mut x = 0;
        while x < crop_w {
            let p = img.get_pixel(x, y).0;
            if p[3] >= 128 {
                let r = p[0] as f64 / 255.0;
                let g = p[1] as f64 / 255.0;
                let b = p[2] as f64 / 255.0;
                sum_r += r;
                sum_g += g;
                sum_b += b;
                count += 1.0;

                let max_c = r.max(g).max(b);
                let min_c = r.min(g).min(b);
                let sat = if max_c > 0.01 {
                    (max_c - min_c) / max_c
                } else {
                    0.0
                };
                let lum = 0.299 * r + 0.587 * g + 0.114 * b;
                let accent_score = sat * (0.4 + 0.6 * (1.0 - (lum - 0.55).abs()));
                if accent_score > best_accent.0 && lum > 0.20 {
                    best_accent = (accent_score, Rgb { r, g, b });
                }
                if lum > best_bright.0 {
                    best_bright = (lum, Rgb { r, g, b });
                }
            }
            x += step_x;
        }
        y += step_y;
    }
    if count < 8.0 {
        return None;
    }
    let dom = Rgb {
        r: (sum_r / count).clamp(0.0, 1.0),
        g: (sum_g / count).clamp(0.0, 1.0),
        b: (sum_b / count).clamp(0.0, 1.0),
    };
    Some((dom, best_accent.1, best_bright.1))
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
pub fn extract_image_palette(_path: &Path, _layout: SpriteLayout) -> Option<(Rgb, Rgb, Rgb)> {
    None
}

fn import_codex_zip(base_dir: &Path, source: &Path) -> Result<CatTheme, String> {
    #[cfg(target_os = "windows")]
    {
        use std::io::Read;
        let file = fs::File::open(source).map_err(|e| format!("读取 ZIP 失败：{e}"))?;
        let mut archive =
            zip::ZipArchive::new(file).map_err(|e| format!("无法解压所选 ZIP 宠物包：{e}"))?;
        let mut manifest_name = None;
        for i in 0..archive.len() {
            if let Ok(entry) = archive.by_index(i) {
                let name = entry.name().to_string();
                if Path::new(&name)
                    .file_name()
                    .is_some_and(|n| n == "pet.json")
                    && !name.starts_with("__MACOSX/")
                {
                    manifest_name = Some(name);
                    break;
                }
            }
        }
        let manifest_member = manifest_name.ok_or_else(|| "ZIP 中未找到 pet.json".to_string())?;
        let mut manifest_bytes = Vec::new();
        archive
            .by_name(&manifest_member)
            .map_err(|e| format!("读取 pet.json 失败：{e}"))?
            .read_to_end(&mut manifest_bytes)
            .map_err(|e| format!("读取 pet.json 失败：{e}"))?;
        let pet: CodexPetManifest = serde_json::from_slice(&manifest_bytes)
            .map_err(|e| format!("解析 ZIP 内 pet.json 失败：{e}"))?;
        let parent = Path::new(&manifest_member)
            .parent()
            .unwrap_or_else(|| Path::new(""));
        let sheet_member = parent
            .join(&pet.spritesheet_path)
            .to_string_lossy()
            .replace('\\', "/");
        let mut sheet_bytes = Vec::new();
        archive
            .by_name(&sheet_member)
            .map_err(|_| "ZIP 内图集文件缺失".to_string())?
            .read_to_end(&mut sheet_bytes)
            .map_err(|e| format!("读取 ZIP 内图集失败：{e}"))?;
        if sheet_bytes.is_empty() {
            return Err("ZIP 内图集文件缺失".into());
        }
        let stem = source
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("codex-pet");
        install_codex_pet_bytes(
            base_dir,
            stem,
            &pet.display_name,
            &pet.owner_name,
            "",
            pet.sprite_version_number,
            &sheet_bytes,
        )
    }
    #[cfg(not(target_os = "windows"))]
    {
        let list_out = std::process::Command::new("/usr/bin/unzip")
            .args(["-Z", "-1"])
            .arg(source)
            .output()
            .map_err(|e| format!("读取 ZIP 失败：{e}"))?;
        if !list_out.status.success() {
            return Err("无法解压所选 ZIP 宠物包".into());
        }
        let listing = String::from_utf8_lossy(&list_out.stdout);
        let manifest_member = listing
            .lines()
            .find(|l| {
                Path::new(l).file_name().is_some_and(|n| n == "pet.json")
                    && !l.starts_with("__MACOSX/")
            })
            .ok_or_else(|| "ZIP 中未找到 pet.json".to_string())?;
        let manifest_out = std::process::Command::new("/usr/bin/unzip")
            .arg("-p")
            .arg(source)
            .arg(manifest_member)
            .output()
            .map_err(|e| format!("读取 pet.json 失败：{e}"))?;
        let pet: CodexPetManifest = serde_json::from_slice(&manifest_out.stdout)
            .map_err(|e| format!("解析 ZIP 内 pet.json 失败：{e}"))?;
        let sheet_member = Path::new(manifest_member)
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .join(&pet.spritesheet_path)
            .to_string_lossy()
            .into_owned();
        let sheet_out = std::process::Command::new("/usr/bin/unzip")
            .arg("-p")
            .arg(source)
            .arg(&sheet_member)
            .output()
            .map_err(|e| format!("读取 ZIP 内图集失败：{e}"))?;
        if !sheet_out.status.success() || sheet_out.stdout.is_empty() {
            return Err("ZIP 内图集文件缺失".into());
        }
        let stem = source
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("codex-pet");
        install_codex_pet_bytes(
            base_dir,
            stem,
            &pet.display_name,
            &pet.owner_name,
            "",
            pet.sprite_version_number,
            &sheet_out.stdout,
        )
    }
}

/// Cross-platform Codex Pets online importer: accepts `https://codex-pets.net/#/pets/<id>`,
/// `npx codex-pets add <id>`, or bare `<id>` and downloads via native OS system proxy.
pub fn import_codex_pet_from_input(raw: &str) -> Result<CatTheme, String> {
    let pet_id = parse_codex_pet_id(raw)?;
    let api_url = format!("https://codex-pets.net/api/pets/{pet_id}");
    let meta_bytes = crate::network::download_https(&api_url, 256 * 1024)?;
    let doc: serde_json::Value = serde_json::from_slice(&meta_bytes)
        .map_err(|_| "无法解析 Codex Pets 素材元数据".to_string())?;
    let pet = &doc["pet"];
    let sheet_url = pet["spritesheetUrl"]
        .as_str()
        .ok_or_else(|| "该宠物未提供有效图集链接".to_string())?;
    let sheet_bytes = crate::network::download_https(sheet_url, 24 * 1024 * 1024)?;
    let display_name = pet["displayName"].as_str().unwrap_or(&pet_id);
    let author = pet["ownerName"].as_str().unwrap_or("codex-pets.net");
    let version = pet["spriteVersionNumber"].as_u64().map(|v| v as u8);
    let source_url = format!("https://codex-pets.net/#/pets/{pet_id}");
    install_codex_pet_bytes(
        &app_support_dir(),
        &pet_id,
        display_name,
        author,
        &source_url,
        version,
        &sheet_bytes,
    )
}

/// Queue a live selection request for a running OpenClack instance (used by `--import-cat`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportRequest {
    pub request_id: String,
    pub cat_id: String,
}

pub fn queue_cat_activation(base_dir: &Path, cat_id: &str) -> Result<(), String> {
    ensure_extension_dirs(base_dir);
    let req_id = format!("req-{}", now_millis());
    let req = ImportRequest {
        request_id: req_id.clone(),
        cat_id: cat_id.to_string(),
    };
    let path = base_dir
        .join("import-requests")
        .join(format!("{req_id}.json"));
    let json = serde_json::to_string(&req).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

pub fn take_pending_activations(base_dir: &Path) -> Vec<String> {
    let dir = base_dir.join("import-requests");
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.extension().is_some_and(|e| e == "json") {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(req) = serde_json::from_str::<ImportRequest>(&raw) {
                    if valid_id(&req.cat_id) {
                        ids.push(req.cat_id);
                    }
                }
            }
            let _ = fs::remove_file(&path);
        }
    }
    ids
}

fn load_custom_wavs(dir: &Path, prefix: &str, out: &mut Vec<SoundOption>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
        })
        .collect();
    paths.sort();
    for path in paths {
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        out.push(SoundOption {
            id: format!("{prefix}{stem}"),
            label: format!("{stem}（自定义）"),
            label_en: format!("{stem} (Custom)"),
            custom_path: Some(path),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_and_click_through_reset() {
        let dir = std::env::temp_dir().join(format!("openclack-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");

        let s = Settings {
            breed: "ragdoll".into(),
            scale: 0.10,
            keyboard_volume: 250,
            click_through: true,
            cat_perspective: true,
            auto_rotate_minutes: 30,
            language: "en".into(),
            ..Default::default()
        };
        s.save_to(&path).expect("save settings");

        let loaded = Settings::load_from(&path);
        assert_eq!(loaded.breed, "kiki-ragdoll");
        assert!((loaded.scale - MIN_SCALE).abs() < 1e-6);
        assert_eq!(loaded.keyboard_volume, 100);
        assert!(loaded.cat_perspective);
        assert_eq!(loaded.auto_rotate_minutes, 30);
        assert!(loaded.use_english());
        assert!(!loaded.click_through, "click_through must reset on launch");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn catalog_imports_json_and_queues_activation() {
        let dir = std::env::temp_dir().join(format!("openclack-pack-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        ensure_extension_dirs(&dir);

        let src = dir.join("silver.json");
        let mut custom_cat = CatTheme::predefined_cats()[0].clone();
        custom_cat.id = "Silver Shorthair!".into();
        custom_cat.name = "银渐层".into();
        fs::write(&src, serde_json::to_string_pretty(&custom_cat).unwrap()).unwrap();

        let imported = import_cat_from_path(&dir, &src).expect("import json");
        assert_eq!(imported.id, "silver-shorthair");
        queue_cat_activation(&dir, &imported.id).expect("queue");

        let catalog = Catalog::load(&dir);
        assert_eq!(catalog.cats.len(), CatTheme::predefined_cats().len() + 1);
        assert_eq!(catalog.cat_by_id("silver-shorthair").name, "银渐层");
        assert_eq!(take_pending_activations(&dir), vec!["silver-shorthair"]);
        assert!(take_pending_activations(&dir).is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn codex_pet_inputs_and_directional_frames_parse_cleanly() {
        assert_eq!(
            parse_codex_pet_id("https://codex-pets.net/#/pets/aegis-sentinel").unwrap(),
            "aegis-sentinel"
        );
        assert_eq!(
            parse_codex_pet_id("npx codex-pets add aegis-sentinel").unwrap(),
            "aegis-sentinel"
        );
        assert_eq!(
            parse_codex_pet_id("aegis-sentinel").unwrap(),
            "aegis-sentinel"
        );
        assert!(parse_codex_pet_id("https://evil.example.com/foo").is_err());

        assert_eq!(codex_look_frame(0.0, -100.0), Some((9, 0)));
        assert_eq!(codex_look_frame(100.0, 0.0), Some((9, 4)));
        assert_eq!(codex_look_frame(0.0, 100.0), Some((10, 0)));
        assert_eq!(codex_look_frame(-100.0, 0.0), Some((10, 4)));
        assert_eq!(codex_look_frame(0.0, 0.0), None);

        assert_eq!(
            VoiceKind::infer("aegis-sentinel", "Aegis Sentinel"),
            VoiceKind::Knight
        );
        assert_eq!(
            VoiceKind::infer("tiaotiao-1872", "TiaoTiao 1872"),
            VoiceKind::Cat
        );
        assert_eq!(VoiceKind::infer("shiba-dev", "Shiba"), VoiceKind::Dog);
        assert_eq!(VoiceKind::infer("mochi-blob", "Mochi"), VoiceKind::Chibi);
    }
}
