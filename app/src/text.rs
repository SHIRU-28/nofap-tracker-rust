//! Minimal text rendering with ab_glyph: system-font discovery, glyph cache,
//! and source-over blending into a tiny-skia Pixmap (premultiplied RGBA).
//! ab_glyph keeps only the raw font bytes and rasterizes outlines on demand,
//! which keeps the heap far smaller than full-parsing font engines.

use std::collections::HashMap;
use std::path::Path;

use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use tiny_skia::{Color, Pixmap};

type GlyphKey = (char, u32, bool);
/// (advance_width, xmin, ymin, width, height, coverage bitmap)
type Glyph = (f32, i32, i32, u32, u32, Vec<u8>);

const REGULAR_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
];
const BOLD_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/noto/NotoSans-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
];

fn load_font(candidates: &[&str]) -> Result<FontArc, String> {
    for p in candidates {
        if Path::new(p).exists() {
            let bytes = std::fs::read(p).map_err(|e| format!("read {p}: {e}"))?;
            return FontArc::try_from_vec(bytes).map_err(|e| format!("parse font {p}: {e:?}"));
        }
    }
    Err(format!("no font found in {candidates:?}"))
}

pub struct Fonts {
    regular: FontArc,
    bold: FontArc,
    cache: HashMap<GlyphKey, Glyph>,
}

impl Fonts {
    pub fn load() -> Result<Self, String> {
        Ok(Self {
            regular: load_font(REGULAR_CANDIDATES)?,
            bold: load_font(BOLD_CANDIDATES)?,
            cache: HashMap::new(),
        })
    }

    fn glyph(&mut self, ch: char, size_px: u32, bold: bool) -> &Glyph {
        let key = (ch, size_px, bold);
        self.cache.entry(key).or_insert_with(|| {
            let font = if bold { &self.bold } else { &self.regular };
            let scale = PxScale::from(size_px as f32);
            let id = font.glyph_id(ch);
            let advance = font.as_scaled(scale).h_advance(id);
            match font.as_scaled(scale).outline_glyph(id.with_scale(scale)) {
                None => (advance, 0, 0, 0, 0, Vec::new()),
                Some(outlined) => {
                    let bounds = outlined.px_bounds();
                    let w = bounds.width().round().max(0.0) as u32;
                    let h = bounds.height().round().max(0.0) as u32;
                    // ab_glyph bounds are y-down pixel coords relative to the
                    // baseline pen; convert the bottom edge to the up-positive
                    // `ymin` convention used by draw() below.
                    let xmin = bounds.min.x.round() as i32;
                    let ymin = -(bounds.max.y.round() as i32);
                    let mut bitmap = vec![0u8; (w * h) as usize];
                    outlined.draw(|x, y, cov| {
                        if x < w && y < h {
                            bitmap[(y * w + x) as usize] =
                                (cov.clamp(0.0, 1.0) * 255.0).round() as u8;
                        }
                    });
                    (advance, xmin, ymin, w, h, bitmap)
                }
            }
        })
    }

    /// Advance width of `text` at `size_px` (device pixels).
    pub fn width(&mut self, text: &str, size_px: u32, bold: bool) -> f32 {
        let mut w = 0.0f32;
        for ch in text.chars() {
            w += self.glyph(ch, size_px, bold).0;
        }
        w
    }

    /// Draw text with the pen origin at (x, baseline_y), both in device pixels.
    pub fn draw(
        &mut self,
        pix: &mut Pixmap,
        text: &str,
        x: f32,
        baseline_y: f32,
        size_px: u32,
        bold: bool,
        color: Color,
    ) {
        let pw = pix.width() as i32;
        let ph = pix.height() as i32;
        let (cr, cg, cb, ca) = (
            color.red() * 255.0,
            color.green() * 255.0,
            color.blue() * 255.0,
            color.alpha(),
        );
        let mut cursor = x;
        // Pass 1: populate the cache, remembering pen positions (no bitmap clones).
        let mut items: Vec<(f32, char)> = Vec::with_capacity(text.chars().count());
        for ch in text.chars() {
            let adv = self.glyph(ch, size_px, bold).0;
            items.push((cursor, ch));
            cursor += adv;
        }
        let data = pix.data_mut();
        // Pass 2: draw from cached bitmaps by reference.
        for (pen_x, ch) in items {
            let Some(&(_, xmin, ymin, w, h, ref bmp)) = self.cache.get(&(ch, size_px, bold)) else {
                continue;
            };
            let bmp: &[u8] = bmp;
            if w == 0 || h == 0 {
                continue;
            }
            let origin_x = pen_x.round() as i32 + xmin;
            let origin_y = baseline_y.round() as i32 - ymin - h as i32;
            for row in 0..h {
                let py = origin_y + row as i32;
                if py < 0 || py >= ph {
                    continue;
                }
                for col in 0..w {
                    let px = origin_x + col as i32;
                    if px < 0 || px >= pw {
                        continue;
                    }
                    let cover = bmp[(row * w + col) as usize] as f32 / 255.0;
                    if cover <= 0.0 {
                        continue;
                    }
                    let src_a = ca * cover;
                    let inv = 1.0 - src_a;
                    let idx = ((py * pw + px) * 4) as usize;
                    // pixmap stores premultiplied RGBA bytes.
                    let dr = data[idx] as f32;
                    let dg = data[idx + 1] as f32;
                    let db = data[idx + 2] as f32;
                    let da = data[idx + 3] as f32;
                    data[idx] = (cr * src_a + dr * inv).clamp(0.0, 255.0) as u8;
                    data[idx + 1] = (cg * src_a + dg * inv).clamp(0.0, 255.0) as u8;
                    data[idx + 2] = (cb * src_a + db * inv).clamp(0.0, 255.0) as u8;
                    data[idx + 3] = (ca * 255.0 * src_a + da * inv).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}
