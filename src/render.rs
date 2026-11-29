//! Native AppKit / CoreGraphics desktop companion renderer.
//! Renders Codex Pets V1/V2 animated multi-frame spritesheets (including 16-direction mouse tracking
//! and two-character handover duels), perspective 3D mini keyboard, ergonomic mouse with distinct
//! left/right/middle button highlights, floating key bubbles, and companion-matched menu bar icon.

use crate::{
    animation::{AnimationState, HandoverPhase, MouseButton, SpriteClipKind},
    keymap::{KEYBOARD_ROWS, KEYBOARD_UNITS_W, KEYS},
    model::{
        codex_look_frame, CatTheme, Catalog, KeyboardPalette, KeyboardStyle, Rgb, Settings,
        SpriteLayout,
    },
};
use objc2::{rc::Retained, AnyThread};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::{cell::RefCell, collections::HashMap, f64::consts::PI, path::PathBuf};

struct CachedSprite {
    image: Retained<NSImage>,
    layout: SpriteLayout,
    sheet_h: f64,
    /// Per-row list of non-empty column indices (auto-detected from alpha so no blank frames ever show).
    visible_cols: Vec<Vec<usize>>,
}

impl CachedSprite {
    fn pick_cell(&self, preferred_row: usize, frame_idx: usize) -> Option<(usize, usize)> {
        if self.visible_cols.is_empty() {
            return None;
        }
        let row = preferred_row.min(self.visible_cols.len() - 1);
        if let Some(cols) = self.visible_cols.get(row).filter(|c| !c.is_empty()) {
            return Some((row, cols[frame_idx % cols.len()]));
        }
        // Fallback to row 0 or the first row with visible artwork
        if let Some(cols) = self.visible_cols.first().filter(|c| !c.is_empty()) {
            return Some((0, cols[frame_idx % cols.len()]));
        }
        for (r, cols) in self.visible_cols.iter().enumerate() {
            if !cols.is_empty() {
                return Some((r, cols[frame_idx % cols.len()]));
            }
        }
        None
    }

    fn has_exact_cell(&self, row: usize, col: usize) -> bool {
        self.visible_cols
            .get(row)
            .is_some_and(|cols| cols.contains(&col))
    }

    fn cell_src_rect(&self, row: usize, col: usize) -> NSRect {
        let cell_w = 192.0;
        let cell_h = 208.0;
        let sx = col as f64 * cell_w;
        let sy = self.sheet_h - (row as f64 + 1.0) * cell_h;
        rect(sx, sy, cell_w, cell_h)
    }
}

struct CachedKeyboardBase {
    key: (u8, bool, [u8; 24]),
    image: Retained<NSImage>,
}

thread_local! {
    static SPRITE_CACHE: RefCell<HashMap<PathBuf, CachedSprite>> = RefCell::new(HashMap::new());
    static KEYBOARD_CACHE: RefCell<Option<CachedKeyboardBase>> = const { RefCell::new(None) };
}

pub const SCENE_W: f64 = 480.0;
pub const SCENE_H: f64 = 360.0;

// Perspective keyboard geometry in logical scene coordinates (origin top-left, flipped view).
const KB_TOP_Y: f64 = 266.0;
const KB_BOT_Y: f64 = 330.0;
const KB_CENTER_X: f64 = 276.0;
const KB_TOP_W: f64 = 224.0;
const KB_BOT_W: f64 = 246.0;

const MOUSE_REST_X: f64 = 108.0;
const MOUSE_REST_Y: f64 = 302.0;

fn ns_color(rgb: Rgb, alpha: f64) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(rgb.r, rgb.g, rgb.b, alpha)
}

fn rgba(r: f64, g: f64, b: f64, a: f64) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, a)
}

