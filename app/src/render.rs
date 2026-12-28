//! Software rendering of the whole widget with tiny-skia.
//! All coordinates are logical (380x620); a scale factor converts to device
//! pixels. Draw functions also emit HitRects for pointer handling.

use std::time::{Duration, Instant};

use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LinearGradient, Paint, Path, PathBuilder, Pixmap,
    Point, Shader, SpreadMode, Stroke, Transform,
};

use crate::model::{
    best_streak, compute_insights, days_in_month, get_state, Action, HitRect, Marks, SimpleDate,
    MONTH_NAMES, WEEKDAY_LETTERS,
};
use crate::text::Fonts;

pub const LOGICAL_W: f32 = 380.0;
pub const LOGICAL_H: f32 = 620.0;

// Crystal-clear palette (current plasmoid values)
pub const C_MINT: (u8, u8, u8) = (0x30, 0xd1, 0x58); // clean green
pub const C_GREEN_BRIGHT: (u8, u8, u8) = (0x4b, 0xe0, 0x7a);
pub const C_CORAL: (u8, u8, u8) = (0xff, 0x69, 0x61); // relapse
pub const C_AMBER: (u8, u8, u8) = (0xff, 0xa7, 0x26); // edge
pub const C_MUTED: (u8, u8, u8) = (0xc7, 0xc7, 0xcc); // secondary label (dark)
pub const C_WHITE: (u8, u8, u8) = (0xff, 0xff, 0xff);
pub const C_BRUSH_ACTIVE: (u8, u8, u8) = (0xff, 0x3b, 0x30);

fn crystal_rgb(st: &str) -> (u8, u8, u8) {
    match st {
        "clean" => C_MINT,
        "edge" => C_AMBER,
        "relapse" => C_CORAL,
        _ => C_MUTED,
    }
}

fn col(rgb: (u8, u8, u8), a: f32) -> Color {
    Color::from_rgba8(rgb.0, rgb.1, rgb.2, (a.clamp(0.0, 1.0) * 255.0) as u8)
}
fn lerp_color(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

pub fn ease_out_cubic(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    1.0 - (1.0 - p).powi(3)
}
pub fn ease_out_quint(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    1.0 - (1.0 - p).powi(5)
}
pub fn ease_out_back(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    let c = 1.70158f32;
    1.0 + (c + 1.0) * (p - 1.0).powi(3) + c * (p - 1.0).powi(2)
}

#[derive(Clone)]
pub struct AnimState {
    pub tab_from: f32,
    pub tab_start: Instant,
    pub month_dir: f32,
    pub month_start: Instant,
    pub view_start: Instant,
    pub stat_from: (i32, i32, i32),
    pub stat_start: Instant,
}

impl AnimState {
    pub fn new(now: Instant) -> Self {
        Self {
            tab_from: 0.0,
            tab_start: now,
            month_dir: 0.0,
            month_start: now,
            view_start: now,
            stat_from: (0, 0, 0),
            stat_start: now,
        }
    }
    fn p(&self, start: Instant, dur_ms: u64, now: Instant) -> f32 {
        (now.duration_since(start).as_millis() as f32 / dur_ms as f32).clamp(0.0, 1.0)
    }
    pub fn tab_fraction(&self, now: Instant, target: usize) -> f32 {
        // Springy overshoot — the dock pill settles like an iOS segmented control.
        let e = ease_out_back(self.p(self.tab_start, 520, now));
        self.tab_from + (target as f32 - self.tab_from) * e
    }
    /// (dx, alpha) for the month-slide animation.
    pub fn month_slide(&self, now: Instant) -> (f32, f32) {
        let p = self.p(self.month_start, 460, now);
        if p >= 1.0 {
            return (0.0, 1.0);
        }
        let e = ease_out_quint(p);
        (
            26.0 * self.month_dir * (1.0 - e),
            0.4 + 0.6 * ease_out_cubic(p),
        )
    }
    pub fn view_progress(&self, dur_ms: u64, now: Instant) -> f32 {
        ease_out_cubic(self.p(self.view_start, dur_ms, now))
    }
    pub fn stat_progress(&self, now: Instant) -> f32 {
        ease_out_cubic(self.p(self.stat_start, 450, now))
    }
    pub fn is_animating(&self, now: Instant, particles: &[Particle]) -> bool {
        now.duration_since(self.tab_start) < Duration::from_millis(540)
            || now.duration_since(self.month_start) < Duration::from_millis(460)
            || now.duration_since(self.view_start) < Duration::from_millis(1450)
            || now.duration_since(self.stat_start) < Duration::from_millis(450)
            || particles
                .iter()
                .any(|p| now.duration_since(p.born) < Duration::from_millis(700))
    }
}

#[derive(Clone)]
pub struct Particle {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub born: Instant,
    pub rgb: (u8, u8, u8),
}

pub struct ViewParams<'a> {
    pub marks: &'a Marks,
    pub today: SimpleDate,
    pub display_y: i32,
    pub display_m0: u32,
    pub tab: usize,
    pub clear_mode: bool,
    pub insights_mode: u8,
    /// Streak goal in days (Milestones tab; default 30, clamped by Core).
    pub goal_days: u32,
    pub anim: &'a AnimState,
    pub hover: Option<(f64, f64)>,
    pub pressed: Option<(f64, f64)>,
    pub particles: &'a [Particle],
    pub now: Instant,
    /// (current streak, best streak, displayed-month clean) currently shown
    /// (interpolated by the caller during stat animations).
    pub displayed: (i32, i32, i32),
    /// Insights-tab scroll offset in logical px (0 = top). Ignored by other tabs.
    pub scroll: f32,
}

struct Ctx<'a> {
    pix: &'a mut Pixmap,
    fonts: &'a mut Fonts,
    s: f32,
    hits: Vec<HitRect>,
}

