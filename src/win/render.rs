//! Native Windows Direct2D + DirectWrite renderer onto a 32-bit premultiplied BGRA DIBSection
//! for pixel-accurate `UpdateLayeredWindow` transparency (100% visual parity with macOS).

use crate::{
    animation::{
        AnimationState, HandoverPhase, MouseButton, SpriteClipKind, CLICK_LEFT_CLIP_FPS,
        CLICK_MIDDLE_CLIP_FPS, CLICK_RIGHT_CLIP_FPS, TYPING_CLIP_FPS,
    },
    keymap::{KEYBOARD_ROWS, KEYBOARD_UNITS_W, KEYS},
    model::{
        codex_look_frame, CatTheme, Catalog, KeyboardPalette, KeyboardStyle, Rgb, Settings,
        SpriteLayout,
    },
};
use std::{
    collections::HashMap,
    f64::consts::PI,
    path::{Path, PathBuf},
};
use windows::{
    core::PCWSTR,
    Foundation::Numerics::Matrix3x2,
    Win32::{
        Foundation::RECT,
        Graphics::{
            Direct2D::{
                Common::{
                    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
                    D2D1_FIGURE_END_CLOSED, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
                    D2D_SIZE_U,
                },
                D2D1CreateFactory, ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1Factory,
                ID2D1PathGeometry, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, D2D1_ELLIPSE,
                D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
                D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS, D2D1_RENDER_TARGET_PROPERTIES,
                D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
            },
            DirectWrite::{
                DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
                DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            },
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::{
                CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject,
                BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
            },
        },
    },
};

pub const SCENE_W: f64 = 480.0;
pub const SCENE_H: f64 = 360.0;

const KB_TOP_Y: f64 = 266.0;
const KB_BOT_Y: f64 = 330.0;
const KB_TOP_W: f64 = 224.0;
const KB_BOT_W: f64 = 246.0;
const MOUSE_REST_Y: f64 = 302.0;

fn kb_center_x(cat_perspective: bool) -> f64 {
    if cat_perspective {
        276.0
    } else {
        204.0
    }
}

fn mouse_rest_x(cat_perspective: bool) -> f64 {
    if cat_perspective {
        106.0
    } else {
        374.0
    }
}

fn desk_center_x(cat_perspective: bool) -> f64 {
    if cat_perspective {
        248.0
    } else {
        232.0
    }
}

fn ease_out_cubic(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn ease_out_back(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.45;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn keyboard_point(nx: f64, ny: f64, cat_perspective: bool) -> (f64, f64) {
    let ny = ny.clamp(0.0, 1.0);
    let nx = nx.clamp(0.0, 1.0);
    let (vx, vy) = if cat_perspective {
        (1.0 - nx, 1.0 - ny)
    } else {
        (nx, ny)
    };
    let w = lerp(KB_TOP_W - 14.0, KB_BOT_W - 16.0, vy);
    let x = kb_center_x(cat_perspective) + (vx - 0.5) * w;
    let y = lerp(KB_TOP_Y + 6.0, KB_BOT_Y - 7.0, vy);
    (x, y)
}

fn mouse_point(anim: &AnimationState, cat_perspective: bool) -> (f64, f64) {
    let rest_x = mouse_rest_x(cat_perspective);
    let mx = if cat_perspective {
        anim.mouse_x.clamp(-1.0, 0.55) * 32.0
    } else {
        anim.mouse_x.clamp(-0.55, 1.0) * 32.0
    };
    let my = anim.mouse_y.clamp(-1.0, 1.0) * 22.0;
    (rest_x + mx, MOUSE_REST_Y + my)
}

fn c_rgb(rgb: Rgb, a: f64) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: rgb.r as f32,
        g: rgb.g as f32,
        b: rgb.b as f32,
        a: a as f32,
    }
}

fn c_rgba(r: f64, g: f64, b: f64, a: f64) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: r as f32,
        g: g as f32,
        b: b as f32,
        a: a as f32,
    }
}

fn pt(x: f64, y: f64) -> D2D_POINT_2F {
    D2D_POINT_2F {
        x: x as f32,
        y: y as f32,
    }
}

fn d2d_rect(x: f64, y: f64, w: f64, h: f64) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x as f32,
        top: y as f32,
        right: (x + w) as f32,
        bottom: (y + h) as f32,
    }
}

fn mul_mat(a: Matrix3x2, b: Matrix3x2) -> Matrix3x2 {
    Matrix3x2 {
        M11: a.M11 * b.M11 + a.M12 * b.M21,
        M12: a.M11 * b.M12 + a.M12 * b.M22,
        M21: a.M21 * b.M11 + a.M22 * b.M21,
        M22: a.M21 * b.M12 + a.M22 * b.M22,
        M31: a.M31 * b.M11 + a.M32 * b.M21 + b.M31,
        M32: a.M31 * b.M12 + a.M32 * b.M22 + b.M32,
    }
}

fn mat_translate(tx: f64, ty: f64) -> Matrix3x2 {
    Matrix3x2 {
        M11: 1.0,
        M12: 0.0,
        M21: 0.0,
        M22: 1.0,
        M31: tx as f32,
        M32: ty as f32,
    }
}

fn mat_scale(sx: f64, sy: f64) -> Matrix3x2 {
    Matrix3x2 {
        M11: sx as f32,
        M12: 0.0,
        M21: 0.0,
        M22: sy as f32,
        M31: 0.0,
        M32: 0.0,
    }
}

fn mat_rotate_deg(deg: f64) -> Matrix3x2 {
    let r = (deg as f32).to_radians();
    let (s, c) = r.sin_cos();
    Matrix3x2 {
        M11: c,
        M12: s,
        M21: -s,
        M22: c,
        M31: 0.0,
        M32: 0.0,
    }
}