fn pt(x: f64, y: f64) -> NSPoint {
    NSPoint::new(x, y)
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

fn ease_out_cubic(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn ease_in_out(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Map normalized keyboard coordinates (nx in 0..1, ny in 0..1) into scene coordinates.
pub fn keyboard_point(nx: f64, ny: f64) -> (f64, f64) {
    let ny = ny.clamp(0.0, 1.0);
    let nx = nx.clamp(0.0, 1.0);
    let w = lerp(KB_TOP_W - 14.0, KB_BOT_W - 16.0, ny);
    let x = KB_CENTER_X + (nx - 0.5) * w;
    let y = lerp(KB_TOP_Y + 6.0, KB_BOT_Y - 7.0, ny);
    (x, y)
}

pub fn mouse_point(anim: &AnimationState) -> (f64, f64) {
    // Allow generous sweep left/up/down while clamping right excursion so mouse never clips under keyboard.
    let mx = anim.mouse_x.clamp(-1.0, 0.55) * 32.0;
    let my = anim.mouse_y.clamp(-1.0, 1.0) * 22.0;
    (MOUSE_REST_X + mx, MOUSE_REST_Y + my)
}

/// Draw the entire scene scaled to fill `bounds` (flipped coordinate space).
pub unsafe fn draw_scene(
    bounds: NSRect,
    anim: &AnimationState,
    settings: &Settings,
    catalog: &Catalog,
) {
    let sx = bounds.size.width / SCENE_W;
    let sy = bounds.size.height / SCENE_H;
    let scale = sx.min(sy);
    let offset_x = (bounds.size.width - SCENE_W * scale) * 0.5;
    let offset_y = (bounds.size.height - SCENE_H * scale) * 0.5;

    let Some(ctx) = NSGraphicsContext::currentContext() else {
        return;
    };
    ctx.saveGraphicsState();
    let transform = NSAffineTransform::transform();
    transform.translateXBy_yBy(offset_x, offset_y);
    transform.scaleBy(scale);
    if settings.mirror_horizontal {
        transform.translateXBy_yBy(SCENE_W, 0.0);
        transform.scaleXBy_yBy(-1.0, 1.0);
    }
    transform.concat();

    // Soft ground shadow under keyboard & mouse
    draw_ground_shadows(anim);

    let active_cat = catalog.cat_by_id(&anim.active_breed);
    let palette = if let Some(handover) = &anim.handover {
        let p_out = KeyboardPalette::resolve(
            settings.keyboard_theme,
            catalog.cat_by_id(&handover.outgoing_breed),
        );
        let p_in = KeyboardPalette::resolve(
            settings.keyboard_theme,
            catalog.cat_by_id(&handover.incoming_breed),
        );
        let (phase, p) = handover.phase();
        let blend = match phase {
            HandoverPhase::Approach => 0.0,
            HandoverPhase::Duel => 0.5,
            HandoverPhase::Retreat => 0.5 + p * 0.5,
            HandoverPhase::Settle => 1.0,
        };
        KeyboardPalette {
            chassis: p_out.chassis.lerp(p_in.chassis, blend),
            lip: p_out.lip.lerp(p_in.lip, blend),
            keycap: p_out.keycap.lerp(p_in.keycap, blend),
            modifier: p_out.modifier.lerp(p_in.modifier, blend),
            accent: p_out.accent.lerp(p_in.accent, blend),
            pressed: p_out.pressed.lerp(p_in.pressed, blend),
            legend: p_out.legend.lerp(p_in.legend, blend),
            accent_legend: p_out.accent_legend.lerp(p_in.accent_legend, blend),
            mouse_wheel: p_out.mouse_wheel.lerp(p_in.mouse_wheel, blend),
        }
    } else {
        KeyboardPalette::resolve(settings.keyboard_theme, active_cat)
    };

    if let Some(handover) = &anim.handover {
        // Draw companions BEHIND keyboard & mouse during handover so they sit naturally on the desk!
        draw_handover_cats(handover, anim.time, catalog);
        draw_mouse(anim, false, palette);
        draw_keyboard(anim, settings, palette);
    } else {
        let cat = active_cat;
        let custom_img = catalog.custom_image_path(cat);
        // Back layer: Codex Pets animated spritesheet (or clean downloading badge while fetching)
        if let Some(img_path) = &custom_img {
            draw_custom_companion(
                img_path,
                cat.sprite_layout,
                anim,
                settings.paused,
                settings.reduced_motion,
            );
        } else {
            draw_loading_companion_placeholder(cat, anim.time, settings.use_english());
        }
        // Middle layer: mouse & keyboard (palette-adapted to companion or user preset!)
        draw_mouse(anim, anim.mouse_blend > 0.2, palette);
        draw_keyboard(anim, settings, palette);
        // Top layer: floating keycap / mouse-click bubbles (unmirrored text so always legible)
        if settings.show_key_bubbles && !settings.privacy_mode {
            draw_bubbles(anim, settings.mirror_horizontal);
        }
    }

    ctx.restoreGraphicsState();
}

unsafe fn draw_ground_shadows(anim: &AnimationState) {
    let kb_shadow = NSBezierPath::bezierPathWithOvalInRect(rect(
        KB_CENTER_X - KB_BOT_W * 0.52,
        KB_BOT_Y - 4.0,
        KB_BOT_W * 1.04,
        16.0,
    ));
    rgba(0.0, 0.0, 0.0, 0.16).setFill();
    kb_shadow.fill();

    let (mx, my) = mouse_point(anim);
    let m_shadow = NSBezierPath::bezierPathWithOvalInRect(rect(mx - 17.0, my + 14.0, 34.0, 12.0));
    rgba(0.0, 0.0, 0.0, 0.14).setFill();
    m_shadow.fill();
}

unsafe fn draw_mouse(anim: &AnimationState, active: bool, palette: KeyboardPalette) {
    let (mx, my) = mouse_point(anim);
    let Some(ctx) = NSGraphicsContext::currentContext() else {
        return;
    };
    ctx.saveGraphicsState();
    let t = NSAffineTransform::transform();
    t.translateXBy_yBy(mx, my);
    t.rotateByDegrees(-8.0 + anim.mouse_x * 14.0);
    t.concat();

    // Outer ergonomic shell (upright viewer perspective: Left button = left half, Right button = right half!)
    let body = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
        rect(-16.0, -22.0, 32.0, 44.0),
        15.0,
        15.0,
    );
    rgba(0.96, 0.95, 0.92, 1.0).setFill();
    body.fill();

    // Subtle palm-rest shading on the lower half
    let palm = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
        rect(-14.5, 2.0, 29.0, 18.5),
        12.0,
        12.0,
    );
    rgba(0.86, 0.84, 0.80, 0.45).setFill();
    palm.fill();

    // Crisp button-click highlight clipped cleanly inside the mouse shell (no outer ring!).
    // Left click lights up the LEFT button (x < 0); Right click lights up the RIGHT button (x > 0)!
    if let Some((btn, strength)) = anim.mouse_click_flash {
        let s = ease_out_cubic(strength);
        ctx.saveGraphicsState();
        body.addClip();
        match btn {
            MouseButton::Left => {
                ns_color(palette.pressed, 0.96 * s).setFill();
                NSBezierPath::fillRect(rect(-17.0, -23.0, 17.0, 23.0));
            }
            MouseButton::Right => {
                ns_color(palette.accent, 0.96 * s).setFill();
                NSBezierPath::fillRect(rect(0.0, -23.0, 17.0, 23.0));
            }
            MouseButton::Middle => {
                ns_color(palette.pressed, 0.96 * s).setFill();
                let p = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                    rect(-4.6, -16.5, 9.2, 13.5),
                    4.0,
                    4.0,
                );
                p.fill();
            }
        }
        ctx.restoreGraphicsState();
    }

    // Crisp button divider seams on the upper half
    let seam = NSBezierPath::bezierPath();
    seam.moveToPoint(pt(-15.2, 0.0));
    seam.lineToPoint(pt(15.2, 0.0));
    seam.moveToPoint(pt(0.0, -21.5));
    seam.lineToPoint(pt(0.0, 0.0));
    rgba(0.50, 0.48, 0.44, 0.70).setStroke();
    seam.setLineWidth(1.0);
    seam.stroke();

    // Scroll wheel centered between Left & Right buttons
    let wheel = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
        rect(-2.5, -14.5, 5.0, 9.5),
        2.3,
        2.3,
    );
    if active {
        ns_color(palette.accent, 1.0).setFill();
    } else {
        ns_color(palette.mouse_wheel, 0.92).setFill();
    }
    wheel.fill();

    // Shell outline
    rgba(0.28, 0.26, 0.24, 0.86).setStroke();
    body.setLineWidth(1.4);
    body.stroke();

    ctx.restoreGraphicsState();
}

const KB_CACHE_X: f64 = 144.0;
const KB_CACHE_Y: f64 = 258.0;
const KB_CACHE_W: f64 = 264.0;
const KB_CACHE_H: f64 = 88.0;

fn keyboard_cache_key(
    style: KeyboardStyle,
    show_labels: bool,
    p: KeyboardPalette,
) -> (u8, bool, [u8; 24]) {
    let s = match style {
        KeyboardStyle::Classic60 => 0,
        KeyboardStyle::MacMagic => 1,
        KeyboardStyle::RetroRgb => 2,
    };
    let q = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let bytes = [
        q(p.chassis.r),
        q(p.chassis.g),
        q(p.chassis.b),
        q(p.lip.r),
        q(p.lip.g),
        q(p.lip.b),
        q(p.keycap.r),
        q(p.keycap.g),
        q(p.keycap.b),
        q(p.modifier.r),
        q(p.modifier.g),
        q(p.modifier.b),
        q(p.accent.r),
        q(p.accent.g),
        q(p.accent.b),
        q(p.pressed.r),
        q(p.pressed.g),
        q(p.pressed.b),
        q(p.legend.r),
        q(p.legend.g),
        q(p.legend.b),
        q(p.accent_legend.r),
        q(p.accent_legend.g),
        q(p.accent_legend.b),
    ];
    (s, show_labels, bytes)
}