impl<'a> Ctx<'a> {
    fn v(&self, x: f32) -> f32 {
        x * self.s
    }
    fn pt(&self, x: f32, y: f32) -> Point {
        Point::from_xy(self.v(x), self.v(y))
    }
    fn rr_path(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let (x, y, w, h, r) = (self.v(x), self.v(y), self.v(w), self.v(h), self.v(r));
        let mut pb = PathBuilder::new();
        pb.move_to(x + r, y);
        pb.line_to(x + w - r, y);
        pb.quad_to(x + w, y, x + w, y + r);
        pb.line_to(x + w, y + h - r);
        pb.quad_to(x + w, y + h, x + w - r, y + h);
        pb.line_to(x + r, y + h);
        pb.quad_to(x, y + h, x, y + h - r);
        pb.line_to(x, y + r);
        pb.quad_to(x, y, x + r, y);
        pb.close();
        pb.finish().expect("rounded rect path")
    }
    fn circle_path(&self, cx: f32, cy: f32, r: f32) -> Path {
        let mut pb = PathBuilder::new();
        pb.push_circle(self.v(cx), self.v(cy), self.v(r));
        pb.finish().expect("circle path")
    }
    fn paint(&self, shader: Shader<'static>) -> Paint<'static> {
        Paint {
            shader,
            anti_alias: true,
            ..Default::default()
        }
    }
    fn solid(&self, c: Color) -> Paint<'static> {
        self.paint(Shader::SolidColor(c))
    }
    fn fill(&mut self, path: &Path, c: Color) {
        let p = self.solid(c);
        self.pix
            .fill_path(path, &p, FillRule::Winding, Transform::identity(), None);
    }
    fn fill_grad_v(&mut self, path: &Path, x: f32, y: f32, h: f32, stops: &[(f32, Color)]) {
        let shader = LinearGradient::new(
            self.pt(x, y),
            self.pt(x, y + h),
            stops
                .iter()
                .map(|(p, c)| GradientStop::new(*p, *c))
                .collect(),
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or_else(|| Shader::SolidColor(stops[stops.len() - 1].1));
        let p = self.paint(shader);
        self.pix
            .fill_path(path, &p, FillRule::Winding, Transform::identity(), None);
    }
    fn fill_grad_h(&mut self, path: &Path, x: f32, y: f32, w: f32, stops: &[(f32, Color)]) {
        let shader = LinearGradient::new(
            self.pt(x, y),
            self.pt(x + w, y),
            stops
                .iter()
                .map(|(p, c)| GradientStop::new(*p, *c))
                .collect(),
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or_else(|| Shader::SolidColor(stops[stops.len() - 1].1));
        let p = self.paint(shader);
        self.pix
            .fill_path(path, &p, FillRule::Winding, Transform::identity(), None);
    }
    fn stroke(&mut self, path: &Path, c: Color, width: f32) {
        let p = self.solid(c);
        let st = Stroke {
            width: self.v(width),
            ..Default::default()
        };
        self.pix
            .stroke_path(path, &p, &st, Transform::identity(), None);
    }
    /// Vertical-gradient stroke (specular rim in Glass.qml is a gradient ring).
    fn stroke_grad_v(
        &mut self,
        path: &Path,
        x: f32,
        y: f32,
        h: f32,
        stops: &[(f32, Color)],
        width: f32,
    ) {
        let shader = LinearGradient::new(
            self.pt(x, y),
            self.pt(x, y + h),
            stops
                .iter()
                .map(|(p, c)| GradientStop::new(*p, *c))
                .collect(),
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or_else(|| Shader::SolidColor(stops[stops.len() - 1].1));
        let paint = self.paint(shader);
        let st = Stroke {
            width: self.v(width),
            ..Default::default()
        };
        self.pix
            .stroke_path(path, &paint, &st, Transform::identity(), None);
    }
    /// Diagonal light sweep (Glass.qml): a rotated stadium band across the
    /// upper-left (46% wide, 30% tall, x=5%, y=4%, rotation -16deg) with a
    /// horizontal white gradient peaking at alpha 0.06*opacity in the
    /// middle, clipped (Sutherland-Hodgman) to the panel rect. Static.
    fn sweep_band(&mut self, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        let bw = w * 0.46;
        let bh = (h * 0.30).max(8.0);
        let bx = x + w * 0.05;
        let by = y + h * 0.04;
        let (cx, cy) = (bx + bw / 2.0, by + bh / 2.0);
        let ang = (-16.0f32).to_radians();
        let (cos, sin) = (ang.cos(), ang.sin());
        let rot = |lx: f32, ly: f32| -> (f32, f32) {
            let dx = lx - cx;
            let dy = ly - cy;
            (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
        };
        // stadium outline: straight top/bottom + semicircular ends
        let r = bh / 2.0;
        let mut pts: Vec<(f32, f32)> = Vec::new();
        pts.push(rot(bx + r, by));
        pts.push(rot(bx + bw - r, by));
        // 14 segments per cap: 6 read as a faceted polygon behind the text.
        for i in 1..14 {
            let a = (-90.0 + i as f32 * (180.0 / 14.0)).to_radians();
            pts.push(rot(bx + bw - r + r * a.cos(), cy + r * a.sin()));
        }
        pts.push(rot(bx + bw - r, by + bh));
        pts.push(rot(bx + r, by + bh));
        for i in 1..14 {
            let a = (90.0 + i as f32 * (180.0 / 14.0)).to_radians();
            pts.push(rot(bx + r + r * a.cos(), cy + r * a.sin()));
        }
        // clip polygon to panel rect
        let clip = |poly: Vec<(f32, f32)>,
                    inside: &dyn Fn((f32, f32)) -> bool,
                    intersect: &dyn Fn((f32, f32), (f32, f32)) -> (f32, f32)|
         -> Vec<(f32, f32)> {
            let mut out = Vec::new();
            if poly.is_empty() {
                return out;
            }
            let mut prev = poly[poly.len() - 1];
            let mut prev_in = inside(prev);
            for &cur in &poly {
                let cur_in = inside(cur);
                if cur_in {
                    if !prev_in {
                        out.push(intersect(prev, cur));
                    }
                    out.push(cur);
                } else if prev_in {
                    out.push(intersect(prev, cur));
                }
                prev = cur;
                prev_in = cur_in;
            }
            out
        };
        let mut poly = pts;
        poly = clip(poly, &|p| p.0 >= x, &|a, b| {
            let t = (x - a.0) / (b.0 - a.0).max(0.0001);
            (
                x,
                a.1 + (b.1 - a.1) * (if (b.0 - a.0).abs() < 0.0001 { 0.0 } else { t }),
            )
        });
        poly = clip(poly, &|p| p.0 <= x + w, &|a, b| {
            let t = ((x + w) - a.0) / (b.0 - a.0).max(0.0001);
            (
                (x + w),
                a.1 + (b.1 - a.1) * (if (b.0 - a.0).abs() < 0.0001 { 0.0 } else { t }),
            )
        });
        poly = clip(poly, &|p| p.1 >= y, &|a, b| {
            let t = (y - a.1) / (b.1 - a.1).max(0.0001);
            (
                a.0 + (b.0 - a.0) * (if (b.1 - a.1).abs() < 0.0001 { 0.0 } else { t }),
                y,
            )
        });
        poly = clip(poly, &|p| p.1 <= y + h, &|a, b| {
            let t = ((y + h) - a.1) / (b.1 - a.1).max(0.0001);
            (
                a.0 + (b.0 - a.0) * (if (b.1 - a.1).abs() < 0.0001 { 0.0 } else { t }),
                y + h,
            )
        });
        if poly.len() < 3 {
            return;
        }
        let (gx0, gy0) = rot(bx, cy);
        let (gx1, gy1) = rot(bx + bw, cy);
        let shader = LinearGradient::new(
            self.pt(gx0, gy0),
            self.pt(gx1, gy1),
            vec![
                GradientStop::new(0.0, col(C_WHITE, 0.0)),
                GradientStop::new(0.5, col(C_WHITE, 0.06 * opacity)),
                GradientStop::new(1.0, col(C_WHITE, 0.0)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or_else(|| Shader::SolidColor(col(C_WHITE, 0.0)));
        let path = self.poly_path(&poly, true);
        let paint = self.paint(shader);
        self.pix.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    fn fill_rr(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        let path = self.rr_path(x, y, w, h, r);
        self.fill(&path, c);
    }
    fn stroke_rr(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color, width: f32) {
        let path = self.rr_path(x, y, w, h, r);
        self.stroke(&path, c, width);
    }
    fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, c: Color) {
        let path = self.circle_path(cx, cy, r);
        self.fill(&path, c);
    }
    fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, c: Color, width: f32) {
        let path = self.circle_path(cx, cy, r);
        self.stroke(&path, c, width);
    }
    fn arc_path(&self, cx: f32, cy: f32, r: f32, start_deg: f32, sweep_deg: f32) -> Path {
        let mut pb = PathBuilder::new();
        let steps = ((sweep_deg.abs() / 3.0).ceil() as i32).clamp(1, 256);
        for i in 0..=steps {
            let a = (start_deg + sweep_deg * i as f32 / steps as f32).to_radians();
            let x = self.v(cx + r * a.cos());
            let y = self.v(cy + r * a.sin());
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        pb.finish().expect("arc path")
    }
    fn stroke_arc(&mut self, cx: f32, cy: f32, r: f32, a0: f32, sweep: f32, c: Color, w: f32) {
        if sweep.abs() < 0.01 {
            return;
        }
        // Round caps (QML Canvas lineCap="round" for the donut; also
        // matches the milestones progress ring).
        let path = self.arc_path(cx, cy, r, a0, sweep);
        let p = self.solid(c);
        let st = Stroke {
            width: self.v(w),
            line_cap: LineCap::Round,
            ..Default::default()
        };
        self.pix
            .stroke_path(&path, &p, &st, Transform::identity(), None);
    }
    fn poly_path(&self, pts: &[(f32, f32)], close: bool) -> Path {
        let mut pb = PathBuilder::new();
        for (i, &(x, y)) in pts.iter().enumerate() {
            if i == 0 {
                pb.move_to(self.v(x), self.v(y));
            } else {
                pb.line_to(self.v(x), self.v(y));
            }
        }
        if close {
            pb.close();
        }
        // Degenerate inputs (single point, or all points coincident —
        // e.g. a radar polygon at grow=0) make finish() return None;
        // fall back to a tiny triangle at the first point instead of
        // panicking inside a pointer/animation handler.
        match pb.finish() {
            Some(p) => p,
            None => {
                let (x, y) = pts.first().copied().unwrap_or((0.0, 0.0));
                let mut pb = PathBuilder::new();
                pb.move_to(self.v(x), self.v(y));
                pb.line_to(self.v(x + 0.01), self.v(y));
                pb.line_to(self.v(x), self.v(y + 0.01));
                pb.close();
                pb.finish().expect("fallback poly path")
            }
        }
    }
    fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, c: Color, w: f32) {
        let path = self.poly_path(&[(x1, y1), (x2, y2)], false);
        // butt caps would look cut on anti-aliased short lines; extend slightly
        self.stroke(&path, c, w);
    }
    fn text(&mut self, t: &str, x: f32, baseline: f32, size: f32, bold: bool, c: Color) {
        let px = (size * self.s).round().max(1.0) as u32;
        self.fonts
            .draw(self.pix, t, self.v(x), self.v(baseline), px, bold, c);
    }
    fn text_w(&mut self, t: &str, size: f32, bold: bool) -> f32 {
        let px = (size * self.s).round().max(1.0) as u32;
        self.fonts.width(t, px, bold) / self.s
    }
    fn text_cx(&mut self, t: &str, cx: f32, baseline: f32, size: f32, bold: bool, c: Color) {
        let w = self.text_w(t, size, bold);
        self.text(t, cx - w / 2.0, baseline, size, bold, c);
    }
    fn text_right(
        &mut self,
        t: &str,
        x_right: f32,
        baseline: f32,
        size: f32,
        bold: bool,
        c: Color,
    ) {
        let w = self.text_w(t, size, bold);
        self.text(t, x_right - w, baseline, size, bold, c);
    }
    fn hit(&mut self, x: f32, y: f32, w: f32, h: f32, action: Action) {
        self.hits.push(HitRect { x, y, w, h, action });
    }
    /// Crystal-clear inner card (plasmoid Glass defaults): barely-there white
    /// fill (top stop 0.02+hi*0.04, Glass.qml), legibility dim 0.08
    /// (0.044 top -> 0.08), soft top sheen, specular rim and a faint bottom
    /// shade. `hi` is the sheen intensity passed by callers (0.14..0.38).
    fn glass(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, hi: f32) {
        self.glass_impl(x, y, w, h, r, hi, None);
    }

    fn glass_impl(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, hi: f32, tint: Option<Color>) {
        // QML Glass stack order (rim=1.0 default for inner cards): barely-
        // there white fill (inset 1), legibility dim 0.08 over it, optional
        // tint, top sheen, diagonal sweep, bottom shade, specular rim.
        let path = self.rr_path(x, y, w, h, r);
        let inner = self.rr_path(x + 1.0, y + 1.0, w - 2.0, h - 2.0, (r - 1.0).max(0.0));
        self.fill_grad_v(
            &inner,
            x,
            y,
            h,
            &[
                (0.0, col(C_WHITE, 0.02 + hi * 0.04)),
                (0.5, col(C_WHITE, 0.01)),
                (1.0, col(C_WHITE, 0.02)),
            ],
        );
        self.fill_grad_v(
            &inner,
            x,
            y,
            h,
            &[
                (0.0, col((0, 0, 0), 0.08 * 0.55)),
                (1.0, col((0, 0, 0), 0.08)),
            ],
        );
        if let Some(t) = tint {
            self.fill(&inner, t);
        }
        let sheen = self.rr_path(
            x + 1.0,
            y + 1.0,
            w - 2.0,
            (h * 0.5).max(1.0),
            (r - 1.0).max(0.0),
        );
        self.fill_grad_v(
            &sheen,
            x,
            y,
            h * 0.5,
            &[
                (0.0, col(C_WHITE, hi * 0.25)),
                (0.55, col(C_WHITE, 0.02)),
                (1.0, col(C_WHITE, 0.0)),
            ],
        );
        // diagonal sweep: full opacity on wide panels, faint on narrow ones
        self.sweep_band(x, y, w, h, if w > 90.0 { 0.9 } else { 0.35 });
        if h > 20.0 {
            let shade = self.rr_path(x + 1.0, y + h - 13.0, w - 2.0, 12.0, (r - 1.0).max(0.0));
            self.fill_grad_v(
                &shade,
                x,
                y + h - 13.0,
                12.0,
                &[(0.0, col((0, 0, 0), 0.0)), (1.0, col((0, 0, 0), 0.05))],
            );
        }
        // specular rim: vertical gradient ring (0.68 -> 0.30 -> 0.18, rim=1.0)
        self.stroke_grad_v(
            &path,
            x,
            y,
            h,
            &[
                (0.0, col(C_WHITE, 0.68)),
                (0.4, col(C_WHITE, 0.30)),
                (1.0, col(C_WHITE, 0.18)),
            ],
            1.0,
        );
    }
    fn glass_tint(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, tint: Color, hi: f32) {
        // QML Glass: tint layer sits after the dim and under the sheen.
        self.glass_impl(x, y, w, h, r, hi, Some(tint));
    }
}

const DOCK_Y: f32 = 554.0;
const PAD: f32 = 20.0;
const CONTENT_W: f32 = LOGICAL_W - 2.0 * PAD; // 340

/// Insights scroll viewport (logical px): content is drawn into a temp
/// pixmap translated by -scroll and composited only inside this band
/// (the plasmoid's Flickable clip area, above the dock).
pub const INS_VIEW_TOP: f32 = 10.0;
pub const INS_VIEW_BOTTOM: f32 = DOCK_Y - 6.0; // 548
/// Total insights column height incl. top/bottom margins (QML layout sum).
pub const INS_CONTENT_H: f32 = 1142.0;
pub const INS_MAX_SCROLL: f32 = INS_CONTENT_H - (INS_VIEW_BOTTOM - INS_VIEW_TOP); // 604

pub fn draw_widget(
    pix: &mut Pixmap,
    fonts: &mut Fonts,
    scale: f32,
    p: &ViewParams,
) -> Vec<HitRect> {
    let mut ctx = Ctx {
        pix,
        fonts,
        s: scale.max(0.25),
        hits: Vec::new(),
    };
    // ---- card background: crystal-clear Liquid Glass (plasmoid Glass.qml,
    // outer instance hi=0.38 rim=1.15 dim=0.47) ----
    // Order per QML: rim gradient base, white fill (inset 1), dim, top
    // sheen (top 50%), diagonal sweep, bottom shade.
    let card = ctx.rr_path(0.0, 0.0, LOGICAL_W, LOGICAL_H, 28.0);
    let inner = ctx.rr_path(1.0, 1.0, LOGICAL_W - 2.0, LOGICAL_H - 2.0, 27.0);
    // QML order (Glass.qml): white fill (inset 1) first, legibility dim
    // 0.47 over it — same stack as inner cards, outer rim=1.15.
    ctx.fill_grad_v(
        &inner,
        0.0,
        0.0,
        LOGICAL_H,
        &[
            (0.0, col(C_WHITE, 0.02 + 0.38 * 0.04)),
            (0.5, col(C_WHITE, 0.01)),
            (1.0, col(C_WHITE, 0.02)),
        ],
    );
    ctx.fill_grad_v(
        &inner,
        0.0,
        0.0,
        LOGICAL_H,
        &[
            (0.0, col((0, 0, 0), 0.47 * 0.55)),
            (1.0, col((0, 0, 0), 0.47)),
        ],
    );
    // soft top sheen over the top 50%: hi*0.25 -> 0.02 at 55% -> 0
    let sheen = ctx.rr_path(1.0, 1.0, LOGICAL_W - 2.0, LOGICAL_H * 0.5, 27.0);
    ctx.fill_grad_v(
        &sheen,
        0.0,
        0.0,
        LOGICAL_H * 0.5,
        &[
            (0.0, col(C_WHITE, 0.38 * 0.25)),
            (0.55, col(C_WHITE, 0.02)),
            (1.0, col(C_WHITE, 0.0)),
        ],
    );
    // diagonal light sweep across the upper-left (static, clipped)
    ctx.sweep_band(0.0, 0.0, LOGICAL_W, LOGICAL_H, 0.9);
    // faint bottom shading: 12px strip, black 0 -> 0.05 (QML)
    let shade = ctx.rr_path(1.0, LOGICAL_H - 13.0, LOGICAL_W - 2.0, 12.0, 27.0);
    ctx.fill_grad_v(
        &shade,
        0.0,
        LOGICAL_H - 13.0,
        12.0,
        &[(0.0, col((0, 0, 0), 0.0)), (1.0, col((0, 0, 0), 0.05))],
    );
    // specular rim: vertical gradient ring, rim=1.15 (0.78/0.35/0.21)
    ctx.stroke_grad_v(
        &card,
        0.0,
        0.0,
        LOGICAL_H,
        &[
            (0.0, col(C_WHITE, 0.68 * 1.15)),
            (0.4, col(C_WHITE, 0.30 * 1.15)),
            (1.0, col(C_WHITE, 0.18 * 1.15)),
        ],
        1.0,
    );

    match p.tab {
        0 => draw_calendar(&mut ctx, p),
        1 => {
            // Scrollable insights: render into a temp pixmap (content
            // translated by -scroll inside draw_insights), then composite
            // only the viewport band over the card background. This gives
            // true clipping at the stage edges without a clip stack.
            let scale = ctx.s;
            let mut composited = false;
            if let Some(mut tmp) = Pixmap::new(ctx.pix.width(), ctx.pix.height()) {
                tmp.fill(Color::TRANSPARENT);
                let hits = {
                    let mut tctx = Ctx {
                        pix: &mut tmp,
                        fonts: &mut *ctx.fonts,
                        s: scale,
                        hits: Vec::new(),
                    };
                    draw_insights(&mut tctx, p);
                    tctx.hits
                };
                let w = ctx.pix.width() as usize;
                let y0 = ((INS_VIEW_TOP * scale).round() as usize).min(ctx.pix.height() as usize);
                let y1 =
                    ((INS_VIEW_BOTTOM * scale).round() as usize).min(ctx.pix.height() as usize);
                let src = tmp.data();
                let dst = ctx.pix.data_mut();
                for idx in y0 * w..y1 * w {
                    let s4 = &src[idx * 4..idx * 4 + 4];
                    let sa = s4[3] as f32 / 255.0;
                    if sa <= 0.0 {
                        continue;
                    }
                    let d4 = &mut dst[idx * 4..idx * 4 + 4];
                    if sa >= 1.0 {
                        d4.copy_from_slice(s4);
                    } else {
                        // premultiplied source-over
                        let inv = 1.0 - sa;
                        for c in 0..3 {
                            d4[c] = (s4[c] as f32 + d4[c] as f32 * inv).min(255.0) as u8;
                        }
                        d4[3] = (s4[3] as f32 + d4[3] as f32 * inv).min(255.0) as u8;
                    }
                }
                // Keep only hits intersecting the viewport band.
                ctx.hits.extend(
                    hits.into_iter()
                        .filter(|h| h.y + h.h > INS_VIEW_TOP && h.y < INS_VIEW_BOTTOM),
                );
                composited = true;
            }
            if !composited {
                draw_insights(&mut ctx, p);
            }
        }
        _ => draw_milestones(&mut ctx, p),
    }
    draw_dock(&mut ctx, p);
    draw_particles(&mut ctx, p);
    ctx.hits
}

fn draw_particles(ctx: &mut Ctx, p: &ViewParams) {
    for pt in p.particles {
        let el = p.now.duration_since(pt.born).as_millis() as f32 / 700.0;
        if el < 0.0 || el >= 1.0 {
            continue;
        }
        let e = ease_out_cubic(el);
        let x = pt.x0 + (pt.x1 - pt.x0) * e;
        let y = pt.y0 + (pt.y1 - pt.y0) * e;
        let r = 3.0 * (1.0 - el * 0.5);
        ctx.fill_circle(x, y, r, col(pt.rgb, (1.0 - el) * 0.9));
    }
}

/// Painter-drawn state mark (0=check, 1=minus, 2=cross), `size` is the
/// mark's width in logical px. Drawn as strokes, not text glyphs: Segoe UI
/// (Windows) lacks U+2713/U+2717, so glyph marks rendered as tofu boxes
/// there while macOS/Linux fonts happened to have them.
fn draw_state_mark(ctx: &mut Ctx, cx: f32, cy: f32, size: f32, kind: u8, c: Color) {
    let paint = ctx.solid(c);
    let st = Stroke {
        width: ctx.v((size * 0.24).max(1.2)),
        line_cap: LineCap::Round,
        line_join: tiny_skia::LineJoin::Round,
        ..Default::default()
    };
    let stroke_pts = |ctx: &mut Ctx, pts: &[(f32, f32)]| {
        let path = ctx.poly_path(pts, false);
        ctx.pix
            .stroke_path(&path, &paint, &st, Transform::identity(), None);
    };
    let h = size / 2.0;
    match kind {
        0 => stroke_pts(
            ctx,
            &[
                (cx - h, cy - size * 0.02),
                (cx - h * 0.35, cy + size * 0.30),
                (cx + h, cy - size * 0.32),
            ],
        ),
        1 => stroke_pts(ctx, &[(cx - h, cy), (cx + h, cy)]),
        _ => {
            stroke_pts(
                ctx,
                &[(cx - h * 0.8, cy - h * 0.8), (cx + h * 0.8, cy + h * 0.8)],
            );
            stroke_pts(
                ctx,
                &[(cx + h * 0.8, cy - h * 0.8), (cx - h * 0.8, cy + h * 0.8)],
            );
        }
    }
}

/// Painter-drawn paintbrush (no text glyph): rotated rounded-rect handle,
/// ferrule band and triangular tip, ~`size`px long, angled handle-up-right.
/// `fill` is white normally and red (#ff3b30) when clear-mode is active.
fn draw_brush(ctx: &mut Ctx, cx: f32, cy: f32, size: f32, fill: Color) {
    let half = size / 2.0;
    let ang = (-40.0f32).to_radians();
    let (cos, sin) = (ang.cos(), ang.sin());
    let rot = |lx: f32, ly: f32| (cx + lx * cos - ly * sin, cy + lx * sin + ly * cos);
    // rounded-rect polygon (8 pts) in brush-local coords
    let rr = |x0: f32, x1: f32, y0: f32, y1: f32, r: f32| -> Path {
        let pts: Vec<(f32, f32)> = vec![
            (x0 + r, y0),
            (x1 - r, y0),
            (x1, y0 + r),
            (x1, y1 - r),
            (x1 - r, y1),
            (x0 + r, y1),
            (x0, y1 - r),
            (x0, y0 + r),
        ]
        .into_iter()
        .map(|(lx, ly)| rot(lx, ly))
        .collect();
        ctx.poly_path(&pts, true)
    };
    let ferrule_w = size * 0.26;
    let handle_w = size * 0.24;
    // handle: from ferrule to rounded end (build all paths before filling:
    // `rr` borrows ctx immutably, `fill` needs it mutably)
    let handle = rr(
        -ferrule_w * 0.5,
        half,
        -handle_w / 2.0,
        handle_w / 2.0,
        handle_w / 2.0,
    );
    // ferrule band (slightly darker overlay of the same fill keeps it one hue)
    let ferrule = rr(
        -ferrule_w * 0.5 - ferrule_w,
        -ferrule_w * 0.5,
        -handle_w * 0.58,
        handle_w * 0.58,
        1.5,
    );
    let band = rr(
        -ferrule_w * 0.5 - ferrule_w * 0.55,
        -ferrule_w * 0.5 - ferrule_w * 0.45,
        -handle_w * 0.58,
        handle_w * 0.58,
        0.5,
    );
    ctx.fill(&handle, fill);
    ctx.fill(&ferrule, fill);
    ctx.fill(&band, col((0, 0, 0), 0.22));
    // bristle tip: triangle tapering to a soft point
    let tip_pts: Vec<(f32, f32)> = vec![
        rot(-ferrule_w * 1.5, -handle_w * 0.52),
        rot(-ferrule_w * 1.5, handle_w * 0.52),
        rot(-half, 0.0),
    ];
    let tip = ctx.poly_path(&tip_pts, true);
    ctx.fill(&tip, fill);
}

/// Clear-mode round button: same chrome/hit area as `round_button`, but the
/// icon is the painter-path brush (white, or red when active).
fn round_button_brush(ctx: &mut Ctx, cx: f32, cy: f32, d: f32, active: bool) {
    let x = cx - d / 2.0;
    let y = cy - d / 2.0;
    if active {
        ctx.glass_tint(x, y, d, d, d / 2.0, col(C_BRUSH_ACTIVE, 0.16), 0.2);
        let path = ctx.rr_path(x, y, d, d, d / 2.0);
        ctx.stroke(&path, col(C_BRUSH_ACTIVE, 0.55), 1.0);
    } else {
        ctx.glass(x, y, d, d, d / 2.0, 0.18);
    }
    let fill = if active {
        col(C_BRUSH_ACTIVE, 1.0)
    } else {
        col(C_WHITE, 0.95)
    };
    draw_brush(ctx, cx, cy, 19.0, fill);
}

/// Month-nav round button with a DRAWN chevron (2px white stroke, round
/// caps) instead of a text glyph, matching the brush button's weight.
fn round_button_chevron(ctx: &mut Ctx, cx: f32, cy: f32, d: f32, dir: f32) {
    let x = cx - d / 2.0;
    let y = cy - d / 2.0;
    ctx.glass(x, y, d, d, d / 2.0, 0.18);
    let pts = [
        (cx - dir * 3.5, cy - 5.0),
        (cx + dir * 2.5, cy),
        (cx - dir * 3.5, cy + 5.0),
    ];
    let path = ctx.poly_path(&pts, false);
    let paint = ctx.solid(col(C_WHITE, 0.95));
    let st = Stroke {
        width: ctx.v(2.0),
        line_cap: LineCap::Round,
        line_join: tiny_skia::LineJoin::Round,
        ..Default::default()
    };
    ctx.pix
        .stroke_path(&path, &paint, &st, Transform::identity(), None);
}

fn draw_calendar(ctx: &mut Ctx, p: &ViewParams) {
    let (slide_dx, slide_a) = p.anim.month_slide(p.now);
    let viewing_current = p.display_y == p.today.y && p.display_m0 == p.today.m0;

    // ---- header ----
    ctx.text(
        MONTH_NAMES[p.display_m0 as usize],
        PAD + slide_dx,
        50.0,
        30.0,
        false,
        col(C_WHITE, slide_a),
    );
    ctx.text(
        &p.display_y.to_string(),
        PAD + slide_dx,
        68.0,
        13.0,
        false,
        col(C_WHITE, 0.95 * slide_a),
    );
    // right-side buttons: [Today] [clear] [prev] [next]
    let bd = 34.0;
    let cy = 37.0;
    let right = LOGICAL_W - PAD;
    let next_cx = right - bd / 2.0;
    let prev_cx = next_cx - bd - 6.0;
    let clear_cx = prev_cx - bd - 6.0;
    if !viewing_current {
        let tw = 56.0;
        let tx = clear_cx - bd / 2.0 - 6.0 - tw;
        ctx.glass_tint(tx, cy - 17.0, tw, 34.0, 17.0, col(C_MINT, 0.16), 0.2);
        let path = ctx.rr_path(tx, cy - 17.0, tw, 34.0, 17.0);
        ctx.stroke(&path, col(C_MINT, 0.55), 1.0);
        ctx.text_cx(
            "Today",
            tx + tw / 2.0,
            cy + 4.5,
            12.0,
            false,
            col(C_GREEN_BRIGHT, 1.0),
        );
        ctx.hit(tx, cy - 17.0, tw, 34.0, Action::Today);
    }
    round_button_brush(ctx, clear_cx, cy, bd, p.clear_mode);
    ctx.hit(
        clear_cx - bd / 2.0,
        cy - bd / 2.0,
        bd,
        bd,
        Action::ToggleClear,
    );
    round_button_chevron(ctx, prev_cx, cy, bd, -1.0);
    ctx.hit(prev_cx - bd / 2.0, cy - bd / 2.0, bd, bd, Action::PrevMonth);
    round_button_chevron(ctx, next_cx, cy, bd, 1.0);
    ctx.hit(next_cx - bd / 2.0, cy - bd / 2.0, bd, bd, Action::NextMonth);

    // ---- weekday letters ----
    let grid_top = 104.0;
    let col_gap = 6.0;
    let cell_w = (CONTENT_W - col_gap * 6.0) / 7.0;
    for i in 0..7 {
        let cx = PAD + i as f32 * (cell_w + col_gap) + cell_w / 2.0;
        ctx.text_cx(
            WEEKDAY_LETTERS[i],
            cx,
            grid_top - 6.0,
            11.0,
            false,
            col(C_WHITE, 0.95),
        );
    }

    // ---- day grid ----
    let week_h = 44.0;
    // StatCard.qml preferredHeight 94 (the Rust port had 64, which made
    // the day grid taller and the cards squat vs the plasmoid).
    let stats_h = 94.0;
    let week_y = DOCK_Y - 10.0 - stats_h - 10.0 - week_h;
    let grid_bottom = week_y - 10.0;
    let dim = days_in_month(p.display_y, p.display_m0);
    let first = SimpleDate::new(p.display_y, p.display_m0, 1).weekday() as u32;
    let rows = (first + dim).div_ceil(7).max(1);
    let row_gap = 5.0;
    let cell_h = ((grid_bottom - grid_top - row_gap * (rows as f32 - 1.0)) / rows as f32).max(30.0);
    let since_month = p.now.duration_since(p.anim.month_start).as_millis() as f32;

    for day in 1..=dim {
        let idx = first + day - 1;
        let col_i = (idx % 7) as f32;
        let row_i = (idx / 7) as f32;
        let gx = PAD + col_i * (cell_w + col_gap) + slide_dx;
        let gy = grid_top + row_i * (cell_h + row_gap);
        let date = SimpleDate::new(p.display_y, p.display_m0, day);
        let st = get_state(p.marks, date.y, date.m0, date.d);
        let is_today = date == p.today;
        let is_future = date.days() > p.today.days();

        // appear stagger (day*14ms delay, 520ms out-back), hover/press scale
        let ap = ((since_month - day as f32 * 14.0) / 520.0).clamp(0.0, 1.0);
        let mut sc = 0.75 + 0.25 * ease_out_back(ap);
        let cell_cx = gx + cell_w / 2.0;
        let cell_cy = gy + cell_h / 2.0;
        let hovered = p
            .hover
            .map(|(hx, hy)| {
                hx >= gx as f64
                    && hx < (gx + cell_w) as f64
                    && hy >= gy as f64
                    && hy < (gy + cell_h) as f64
            })
            .unwrap_or(false);
        let pressed = p
            .pressed
            .map(|(hx, hy)| {
                hx >= gx as f64
                    && hx < (gx + cell_w) as f64
                    && hy >= gy as f64
                    && hy < (gy + cell_h) as f64
            })
            .unwrap_or(false);
        if pressed {
            sc *= 0.9;
        } else if hovered {
            sc *= 1.07;
        }
        let w = cell_w * sc;
        let h = cell_h * sc;
        let x0 = cell_cx - w / 2.0;
        let y0 = cell_cy - h / 2.0;
        let appear_a = (0.25 + 0.75 * ap) * slide_a;

        let (fill_c, border_c, txt_c) = day_cell_colors(st, hovered, p.clear_mode);
        ctx.fill_rr(x0, y0, w, h, 12.0, with_alpha(fill_c, appear_a));
        // per-cell glass sheen (DayCell.qml): white alpha at top
        // (0.20 empty / 0.35 marked) fading to 0 at 60% of cell height.
        let sheen_path = ctx.rr_path(
            x0 + 1.0,
            y0 + 1.0,
            (w - 2.0).max(1.0),
            (h - 2.0).max(1.0),
            11.0,
        );
        let hi_a = if st.is_empty() { 0.20 } else { 0.35 } * appear_a;
        ctx.fill_grad_v(
            &sheen_path,
            x0,
            y0,
            h,
            &[
                (0.0, col(C_WHITE, hi_a)),
                (0.6, col(C_WHITE, 0.0)),
                (1.0, col(C_WHITE, 0.0)),
            ],
        );
        // DayCell.qml: today gets a faint white outer outline (margins
        // -1.5, white 0.25, 1px) plus a #34c759 border at width 2.
        if is_today {
            ctx.stroke_rr(
                x0 - 1.5,
                y0 - 1.5,
                w + 3.0,
                h + 3.0,
                13.5,
                col(C_WHITE, 0.25 * appear_a),
                1.0,
            );
        }
        let (border, bw_) = if is_today {
            (col((0x34, 0xc7, 0x59), appear_a), 2.0)
        } else {
            (with_alpha(border_c, appear_a), 1.0)
        };
        ctx.stroke_rr(x0, y0, w, h, 12.0, border, bw_);
        let num_a = if is_future { 0.55 } else { 1.0 } * appear_a;
        // numbers white (bold for marked days — Fonts has a bold face)
        let num_c = with_alpha(txt_c, num_a);
        ctx.text_cx(
            &day.to_string(),
            cell_cx,
            cell_cy + 5.5,
            14.0,
            !st.is_empty(),
            num_c,
        );
        if !st.is_empty() {
            // Painter-drawn check/minus/cross (glyphs tofu on Windows).
            let kind = match st {
                "clean" => 0,
                "edge" => 1,
                _ => 2,
            };
            draw_state_mark(
                ctx,
                cell_cx,
                y0 + h - 5.0,
                6.5,
                kind,
                with_alpha(txt_c, 0.85 * appear_a),
            );
        }
        ctx.hit(
            gx,
            gy,
            cell_w,
            cell_h,
            Action::Day {
                y: date.y,
                m0: date.m0,
                d: date.d,
            },
        );
    }

    // ---- this-week strip ----
    ctx.glass(PAD, week_y, CONTENT_W, week_h, 22.0, 0.22);
    ctx.text(
        "This week",
        PAD + 16.0,
        week_y + week_h / 2.0 + 4.5,
        12.0,
        false,
        col(C_WHITE, 1.0),
    );
    let sunday = p.today.add_days(-(p.today.weekday() as i64));
    let dot_d = 24.0;
    let slot = 26.0;
    let total_w = slot * 7.0 + 4.0 * 6.0;
    let mut dx = LOGICAL_W - PAD - 12.0 - total_w;
    for i in 0..7u32 {
        let date = sunday.add_days(i as i64);
        let st = get_state(p.marks, date.y, date.m0, date.d);
        let is_today = date == p.today;
        let cx = dx + slot / 2.0;
        let cy = week_y + week_h / 2.0;
        // Uniform radius for ALL seven dots (no today size branch): today
        // is emphasized only by its white ring + state fill. The ring is
        // inset by half the stroke-width difference so every dot's OUTER
        // diameter (dot_d + 0.75) is identical, ring included.
        let dot_r = dot_d / 2.0;
        let fill = if st.is_empty() {
            // CalendarView.qml: inactive dot is BLACK a=0.20 (a dark chip
            // on the glass); today-empty is white 0.30.
            if is_today {
                col(C_WHITE, 0.30)
            } else {
                col((0, 0, 0), 0.20)
            }
        } else {
            col(crystal_rgb(st), 1.0)
        };
        ctx.fill_circle(cx, cy, dot_r, fill);
        if is_today {
            ctx.stroke_circle(cx, cy, dot_r - 0.625, col(C_WHITE, 1.0), 2.0);
        } else {
            ctx.stroke_circle(cx, cy, dot_r, col(C_WHITE, 0.32), 0.75);
        }
        let tc = col(C_WHITE, 1.0);
        ctx.text_cx(WEEKDAY_LETTERS[i as usize], cx, cy + 3.5, 10.0, false, tc);
        ctx.hit(
            dx,
            week_y,
            slot,
            week_h,
            Action::Day {
                y: date.y,
                m0: date.m0,
                d: date.d,
            },
        );
        dx += slot + 4.0;
    }

    // ---- stat cards ----
    let stats_y = DOCK_Y - 10.0 - stats_h;
    let card_w = (CONTENT_W - 16.0) / 3.0;
    let (cur, best, mon) = p.displayed;
    let month_label2 = if viewing_current {
        "this month".to_string()
    } else {
        format!("in {}", MONTH_NAMES[p.display_m0 as usize])
    };
    let cards: [(f32, (u8, u8, u8), &str, &str); 3] = [
        (cur as f32, (0xff, 0x9a, 0x4d), "Current", "streak"),
        (best as f32, (0xff, 0x95, 0x00), "Best", "streak"),
        (mon as f32, C_GREEN_BRIGHT, "Clean days", &month_label2),
    ];
    for (i, (val, icon_rgb, l1, l2)) in cards.iter().enumerate() {
        let x = PAD + i as f32 * (card_w + 8.0);
        // StatCard.qml: Glass hi=0.20 rim=1.0, radius 20.
        ctx.glass(x, stats_y, card_w, stats_h, 20.0, 0.20);
        // "lit" outline on the Current card while a streak is active
        // (StatCard.qml: #34c759 1.5px at opacity 0.5, static).
        if i == 0 && cur > 0 {
            ctx.stroke_rr(
                x,
                stats_y,
                card_w,
                stats_h,
                20.0,
                col((0x34, 0xc7, 0x59), 0.5),
                1.5,
            );
        }
        // Counter: 30px at topMargin 10, leftMargin 14.
        ctx.text(
            &format!("{}", val.round() as i32),
            x + 14.0,
            stats_y + 37.0,
            30.0,
            true,
            col(C_WHITE, 1.0),
        );
        // Icon chip (StatCard.qml): 28px circle, topMargin 11,
        // rightMargin 10, fill a=0.16, border a=0.30.
        let chip_cx = x + card_w - 24.0;
        let chip_cy = stats_y + 25.0;
        ctx.fill_circle(chip_cx, chip_cy, 14.0, col(*icon_rgb, 0.16));
        ctx.stroke_circle(chip_cx, chip_cy, 14.0, col(*icon_rgb, 0.30), 1.0);
        match i {
            0 => draw_flame(ctx, chip_cx, chip_cy),
            1 => draw_trophy(ctx, chip_cx, chip_cy, 15.0, col(*icon_rgb, 1.0)),
            // Painter check (the U+2713 glyph is tofu in Segoe UI).
            _ => draw_state_mark(ctx, chip_cx, chip_cy, 11.0, 0, col(*icon_rgb, 1.0)),
        }
        // Labels: 11px, leftMargin 14, block bottom-anchored (bottomMargin 11).
        ctx.text(
            l1,
            x + 14.0,
            stats_y + stats_h - 24.0,
            11.0,
            false,
            col(C_WHITE, 0.9),
        );
        ctx.text(
            l2,
            x + 14.0,
            stats_y + stats_h - 13.0,
            11.0,
            false,
            col(C_WHITE, 0.9),
        );
    }
}

fn with_alpha(c: Color, f: f32) -> Color {
    Color::from_rgba8(
        (c.red() * 255.0) as u8,
        (c.green() * 255.0) as u8,
        (c.blue() * 255.0) as u8,
        ((c.alpha() * f).clamp(0.0, 1.0) * 255.0) as u8,
    )
}

fn day_cell_colors(st: &str, hovered: bool, _clear: bool) -> (Color, Color, Color) {
    if st.is_empty() {
        let fill = col(C_WHITE, if hovered { 0.20 } else { 0.13 });
        let border = col(C_WHITE, 0.32);
        (fill, border, col(C_WHITE, 0.9))
    } else {
        let rgb = crystal_rgb(st);
        let fill = col(rgb, if hovered { 0.52 } else { 0.45 });
        let border = col(rgb, 0.68);
        (fill, border, col(C_WHITE, 1.0))
    }
}

/// Card title row used by insights cards: 13px medium title at left,
/// optional right-aligned label. `y` is the card top; margins 14 (QML).
fn ins_card_title(ctx: &mut Ctx, x: f32, y: f32, w: f32, title: &str, right: Option<&str>) {
    ctx.text(title, x + 14.0, y + 25.0, 13.0, false, col(C_WHITE, 1.0));
    if let Some(r) = right {
        ctx.text_right(r, x + w - 14.0, y + 24.0, 10.0, false, col(C_WHITE, 0.9));
    }
}

fn draw_insights(ctx: &mut Ctx, p: &ViewParams) {
    // Layout mirrors plasmoid InsightsView.qml exactly: a single column
    // (x=20, w=348, spacing 18, top margin 20) inside a scroll viewport.
    // Total content height 1142px (see INS_CONTENT_H) vs a 538px viewport,
    // so the column scrolls (offset in p.scroll, applied by the caller
    // compositing in draw_widget).
    let all_time = p.insights_mode == 1;
    let s = compute_insights(p.marks, p.display_y, p.display_m0, p.today, all_time);
    let x0 = 20.0f32;
    let w = LOGICAL_W - 20.0 - 12.0; // 348, QML scroller margins L20/R12
    let mut y = 20.0 - p.scroll.clamp(0.0, INS_MAX_SCROLL);

    // ---- header: title left, segmented toggle top-right (150x32) ----
    ctx.text("Insights", x0, y + 25.0, 28.0, false, col(C_WHITE, 1.0));
    let tw = 150.0;
    let tx = x0 + w - tw;
    let ty = y;
    ctx.glass(tx, ty, tw, 32.0, 10.0, 0.20);
    let knob_x = tx + if p.insights_mode == 0 { 3.0 } else { 77.0 };
    let shadow = ctx.rr_path(knob_x, ty + 4.0, 68.0, 26.0, 9.0);
    ctx.fill(&shadow, col((0, 0, 0), 0.15));
    let knob = ctx.rr_path(knob_x, ty + 3.0, 68.0, 26.0, 9.0);
    ctx.fill(&knob, col(C_WHITE, 0.92));
    ctx.stroke(&knob, col(C_WHITE, 0.5), 1.0);
    for (i, label) in ["This month", "All time"].iter().enumerate() {
        let on = (i as u8) == p.insights_mode;
        let cx = tx + 3.0 + i as f32 * 72.0 + 36.0;
        ctx.text_cx(
            label,
            cx,
            ty + 20.5,
            11.0,
            on,
            if on {
                col((28, 28, 30), 1.0)
            } else {
                col(C_WHITE, 0.9)
            },
        );
        ctx.hit(
            tx + 3.0 + i as f32 * 72.0,
            ty + 3.0,
            72.0,
            26.0,
            Action::InsightsMode(i as u8),
        );
    }
    y += 32.0 + 18.0;

    // ---- 1. hero donut: LARGE, CENTERED in a 186px section (168 canvas) ----
    {
        let cx = x0 + w / 2.0;
        let cy = y + 93.0;
        let r = 72.0; // 168/2 - 12
        ctx.stroke_circle(cx, cy, r, col(C_WHITE, 0.12), 14.0);
        let reveal = p.anim.view_progress(1000, p.now);
        if s.total > 0 {
            let gap_deg = 0.045f32.to_degrees();
            let mut start = -90.0f32;
            for (count, rgb) in [(s.clean, C_MINT), (s.edge, C_AMBER), (s.relapse, C_CORAL)] {
                if count == 0 {
                    continue;
                }
                let frac = count as f32 / s.total as f32;
                let sweep = frac * 360.0 * reveal;
                if sweep > gap_deg {
                    ctx.stroke_arc(
                        cx,
                        cy,
                        r,
                        start + gap_deg / 2.0,
                        sweep - gap_deg,
                        col(rgb, 1.0),
                        14.0,
                    );
                }
                start += frac * 360.0;
            }
        }
        if s.total == 0 {
            // Honest empty state: "0% CLEAN" would read as a measured
            // failure on a fresh install with nothing logged yet.
            ctx.text_cx(
                "No days tracked yet",
                cx,
                cy + 2.0,
                12.0,
                false,
                col(C_WHITE, 0.95),
            );
            ctx.text_cx(
                "MARK A DAY TO BEGIN",
                cx,
                cy + 17.0,
                8.0,
                false,
                col(C_MUTED, 0.9),
            );
        } else {
            ctx.text_cx(
                &format!("{}%", s.pct),
                cx,
                cy + 8.0,
                36.0,
                true,
                col(C_WHITE, 1.0),
            );
            ctx.text_cx("CLEAN", cx, cy + 24.0, 10.0, false, col(C_WHITE, 0.9));
        }
    }
    y += 186.0 + 18.0;

    // ---- 2. weekly balance: full-width radar card (252px) ----
    {
        let card_h = 252.0;
        ctx.glass(x0, y, w, card_h, 20.0, 0.20);
        ins_card_title(ctx, x0, y, w, "Weekly balance", None);
        // legend right: dot + label for clean/edge/relapse
        let legend: [((u8, u8, u8), &str); 3] =
            [(C_MINT, "Clean"), (C_AMBER, "Edge"), (C_CORAL, "Relapse")];
        let mut lx_right = x0 + w - 14.0;
        for (rgb, label) in legend.iter().rev() {
            let lw = ctx.text_w(label, 10.0, false);
            let item_w = 6.0 + 4.0 + lw;
            lx_right -= item_w;
            ctx.fill_circle(lx_right + 3.0, y + 20.0, 3.0, col(*rgb, 1.0));
            ctx.text(
                label,
                lx_right + 10.0,
                y + 24.0,
                10.0,
                false,
                col(C_WHITE, 1.0),
            );
            lx_right -= 8.0;
        }
        // radar canvas: card inner area below the title row
        let can_top = y + 14.0 + 16.0 + 2.0;
        let can_bot = y + card_h - 14.0;
        let (cx, cy) = (x0 + w / 2.0, (can_top + can_bot) / 2.0);
        let r = ((w - 28.0).min(can_bot - can_top) / 2.0 - 24.0).max(8.0);
        let grow = p.anim.view_progress(1100, p.now);
        // web rings
        for (ri, f) in [0.25f32, 0.5, 0.75, 1.0].iter().enumerate() {
            let pts: Vec<(f32, f32)> = (0..7)
                .map(|i| {
                    let a = (-90.0 + i as f32 * 360.0 / 7.0).to_radians();
                    (cx + r * f * a.cos(), cy + r * f * a.sin())
                })
                .collect();
            let path = ctx.poly_path(&pts, true);
            let alpha = if ri == 3 { 0.20 } else { 0.12 };
            ctx.stroke(&path, col(C_WHITE, alpha), 1.0);
        }
        // spokes
        for i in 0..7 {
            let a = (-90.0 + i as f32 * 360.0 / 7.0).to_radians();
            ctx.line(
                cx,
                cy,
                cx + r * a.cos(),
                cy + r * a.sin(),
                col(C_WHITE, 0.15),
                1.0,
            );
        }
        // shared scale across all three series (QML radarMax = max of all)
        let max_v = s.radar_max.max(s.relapse_max).max(1) as f32;
        let draw_poly = |ctx: &mut Ctx,
                         vals: &[u32; 7],
                         stroke_rgb: (u8, u8, u8),
                         fill: (u8, u8, u8),
                         fill_a: f32| {
            let pts: Vec<(f32, f32)> = (0..7)
                .map(|i| {
                    let a = (-90.0 + i as f32 * 360.0 / 7.0).to_radians();
                    let v = ((vals[i] as f32 / max_v) * grow).min(1.0);
                    (cx + r * v * a.cos(), cy + r * v * a.sin())
                })
                .collect();
            let path = ctx.poly_path(&pts, true);
            ctx.fill(&path, col(fill, fill_a));
            ctx.stroke(&path, col(stroke_rgb, 1.0), 1.5);
        };
        // QML draw order: relapse, edge, clean (clean on top)
        draw_poly(ctx, &s.radar_relapse, C_CORAL, (255, 59, 59), 0.18);
        draw_poly(ctx, &s.radar_edge, C_AMBER, (255, 158, 10), 0.14);
        draw_poly(ctx, &s.radar_clean, C_MINT, (51, 199, 89), 0.22);
        // weekday initials at r+14
        for i in 0..7 {
            let a = (-90.0 + i as f32 * 360.0 / 7.0).to_radians();
            ctx.text_cx(
                WEEKDAY_LETTERS[i],
                cx + (r + 14.0) * a.cos(),
                cy + (r + 14.0) * a.sin() + 4.0,
                11.0,
                true,
                col(C_WHITE, 0.95),
            );
        }
    }
    y += 252.0 + 18.0;

    // ---- 3. relapse risk: weekday rows with horizontal red bars (184px) ----
    {
        let card_h = 184.0;
        ctx.glass(x0, y, w, card_h, 20.0, 0.20);
        let right = if all_time { "All time" } else { &s.heat_label };
        ins_card_title(ctx, x0, y, w, "Relapse risk", Some(right));
        let grow = p.anim.view_progress(820, p.now);
        let rows_top = y + 14.0 + 16.0 + 8.0;
        let rows_bot = y + card_h - 14.0;
        let pitch = (rows_bot - rows_top) / 7.0;
        let bar_x = x0 + 14.0 + 26.0 + 10.0;
        let bar_w = (x0 + w - 14.0 - 14.0) - bar_x;
        let day_names = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        for i in 0..7 {
            let cy = rows_top + pitch * i as f32 + pitch / 2.0;
            ctx.text(
                day_names[i],
                x0 + 14.0,
                cy + 3.5,
                10.0,
                false,
                col(C_WHITE, 0.9),
            );
            ctx.fill_rr(bar_x, cy - 3.0, bar_w, 6.0, 3.0, col(C_WHITE, 0.10));
            let frac = s.radar_relapse[i] as f32 / s.relapse_max.max(1) as f32;
            let fw = bar_w * frac * grow;
            if fw > 1.0 {
                ctx.fill_rr(bar_x, cy - 3.0, fw, 6.0, 3.0, col(C_CORAL, 1.0));
            }
            ctx.text_right(
                &s.radar_relapse[i].to_string(),
                x0 + w - 14.0,
                cy + 3.5,
                10.0,
                false,
                col(C_WHITE, 0.9),
            );
        }
    }
    y += 184.0 + 18.0;

    // ---- 4. streak momentum: green polyline + gradient fill (132px) ----
    {
        let card_h = 132.0;
        ctx.glass(x0, y, w, card_h, 20.0, 0.20);
        let right = if all_time {
            "Last 32 days"
        } else {
            &s.heat_label
        };
        ins_card_title(ctx, x0, y, w, "Streak momentum", Some(right));
        let plot_x0 = x0 + 14.0 + 10.0;
        let plot_x1 = x0 + w - 14.0 - 10.0;
        let plot_top = y + 14.0 + 16.0;
        let plot_bot = y + card_h - 14.0;
        let mid = (plot_top + plot_bot) / 2.0;
        // dashed zero baseline (4px dash, 5px gap)
        let mut gx = plot_x0;
        while gx < plot_x1 {
            ctx.line(
                gx,
                mid,
                (gx + 4.0).min(plot_x1),
                mid,
                col(C_WHITE, 0.12),
                1.0,
            );
            gx += 9.0;
        }
        let n = s.momentum.len();
        if n >= 2 {
            let reveal = p.anim.view_progress(1050, p.now);
            let shown = ((reveal * n as f32).ceil() as usize).clamp(1, n);
            if shown < 2 {
                // nothing to draw yet at reveal≈0 (avoids 1-point paths)
            } else {
                let pt = |i: usize| -> (f32, f32) {
                    let fx = plot_x0 + (plot_x1 - plot_x0) * (i as f32 / (n - 1) as f32);
                    let fy = mid - s.momentum[i] as f32 * (plot_bot - plot_top) * 0.34;
                    (fx, fy)
                };
                // gradient area fill under the line
                let mut fill_pts: Vec<(f32, f32)> = (0..shown).map(pt).collect();
                fill_pts.push((pt(shown - 1).0, plot_bot));
                fill_pts.push((pt(0).0, plot_bot));
                let fill_path = ctx.poly_path(&fill_pts, true);
                ctx.fill_grad_v(
                    &fill_path,
                    plot_x0,
                    plot_top,
                    plot_bot - plot_top,
                    &[(0.0, col(C_MINT, 0.28)), (1.0, col(C_MINT, 0.0))],
                );
                // polyline + dots
                let line_pts: Vec<(f32, f32)> = (0..shown).map(pt).collect();
                let line_path = ctx.poly_path(&line_pts, false);
                ctx.stroke(&line_path, col(C_MINT, 1.0), 2.5);
            }
        }
    }
    y += 132.0 + 18.0;

    // ---- 5. consistency map: 16-column heat grid (108px) ----
    {
        let card_h = 108.0;
        ctx.glass(x0, y, w, card_h, 20.0, 0.20);
        ins_card_title(ctx, x0, y, w, "Consistency map", Some(&s.heat_label));
        let gx0 = x0 + 14.0;
        let gy0 = y + 14.0 + 16.0 + 8.0;
        let cols = 16.0f32;
        let cell = ((w - 28.0 - 15.0 * 4.0) / cols).max(8.0);
        for (i, cell_data) in s.heat.iter().enumerate() {
            let cx0 = gx0 + (i % 16) as f32 * (cell + 4.0);
            let cy0 = gy0 + (i / 16) as f32 * (cell + 4.0);
            let (fill, border_a) = if cell_data.state.is_empty() {
                (col(C_WHITE, 0.12), 0.10)
            } else {
                (col(crystal_rgb(cell_data.state), 1.0), 0.18)
            };
            ctx.fill_rr(cx0, cy0, cell, cell, 5.0, fill);
            ctx.stroke_rr(cx0, cy0, cell, cell, 5.0, col(C_WHITE, border_a), 1.0);
        }
    }
    y += 108.0 + 18.0;

    // ---- 6. best run / vulnerability mini-cards (92px) ----
    {
        let card_h = 92.0;
        let card_w = (w - 10.0) / 2.0;
        let sub = if all_time { "all time" } else { "this month" };
        // best run
        ctx.glass(x0, y, card_w, card_h, 20.0, 0.20);
        ctx.text(
            "Best run",
            x0 + 14.0,
            y + 26.0,
            12.0,
            false,
            col(C_GREEN_BRIGHT, 1.0),
        );
        ctx.text(
            &s.best.to_string(),
            x0 + 14.0,
            y + 58.0,
            26.0,
            true,
            col(C_WHITE, 1.0),
        );
        ctx.text(sub, x0 + 14.0, y + 76.0, 11.0, false, col(C_WHITE, 0.9));
        // vulnerability
        let vx = x0 + card_w + 10.0;
        ctx.glass(vx, y, card_w, card_h, 20.0, 0.20);
        ctx.text(
            "Vulnerability",
            vx + 14.0,
            y + 26.0,
            12.0,
            false,
            col(C_CORAL, 1.0),
        );
        let vsize = if s.vulnerable.len() > 8 { 16.0 } else { 20.0 };
        ctx.text(
            &s.vulnerable,
            vx + 14.0,
            y + 56.0,
            vsize,
            true,
            col(C_WHITE, 1.0),
        );
        ctx.text(
            &format!("Highest risk \u{00B7} {sub}"),
            vx + 14.0,
            y + 76.0,
            11.0,
            false,
            col(C_WHITE, 0.9),
        );
    }
    let _ = y; // trailing 20px spacer lives in y_next (content height accounting above)
}

fn draw_milestones(ctx: &mut Ctx, p: &ViewParams) {
    let streak = p.displayed.0.max(0) as u32;
    let best = best_streak(p.marks);
    ctx.text("Milestones", PAD, 48.0, 26.0, false, col(C_WHITE, 1.0));

    // ---- ring + hexagon ----
    let cx = LOGICAL_W / 2.0;
    let cy = 172.0;
    // ONE ring: faint full track, progress arc same radius/width (below).
    // (No halo blob — it read as a solid circle behind the hexagon.)
    ctx.stroke_circle(cx, cy, 92.0, col(C_WHITE, 0.20), 7.0);
    // Streak goal is configurable (settings.json / --goal-days, default
    // 30); Core clamps it to 1..=3650, but guard the division anyway.
    let goal = p.goal_days.max(1);
    let pct = (streak as f32 / goal as f32).min(1.0);
    let sweep = p.anim.view_progress(1400, p.now) * pct * 359.9;
    ctx.stroke_arc(cx, cy, 92.0, -90.0, sweep, col(C_MINT, 1.0), 7.0);

    // hexagon (gradient-ish segmented stroke, white face) — settles in with a
    // small rotational spring on entry, unique to this widget.
    let hex_r = 66.0;
    let rot = -24.0 * (1.0 - ease_out_back(p.anim.p(p.anim.view_start, 1400, p.now)));
    let hex_pts: Vec<(f32, f32)> = (0..6)
        .map(|k| {
            let a = (-90.0 + rot + 60.0 * k as f32).to_radians();
            (cx + hex_r * a.cos(), cy + hex_r * a.sin())
        })
        .collect();
    // Saturated conical gradient fill (QML ConicalGradient on hexPts(66)):
    // #30d158 -> #0a84ff (0.35) -> #bf5af2 (0.7) -> #30d158, drawn as
    // 36 wedge triangles (center + subdivided hexagon edges) colored by
    // the segment's angle relative to the (rotating) top vertex.
    {
        // Orientation matched to the plasmoid reference (settled):
        // cyan at the TOP vertex, green at the RIGHT vertex, purple at
        // the bottom / bottom-left, blue at the LEFT vertex.
        let stops: [(f32, (u8, u8, u8)); 5] = [
            (0.0, (0x38, 0xb6, 0xff)),
            (0.25, (0x30, 0xd1, 0x58)),
            (0.5, (0xbf, 0x5a, 0xf2)),
            (0.75, (0x0a, 0x84, 0xff)),
            (1.0, (0x38, 0xb6, 0xff)),
        ];
        let color_at = |t: f32| -> (u8, u8, u8) {
            for w in stops.windows(2) {
                if t <= w[1].0 {
                    let f = (t - w[0].0) / (w[1].0 - w[0].0).max(0.001);
                    return lerp_color(w[0].1, w[1].1, f.clamp(0.0, 1.0));
                }
            }
            stops[stops.len() - 1].1
        };
        let subdiv = 6usize;
        for k in 0..6 {
            let a = hex_pts[k];
            let b = hex_pts[(k + 1) % 6];
            for j in 0..subdiv {
                let t0 = j as f32 / subdiv as f32;
                let t1 = (j + 1) as f32 / subdiv as f32;
                let p0 = (a.0 + (b.0 - a.0) * t0, a.1 + (b.1 - a.1) * t0);
                let p1 = (a.0 + (b.0 - a.0) * t1, a.1 + (b.1 - a.1) * t1);
                // angle of segment midpoint relative to top vertex (-90+rot)
                let mx = (p0.0 + p1.0) / 2.0 - cx;
                let my = (p0.1 + p1.1) / 2.0 - cy;
                let ang = my.atan2(mx).to_degrees();
                let mut rel = ang - (-90.0 + rot);
                while rel < 0.0 {
                    rel += 360.0;
                }
                while rel >= 360.0 {
                    rel -= 360.0;
                }
                let wedge = ctx.poly_path(&[(cx, cy), p0, p1], true);
                ctx.fill(&wedge, col(color_at(rel / 360.0), 1.0));
            }
        }
    }
    // frosted glass face: white alpha 0.35 inset hexagon (QML hexPts(62))
    let face_pts: Vec<(f32, f32)> = hex_pts
        .iter()
        .map(|&(hx, hy)| (cx + (hx - cx) * 62.0 / 66.0, cy + (hy - cy) * 62.0 / 66.0))
        .collect();
    let face = ctx.poly_path(&face_pts, true);
    ctx.fill(&face, col(C_WHITE, 0.35));
    // gradient rim strokes: each edge colored by its midpoint angle
    // on the same conical stops as the fill.
    {
        let stops: [(f32, (u8, u8, u8)); 5] = [
            (0.0, (0x38, 0xb6, 0xff)),
            (0.25, (0x30, 0xd1, 0x58)),
            (0.5, (0xbf, 0x5a, 0xf2)),
            (0.75, (0x0a, 0x84, 0xff)),
            (1.0, (0x38, 0xb6, 0xff)),
        ];
        let color_at = |t: f32| -> (u8, u8, u8) {
            for w in stops.windows(2) {
                if t <= w[1].0 {
                    let f = (t - w[0].0) / (w[1].0 - w[0].0).max(0.001);
                    return lerp_color(w[0].1, w[1].1, f.clamp(0.0, 1.0));
                }
            }
            stops[stops.len() - 1].1
        };
        for k in 0..6 {
            let a = hex_pts[k];
            let b = hex_pts[(k + 1) % 6];
            let cc = color_at((k as f32 + 0.5) / 6.0);
            ctx.line(a.0, a.1, b.0, b.1, col(cc, 1.0), 2.5);
        }
    }
    ctx.text_cx(
        &streak.to_string(),
        cx,
        cy + 14.0,
        48.0,
        true,
        col(C_WHITE, 1.0),
    );
    ctx.text_cx(
        "D A Y   S T R E A K",
        cx,
        cy + 32.0,
        9.0,
        false,
        col(C_WHITE, 0.75),
    );

    // Headline/sub thresholds mirror MilestonesView.qml (goal-relative).
    let headline = if streak >= goal {
        format!("{goal}+ Day Streak")
    } else {
        format!("{streak} Day Streak")
    };
    let almost_there = (goal as f32 * 2.0 / 3.0).round() as u32;
    let sub = if streak >= goal {
        "Legendary. You did it!"
    } else if streak >= almost_there {
        "Almost there\u{2026}"
    } else if streak > 0 {
        "You\u{2019}re on a roll!"
    } else {
        "Your streak starts today."
    };
    ctx.text_cx(&headline, cx, 310.0, 20.0, false, col(C_WHITE, 1.0));
    ctx.text_cx(sub, cx, 332.0, 13.0, false, col(C_MUTED, 0.95));

    // ---- rung cards (MilestonesView.qml formula: 7/14/21 scaled by
    // goal/30, then the goal itself, deduped for small goals) ----
    let mut rungs: Vec<u32> = Vec::new();
    for r in [
        ((goal as f32 * 7.0 / 30.0).round() as u32).max(1),
        ((goal as f32 * 14.0 / 30.0).round() as u32).max(1),
        ((goal as f32 * 21.0 / 30.0).round() as u32).max(1),
        goal,
    ] {
        if !rungs.contains(&r) {
            rungs.push(r);
        }
    }
    let card_w = (CONTENT_W - 7.0 * (rungs.len() as f32 - 1.0)) / rungs.len() as f32;
    let card_h = 60.0;
    let ry = 352.0;
    let elapsed_ms = p.now.duration_since(p.anim.view_start).as_millis() as f32;
    for (i, rung) in rungs.iter().enumerate() {
        let got = best >= *rung;
        let x = PAD + i as f32 * (card_w + 7.0);
        // entrance: stagger 200 + i*90 ms, 520ms out-back scale
        let pr = ((elapsed_ms - (200.0 + i as f32 * 90.0)) / 520.0).clamp(0.0, 1.0);
        let sc = 0.7 + 0.3 * ease_out_back(pr);
        let w = card_w * sc;
        let h = card_h * sc;
        let x0 = x + (card_w - w) / 2.0;
        let y0 = ry + (card_h - h) / 2.0;
        if got {
            ctx.glass_tint(x0, y0, w, h, 16.0, col(C_MINT, 0.30), 0.24);
            let path = ctx.rr_path(x0, y0, w, h, 16.0);
            ctx.stroke(&path, col(C_MINT, 0.55), 1.0);
        } else {
            ctx.glass(x0, y0, w, h, 16.0, 0.14);
        }
        let ccx = x + card_w / 2.0;
        if got {
            // Painter check (U+2713 glyph is tofu in Segoe UI / Windows).
            draw_state_mark(ctx, ccx, ry + 22.0, 13.0, 0, col(C_MINT, 1.0));
        } else {
            // tiny lock: shackle arc + body
            let ly = ry + 20.0;
            ctx.stroke_arc(ccx, ly - 2.0, 4.5, 180.0, 180.0, col(C_MUTED, 0.85), 1.6);
            ctx.fill_rr(ccx - 5.5, ly - 2.0, 11.0, 9.0, 2.0, col(C_MUTED, 0.45));
        }
        ctx.text_cx(
            &format!("{rung} days"),
            ccx,
            ry + 48.0,
            11.0,
            got,
            if got {
                col(C_MINT, 1.0)
            } else {
                col(C_MUTED, 0.9)
            },
        );
    }

    // ---- goal card ----
    let gy = 428.0;
    ctx.glass(PAD, gy, CONTENT_W, 80.0, 20.0, 0.22);
    ctx.text(
        "Your goal",
        PAD + 16.0,
        gy + 26.0,
        14.0,
        false,
        col(C_WHITE, 1.0),
    );
    ctx.text(
        &format!("Reach a {goal} day streak"),
        PAD + 16.0,
        gy + 44.0,
        12.0,
        false,
        col(C_MUTED, 0.9),
    );
    // value group right-aligned with a true 16px inset inside the card:
    // measure both parts so the "/ goal" suffix never clips past the edge.
    {
        let val = format!("{}", streak.min(goal));
        let suffix = format!("/ {goal}");
        let suf_w = ctx.text_w(&suffix, 12.0, false);
        let right_edge = PAD + CONTENT_W - 16.0;
        let suf_x = right_edge - suf_w;
        ctx.text_right(&val, suf_x - 4.0, gy + 36.0, 24.0, true, col(C_WHITE, 1.0));
        ctx.text(&suffix, suf_x, gy + 36.0, 12.0, false, col(C_WHITE, 0.9));
    }
    let bx = PAD + 16.0;
    let bw = CONTENT_W - 32.0;
    let by = gy + 80.0 - 19.0;
    ctx.fill_rr(bx, by, bw, 6.0, 3.0, col((51, 66, 102), 0.5));
    let grow = p.anim.view_progress(950, p.now);
    let fw = bw * pct * grow;
    if fw > 2.0 {
        let path = ctx.rr_path(bx, by, fw, 6.0, 3.0);
        ctx.fill_grad_h(
            &path,
            bx,
            by,
            fw,
            &[(0.0, col((0x2f, 0xbf, 0x88), 1.0)), (1.0, col(C_MINT, 1.0))],
        );
    }
}

fn draw_dock(ctx: &mut Ctx, p: &ViewParams) {
    let x = PAD - 6.0; // dock margins 14 in QML relative to card edges
    let y = DOCK_Y;
    let w = LOGICAL_W - 2.0 * x;
    let h = 52.0;
    // dock panel: crystal glass, hi=0.38 rim=1.3 dim=0.42 (main.qml).
    // QML order: white fill (inset 1, top 0.02+0.38*0.04) then dim over it.
    let dock_path = ctx.rr_path(x, y, w, h, 24.0);
    let dock_inner = ctx.rr_path(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 23.0);
    ctx.fill_grad_v(
        &dock_inner,
        x,
        y,
        h,
        &[
            (0.0, col(C_WHITE, 0.02 + 0.38 * 0.04)),
            (0.5, col(C_WHITE, 0.01)),
            (1.0, col(C_WHITE, 0.02)),
        ],
    );
    ctx.fill_grad_v(
        &dock_inner,
        x,
        y,
        h,
        &[
            (0.0, col((0, 0, 0), 0.42 * 0.55)),
            (1.0, col((0, 0, 0), 0.42)),
        ],
    );
    // dock sheen (hi=0.38: 0.095 -> 0.02 at 55% -> 0 over the top half)
    let dock_sheen = ctx.rr_path(x + 1.0, y + 1.0, w - 2.0, h * 0.5, 23.0);
    ctx.fill_grad_v(
        &dock_sheen,
        x,
        y,
        h * 0.5,
        &[
            (0.0, col(C_WHITE, 0.38 * 0.25)),
            (0.55, col(C_WHITE, 0.02)),
            (1.0, col(C_WHITE, 0.0)),
        ],
    );
    ctx.sweep_band(x, y, w, h, 0.9);
    ctx.stroke_grad_v(
        &dock_path,
        x,
        y,
        h,
        &[
            (0.0, col(C_WHITE, 0.68 * 1.3)),
            (0.4, col(C_WHITE, 0.30 * 1.3)),
            (1.0, col(C_WHITE, 0.18 * 1.3)),
        ],
        1.0,
    );
    let inner_w = w - 10.0;
    let pill_w = inner_w / 3.0;
    let frac = p.anim.tab_fraction(p.now, p.tab);
    let pill_x = x + 5.0 + frac * pill_w;
    // Raised white pill (iOS segmented style) with a soft fake shadow.
    let shadow = ctx.rr_path(pill_x, y + 6.5, pill_w, h - 10.0, 16.0);
    ctx.fill(&shadow, col((0, 0, 0), 0.10));
    let path = ctx.rr_path(pill_x, y + 5.0, pill_w, h - 10.0, 16.0);
    // active pill: white gradient 0.92 -> 0.78 left-to-right (plasmoid)
    ctx.fill_grad_h(
        &path,
        pill_x,
        y + 5.0,
        pill_w,
        &[(0.0, col(C_WHITE, 0.92)), (1.0, col(C_WHITE, 0.78))],
    );
    ctx.stroke(&path, col(C_WHITE, 0.45), 1.0);

    let labels = ["Calendar", "Insights", "Milestones"];
    for i in 0..3 {
        let sx = x + 5.0 + i as f32 * pill_w;
        let on = p.tab == i;
        let tc = if on {
            col((28, 28, 30), 1.0) // #1c1c1e on the white pill
        } else {
            col(C_WHITE, 0.92)
        };
        let cy = y + h / 2.0;
        // icon + label group, centered as a unit
        let label = labels[i];
        let tw = ctx.text_w(label, 12.0, false);
        let icon_w = 16.0;
        let total = icon_w + 6.0 + tw;
        let gx = sx + (pill_w - total) / 2.0;
        draw_tab_icon(ctx, i, gx, cy, tc);
        ctx.text(label, gx + icon_w + 6.0, cy + 4.5, 12.0, false, tc);
        ctx.hit(sx, y + 5.0, pill_w, h - 10.0, Action::Tab(i));
    }
}

/// Trophy drawn with paths (cup trapezoid + handle arcs + stem + base),
/// centered at (cx, cy); `size` is the overall icon height (~16 dock, ~11 chip).
fn draw_trophy(ctx: &mut Ctx, cx: f32, cy: f32, size: f32, c: Color) {
    let k = size / 16.0;
    // handles first (cup covers their inner ends)
    ctx.stroke_arc(cx - 5.6 * k, cy - 3.5 * k, 2.7 * k, 90.0, 180.0, c, 1.6 * k);
    ctx.stroke_arc(
        cx + 5.6 * k,
        cy - 3.5 * k,
        2.7 * k,
        -90.0,
        180.0,
        c,
        1.6 * k,
    );
    let cup = ctx.poly_path(
        &[
            (cx - 6.0 * k, cy - 7.0 * k),
            (cx + 6.0 * k, cy - 7.0 * k),
            (cx + 4.4 * k, cy + 2.0 * k),
            (cx - 4.4 * k, cy + 2.0 * k),
        ],
        true,
    );
    ctx.fill(&cup, c);
    ctx.line(
        cx - 6.0 * k,
        cy - 7.0 * k,
        cx + 6.0 * k,
        cy - 7.0 * k,
        c,
        1.2 * k,
    );
    ctx.fill_rr(cx - 1.0 * k, cy + 2.0 * k, 2.0 * k, 3.4 * k, 0.7 * k, c);
    ctx.fill_rr(cx - 3.6 * k, cy + 5.4 * k, 7.2 * k, 1.8 * k, 0.9 * k, c);
}

/// Flame drawn with bezier paths (teardrop + inner core), centered at (cx, cy).
fn draw_flame(ctx: &mut Ctx, cx: f32, cy: f32) {
    let teardrop = |ctx: &Ctx, tip_y: f32, bot_y: f32, half_w: f32| -> Path {
        let mut pb = PathBuilder::new();
        pb.move_to(ctx.v(cx), ctx.v(tip_y));
        pb.cubic_to(
            ctx.v(cx + half_w),
            ctx.v(cy - 0.5),
            ctx.v(cx + half_w * 0.85),
            ctx.v(bot_y),
            ctx.v(cx),
            ctx.v(bot_y + 0.5),
        );
        pb.cubic_to(
            ctx.v(cx - half_w * 0.85),
            ctx.v(bot_y),
            ctx.v(cx - half_w),
            ctx.v(cy - 0.5),
            ctx.v(cx),
            ctx.v(tip_y),
        );
        pb.close();
        pb.finish().expect("flame path")
    };
    let outer = teardrop(ctx, cy - 6.0, cy + 5.0, 5.0);
    ctx.fill(&outer, col((0xff, 0x9a, 0x4d), 1.0));
    let inner = teardrop(ctx, cy - 0.5, cy + 4.2, 2.4);
    ctx.fill(&inner, col((0xff, 0xd9, 0x59), 0.95));
}

fn draw_tab_icon(ctx: &mut Ctx, i: usize, x: f32, cy: f32, c: Color) {
    match i {
        0 => {
            // mini calendar: outline + header bar + dots
            ctx.stroke_rr(x + 1.0, cy - 7.0, 14.0, 14.0, 3.0, c, 1.6);
            ctx.line(x + 1.0, cy - 2.5, x + 15.0, cy - 2.5, c, 1.6);
            ctx.fill_circle(x + 5.0, cy + 2.5, 1.3, c);
            ctx.fill_circle(x + 11.0, cy + 2.5, 1.3, c);
        }
        1 => {
            // ascending bars
            let base = cy + 7.0;
            for (j, bh) in [6.0f32, 10.0, 14.0].iter().enumerate() {
                let bx = x + 1.5 + j as f32 * 5.0;
                ctx.fill_rr(bx, base - bh, 3.4, *bh, 1.2, c);
            }
        }
        _ => {
            // trophy (drawn paths, shared with the stat-card chip)
            draw_trophy(ctx, x + 8.0, cy, 16.0, c);
        }
    }
}