struct CachedSprite {
    bitmap: ID2D1Bitmap,
    layout: SpriteLayout,
    width: u32,
    height: u32,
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

    /// Top-down source rect inside Direct2D bitmap (origin top-left, row 0 at top!).
    fn cell_src_rect(&self, row: usize, col: usize) -> D2D_RECT_F {
        let rows = match self.layout {
            SpriteLayout::CodexV2 => 11.0,
            SpriteLayout::CodexV1 => 9.0,
            _ => 1.0,
        };
        let cell_w = self.width as f32 / 8.0;
        let cell_h = self.height as f32 / rows;
        D2D_RECT_F {
            left: col as f32 * cell_w,
            top: row as f32 * cell_h,
            right: (col + 1) as f32 * cell_w,
            bottom: (row + 1) as f32 * cell_h,
        }
    }

    fn draw_size(&self, max_side: f64) -> (f64, f64) {
        let (w, h) = match self.layout {
            SpriteLayout::CodexV1 | SpriteLayout::CodexV2 => (192.0, 208.0),
            _ => (self.width.max(1) as f64, self.height.max(1) as f64),
        };
        let scale = max_side / w.max(h);
        (w * scale, h * scale)
    }
}

/// Premultiplied 32-bit BGRA DIB surface bound to a memory HDC for `UpdateLayeredWindow`.
pub struct LayeredSurface {
    pub hdc: HDC,
    bitmap: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u8,
    pub width: i32,
    pub height: i32,
}

impl LayeredSurface {
    pub fn new(width: i32, height: i32) -> Result<Self, String> {
        let w = width.max(1);
        let h = height.max(1);
        unsafe {
            let hdc = CreateCompatibleDC(None);
            if hdc.0.is_null() {
                return Err("CreateCompatibleDC failed".into());
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                .map_err(|e| format!("CreateDIBSection: {e}"))?;
            let old_obj = SelectObject(hdc, bitmap);
            Ok(Self {
                hdc,
                bitmap,
                old_obj,
                bits: bits as *mut u8,
                width: w,
                height: h,
            })
        }
    }

    /// Save the rendered premultiplied BGRA DIB to a PNG file (optionally composited over `bg`).
    pub fn save_png(&self, path: &Path, bg: Option<Rgb>) -> Result<(), String> {
        if self.bits.is_null() {
            return Err("surface bits null".into());
        }
        let w = self.width as u32;
        let h = self.height as u32;
        let raw = unsafe { std::slice::from_raw_parts(self.bits, (w * h * 4) as usize) };
        let mut out = vec![0u8; (w * h * 4) as usize];
        let bg_rgb = bg.map(|c| {
            (
                (c.r * 255.0).round() as f32,
                (c.g * 255.0).round() as f32,
                (c.b * 255.0).round() as f32,
            )
        });
        for (src, dst) in raw.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
            let b = src[0] as f32;
            let g = src[1] as f32;
            let r = src[2] as f32;
            let a = src[3] as f32 / 255.0;
            if let Some((br, bg_c, bb)) = bg_rgb {
                dst[0] = (r + br * (1.0 - a)).clamp(0.0, 255.0) as u8;
                dst[1] = (g + bg_c * (1.0 - a)).clamp(0.0, 255.0) as u8;
                dst[2] = (b + bb * (1.0 - a)).clamp(0.0, 255.0) as u8;
                dst[3] = 255;
            } else if a > 0.001 {
                dst[0] = (r / a).clamp(0.0, 255.0) as u8;
                dst[1] = (g / a).clamp(0.0, 255.0) as u8;
                dst[2] = (b / a).clamp(0.0, 255.0) as u8;
                dst[3] = src[3];
            }
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let img = image::RgbaImage::from_raw(w, h, out)
            .ok_or_else(|| "create RgbaImage failed".to_string())?;
        img.save(path).map_err(|e| format!("save PNG: {e}"))
    }
}

impl Drop for LayeredSurface {
    fn drop(&mut self) {
        unsafe {
            if !self.hdc.0.is_null() {
                let _ = SelectObject(self.hdc, self.old_obj);
                let _ = DeleteObject(self.bitmap);
                let _ = DeleteDC(self.hdc);
            }
        }
    }
}

pub struct WinRenderer {
    d2d: ID2D1Factory,
    rt: ID2D1DCRenderTarget,
    dwrite: IDWriteFactory,
    text_formats: HashMap<(u32, bool), IDWriteTextFormat>,
    sprites: HashMap<PathBuf, CachedSprite>,
    surface: Option<LayeredSurface>,
}

impl WinRenderer {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                .map_err(|e| format!("D2D1CreateFactory: {e}"))?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = d2d
                .CreateDCRenderTarget(&props)
                .map_err(|e| format!("CreateDCRenderTarget: {e}"))?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| format!("DWriteCreateFactory: {e}"))?;