unsafe fn draw_single_keycap(
    key: &crate::keymap::KeyDef,
    style: KeyboardStyle,
    top_y: f64,
    bot_y: f64,
    palette: KeyboardPalette,
    press: f64,
    show_labels: bool,
) {
    let pad_x = match style {
        KeyboardStyle::MacMagic => 0.026,
        KeyboardStyle::RetroRgb => 0.042,
        KeyboardStyle::Classic60 => 0.032,
    };
    let pad_y = match style {
        KeyboardStyle::MacMagic => 0.08,
        KeyboardStyle::RetroRgb => 0.11,
        KeyboardStyle::Classic60 => 0.09,
    };
    let inner_h = (bot_y - top_y) * (1.0 - pad_y * 2.0);
    let row_h = inner_h / KEYBOARD_ROWS as f64;
    let key_gap_y = if style == KeyboardStyle::MacMagic {
        1.6
    } else {
        2.2
    };

    let vis_row = key.visual_row();
    let (vx0, vx1) = key.visual_span();
    let row_top = top_y + (bot_y - top_y) * pad_y + vis_row as f64 * row_h;
    let row_bot = row_top + row_h - key_gap_y;
    let t_top = ((row_top - top_y) / (bot_y - top_y)).clamp(0.0, 1.0);
    let t_bot = ((row_bot - top_y) / (bot_y - top_y)).clamp(0.0, 1.0);

    let w_top = lerp(KB_TOP_W, KB_BOT_W, t_top) * (1.0 - pad_x * 2.0);
    let w_bot = lerp(KB_TOP_W, KB_BOT_W, t_bot) * (1.0 - pad_x * 2.0);

    let inset = if style == KeyboardStyle::MacMagic {
        0.06
    } else {
        0.08
    };
    let u0 = (vx0 + inset) / KEYBOARD_UNITS_W;
    let u1 = (vx1 - inset) / KEYBOARD_UNITS_W;

    let sink = press
        * if style == KeyboardStyle::MacMagic {
            1.0
        } else {
            1.7
        };
    let p_tl = pt(KB_CENTER_X + (u0 - 0.5) * w_top, row_top + sink);
    let p_tr = pt(KB_CENTER_X + (u1 - 0.5) * w_top, row_top + sink);
    let p_br = pt(KB_CENTER_X + (u1 - 0.5) * w_bot, row_bot + sink);
    let p_bl = pt(KB_CENTER_X + (u0 - 0.5) * w_bot, row_bot + sink);

    let cap = NSBezierPath::bezierPath();
    cap.moveToPoint(p_tl);
    cap.lineToPoint(p_tr);
    cap.lineToPoint(p_br);
    cap.lineToPoint(p_bl);
    cap.closePath();

    let is_modifier = !key.accent && (key.w > 1.05 && key.code != 49);
    let base_rgb = if key.accent {
        palette.accent
    } else if is_modifier {
        palette.modifier
    } else {
        palette.keycap
    };
    let fill_rgb = base_rgb.lerp(palette.pressed, press);
    ns_color(fill_rgb, 1.0).setFill();
    cap.fill();

    let stroke_col = if press > 0.2 {
        ns_color(palette.accent, 0.95)
    } else {
        ns_color(palette.chassis, 0.45)
    };
    stroke_col.setStroke();
    cap.setLineWidth(0.7);
    cap.stroke();

    if show_labels && !key.cap.is_empty() {
        let cx = (p_tl.x + p_tr.x + p_bl.x + p_br.x) * 0.25;
        let cy = (p_tl.y + p_bl.y) * 0.5;
        let text_col = if key.accent {
            ns_color(palette.accent_legend, 0.94)
        } else {
            ns_color(palette.legend, 0.88)
        };
        let font_size = if key.cap.len() > 2 { 5.0 } else { 6.2 };
        if let Some(ctx) = NSGraphicsContext::currentContext() {
            ctx.saveGraphicsState();
            let t = NSAffineTransform::transform();
            t.translateXBy_yBy(cx, cy);
            t.rotateByDegrees(180.0);
            t.concat();
            draw_centered_text(key.cap, 0.0, 0.0, font_size, true, &text_col);
            ctx.restoreGraphicsState();
        }
    }
}

unsafe fn render_keyboard_base_image(
    style: KeyboardStyle,
    palette: KeyboardPalette,
    show_labels: bool,
) -> Option<Retained<NSImage>> {
    let scale = 2.0;
    let pw = (KB_CACHE_W * scale) as isize;
    let ph = (KB_CACHE_H * scale) as isize;
    let rep = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
        NSBitmapImageRep::alloc(),
        std::ptr::null_mut(),
        pw,
        ph,
        8,
        4,
        true,
        false,
        NSCalibratedRGBColorSpace,
        0,
        0,
    )?;
    let ctx = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
    let prev = NSGraphicsContext::currentContext();
    NSGraphicsContext::setCurrentContext(Some(&ctx));
    ctx.saveGraphicsState();

    // Flip to match scene coordinates (top-left origin) shifted by (-KB_CACHE_X, -KB_CACHE_Y)
    let t = NSAffineTransform::transform();
    t.translateXBy_yBy(0.0, ph as f64);
    t.scaleXBy_yBy(scale, -scale);
    t.translateXBy_yBy(-KB_CACHE_X, -KB_CACHE_Y);
    t.concat();

    let (top_y, bot_y, lip_h) = match style {
        KeyboardStyle::MacMagic => (KB_TOP_Y + 5.0, KB_BOT_Y - 4.0, 2.5),
        KeyboardStyle::RetroRgb => (KB_TOP_Y - 2.0, KB_BOT_Y + 2.0, 9.0),
        KeyboardStyle::Classic60 => (KB_TOP_Y, KB_BOT_Y, 6.0),
    };
    let tl = pt(KB_CENTER_X - KB_TOP_W * 0.5, top_y);
    let tr = pt(KB_CENTER_X + KB_TOP_W * 0.5, top_y);
    let br = pt(KB_CENTER_X + KB_BOT_W * 0.5, bot_y);
    let bl = pt(KB_CENTER_X - KB_BOT_W * 0.5, bot_y);

    // 3D front lip
    let lip = NSBezierPath::bezierPath();
    lip.moveToPoint(pt(bl.x, bot_y - 2.5));
    lip.lineToPoint(pt(br.x, bot_y - 2.5));
    lip.lineToPoint(pt(br.x - 1.0, bot_y + lip_h));
    lip.lineToPoint(pt(bl.x + 1.0, bot_y + lip_h));
    lip.closePath();
    ns_color(palette.lip, 1.0).setFill();
    lip.fill();

    // Keyboard chassis trapezoid
    let chassis = NSBezierPath::bezierPath();
    chassis.moveToPoint(tl);
    chassis.lineToPoint(tr);
    chassis.lineToPoint(br);
    chassis.lineToPoint(bl);
    chassis.closePath();
    ns_color(palette.chassis, 1.0).setFill();
    chassis.fill();
    ns_color(palette.lip, 0.85).setStroke();
    chassis.setLineWidth(if style == KeyboardStyle::MacMagic {
        1.0
    } else {
        1.4
    });
    chassis.stroke();

    for key in KEYS {
        draw_single_keycap(key, style, top_y, bot_y, palette, 0.0, show_labels);
    }

    ctx.restoreGraphicsState();
    NSGraphicsContext::setCurrentContext(prev.as_deref());

    let img = NSImage::initWithSize(NSImage::alloc(), NSSize::new(KB_CACHE_W, KB_CACHE_H));
    img.addRepresentation(&rep);
    Some(img)
}

unsafe fn draw_keyboard(anim: &AnimationState, settings: &Settings, palette: KeyboardPalette) {
    let style = settings.keyboard_style;
    let (top_y, bot_y, lip_h) = match style {
        KeyboardStyle::MacMagic => (KB_TOP_Y + 5.0, KB_BOT_Y - 4.0, 2.5),
        KeyboardStyle::RetroRgb => (KB_TOP_Y - 2.0, KB_BOT_Y + 2.0, 9.0),
        KeyboardStyle::Classic60 => (KB_TOP_Y, KB_BOT_Y, 6.0),
    };
    let br = pt(KB_CENTER_X + KB_BOT_W * 0.5, bot_y);
    let bl = pt(KB_CENTER_X - KB_BOT_W * 0.5, bot_y);

    // Custom RGB underglow halo along front edge for RetroRgb style
    if style == KeyboardStyle::RetroRgb {
        let phase = if settings.reduced_motion {
            0.0
        } else {
            anim.time * 1.4
        };
        let glow_r = 0.55 + 0.45 * phase.sin();
        let glow_g = 0.55 + 0.45 * (phase + 2.1).sin();
        let glow_b = 0.55 + 0.45 * (phase + 4.2).sin();
        let glow = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
            rect(bl.x - 4.0, bot_y + 1.0, KB_BOT_W + 8.0, 12.0),
            6.0,
            6.0,
        );
        rgba(glow_r, glow_g, glow_b, 0.32).setFill();
        glow.fill();
    }

    // Fast 1-blit cached static keyboard base (avoids shaping 60 CoreText keycap legends every frame!)
    let key = keyboard_cache_key(style, settings.show_key_labels, palette);
    KEYBOARD_CACHE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let need_rebuild = guard.as_ref().is_none_or(|cached| cached.key != key);
        if need_rebuild {
            if let Some(img) = render_keyboard_base_image(style, palette, settings.show_key_labels)
            {
                *guard = Some(CachedKeyboardBase { key, image: img });
            }
        }
        if let Some(cached) = guard.as_ref() {
            draw_image_upright(
                &cached.image,
                rect(KB_CACHE_X, KB_CACHE_Y, KB_CACHE_W, KB_CACHE_H),
                NSRect::ZERO,
            );
        }
    });

    // Crisp RGB light bar inset for RetroRgb
    if style == KeyboardStyle::RetroRgb {
        let phase = if settings.reduced_motion {
            0.0
        } else {
            anim.time * 1.6
        };
        let bar = NSBezierPath::bezierPath();
        bar.moveToPoint(pt(bl.x + 12.0, bot_y + lip_h * 0.55));
        bar.lineToPoint(pt(br.x - 12.0, bot_y + lip_h * 0.55));
        rgba(
            0.55 + 0.45 * phase.sin(),
            0.55 + 0.45 * (phase + 2.0).sin(),
            0.55 + 0.45 * (phase + 4.0).sin(),
            0.92,
        )
        .setStroke();
        bar.setLineWidth(2.2);
        bar.setLineCapStyle(NSLineCapStyle::Round);
        bar.stroke();
    }

    // Draw ONLY currently pressed keycaps on top of the cached keyboard base!
    if !settings.privacy_mode && !anim.pressed_keys.is_empty() {
        for (&code, &press) in &anim.pressed_keys {
            if press > 0.01 {
                if let Some(key_def) = crate::keymap::lookup_key(code) {
                    draw_single_keycap(
                        key_def,
                        style,
                        top_y,
                        bot_y,
                        palette,
                        press,
                        settings.show_key_labels,
                    );
                }
            }
        }
    }
}

unsafe fn draw_loading_companion_placeholder(cat: &CatTheme, time: f64, english: bool) {
    let pulse = 0.65 + 0.35 * (time * 3.2).sin();
    let cx = KB_CENTER_X;
    let cy = KB_TOP_Y - 56.0;
    let w = 188.0;
    let h = 44.0;
    let pill = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
        rect(cx - w * 0.5, cy - h * 0.5, w, h),
        14.0,
        14.0,
    );
    rgba(0.98, 0.98, 0.99, 0.90).setFill();
    pill.fill();
    rgba(0.20, 0.22, 0.28, 0.16).setStroke();
    pill.setLineWidth(1.0);
    pill.stroke();

    let title = if english {
        format!("Loading {}…", cat.display_name(true))
    } else {
        format!("正在获取 {}…", cat.display_name(false))
    };
    let text_col = rgba(0.22, 0.23, 0.27, pulse);
    draw_centered_text(&title, cx, cy, 11.5, true, &text_col);
}

#[derive(Clone, Copy)]
enum HandoverActorPose {
    Idle { look_left: bool },
    Walk { facing_right: bool, phase: f64 },
    Duel { facing_right: bool, time: f64 },
    Settle { bounce: f64 },
}

unsafe fn draw_handover_actor(
    cat: &CatTheme,
    catalog: &Catalog,
    cx: f64,
    ground_y: f64,
    pose: HandoverActorPose,
    time: f64,
) {
    if let Some(img_path) = catalog.custom_image_path(cat) {
        draw_custom_handover_actor(&img_path, cat.sprite_layout, cx, ground_y, pose, time);
    }
}

/// Draw an NSImage right-side-up in flipped scene coordinates, working identically both inside
/// live `PetCanvasView` (`isFlipped == true`) and offline Y-flipped `NSBitmapImageRep` contexts.
unsafe fn draw_image_upright(img: &NSImage, dest: NSRect, src: NSRect) {
    let needs_unflip = NSGraphicsContext::currentContext().is_some_and(|c| !c.isFlipped());
    if needs_unflip {
        if let Some(ctx) = NSGraphicsContext::currentContext() {
            ctx.saveGraphicsState();
            let t = NSAffineTransform::transform();
            t.translateXBy_yBy(
                dest.origin.x + dest.size.width * 0.5,
                dest.origin.y + dest.size.height * 0.5,
            );
            t.scaleXBy_yBy(1.0, -1.0);
            t.concat();
            img.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                rect(
                    -dest.size.width * 0.5,
                    -dest.size.height * 0.5,
                    dest.size.width,
                    dest.size.height,
                ),
                src,
                NSCompositingOperation::SourceOver,
                1.0,
                false,
                None,
            );
            ctx.restoreGraphicsState();
            return;
        }
    }
    img.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
        dest,
        src,
        NSCompositingOperation::SourceOver,
        1.0,
        true,
        None,
    );
}