            Ok(Self {
                d2d,
                rt,
                dwrite,
                text_formats: HashMap::new(),
                sprites: HashMap::new(),
                surface: None,
            })
        }
    }

    pub fn clear_sprites(&mut self) {
        self.sprites.clear();
    }

    /// Render the full OpenClack scene into the internal DIB surface and return a reference to it.
    pub fn render_to_surface(
        &mut self,
        pixel_w: i32,
        pixel_h: i32,
        anim: &AnimationState,
        settings: &Settings,
        catalog: &Catalog,
    ) -> Result<&LayeredSurface, String> {
        let need_new = self
            .surface
            .as_ref()
            .is_none_or(|s| s.width != pixel_w || s.height != pixel_h);
        if need_new {
            self.surface = Some(LayeredSurface::new(pixel_w, pixel_h)?);
        }

        // Preload active sprite(s) before BeginDraw so bitmap creation stays clean.
        if let Some(handover) = &anim.handover {
            let out_cat = catalog.cat_by_id(&handover.outgoing_breed);
            let in_cat = catalog.cat_by_id(&handover.incoming_breed);
            if let Some(p) = catalog.custom_image_path(out_cat) {
                self.ensure_sprite(&p, out_cat.sprite_layout);
            }
            if let Some(p) = catalog.custom_image_path(in_cat) {
                self.ensure_sprite(&p, in_cat.sprite_layout);
            }
        } else {
            let cat = catalog.cat_by_id(&anim.active_breed);
            if let Some(p) = catalog.custom_image_path(cat) {
                self.ensure_sprite(&p, cat.sprite_layout);
            }
        }

        let surf_hdc = self.surface.as_ref().unwrap().hdc;
        let bind_rect = RECT {
            left: 0,
            top: 0,
            right: pixel_w,
            bottom: pixel_h,
        };

        unsafe {
            self.rt
                .BindDC(surf_hdc, &bind_rect)
                .map_err(|e| format!("BindDC: {e}"))?;
            self.rt.BeginDraw();
            self.rt.Clear(Some(&c_rgba(0.0, 0.0, 0.0, 0.0)));

            let sx = pixel_w as f64 / SCENE_W;
            let sy = pixel_h as f64 / SCENE_H;
            let scale = sx.min(sy);
            let ox = (pixel_w as f64 - SCENE_W * scale) * 0.5;
            let oy = (pixel_h as f64 - SCENE_H * scale) * 0.5;
            let base_mat = mul_mat(mat_scale(scale, scale), mat_translate(ox, oy));
            self.rt.SetTransform(&base_mat);

            self.draw_scene(base_mat, anim, settings, catalog);

            let _ = self.rt.EndDraw(None, None);
        }

        Ok(self.surface.as_ref().unwrap())
    }

    fn ensure_sprite(&mut self, path: &Path, layout: SpriteLayout) {
        if self.sprites.contains_key(path) {
            return;
        }
        let Ok(dyn_img) = image::open(path) else {
            return;
        };
        let rgba = dyn_img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w == 0 || h == 0 {
            return;
        }

        // Auto-detect non-empty cells on Codex V1/V2 sheets (same logic as macOS)
        let visible_cols = match layout {
            SpriteLayout::CodexV2 => probe_visible_cells(&rgba, 11),
            SpriteLayout::CodexV1 => probe_visible_cells(&rgba, 9),
            _ => Vec::new(),
        };

        // Convert RGBA8 -> premultiplied BGRA8 for Direct2D
        let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
        for (src, dst) in rgba.as_raw().chunks_exact(4).zip(bgra.chunks_exact_mut(4)) {
            let a = src[3] as u32;
            dst[0] = ((src[2] as u32 * a + 127) / 255) as u8; // B
            dst[1] = ((src[1] as u32 * a + 127) / 255) as u8; // G
            dst[2] = ((src[0] as u32 * a + 127) / 255) as u8; // R
            dst[3] = src[3]; // A
        }

        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let bitmap = unsafe {
            self.rt.CreateBitmap(
                D2D_SIZE_U {
                    width: w,
                    height: h,
                },
                Some(bgra.as_ptr() as *const core::ffi::c_void),
                w * 4,
                &props,
            )
        };
        if let Ok(bitmap) = bitmap {
            self.sprites.insert(
                path.to_path_buf(),
                CachedSprite {
                    bitmap,
                    layout,
                    width: w,
                    height: h,
                    visible_cols,
                },
            );
        }
    }

    unsafe fn draw_scene(
        &mut self,
        base_mat: Matrix3x2,
        anim: &AnimationState,
        settings: &Settings,
        catalog: &Catalog,
    ) {
        let cat_persp = settings.cat_perspective;
        let pure_pet = !settings.show_desk;
        let base_mat = if pure_pet {
            let shifted = mul_mat(
                mat_translate(SCENE_W * 0.5 - desk_center_x(cat_persp), 48.0),
                base_mat,
            );
            self.rt.SetTransform(&shifted);
            self.fill_ellipse(
                desk_center_x(cat_persp),
                KB_TOP_Y + 12.0,
                56.0,
                8.0,
                c_rgba(0.0, 0.0, 0.0, 0.14),
            );
            shifted
        } else {
            self.draw_ground_shadows(anim, cat_persp);
            base_mat
        };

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
                HandoverPhase::Retire => p * 0.4,
                HandoverPhase::Emerge => 0.4 + p * 0.6,
                HandoverPhase::Greet => 1.0,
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
            self.draw_handover_cats(base_mat, handover, catalog, cat_persp);
            if !pure_pet {
                self.rt.SetTransform(&base_mat);
                self.draw_mouse(base_mat, anim, false, palette, cat_persp);
                self.rt.SetTransform(&base_mat);
                self.draw_keyboard(base_mat, anim, settings, palette);
            }
        } else {
            if let Some(img_path) = catalog.custom_image_path(active_cat) {
                self.draw_custom_companion(
                    base_mat,
                    &img_path,
                    anim,
                    settings.paused,
                    settings.reduced_motion,
                    cat_persp,
                );
            } else {
                self.draw_loading_placeholder(
                    active_cat,
                    anim.time,
                    settings.use_english(),
                    cat_persp,
                );
            }
            if !pure_pet {
                self.rt.SetTransform(&base_mat);
                self.draw_mouse(base_mat, anim, anim.mouse_blend > 0.2, palette, cat_persp);
                self.rt.SetTransform(&base_mat);
                self.draw_keyboard(base_mat, anim, settings, palette);
            }
            self.rt.SetTransform(&base_mat);
            if !pure_pet && settings.show_key_bubbles && !settings.privacy_mode {
                self.draw_bubbles(anim, cat_persp);
            }
        }
    }

    unsafe fn fill_ellipse(&self, cx: f64, cy: f64, rx: f64, ry: f64, col: D2D1_COLOR_F) {
        if let Ok(brush) = self.rt.CreateSolidColorBrush(&col, None) {
            self.rt.FillEllipse(
                &D2D1_ELLIPSE {
                    point: pt(cx, cy),
                    radiusX: rx as f32,
                    radiusY: ry as f32,
                },
                &brush,
            );
        }
    }

    unsafe fn fill_round_rect(
        &self,
        r: D2D_RECT_F,
        rad: f64,
        fill: Option<D2D1_COLOR_F>,
        stroke: Option<(D2D1_COLOR_F, f64)>,
    ) {
        let rr = D2D1_ROUNDED_RECT {
            rect: r,
            radiusX: rad as f32,
            radiusY: rad as f32,
        };
        if let Some(col) = fill {
            if let Ok(b) = self.rt.CreateSolidColorBrush(&col, None) {
                self.rt.FillRoundedRectangle(&rr, &b);
            }
        }
        if let Some((col, w)) = stroke {
            if let Ok(b) = self.rt.CreateSolidColorBrush(&col, None) {
                self.rt.DrawRoundedRectangle(&rr, &b, w as f32, None);
            }
        }
    }

    unsafe fn fill_quad(
        &self,
        pts: [D2D_POINT_2F; 4],
        fill: D2D1_COLOR_F,
        stroke: Option<(D2D1_COLOR_F, f64)>,
    ) {
        let Ok(geo): windows::core::Result<ID2D1PathGeometry> = self.d2d.CreatePathGeometry()
        else {
            return;
        };
        let Ok(sink) = geo.Open() else {
            return;
        };
        sink.BeginFigure(pts[0], D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLines(&pts[1..]);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        let _ = sink.Close();
        if let Ok(b) = self.rt.CreateSolidColorBrush(&fill, None) {
            self.rt.FillGeometry(&geo, &b, None);
        }
        if let Some((col, w)) = stroke {
            if let Ok(b) = self.rt.CreateSolidColorBrush(&col, None) {
                self.rt.DrawGeometry(&geo, &b, w as f32, None);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_centered_text(
        &mut self,
        text: &str,
        cx: f64,
        cy: f64,
        box_w: f64,
        box_h: f64,
        size: f64,
        bold: bool,
        col: D2D1_COLOR_F,
    ) {
        let key = ((size * 10.0).round() as u32, bold);
        if !self.text_formats.contains_key(&key) {
            let font_name: Vec<u16> = "Microsoft YaHei UI"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let locale: Vec<u16> = "zh-CN".encode_utf16().chain(std::iter::once(0)).collect();
            let weight = if bold {
                DWRITE_FONT_WEIGHT_SEMI_BOLD
            } else {
                DWRITE_FONT_WEIGHT_NORMAL
            };
            if let Ok(fmt) = self.dwrite.CreateTextFormat(
                PCWSTR(font_name.as_ptr()),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size as f32,
                PCWSTR(locale.as_ptr()),
            ) {
                let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                self.text_formats.insert(key, fmt);
            }
        }
        let Some(fmt) = self.text_formats.get(&key) else {
            return;
        };
        let Ok(brush) = self.rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let layout_rect = d2d_rect(cx - box_w * 0.5, cy - box_h * 0.5, box_w, box_h);
        self.rt.DrawText(
            &wide,
            fmt,
            &layout_rect,
            &brush,
            windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_NONE,
            windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
        );
    }

    unsafe fn draw_ground_shadows(&self, anim: &AnimationState, cat_perspective: bool) {
        let kb_cx = kb_center_x(cat_perspective);
        self.fill_ellipse(
            kb_cx,
            KB_BOT_Y + 4.0,
            KB_BOT_W * 0.52,
            8.0,
            c_rgba(0.0, 0.0, 0.0, 0.16),
        );
        let (mx, my) = mouse_point(anim, cat_perspective);
        self.fill_ellipse(mx, my + 20.0, 17.0, 6.0, c_rgba(0.0, 0.0, 0.0, 0.14));
    }

    unsafe fn draw_mouse(
        &self,
        base_mat: Matrix3x2,
        anim: &AnimationState,
        active: bool,
        palette: KeyboardPalette,
        cat_perspective: bool,
    ) {
        let (mx, my) = mouse_point(anim, cat_perspective);
        let angle = if cat_perspective { 172.0 } else { 8.0 };
        let local = mul_mat(mat_rotate_deg(angle), mat_translate(mx, my));
        self.rt.SetTransform(&mul_mat(local, base_mat));

        let shell_rect = d2d_rect(-16.0, -22.0, 32.0, 44.0);
        let shell_rr = D2D1_ROUNDED_RECT {
            rect: shell_rect,
            radiusX: 15.0,
            radiusY: 15.0,
        };
        self.fill_round_rect(shell_rect, 15.0, Some(c_rgba(0.96, 0.95, 0.92, 1.0)), None);
        self.fill_round_rect(
            d2d_rect(-14.5, 2.0, 29.0, 18.5),
            12.0,
            Some(c_rgba(0.86, 0.84, 0.80, 0.45)),
            None,
        );

        // Clipped Left/Right/Middle button highlight cleanly inside mouse shell
        if let Some((btn, strength)) = anim.mouse_click_flash {
            let s = ease_out_cubic(strength);
            if let Ok(clip_geo) = self.d2d.CreateRoundedRectangleGeometry(&shell_rr) {
                if let Ok(layer) = self.rt.CreateLayer(None) {
                    let old_lp = D2D1_LAYER_PARAMETERS {
                        contentBounds: shell_rect,
                        geometricMask: std::mem::ManuallyDrop::new(Some(clip_geo.into())),
                        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                        maskTransform: Matrix3x2::identity(),
                        opacity: 1.0,
                        opacityBrush: std::mem::ManuallyDrop::new(None),
                        layerOptions: D2D1_LAYER_OPTIONS_NONE,
                    };
                    self.rt.PushLayer(&old_lp, &layer);
                    match btn {
                        MouseButton::Left => {
                            if let Ok(b) = self
                                .rt
                                .CreateSolidColorBrush(&c_rgb(palette.pressed, 0.96 * s), None)
                            {
                                self.rt
                                    .FillRectangle(&d2d_rect(-17.0, -23.0, 17.0, 23.0), &b);
                            }
                        }
                        MouseButton::Right => {
                            if let Ok(b) = self
                                .rt
                                .CreateSolidColorBrush(&c_rgb(palette.accent, 0.96 * s), None)
                            {
                                self.rt.FillRectangle(&d2d_rect(0.0, -23.0, 17.0, 23.0), &b);
                            }
                        }
                        MouseButton::Middle => {
                            self.fill_round_rect(
                                d2d_rect(-4.6, -16.5, 9.2, 13.5),
                                4.0,
                                Some(c_rgb(palette.pressed, 0.96 * s)),
                                None,
                            );
                        }
                    }
                    self.rt.PopLayer();
                    // Drop geometricMask cleanly
                    let mut mask = old_lp.geometricMask;
                    std::mem::ManuallyDrop::drop(&mut mask);
                }
            }
        }

        // Button seam lines
        if let Ok(seam_b) = self
            .rt
            .CreateSolidColorBrush(&c_rgba(0.50, 0.48, 0.44, 0.70), None)
        {
            self.rt
                .DrawLine(pt(-15.2, 0.0), pt(15.2, 0.0), &seam_b, 1.0, None);
            self.rt
                .DrawLine(pt(0.0, -21.5), pt(0.0, 0.0), &seam_b, 1.0, None);
        }

        // Scroll wheel
        let wheel_col = if active {
            c_rgb(palette.accent, 1.0)
        } else {
            c_rgb(palette.mouse_wheel, 0.92)
        };
        self.fill_round_rect(d2d_rect(-2.5, -14.5, 5.0, 9.5), 2.3, Some(wheel_col), None);

        // Shell outline
        self.fill_round_rect(
            shell_rect,
            15.0,
            None,
            Some((c_rgba(0.28, 0.26, 0.24, 0.86), 1.4)),
        );
    }

    unsafe fn draw_keyboard(
        &mut self,
        base_mat: Matrix3x2,
        anim: &AnimationState,
        settings: &Settings,
        palette: KeyboardPalette,
    ) {
        let style = settings.keyboard_style;
        let cat_persp = settings.cat_perspective;
        let kb_cx = kb_center_x(cat_persp);
        let (top_y, bot_y, lip_h) = match style {
            KeyboardStyle::MacMagic => (KB_TOP_Y + 5.0, KB_BOT_Y - 4.0, 2.5),
            KeyboardStyle::RetroRgb => (KB_TOP_Y - 2.0, KB_BOT_Y + 2.0, 9.0),
            KeyboardStyle::Classic60 => (KB_TOP_Y, KB_BOT_Y, 6.0),
        };
        let tl = pt(kb_cx - KB_TOP_W * 0.5, top_y);
        let tr = pt(kb_cx + KB_TOP_W * 0.5, top_y);
        let br = pt(kb_cx + KB_BOT_W * 0.5, bot_y);
        let bl = pt(kb_cx - KB_BOT_W * 0.5, bot_y);

        // RGB underglow halo
        if style == KeyboardStyle::RetroRgb {
            let phase = if settings.reduced_motion {
                0.0
            } else {
                anim.time * 1.4
            };
            self.fill_round_rect(
                d2d_rect(bl.x as f64 - 4.0, bot_y + 1.0, KB_BOT_W + 8.0, 12.0),
                6.0,
                Some(c_rgba(
                    0.55 + 0.45 * phase.sin(),
                    0.55 + 0.45 * (phase + 2.1).sin(),
                    0.55 + 0.45 * (phase + 4.2).sin(),
                    0.32,
                )),
                None,
            );
        }

        // 3D front lip
        self.fill_quad(
            [
                pt(bl.x as f64, bot_y - 2.5),
                pt(br.x as f64, bot_y - 2.5),
                pt(br.x as f64 - 1.0, bot_y + lip_h),
                pt(bl.x as f64 + 1.0, bot_y + lip_h),
            ],
            c_rgb(palette.lip, 1.0),
            None,
        );

        // Chassis trapezoid
        let border_w = if style == KeyboardStyle::MacMagic {
            1.0
        } else {
            1.4
        };
        self.fill_quad(
            [tl, tr, br, bl],
            c_rgb(palette.chassis, 1.0),
            Some((c_rgb(palette.lip, 0.85), border_w)),
        );

        // Keycaps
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
        let inset = if style == KeyboardStyle::MacMagic {
            0.06
        } else {
            0.08
        };

        for key in KEYS {
            let press = if settings.privacy_mode {
                0.0
            } else {
                anim.pressed_keys.get(&key.code).copied().unwrap_or(0.0)
            };
            let (vis_row, (vx0, vx1)) = if cat_persp {
                (
                    KEYBOARD_ROWS as u8 - 1 - key.row,
                    (KEYBOARD_UNITS_W - (key.x + key.w), KEYBOARD_UNITS_W - key.x),
                )
            } else {
                (key.visual_row(), key.visual_span())
            };
            let row_top = top_y + (bot_y - top_y) * pad_y + vis_row as f64 * row_h;
            let row_bot = row_top + row_h - key_gap_y;
            let t_top = ((row_top - top_y) / (bot_y - top_y)).clamp(0.0, 1.0);
            let t_bot = ((row_bot - top_y) / (bot_y - top_y)).clamp(0.0, 1.0);
            let w_top = lerp(KB_TOP_W, KB_BOT_W, t_top) * (1.0 - pad_x * 2.0);
            let w_bot = lerp(KB_TOP_W, KB_BOT_W, t_bot) * (1.0 - pad_x * 2.0);
            let u0 = (vx0 + inset) / KEYBOARD_UNITS_W;
            let u1 = (vx1 - inset) / KEYBOARD_UNITS_W;
            let sink = press
                * if style == KeyboardStyle::MacMagic {
                    1.0
                } else {
                    1.7
                };

            let p_tl = pt(kb_cx + (u0 - 0.5) * w_top, row_top + sink);
            let p_tr = pt(kb_cx + (u1 - 0.5) * w_top, row_top + sink);
            let p_br = pt(kb_cx + (u1 - 0.5) * w_bot, row_bot + sink);
            let p_bl = pt(kb_cx + (u0 - 0.5) * w_bot, row_bot + sink);

            let is_mod = !key.accent && (key.w > 1.05 && key.code != 49);
            let base_rgb = if key.accent {
                palette.accent
            } else if is_mod {
                palette.modifier
            } else {
                palette.keycap
            };
            let fill_rgb = base_rgb.lerp(palette.pressed, press);
            let stroke_col = if press > 0.2 {
                c_rgb(palette.accent, 0.95)
            } else {
                c_rgb(palette.chassis, 0.45)
            };
            self.fill_quad(
                [p_tl, p_tr, p_br, p_bl],
                c_rgb(fill_rgb, 1.0),
                Some((stroke_col, 0.7)),
            );

            let cap = key.platform_cap();
            if settings.show_key_labels && !cap.is_empty() {
                let cx = (p_tl.x + p_tr.x + p_bl.x + p_br.x) as f64 * 0.25;
                let cy = (p_tl.y + p_bl.y) as f64 * 0.5;
                let text_col = if key.accent {
                    c_rgb(palette.accent_legend, 0.94)
                } else {
                    c_rgb(palette.legend, 0.88)
                };
                let font_sz = if cap.len() > 2 { 4.8 } else { 6.0 };
                let kw = (p_tr.x - p_tl.x) as f64;
                if cat_persp {
                    let rot = mul_mat(mat_rotate_deg(180.0), mat_translate(cx, cy));
                    self.rt.SetTransform(&mul_mat(rot, base_mat));
                    self.draw_centered_text(
                        cap,
                        0.0,
                        0.0,
                        kw + 4.0,
                        row_h,
                        font_sz,
                        true,
                        text_col,
                    );
                    self.rt.SetTransform(&base_mat);
                } else {
                    self.draw_centered_text(cap, cx, cy, kw + 4.0, row_h, font_sz, true, text_col);
                }
            }
        }

        // RGB front light bar
        if style == KeyboardStyle::RetroRgb {
            let phase = if settings.reduced_motion {
                0.0
            } else {
                anim.time * 1.6
            };
            let bar_col = c_rgba(
                0.55 + 0.45 * phase.sin(),
                0.55 + 0.45 * (phase + 2.0).sin(),
                0.55 + 0.45 * (phase + 4.0).sin(),
                0.92,
            );
            if let Ok(b) = self.rt.CreateSolidColorBrush(&bar_col, None) {
                self.rt.DrawLine(
                    pt(bl.x as f64 + 12.0, bot_y + lip_h * 0.55),
                    pt(br.x as f64 - 12.0, bot_y + lip_h * 0.55),
                    &b,
                    2.2,
                    None,
                );
            }
        }
    }

    unsafe fn draw_loading_placeholder(
        &mut self,
        cat: &CatTheme,
        time: f64,
        english: bool,
        cat_perspective: bool,
    ) {
        let pulse = 0.65 + 0.35 * (time * 3.2).sin();
        let cx = desk_center_x(cat_perspective);
        let cy = KB_TOP_Y - 56.0;
        let w = 188.0;
        let h = 44.0;
        self.fill_round_rect(
            d2d_rect(cx - w * 0.5, cy - h * 0.5, w, h),
            14.0,
            Some(c_rgba(0.98, 0.98, 0.99, 0.90)),
            Some((c_rgba(0.20, 0.22, 0.28, 0.16), 1.0)),
        );
        let title = if english {
            format!("Loading {}…", cat.display_name(true))
        } else {
            format!("正在获取 {}…", cat.display_name(false))
        };
        self.draw_centered_text(
            &title,
            cx,
            cy,
            w - 12.0,
            h,
            11.5,
            true,
            c_rgba(0.22, 0.23, 0.27, pulse),
        );
    }

    unsafe fn draw_custom_companion(
        &self,
        _base_mat: Matrix3x2,
        path: &Path,
        anim: &AnimationState,
        paused: bool,
        reduced_motion: bool,
        cat_perspective: bool,
    ) {
        let Some(sprite) = self.sprites.get(path) else {
            return;
        };
        // Stay completely grounded behind the desk (zero artificial sliding, bouncing, or rotation).
        let cx = desk_center_x(cat_perspective);
        let (draw_w, draw_h) = sprite.draw_size(204.0);
        let dest = d2d_rect(cx - draw_w * 0.5, KB_TOP_Y - draw_h + 20.0, draw_w, draw_h);

        let src_rect: Option<D2D_RECT_F> = match sprite.layout {
            SpriteLayout::CodexV1 | SpriteLayout::CodexV2 => {
                let cell = if anim.is_dragging {
                    let lift_col = 1 + ((anim.drag_time * 3.6) as usize % 3);
                    sprite.pick_cell(4, lift_col)
                } else if paused || (!reduced_motion && anim.idle_seconds >= 60.0) {
                    let sleep_col = if anim.idle_seconds >= 60.0 {
                        let nap_t = anim.idle_seconds - 60.0;
                        if nap_t < 1.2 {
                            (nap_t * 3.5) as usize
                        } else {
                            4 + ((nap_t * 0.9) as usize % 2)
                        }
                    } else {
                        4
                    };
                    sprite.pick_cell(5, sleep_col)
                } else {
                    match anim.sprite_clip {
                        SpriteClipKind::ClickLeft => {
                            let f = ((anim.sprite_clip_time * CLICK_LEFT_CLIP_FPS) as usize).min(3);
                            sprite.pick_cell(3, f)
                        }
                        SpriteClipKind::ClickRight => {
                            let f =
                                ((anim.sprite_clip_time * CLICK_RIGHT_CLIP_FPS) as usize).min(5);
                            sprite.pick_cell(7, f).or_else(|| sprite.pick_cell(3, f))
                        }
                        SpriteClipKind::ClickMiddle => {
                            let f =
                                ((anim.sprite_clip_time * CLICK_MIDDLE_CLIP_FPS) as usize).min(5);
                            sprite.pick_cell(8, f).or_else(|| sprite.pick_cell(4, f))
                        }
                        SpriteClipKind::Typing => {
                            let sub = ((anim.sprite_clip_time * TYPING_CLIP_FPS) as usize).min(1);
                            let f = (anim.typing_beat * 2 + sub) % 6;
                            sprite.pick_cell(6, f).or_else(|| sprite.pick_cell(3, f))
                        }
                        SpriteClipKind::Idle => {
                            if sprite.layout == SpriteLayout::CodexV2
                                && anim.mouse_blend > 0.25
                                && anim.mouse_idle_timer < 1.2
                            {
                                if let Some((r, c)) =
                                    codex_look_frame(anim.smooth_cursor_dx, anim.smooth_cursor_dy)
                                {
                                    if sprite.has_exact_cell(r, c) {
                                        Some((r, c))
                                    } else {
                                        sprite.pick_cell(0, 0)
                                    }
                                } else {
                                    sprite.pick_cell(0, 0)
                                }
                            } else if anim.blink_amount > 0.35 && sprite.has_exact_cell(0, 1) {
                                Some((0, 1))
                            } else {
                                sprite.pick_cell(0, 0)
                            }
                        }
                    }
                };
                cell.map(|(r, c)| sprite.cell_src_rect(r, c))
            }
            _ => None,
        };

        self.rt.DrawBitmap(
            &sprite.bitmap,
            Some(&dest),
            1.0,
            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            src_rect.as_ref().map(|r| r as *const D2D_RECT_F),
        );
    }

    unsafe fn draw_handover_cats(
        &mut self,
        base_mat: Matrix3x2,
        handover: &crate::animation::HandoverState,
        catalog: &Catalog,
        cat_perspective: bool,
    ) {
        let outgoing = catalog.cat_by_id(&handover.outgoing_breed);
        let incoming = catalog.cat_by_id(&handover.incoming_breed);
        let (phase, p) = handover.phase();
        let center_x = desk_center_x(cat_perspective);

        match phase {
            HandoverPhase::Retire => {
                let ease = p * p;
                let dy = ease * 42.0;
                let scale = 1.0 - ease * 0.10;
                let alpha = (1.0 - p * 1.15).clamp(0.0, 1.0);
                if let Some(path) = catalog.custom_image_path(outgoing) {
                    self.draw_handover_sprite(
                        base_mat,
                        &path,
                        center_x,
                        dy,
                        scale,
                        ease * 3.0,
                        alpha,
                        0,
                        p,
                    );
                }
            }
            HandoverPhase::Emerge => {
                let pop = ease_out_back(p);
                let dy = (1.0 - pop) * 44.0;
                let scale = 0.90 + 0.10 * p.min(1.0);
                let alpha = (p / 0.38).clamp(0.0, 1.0);
                if let Some(path) = catalog.custom_image_path(incoming) {
                    self.draw_handover_sprite(
                        base_mat, &path, center_x, dy, scale, 0.0, alpha, 1, p,
                    );
                }
            }
            HandoverPhase::Greet => {
                let wave_env = (p * PI).sin();
                let v1_tilt = if incoming.sprite_layout == SpriteLayout::CodexV2 {
                    0.0
                } else {
                    wave_env * 4.5
                };
                if let Some(path) = catalog.custom_image_path(incoming) {
                    self.draw_handover_sprite(
                        base_mat, &path, center_x, 0.0, 1.0, v1_tilt, 1.0, 2, p,
                    );
                }
                if wave_env > 0.06 {
                    let txt = if incoming.voice == crate::model::VoiceKind::Cat {
                        "喵~"
                    } else {
                        "Hi!"
                    };
                    let a = (wave_env * 1.6).min(1.0);
                    let bx = center_x + 68.0;
                    let by = KB_TOP_Y - 148.0 - p * 14.0;
                    self.rt.SetTransform(&base_mat);
                    self.fill_round_rect(
                        d2d_rect(bx - 20.0, by - 11.0, 40.0, 22.0),
                        11.0,
                        Some(c_rgba(0.99, 0.99, 0.98, 0.92 * a)),
                        Some((c_rgba(0.24, 0.22, 0.20, 0.22 * a), 1.0)),
                    );
                    self.draw_centered_text(
                        txt,
                        bx,
                        by,
                        40.0,
                        22.0,
                        11.0,
                        true,
                        c_rgba(0.22, 0.19, 0.17, 0.95 * a),
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_handover_sprite(
        &self,
        base_mat: Matrix3x2,
        path: &Path,
        cx: f64,
        dy: f64,
        scale_factor: f64,
        tilt_deg: f64,
        alpha: f64,
        mode: u8,
        progress: f64,
    ) {
        if alpha <= 0.01 {
            return;
        }
        let Some(sprite) = self.sprites.get(path) else {
            return;
        };
        let src_rect: Option<D2D_RECT_F> = match sprite.layout {
            SpriteLayout::CodexV2 => {
                let (r, c) = match mode {
                    0 => (5, ((progress * 3.8) as usize).min(3)),
                    1 => {
                        if progress > 0.72 {
                            (3, 1)
                        } else {
                            (0, 0)
                        }
                    }
                    _ => {
                        if progress < 0.28 {
                            (3, 1)
                        } else if progress < 0.62 {
                            (3, 2)
                        } else if progress < 0.84 {
                            (3, 3)
                        } else {
                            (0, 0)
                        }
                    }
                };
                if sprite.has_exact_cell(r, c) {
                    Some(sprite.cell_src_rect(r, c))
                } else {
                    sprite
                        .pick_cell(0, 0)
                        .map(|(rr, cc)| sprite.cell_src_rect(rr, cc))
                }
            }
            SpriteLayout::CodexV1 => sprite
                .pick_cell(0, 0)
                .map(|(rr, cc)| sprite.cell_src_rect(rr, cc)),
            _ => None,
        };

        let (base_w, base_h) = sprite.draw_size(204.0);
        let draw_w = base_w * scale_factor;
        let draw_h = base_h * scale_factor;
        let center_y = KB_TOP_Y + 20.0 - draw_h * 0.5 + dy;

        self.rt.SetTransform(&base_mat);
        self.rt.PushAxisAlignedClip(
            &d2d_rect(0.0, 0.0, SCENE_W, KB_TOP_Y + 26.0),
            windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );
        let local = mul_mat(mat_rotate_deg(tilt_deg), mat_translate(cx, center_y));
        self.rt.SetTransform(&mul_mat(local, base_mat));
        self.rt.DrawBitmap(
            &sprite.bitmap,
            Some(&d2d_rect(-draw_w * 0.5, -draw_h * 0.5, draw_w, draw_h)),
            alpha as f32,
            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            src_rect.as_ref().map(|r| r as *const D2D_RECT_F),
        );
        self.rt.SetTransform(&base_mat);
        self.rt.PopAxisAlignedClip();
    }

    unsafe fn draw_bubbles(&mut self, anim: &AnimationState, cat_perspective: bool) {
        let (mx, my) = mouse_point(anim, cat_perspective);
        for bubble in &anim.bubbles {
            let p = bubble.progress();
            let alpha = bubble.alpha();
            if alpha <= 0.01 {
                continue;
            }
            let (bx, by) = if bubble.over_mouse {
                (mx, my - 30.0 - ease_out_cubic(p) * 34.0)
            } else {
                let (kx, _) = keyboard_point(bubble.anchor_x, 0.2, cat_perspective);
                (kx, KB_TOP_Y - 12.0 - ease_out_cubic(p) * 56.0)
            };
            let char_count = bubble.label.chars().count();
            let w = (22.0 + char_count as f64 * 10.5).max(32.0);
            let h = 24.0;
            let pill_rect = d2d_rect(bx - w * 0.5, by - h * 0.5, w, h);
            let shadow_rect = d2d_rect(bx - w * 0.5, by - h * 0.5 + 2.5, w, h);

            self.fill_round_rect(
                shadow_rect,
                7.0,
                Some(c_rgba(0.0, 0.0, 0.0, 0.16 * alpha)),
                None,
            );
            self.fill_round_rect(
                pill_rect,
                7.0,
                Some(c_rgba(0.99, 0.99, 0.99, 0.96 * alpha)),
                Some((c_rgba(0.22, 0.22, 0.24, 0.22 * alpha), 1.0)),
            );
            self.draw_centered_text(
                &bubble.label,
                bx,
                by,
                w,
                h,
                11.5,
                true,
                c_rgba(0.14, 0.14, 0.16, alpha),
            );
        }
    }
}

fn probe_visible_cells(img: &image::RgbaImage, rows: usize) -> Vec<Vec<usize>> {
    let (w, h) = img.dimensions();
    let cell_w = (w as usize) / 8;
    let cell_h = (h as usize) / rows.max(1);
    if cell_w == 0 || cell_h == 0 {
        return vec![(0..6).collect(); rows];
    }
    let step_x = (cell_w / 10).max(1);
    let step_y = (cell_h / 10).max(1);
    let mut result = vec![Vec::new(); rows];
    for (r, row_cols) in result.iter_mut().enumerate() {
        for c in 0..8usize {
            let x0 = c * cell_w;
            let y0 = r * cell_h;
            let mut visible = false;
            'scan: for dy in (0..cell_h).step_by(step_y) {
                for dx in (0..cell_w).step_by(step_x) {
                    if img.get_pixel((x0 + dx) as u32, (y0 + dy) as u32).0[3] > 20 {
                        visible = true;
                        break 'scan;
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