unsafe fn draw_custom_handover_actor(
    path: &std::path::Path,
    layout: SpriteLayout,
    cx: f64,
    ground_y: f64,
    pose: HandoverActorPose,
    _time: f64,
) {
    let Some(ctx) = NSGraphicsContext::currentContext() else {
        return;
    };
    with_cached_sprite(path, layout, |sprite| {
        // Codex Pets official row semantics (verified directly against V1 & V2 spritesheets):
        // Row 0: Idle, Row 1: Walk/Run Right (->), Row 2: Walk/Run Left (<-),
        // Row 3: Paw Tap / Wave, Row 4: Hop / Jump, Row 5: Sleep,
        // Row 6: Playful Swat / Typing, Row 7: Sitting Curious Look, Row 8: Battle / Duel Stance,
        // Row 9-10 (V2): 16 clockwise look directions (9,4 = right, 10,4 = left).
        let (hop_y, tilt_deg, flip_x, src_rect) = match pose {
            HandoverActorPose::Idle { look_left } => {
                let src = match sprite.layout {
                    SpriteLayout::CodexV2 if look_left && sprite.has_exact_cell(10, 4) => {
                        sprite.cell_src_rect(10, 4)
                    }
                    SpriteLayout::CodexV1 | SpriteLayout::CodexV2 => sprite
                        .pick_cell(0, 0)
                        .map(|(r, c)| sprite.cell_src_rect(r, c))
                        .unwrap_or(NSRect::ZERO),
                    _ => NSRect::ZERO,
                };
                (0.0, 0.0, false, src)
            }
            HandoverActorPose::Walk {
                facing_right,
                phase,
            } => {
                let (src, need_flip, artificial_hop) = match sprite.layout {
                    SpriteLayout::CodexV2 => {
                        // Use clean Row 1 (Walk Right) and mirror horizontally when walking left so
                        // both directions are 100% symmetrical and immune to Row 2 edge wrap artifacts.
                        let frame_idx = (phase * 2.6) as usize;
                        let s = sprite
                            .pick_cell(1, frame_idx)
                            .map(|(r, c)| sprite.cell_src_rect(r, c))
                            .unwrap_or(NSRect::ZERO);
                        (s, !facing_right, 0.0)
                    }
                    SpriteLayout::CodexV1 => {
                        // Safe unified V1 walk: clean seated front frame with gentle rhythmic hop
                        // (avoids V1 community sheets whose Row 1/2 mix left/right/backwards frames).
                        let s = sprite
                            .pick_cell(0, 0)
                            .map(|(r, c)| sprite.cell_src_rect(r, c))
                            .unwrap_or(NSRect::ZERO);
                        (s, !facing_right, (phase * PI).sin().abs() * 8.0)
                    }
                    _ => (NSRect::ZERO, !facing_right, (phase * PI).sin().abs() * 8.0),
                };
                (artificial_hop, 0.0, need_flip, src)
            }
            HandoverActorPose::Duel { facing_right, time } => {
                let lean = if facing_right { 5.0 } else { -5.0 };
                let (src, need_flip) = match sprite.layout {
                    SpriteLayout::CodexV2 => {
                        // Row 8 is standardized standoff stance on V2; play deliberately at 4.0 fps!
                        let s = sprite
                            .pick_cell(8, (time * 4.0) as usize)
                            .or_else(|| sprite.pick_cell(6, (time * 4.0) as usize))
                            .map(|(r, c)| sprite.cell_src_rect(r, c))
                            .unwrap_or(NSRect::ZERO);
                        (s, !facing_right)
                    }
                    SpriteLayout::CodexV1 => {
                        // Safe unified V1 duel: clean front pose leaning toward rival (never spins backwards).
                        let s = sprite
                            .pick_cell(0, 0)
                            .map(|(r, c)| sprite.cell_src_rect(r, c))
                            .unwrap_or(NSRect::ZERO);
                        (s, !facing_right)
                    }
                    _ => (NSRect::ZERO, !facing_right),
                };
                (0.0, lean, need_flip, src)
            }
            HandoverActorPose::Settle { bounce } => {
                let src = match sprite.layout {
                    SpriteLayout::CodexV2 => {
                        if bounce > 0.25 {
                            let hop_frame = (((1.0 - bounce) * 5.0) as usize).min(4);
                            sprite
                                .pick_cell(4, hop_frame)
                                .or_else(|| sprite.pick_cell(0, 0))
                                .map(|(r, c)| sprite.cell_src_rect(r, c))
                                .unwrap_or(NSRect::ZERO)
                        } else {
                            sprite
                                .pick_cell(0, 0)
                                .map(|(r, c)| sprite.cell_src_rect(r, c))
                                .unwrap_or(NSRect::ZERO)
                        }
                    }
                    SpriteLayout::CodexV1 => sprite
                        .pick_cell(0, 0)
                        .map(|(r, c)| sprite.cell_src_rect(r, c))
                        .unwrap_or(NSRect::ZERO),
                    _ => NSRect::ZERO,
                };
                let hop = if sprite.layout == SpriteLayout::CodexV2 {
                    0.0
                } else {
                    bounce * 8.0
                };
                (hop, 0.0, false, src)
            }
        };

        let (draw_w, draw_h) = sprite_draw_size(sprite, 184.0);
        ctx.saveGraphicsState();
        let t = NSAffineTransform::transform();
        t.translateXBy_yBy(cx, ground_y - draw_h * 0.5 - hop_y + 12.0);
        t.rotateByDegrees(tilt_deg);
        if flip_x {
            t.scaleXBy_yBy(-1.0, 1.0);
        }
        t.concat();

        draw_image_upright(
            &sprite.image,
            rect(-draw_w * 0.5, -draw_h * 0.5, draw_w, draw_h),
            src_rect,
        );
        ctx.restoreGraphicsState();
    });
}

unsafe fn draw_handover_cats(
    handover: &crate::animation::HandoverState,
    time: f64,
    catalog: &Catalog,
) {
    let outgoing = catalog.cat_by_id(&handover.outgoing_breed);
    let incoming = catalog.cat_by_id(&handover.incoming_breed);
    let (phase, p) = handover.phase();
    let ground_y = KB_TOP_Y + 2.0;

    match phase {
        HandoverPhase::Approach => {
            let e = ease_in_out(p);
            let in_x = lerp(42.0, KB_CENTER_X - 76.0, e);
            let out_x = lerp(
                KB_CENTER_X,
                KB_CENTER_X + 76.0,
                ease_out_cubic((p - 0.35).max(0.0) / 0.65),
            );
            if p < 0.45 {
                draw_handover_actor(
                    outgoing,
                    catalog,
                    KB_CENTER_X,
                    ground_y,
                    HandoverActorPose::Idle { look_left: true },
                    time,
                );
            } else {
                draw_handover_actor(
                    outgoing,
                    catalog,
                    out_x,
                    ground_y,
                    HandoverActorPose::Walk {
                        facing_right: false,
                        phase: p * 4.0,
                    },
                    time,
                );
            }
            draw_handover_actor(
                incoming,
                catalog,
                in_x,
                ground_y,
                HandoverActorPose::Walk {
                    facing_right: true,
                    phase: p * 8.0,
                },
                time,
            );
        }
        HandoverPhase::Duel => {
            // Eye-to-eye standoff works seamlessly for ANY combination of cats or imported Codex Pets!
            let tremble = (time * 34.0).sin() * 1.6;
            let bob = (time * 8.5).sin().abs() * 2.5;
            draw_handover_actor(
                incoming,
                catalog,
                KB_CENTER_X - 72.0 + tremble,
                ground_y - bob * 0.4,
                HandoverActorPose::Duel {
                    facing_right: true,
                    time,
                },
                time,
            );
            draw_handover_actor(
                outgoing,
                catalog,
                KB_CENTER_X + 72.0 - tremble,
                ground_y - bob * 0.4,
                HandoverActorPose::Duel {
                    facing_right: false,
                    time,
                },
                time,
            );
            draw_duel_sparks(KB_CENTER_X, ground_y - 118.0, time);
        }
        HandoverPhase::Retreat => {
            let e = ease_in_out(p);
            let out_x = lerp(KB_CENTER_X + 72.0, SCENE_W + 76.0, e);
            let in_x = lerp(KB_CENTER_X - 72.0, KB_CENTER_X - 36.0, e * 0.5);
            draw_handover_actor(
                incoming,
                catalog,
                in_x,
                ground_y,
                HandoverActorPose::Walk {
                    facing_right: true,
                    phase: e * 2.5,
                },
                time,
            );
            draw_handover_actor(
                outgoing,
                catalog,
                out_x,
                ground_y,
                HandoverActorPose::Walk {
                    facing_right: true,
                    phase: p * 9.0,
                },
                time,
            );
        }
        HandoverPhase::Settle => {
            let e = ease_in_out(p);
            if p < 0.55 {
                let in_x = lerp(KB_CENTER_X - 54.0, KB_CENTER_X, e / 0.55);
                draw_handover_actor(
                    incoming,
                    catalog,
                    in_x,
                    ground_y,
                    HandoverActorPose::Walk {
                        facing_right: true,
                        phase: p * 6.0,
                    },
                    time,
                );
            } else {
                draw_handover_actor(
                    incoming,
                    catalog,
                    KB_CENTER_X,
                    ground_y,
                    HandoverActorPose::Settle {
                        bounce: (1.0 - (p - 0.55) / 0.45) * 0.8,
                    },
                    time,
                );
            }
        }
    }
}

unsafe fn draw_duel_sparks(cx: f64, cy: f64, time: f64) {
    let pulse = 0.7 + 0.3 * (time * 12.0).sin();
    rgba(0.96, 0.42, 0.24, 0.9 * pulse).setStroke();
    for angle in [-55.0_f64, 0.0, 55.0] {
        let rad = (angle - 90.0).to_radians();
        let p = NSBezierPath::bezierPath();
        p.moveToPoint(pt(cx + rad.cos() * 8.0, cy + rad.sin() * 8.0));
        p.lineToPoint(pt(
            cx + rad.cos() * (18.0 + 4.0 * pulse),
            cy + rad.sin() * (18.0 + 4.0 * pulse),
        ));
        p.setLineCapStyle(NSLineCapStyle::Round);
        p.setLineWidth(2.6);
        p.stroke();
    }
}

fn sprite_draw_size(sprite: &CachedSprite, max_side: f64) -> (f64, f64) {
    let (w, h) = match sprite.layout {
        SpriteLayout::CodexV1 | SpriteLayout::CodexV2 => (192.0, 208.0),
        _ => {
            let sz = sprite.image.size();
            (sz.width.max(1.0), sz.height.max(1.0))
        }
    };
    let scale = max_side / w.max(h);
    (w * scale, h * scale)
}

unsafe fn probe_visible_cells(img: &NSImage, rows: usize, sheet_h: f64) -> Vec<Vec<usize>> {
    // Fast low-res bitmap rasterization (8 cols * 6px = 48px wide, rows * 6px high) to detect
    // which cells contain visible non-transparent artwork on ANY spritesheet without hardcoding frame counts!
    let cw = 6isize;
    let ch = 6isize;
    let bw = 8 * cw;
    let bh = rows as isize * ch;
    let Some(rep) = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
        NSBitmapImageRep::alloc(),
        std::ptr::null_mut(),
        bw,
        bh,
        8,
        4,
        true,
        false,
        NSCalibratedRGBColorSpace,
        0,
        0,
    ) else {
        return vec![(0..6).collect(); rows];
    };
    let Some(ctx) = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep) else {
        return vec![(0..6).collect(); rows];
    };
    let prev = NSGraphicsContext::currentContext();
    NSGraphicsContext::setCurrentContext(Some(&ctx));
    img.setSize(NSSize::new(1536.0, sheet_h));
    img.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
        rect(0.0, 0.0, bw as f64, bh as f64),
        NSRect::ZERO,
        NSCompositingOperation::Copy,
        1.0,
        false,
        None,
    );
    NSGraphicsContext::setCurrentContext(prev.as_deref());

    let mut result = vec![Vec::new(); rows];
    for (r, row_cols) in result.iter_mut().enumerate() {
        for c in 0..8usize {
            let mut visible = false;
            'scan: for py in 0..ch {
                for px in 0..cw {
                    let x = c as isize * cw + px;
                    let y = r as isize * ch + py;
                    if let Some(col) = rep.colorAtX_y(x, y) {
                        if col.alphaComponent() > 0.08 {
                            visible = true;
                            break 'scan;
                        }
                    }
                }
            }
            if visible {
                row_cols.push(c);
            }
        }
    }
    result
}

unsafe fn with_cached_sprite<R>(
    path: &std::path::Path,
    layout: SpriteLayout,
    f: impl FnOnce(&CachedSprite) -> R,
) -> Option<R> {
    SPRITE_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        if !map.contains_key(path) {
            let img = NSImage::initWithContentsOfFile(
                NSImage::alloc(),
                &NSString::from_str(&path.to_string_lossy()),
            )?;
            let (sheet_h, visible_cols) = match layout {
                SpriteLayout::CodexV2 => {
                    let sh = 11.0 * 208.0;
                    img.setSize(NSSize::new(1536.0, sh));
                    let vis = probe_visible_cells(&img, 11, sh);
                    (sh, vis)
                }
                SpriteLayout::CodexV1 => {
                    let sh = 9.0 * 208.0;
                    img.setSize(NSSize::new(1536.0, sh));
                    let vis = probe_visible_cells(&img, 9, sh);
                    (sh, vis)
                }
                _ => {
                    let sz = img.size();
                    (sz.height.max(1.0), Vec::new())
                }
            };
            map.insert(
                path.to_path_buf(),
                CachedSprite {
                    image: img,
                    layout,
                    sheet_h,
                    visible_cols,
                },
            );
        }
        map.get(path).map(f)
    })
}

/// Draw ANY Codex Pets V1/V2 animated multi-frame spritesheet or static custom companion image
/// using true Codex Pets row semantics and smooth clip pacing (no rapid flashing or snapping!).
unsafe fn draw_custom_companion(
    path: &std::path::Path,
    layout: SpriteLayout,
    anim: &AnimationState,
    paused: bool,
    reduced_motion: bool,
) {
    with_cached_sprite(path, layout, |sprite| {
        // Stay completely still and serene when idle (no constant vertical bobbing to distract reading!).
        let bob = if reduced_motion {
            0.0
        } else {
            anim.body_bob * 2.0
        };
        let cx = KB_CENTER_X - anim.mouse_blend * 10.0 + anim.gaze_x * 4.0;
        let (draw_w, draw_h) = sprite_draw_size(sprite, 204.0);
        let dest = rect(
            cx - draw_w * 0.5,
            KB_TOP_Y - draw_h + 20.0 + bob,
            draw_w,
            draw_h,
        );

        let src_rect = match sprite.layout {
            SpriteLayout::CodexV2 => {
                // Standardized V2 11-row choreography: serene idle, grounded typing, calm clicks, 16-dir look.
                let napping = paused || anim.idle_seconds >= 60.0;
                let picked = if napping {
                    let nap_elapsed = if paused {
                        2.0
                    } else {
                        (anim.idle_seconds - 60.0).max(0.0)
                    };
                    let nap_idx = if nap_elapsed < 0.9 {
                        ((nap_elapsed * 4.0) as usize).min(3)
                    } else {
                        4
                    };
                    sprite.pick_cell(5, nap_idx)
                } else {
                    match anim.sprite_clip {
                        SpriteClipKind::ClickLeft => {
                            let frame = ((anim.sprite_clip_time * 5.0) as usize).min(3);
                            sprite.pick_cell(3, frame)
                        }
                        SpriteClipKind::ClickRight => {
                            let frame = ((anim.sprite_clip_time * 5.0) as usize).min(3);
                            sprite
                                .pick_cell(7, frame)
                                .or_else(|| sprite.pick_cell(3, frame))
                        }
                        SpriteClipKind::ClickMiddle => {
                            let frame = ((anim.sprite_clip_time * 5.5) as usize).min(4);
                            sprite.pick_cell(4, frame)
                        }
                        SpriteClipKind::Typing => {
                            let frame = ((anim.sprite_clip_time * 4.2) as usize) % 4;
                            sprite
                                .pick_cell(6, frame)
                                .or_else(|| sprite.pick_cell(3, frame))
                        }
                        SpriteClipKind::Idle => {
                            if anim.mouse_blend > 0.22 {
                                codex_look_frame(anim.smooth_cursor_dx, anim.smooth_cursor_dy)
                                    .filter(|&(r, c)| sprite.has_exact_cell(r, c))
                                    .or_else(|| sprite.pick_cell(0, 0))
                            } else {
                                let blink_frame = if !reduced_motion && anim.blink_amount > 0.45 {
                                    1
                                } else {
                                    0
                                };
                                sprite.pick_cell(0, blink_frame)
                            }
                        }
                    }
                };
                picked
                    .map(|(r, c)| sprite.cell_src_rect(r, c))
                    .unwrap_or(NSRect::ZERO)
            }
            SpriteLayout::CodexV1 => {
                // Safe unified V1 profile: keeps community V1 pets gracefully facing forward & seated
                // (never triggers inconsistent back-facing or flipping frames in V1 rows 6/7/8).
                let napping = paused || anim.idle_seconds >= 60.0;
                let picked = if napping {
                    sprite.pick_cell(5, 3).or_else(|| sprite.pick_cell(0, 0))
                } else {
                    match anim.sprite_clip {
                        SpriteClipKind::Typing => {
                            let frame = ((anim.sprite_clip_time * 3.8) as usize) % 2;
                            sprite.pick_cell(0, frame)
                        }
                        SpriteClipKind::ClickLeft
                        | SpriteClipKind::ClickRight
                        | SpriteClipKind::ClickMiddle => {
                            let frame = ((anim.sprite_clip_time * 4.0) as usize).min(1);
                            sprite.pick_cell(0, frame)
                        }
                        SpriteClipKind::Idle => {
                            let blink_frame = if !reduced_motion && anim.blink_amount > 0.45 {
                                1
                            } else {
                                0
                            };
                            sprite.pick_cell(0, blink_frame)
                        }
                    }
                };
                picked
                    .map(|(r, c)| sprite.cell_src_rect(r, c))
                    .unwrap_or(NSRect::ZERO)
            }
            SpriteLayout::Static => NSRect::ZERO,
        };

        // Apply subtle graceful gaze tilt for Static & V1 images (V2 already has 16 native look frames!).
        if sprite.layout != SpriteLayout::CodexV2 && anim.mouse_blend > 0.18 && !reduced_motion {
            if let Some(ctx) = NSGraphicsContext::currentContext() {
                ctx.saveGraphicsState();
                let t = NSAffineTransform::transform();
                t.translateXBy_yBy(dest.origin.x + draw_w * 0.5, dest.origin.y + draw_h * 0.5);
                t.rotateByDegrees(anim.gaze_x * 6.5);
                t.concat();
                draw_image_upright(
                    &sprite.image,
                    rect(-draw_w * 0.5, -draw_h * 0.5, draw_w, draw_h),
                    src_rect,
                );
                ctx.restoreGraphicsState();
                return;
            }
        }

        draw_image_upright(&sprite.image, dest, src_rect);
    });
}

unsafe fn draw_bubbles(anim: &AnimationState, mirrored: bool) {
    let (mx, my) = mouse_point(anim);
    for bubble in &anim.bubbles {
        let p = bubble.progress();
        let alpha = bubble.alpha();
        if alpha <= 0.01 {
            continue;
        }
        let (bx, by) = if bubble.over_mouse {
            (mx - 8.0, my - 26.0 - ease_out_cubic(p) * 34.0)
        } else {
            let (kx, _) = keyboard_point(bubble.anchor_x, 0.2);
            (kx, KB_TOP_Y - 12.0 - ease_out_cubic(p) * 56.0)
        };

        let char_count = bubble.label.chars().count();
        let w = (22.0 + char_count as f64 * 10.5).max(32.0);
        let h = 24.0;
        let pill_rect = rect(bx - w * 0.5, by - h * 0.5, w, h);

        // Soft drop shadow
        let shadow = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
            rect(pill_rect.origin.x, pill_rect.origin.y + 2.5, w, h),
            7.0,
            7.0,
        );
        rgba(0.0, 0.0, 0.0, 0.16 * alpha).setFill();
        shadow.fill();

        let pill = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(pill_rect, 7.0, 7.0);
        rgba(0.99, 0.99, 0.99, 0.96 * alpha).setFill();
        pill.fill();
        rgba(0.22, 0.22, 0.24, 0.22 * alpha).setStroke();
        pill.setLineWidth(1.0);
        pill.stroke();

        let text_col = rgba(0.14, 0.14, 0.16, alpha);
        if mirrored {
            if let Some(ctx) = NSGraphicsContext::currentContext() {
                ctx.saveGraphicsState();
                let t = NSAffineTransform::transform();
                t.translateXBy_yBy(bx, by);
                t.scaleXBy_yBy(-1.0, 1.0);
                t.concat();
                draw_centered_text(&bubble.label, 0.0, 0.0, 12.0, true, &text_col);
                ctx.restoreGraphicsState();
            }
        } else {
            draw_centered_text(&bubble.label, bx, by, 12.0, true, &text_col);
        }
    }
}

unsafe fn draw_centered_text(text: &str, cx: f64, cy: f64, size: f64, bold: bool, color: &NSColor) {
    let font = NSFont::systemFontOfSize_weight(size, if bold { 0.35 } else { 0.0 });
    let ns_text = NSString::from_str(text);
    let keys = [NSFontAttributeName, NSForegroundColorAttributeName];
    let objects: [&objc2::runtime::AnyObject; 2] = [
        &*(&*font as *const NSFont as *const objc2::runtime::AnyObject),
        &*(color as *const NSColor as *const objc2::runtime::AnyObject),
    ];
    let attrs = NSDictionary::from_slices(&keys, &objects);
    let sz = ns_text.sizeWithAttributes(Some(&attrs));
    // If rendering inside a manually Y-flipped bitmap context where NSGraphicsContext::isFlipped is false,
    // invert locally around (cx, cy) so glyphs always render right-side-up!
    let needs_unflip = NSGraphicsContext::currentContext().is_some_and(|c| !c.isFlipped());
    if needs_unflip {
        if let Some(ctx) = NSGraphicsContext::currentContext() {
            ctx.saveGraphicsState();
            let t = NSAffineTransform::transform();
            t.translateXBy_yBy(cx, cy);
            t.scaleXBy_yBy(1.0, -1.0);
            t.concat();
            ns_text.drawAtPoint_withAttributes(pt(-sz.width * 0.5, -sz.height * 0.5), Some(&attrs));
            ctx.restoreGraphicsState();
            return;
        }
    }
    ns_text.drawAtPoint_withAttributes(pt(cx - sz.width * 0.5, cy - sz.height * 0.5), Some(&attrs));
}

/// Render a crisp 120×120 preview portrait of the active companion for the Settings hero card.
pub unsafe fn build_companion_preview(cat: &CatTheme, catalog: &Catalog) -> Retained<NSImage> {
    let size = NSSize::new(120.0, 120.0);
    let img = NSImage::initWithSize(NSImage::alloc(), size);
    #[allow(deprecated)]
    img.lockFocus();

    // Soft circular stage backdrop
    let circle = NSBezierPath::bezierPathWithOvalInRect(rect(4.0, 4.0, 112.0, 112.0));
    rgba(0.94, 0.94, 0.96, 0.85).setFill();
    circle.fill();

    if let Some(custom_path) = catalog.custom_image_path(cat) {
        let _ = with_cached_sprite(&custom_path, cat.sprite_layout, |sprite| {
            let src = match sprite.layout {
                SpriteLayout::CodexV1 | SpriteLayout::CodexV2 => sprite
                    .pick_cell(0, 0)
                    .map(|(r, c)| sprite.cell_src_rect(r, c))
                    .unwrap_or(NSRect::ZERO),
                _ => NSRect::ZERO,
            };
            let (dw, dh) = sprite_draw_size(sprite, 96.0);
            sprite
                .image
                .drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                    rect((120.0 - dw) * 0.5, (120.0 - dh) * 0.5, dw, dh),
                    src,
                    NSCompositingOperation::SourceOver,
                    1.0,
                    false,
                    None,
                );
        });
    } else if let Some(sym) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        ns_string!("pawprint.fill"),
        None,
    ) {
        sym.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
            rect(38.0, 38.0, 44.0, 44.0),
            NSRect::ZERO,
            NSCompositingOperation::SourceOver,
            0.45,
            false,
            None,
        );
    }

    #[allow(deprecated)]
    img.unlockFocus();
    img
}

static TRAY_ICON_PNG: &[u8] = include_bytes!("../assets/tray-icon.png");

/// Render the fixed brand menu bar & sidebar icon (from our embedded Retina OpenClack icon).
pub unsafe fn build_tray_icon(_cat: &CatTheme, _catalog: &Catalog) -> Retained<NSImage> {
    let data = NSData::with_bytes(TRAY_ICON_PNG);
    if let Some(img) = NSImage::initWithData(NSImage::alloc(), &data) {
        img.setSize(NSSize::new(19.0, 19.0));
        img.setTemplate(false);
        return img;
    }

    if let Some(sym) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        ns_string!("pawprint.fill"),
        Some(ns_string!("OpenClack")),
    ) {
        sym.setTemplate(true);
        return sym;
    }

    let fallback = NSImage::initWithSize(NSImage::alloc(), NSSize::new(18.0, 18.0));
    fallback.setTemplate(true);
    fallback
}

/// Offline PNG renderer used by `--render-preview <dir>` for visual verification.
pub unsafe fn render_scene_to_png(
    path: &std::path::Path,
    anim: &AnimationState,
    settings: &Settings,
    catalog: &Catalog,
    bg_rgb: Option<Rgb>,
) -> Result<(), String> {
    let w = (SCENE_W * 2.0) as isize;
    let h = (SCENE_H * 2.0) as isize;
    let rep = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
        NSBitmapImageRep::alloc(),
        std::ptr::null_mut(),
        w,
        h,
        8,
        4,
        true,
        false,
        NSCalibratedRGBColorSpace,
        0,
        0,
    )
    .ok_or_else(|| "create NSBitmapImageRep failed".to_string())?;

    let ctx = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)
        .ok_or_else(|| "create NSGraphicsContext failed".to_string())?;
    let prev = NSGraphicsContext::currentContext();
    NSGraphicsContext::setCurrentContext(Some(&ctx));
    ctx.saveGraphicsState();

    let bounds = rect(0.0, 0.0, w as f64, h as f64);
    // Flip context to top-left origin matching PetCanvasView::isFlipped
    let flip = NSAffineTransform::transform();
    flip.translateXBy_yBy(0.0, h as f64);
    flip.scaleXBy_yBy(1.0, -1.0);
    flip.concat();

    if let Some(bg) = bg_rgb {
        ns_color(bg, 1.0).setFill();
        NSBezierPath::fillRect(bounds);
    }
    draw_scene(bounds, anim, settings, catalog);

    ctx.restoreGraphicsState();
    NSGraphicsContext::setCurrentContext(prev.as_deref());

    let data = rep
        .representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
        .ok_or_else(|| "encode PNG failed".to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create preview dir: {e}"))?;
    }
    let ok = data.writeToURL_atomically(
        &NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy())),
        true,
    );
    if !ok {
        return Err(format!("failed to write {}", path.display()));
    }
    Ok(())
}
