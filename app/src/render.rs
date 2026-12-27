//! Software rendering of the whole widget with tiny-skia.
//! All coordinates are logical (380x620); a scale factor converts to device
//! pixels. Draw functions also emit HitRects for pointer handling.

use std::time::{Duration, Instant};

use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point, Shader,
    SpreadMode, Stroke, Transform,
};

use crate::model::{
    Action, HitRect, MONTH_NAMES, Marks, SimpleDate, WEEKDAY_LETTERS, best_streak,
    compute_insights, days_in_month, get_state,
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
    pub anim: &'a AnimState,
    pub hover: Option<(f64, f64)>,
    pub pressed: Option<(f64, f64)>,
    pub particles: &'a [Particle],
    pub now: Instant,
    /// (current streak, best streak, displayed-month clean) currently shown
    /// (interpolated by the caller during stat animations).
    pub displayed: (i32, i32, i32),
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
        let path = self.arc_path(cx, cy, r, a0, sweep);
        self.stroke(&path, c, w);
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
        pb.finish().expect("poly path")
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
    /// fill (top stop ~0.02+hi*0.04), legibility dim 0.08 (0.044 top -> 0.08),
    /// soft top sheen, specular rim and a faint bottom shade. `hi` is the
    /// sheen intensity passed by callers (typically 0.14..0.30).
    fn glass(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, hi: f32) {
        let path = self.rr_path(x, y, w, h, r);
        // legibility dimming behind the content
        self.fill_grad_v(
            &path,
            x,
            y,
            h,
            &[(0.0, col((0, 0, 0), 0.044)), (1.0, col((0, 0, 0), 0.08))],
        );
        // clear fill: barely-there white, the background carries through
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
        // soft top sheen pooling along the upper edge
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
            &[(0.0, col(C_WHITE, hi * 0.25)), (1.0, col(C_WHITE, 0.0))],
        );
        // faint bottom shading for thickness (static, no animation)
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
        // specular rim
        self.stroke_rr(x, y, w, h, r, col(C_WHITE, 0.28), 1.0);
    }
    fn glass_tint(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, tint: Color, hi: f32) {
        self.glass(x, y, w, h, r, hi);
        let path = self.rr_path(x + 1.0, y + 1.0, w - 2.0, h - 2.0, (r - 1.0).max(0.0));
        self.fill(&path, tint);
    }
}

const DOCK_Y: f32 = 554.0;
const PAD: f32 = 20.0;
const CONTENT_W: f32 = LOGICAL_W - 2.0 * PAD; // 340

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
    // ---- card background: crystal-clear Liquid Glass (plasmoid) ----
    // Transparent base (pixmap starts cleared) + legibility dim 0.47
    // (black gradient 0.26 top -> 0.47 bottom) + barely-there white fill,
    // top sheen, bottom shade and a bright specular rim.
    let card = ctx.rr_path(0.0, 0.0, LOGICAL_W, LOGICAL_H, 28.0);
    ctx.fill_grad_v(
        &card,
        0.0,
        0.0,
        LOGICAL_H,
        &[(0.0, col((0, 0, 0), 0.26)), (1.0, col((0, 0, 0), 0.47))],
    );
    let inner = ctx.rr_path(1.0, 1.0, LOGICAL_W - 2.0, LOGICAL_H - 2.0, 27.0);
    ctx.fill_grad_v(
        &inner,
        0.0,
        0.0,
        LOGICAL_H,
        &[
            (0.0, col(C_WHITE, 0.035)),
            (0.5, col(C_WHITE, 0.01)),
            (1.0, col(C_WHITE, 0.02)),
        ],
    );
    // top sheen: white alpha ~30/255 -> 0 over the top 45%
    let sheen = ctx.rr_path(1.0, 1.0, LOGICAL_W - 2.0, LOGICAL_H * 0.45, 27.0);
    ctx.fill_grad_v(
        &sheen,
        0.0,
        0.0,
        LOGICAL_H * 0.45,
        &[(0.0, col(C_WHITE, 30.0 / 255.0)), (1.0, col(C_WHITE, 0.0))],
    );
    // faint bottom shading (static)
    let shade = ctx.rr_path(1.0, LOGICAL_H - 32.0, LOGICAL_W - 2.0, 31.0, 27.0);
    ctx.fill_grad_v(
        &shade,
        0.0,
        LOGICAL_H - 32.0,
        31.0,
        &[(0.0, col((0, 0, 0), 0.0)), (1.0, col((0, 0, 0), 0.05))],
    );
    // specular rim (static alpha 0.5; top edge brighter)
    ctx.stroke_rr(
        0.0,
        0.0,
        LOGICAL_W,
        LOGICAL_H,
        28.0,
        col(C_WHITE, 0.5),
        1.0,
    );
    ctx.line(30.0, 1.0, LOGICAL_W - 30.0, 1.0, col(C_WHITE, 0.85), 1.5);

    match p.tab {
        0 => draw_calendar(&mut ctx, p),
        1 => draw_insights(&mut ctx, p),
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
    let handle = rr(-ferrule_w * 0.5, half, -handle_w / 2.0, handle_w / 2.0, handle_w / 2.0);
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
    draw_brush(ctx, cx, cy, 26.0, fill);
}

fn round_button(ctx: &mut Ctx, cx: f32, cy: f32, d: f32, glyph: &str, active: bool) {
    let x = cx - d / 2.0;
    let y = cy - d / 2.0;
    if active {
        ctx.glass_tint(x, y, d, d, d / 2.0, col(C_MINT, 0.16), 0.2);
        let path = ctx.rr_path(x, y, d, d, d / 2.0);
        ctx.stroke(&path, col(C_MINT, 0.55), 1.0);
        ctx.text_cx(glyph, cx, cy + 6.5, 17.0, false, col(C_MINT, 1.0));
    } else {
        ctx.glass(x, y, d, d, d / 2.0, 0.18);
        ctx.text_cx(glyph, cx, cy + 6.5, 17.0, false, col(C_MUTED, 0.9));
    }
}

fn draw_calendar(ctx: &mut Ctx, p: &ViewParams) {
    let (slide_dx, slide_a) = p.anim.month_slide(p.now);
    let viewing_current = p.display_y == p.today.y && p.display_m0 == p.today.m0;

    // ---- header ----
    ctx.text(
        MONTH_NAMES[p.display_m0 as usize],
        PAD + slide_dx,
        50.0,
        28.0,
        true,
        col(C_WHITE, slide_a),
    );
    ctx.text(
        &p.display_y.to_string(),
        PAD + slide_dx,
        68.0,
        13.0,
        false,
        col(C_MUTED, 0.95 * slide_a),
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
            true,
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
    round_button(ctx, prev_cx, cy, bd, "\u{2039}", false);
    ctx.hit(prev_cx - bd / 2.0, cy - bd / 2.0, bd, bd, Action::PrevMonth);
    round_button(ctx, next_cx, cy, bd, "\u{203A}", false);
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
            col(C_MUTED, 0.9),
        );
    }

    // ---- day grid ----
    let week_h = 44.0;
    let stats_h = 64.0;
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
        // glass sheen over the top of the cell
        let sheen_h = h * 0.55;
        let sheen_path = ctx.rr_path(
            x0 + 1.0,
            y0 + 1.0,
            (w - 2.0).max(1.0),
            sheen_h.max(1.0),
            11.0,
        );
        let hi_a = if st.is_empty() { 0.20 } else { 0.35 } * appear_a;
        ctx.fill_grad_v(
            &sheen_path,
            x0,
            y0,
            sheen_h,
            &[(0.0, col(C_WHITE, hi_a)), (1.0, col(C_WHITE, 0.0))],
        );
        if is_today {
            ctx.stroke_rr(
                x0 - 1.5,
                y0 - 1.5,
                w + 3.0,
                h + 3.0,
                13.5,
                col((0, 0, 0), 0.15 * appear_a),
                1.0,
            );
        }
        ctx.stroke_rr(
            x0,
            y0,
            w,
            h,
            12.0,
            with_alpha(border_c, appear_a),
            if is_today { 1.5 } else { 1.0 },
        );
        if is_today {
            ctx.stroke_rr(x0, y0, w, h, 12.0, col(C_WHITE, appear_a), 1.5);
        }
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
            let mark = match st {
                "clean" => "\u{2713}",
                "edge" => "\u{2212}",
                _ => "\u{2717}",
            };
            ctx.text_cx(
                mark,
                cell_cx,
                y0 + h - 2.0,
                8.0,
                false,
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
        col(C_MUTED, 0.95),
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
        let dsz = if is_today { 26.0 } else { dot_d };
        let fill = if st.is_empty() {
            // inactive dark chip (plasmoid), today is a white chip
            if is_today {
                col(C_WHITE, 0.30)
            } else {
                col((0, 0, 0), 0.20)
            }
        } else {
            col(crystal_rgb(st), 1.0)
        };
        ctx.fill_circle(cx, cy, dsz / 2.0, fill);
        ctx.stroke_circle(
            cx,
            cy,
            dsz / 2.0,
            if is_today {
                col(C_WHITE, 1.0)
            } else {
                col(C_WHITE, 0.32)
            },
            if is_today { 2.0 } else { 0.75 },
        );
        let tc = col(C_WHITE, 1.0);
        ctx.text_cx(WEEKDAY_LETTERS[i as usize], cx, cy + 3.5, 10.0, true, tc);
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
    let cards: [(f32, &str, (u8, u8, u8), &str, &str); 3] = [
        (
            cur as f32,
            "\u{25CF}",
            (0xff, 0x9a, 0x4d),
            "Current",
            "streak",
        ),
        (best as f32, "\u{2605}", C_AMBER, "Best", "streak"),
        (mon as f32, "\u{2713}", C_MINT, "Clean days", &month_label2),
    ];
    for (i, (val, icon, icon_rgb, l1, l2)) in cards.iter().enumerate() {
        let x = PAD + i as f32 * (card_w + 8.0);
        ctx.glass(x, stats_y, card_w, stats_h, 20.0, 0.24);
        ctx.text(
            &format!("{}", val.round() as i32),
            x + 12.0,
            stats_y + 31.0,
            24.0,
            true,
            col(C_WHITE, 1.0),
        );
        // tinted icon chip (Apple-style)
        let chip_cx = x + card_w - 20.0;
        let chip_cy = stats_y + 17.0;
        ctx.fill_circle(chip_cx, chip_cy, 10.0, col(*icon_rgb, 0.20));
        ctx.text_cx(
            icon,
            chip_cx,
            chip_cy + 4.5,
            12.0,
            true,
            col(*icon_rgb, 1.0),
        );
        ctx.text(l1, x + 12.0, stats_y + 47.0, 9.5, false, col(C_MUTED, 0.9));
        ctx.text(l2, x + 12.0, stats_y + 59.0, 9.5, false, col(C_MUTED, 0.9));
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

fn section_title(ctx: &mut Ctx, x: f32, y: f32, title: &str, right: Option<&str>) {
    ctx.text(title, x, y + 13.0, 13.0, true, col(C_WHITE, 0.92));
    if let Some(r) = right {
        ctx.text_right(
            r,
            LOGICAL_W - PAD - 14.0,
            y + 12.0,
            10.0,
            false,
            col(C_MUTED, 0.8),
        );
    }
}

fn draw_insights(ctx: &mut Ctx, p: &ViewParams) {
    let all_time = p.insights_mode == 1;
    let s = compute_insights(p.marks, p.display_y, p.display_m0, p.today, all_time);

    // header + mode toggle
    ctx.text("Insights", PAD, 44.0, 26.0, true, col(C_WHITE, 1.0));
    let tw = 186.0;
    let tx = LOGICAL_W - PAD - tw;
    let ty = 16.0;
    ctx.glass(tx, ty, tw, 34.0, 12.0, 0.2);
    let seg_w = (tw - 6.0) / 2.0;
    for (i, label) in ["This month", "All time"].iter().enumerate() {
        let sx = tx + 3.0 + i as f32 * seg_w;
        let on = (i as u8) == p.insights_mode;
        if on {
            // iOS segmented control: raised white pill on a translucent track.
            let shadow = ctx.rr_path(sx, ty + 4.0, seg_w, 29.0, 9.0);
            ctx.fill(&shadow, col((0, 0, 0), 0.30));
            let path = ctx.rr_path(sx, ty + 2.5, seg_w, 29.0, 9.0);
            ctx.fill(&path, col(C_WHITE, 0.95));
        }
        ctx.text_cx(
            label,
            sx + seg_w / 2.0,
            ty + 21.5,
            11.5,
            on,
            if on {
                col((28, 28, 30), 1.0)
            } else {
                col(C_MUTED, 0.9)
            },
        );
        ctx.hit(sx, ty + 2.5, seg_w, 29.0, Action::InsightsMode(i as u8));
    }

    let mut y = 62.0;
    // ---- donut + legend ----
    let donut_h = 100.0;
    ctx.glass(PAD, y, CONTENT_W, donut_h, 22.0, 0.22);
    let ccx = PAD + 62.0;
    let ccy = y + donut_h / 2.0;
    let rad = 40.0;
    ctx.stroke_circle(ccx, ccy, rad, col(C_WHITE, 0.15), 13.0);
    let reveal = p.anim.view_progress(1000, p.now);
    if s.total > 0 {
        let mut ang = -90.0f32;
        for (count, rgb) in [(s.clean, C_MINT), (s.edge, C_AMBER), (s.relapse, C_CORAL)] {
            if count == 0 {
                continue;
            }
            let sweep = (count as f32 / s.total as f32) * 360.0 * reveal;
            let gap = if sweep > 4.0 { 2.0 } else { 0.0 };
            ctx.stroke_arc(
                ccx,
                ccy,
                rad,
                ang + gap / 2.0,
                (sweep - gap).max(0.0),
                col(rgb, 1.0),
                13.0,
            );
            ang += (count as f32 / s.total as f32) * 360.0 * reveal;
        }
    }
    ctx.text_cx(
        &format!("{}%", s.pct),
        ccx,
        ccy + 3.0,
        21.0,
        true,
        col(C_WHITE, 1.0),
    );
    ctx.text_cx("clean", ccx, ccy + 17.0, 9.0, false, col(C_MUTED, 0.85));
    // legend
    let lx = PAD + 122.0;
    let rows: [((u8, u8, u8), &str, u32); 3] = [
        (C_MINT, "Clean", s.clean),
        (C_AMBER, "Edge", s.edge),
        (C_CORAL, "Relapse", s.relapse),
    ];
    for (i, (rgb, label, count)) in rows.iter().enumerate() {
        let ry = y + 22.0 + i as f32 * 26.0;
        ctx.fill_circle(lx + 6.0, ry + 5.0, 5.0, col(*rgb, 1.0));
        ctx.text(label, lx + 20.0, ry + 10.0, 12.0, false, col(C_WHITE, 0.95));
        ctx.text_right(
            &count.to_string(),
            LOGICAL_W - PAD - 14.0,
            ry + 10.0,
            13.0,
            true,
            col(C_WHITE, 1.0),
        );
    }
    ctx.text(
        &format!("{} logged", s.total),
        lx + 20.0,
        y + donut_h - 9.0,
        10.0,
        false,
        col(C_MUTED, 0.8),
    );
    y += donut_h + 10.0;

    // ---- weekly balance + radar ----
    let row2_h = 116.0;
    let pw = (CONTENT_W - 10.0) / 2.0;
    // left: weekly balance
    ctx.glass(PAD, y, pw, row2_h, 20.0, 0.2);
    ctx.text(
        "Weekly balance",
        PAD + 12.0,
        y + 20.0,
        13.0,
        true,
        col(C_WHITE, 0.92),
    );
    let bars_reveal = p.anim.view_progress(820, p.now);
    let bar_w_max = pw - 12.0 - 16.0 - 10.0;
    for i in 0..7 {
        let ry = y + 29.0 + i as f32 * 11.8;
        ctx.text(
            WEEKDAY_LETTERS[i],
            PAD + 12.0,
            ry + 8.0,
            9.5,
            false,
            col(C_MUTED, 0.9),
        );
        let bx = PAD + 12.0 + 14.0;
        ctx.fill_rr(bx, ry + 0.8, bar_w_max, 4.2, 2.1, col(C_WHITE, 0.12));
        ctx.fill_rr(bx, ry + 5.6, bar_w_max, 4.2, 2.1, col(C_WHITE, 0.12));
        let cw = (s.radar_clean[i] as f32 / s.radar_max as f32) * bar_w_max * bars_reveal;
        let rw = (s.radar_relapse[i] as f32 / s.radar_max as f32) * bar_w_max * bars_reveal;
        if cw > 1.0 {
            ctx.fill_rr(bx, ry + 0.8, cw, 4.2, 2.1, col(C_MINT, 1.0));
        }
        if rw > 1.0 {
            ctx.fill_rr(bx, ry + 5.6, rw, 4.2, 2.1, col(C_CORAL, 1.0));
        }
    }
    // right: relapse-risk radar
    let rx = PAD + pw + 10.0;
    ctx.glass(rx, y, pw, row2_h, 20.0, 0.2);
    ctx.text(
        "Relapse risk",
        rx + 12.0,
        y + 20.0,
        13.0,
        true,
        col(C_WHITE, 0.92),
    );
    ctx.text_right(
        if all_time { "All time" } else { &s.heat_label },
        rx + pw - 12.0,
        y + 20.0,
        9.0,
        false,
        col(C_MUTED, 0.75),
    );
    let rcx = rx + pw / 2.0;
    let rcy = y + 69.0;
    let rr_max = 33.0f32;
    let grow = p.anim.view_progress(1100, p.now);
    for f in [0.33f32, 0.66, 1.0] {
        let pts: Vec<(f32, f32)> = (0..7)
            .map(|i| {
                let a = (-90.0 + i as f32 * 360.0 / 7.0).to_radians();
                (rcx + rr_max * f * a.cos(), rcy + rr_max * f * a.sin())
            })
            .collect();
        let path = ctx.poly_path(&pts, true);
        ctx.stroke(&path, col(C_WHITE, 0.15), 1.0);
    }
    let radar_pts = |vals: &[u32; 7]| -> Vec<(f32, f32)> {
        (0..7)
            .map(|i| {
                let a = (-90.0 + i as f32 * 360.0 / 7.0).to_radians();
                let v = (vals[i] as f32 / s.relapse_max.max(1) as f32) * grow;
                (rcx + rr_max * v * a.cos(), rcy + rr_max * v * a.sin())
            })
            .collect()
    };
    let clean_pts = radar_pts(&s.radar_clean);
    let path = ctx.poly_path(&clean_pts, true);
    ctx.fill(&path, col(C_MINT, 0.20));
    ctx.stroke(&path, col(C_MINT, 0.8), 1.25);
    let rel_pts = radar_pts(&s.radar_relapse);
    let path = ctx.poly_path(&rel_pts, true);
    ctx.fill(&path, col(C_CORAL, 0.28));
    ctx.stroke(&path, col(C_CORAL, 0.95), 1.5);
    for i in 0..7 {
        let a = (-90.0 + i as f32 * 360.0 / 7.0).to_radians();
        let lx2 = rcx + (rr_max + 9.0) * a.cos();
        let ly2 = rcy + (rr_max + 9.0) * a.sin();
        ctx.text_cx(
            WEEKDAY_LETTERS[i],
            lx2,
            ly2 + 3.5,
            9.0,
            false,
            col(C_MUTED, 0.85),
        );
    }
    y += row2_h + 10.0;

    // ---- streak momentum ----
    let mom_h = 64.0;
    ctx.glass(PAD, y, CONTENT_W, mom_h, 20.0, 0.2);
    section_title(
        ctx,
        PAD + 14.0,
        y + 6.0,
        "Streak momentum",
        Some(if all_time {
            "Last 32 days"
        } else {
            &s.heat_label
        }),
    );
    let plot_x0 = PAD + 14.0;
    let plot_x1 = LOGICAL_W - PAD - 14.0;
    let plot_top = y + 26.0;
    let plot_bot = y + mom_h - 8.0;
    let mid = (plot_top + plot_bot) / 2.0;
    ctx.line(plot_x0, mid, plot_x1, mid, col(C_WHITE, 0.14), 1.0);
    let n = s.momentum.len().max(1);
    let shown = ((p.anim.view_progress(1050, p.now) * n as f32).ceil() as usize).clamp(1, n);
    let mut prev: Option<(f32, f32)> = None;
    for i in 0..shown.min(s.momentum.len()) {
        let fx = plot_x0 + (plot_x1 - plot_x0) * (i as f32 / (n - 1).max(1) as f32);
        let fy = mid - s.momentum[i] as f32 * (plot_bot - plot_top) / 2.0;
        if let Some((px, py)) = prev {
            ctx.line(px, py, fx, fy, col(C_WHITE, 0.55), 1.5);
        }
        let c = match s.momentum[i] {
            1 => col(C_MINT, 1.0),
            -1 => col(C_CORAL, 1.0),
            _ => col(C_MUTED, 0.5),
        };
        ctx.fill_circle(fx, fy, 2.6, c);
        prev = Some((fx, fy));
    }
    y += mom_h + 10.0;

    // ---- consistency map ----
    let heat_h = 92.0;
    ctx.glass(PAD, y, CONTENT_W, heat_h, 20.0, 0.2);
    section_title(
        ctx,
        PAD + 14.0,
        y + 6.0,
        "Consistency map",
        Some(&s.heat_label),
    );
    let cols = if all_time { 8usize } else { 7usize };
    let rows = s.heat.len().div_ceil(cols).max(1);
    let gap = 3.0;
    let cw = (CONTENT_W - 28.0 - gap * (cols as f32 - 1.0)) / cols as f32;
    // Fit all rows inside the panel (below the title, above the bottom edge).
    let avail_h = heat_h - 26.0 - 8.0;
    let ch = ((avail_h - gap * (rows as f32 - 1.0)) / rows as f32).clamp(6.0, 13.0);
    let hy = y + 26.0;
    for (i, cell) in s.heat.iter().enumerate() {
        let cx0 = PAD + 14.0 + (i % cols) as f32 * (cw + gap);
        let cy0 = hy + (i / cols) as f32 * (ch + gap);
        let fill = if cell.state.is_empty() {
            col(C_WHITE, 0.07)
        } else {
            col(crystal_rgb(cell.state), 0.85)
        };
        ctx.fill_rr(cx0, cy0, cw, ch, 3.5, fill);
    }
    y += heat_h + 10.0;

    // ---- best run / vulnerability cards ----
    let card_w = (CONTENT_W - 8.0) / 2.0;
    let card_h = 64.0;
    let sub_mode = if all_time { "all time" } else { "this month" };
    // best run / vulnerability — stacked label → value → caption, left-aligned.
    // The caption sits under the value (never beside it), so no value length
    // can ever collide with it.
    ctx.glass(PAD, y, card_w, card_h, 18.0, 0.22);
    ctx.text(
        "Best run",
        PAD + 14.0,
        y + 19.0,
        12.0,
        true,
        col(C_MINT, 1.0),
    );
    ctx.text(
        &format!("{} days", s.best),
        PAD + 14.0,
        y + 42.0,
        20.0,
        true,
        col(C_WHITE, 1.0),
    );
    ctx.text(
        sub_mode,
        PAD + 14.0,
        y + 56.0,
        10.0,
        false,
        col(C_MUTED, 0.7),
    );
    // vulnerability
    let vx = PAD + card_w + 8.0;
    ctx.glass(vx, y, card_w, card_h, 18.0, 0.22);
    ctx.text(
        "Vulnerability",
        vx + 14.0,
        y + 19.0,
        12.0,
        true,
        col(C_CORAL, 1.0),
    );
    let vsize = if s.vulnerable.len() > 6 { 17.0 } else { 20.0 };
    ctx.text(
        &s.vulnerable,
        vx + 14.0,
        y + 42.0,
        vsize,
        true,
        col(C_WHITE, 1.0),
    );
    ctx.text(
        "Highest risk",
        vx + 14.0,
        y + 56.0,
        10.0,
        false,
        col(C_MUTED, 0.7),
    );
}

fn draw_milestones(ctx: &mut Ctx, p: &ViewParams) {
    let streak = p.displayed.0.max(0) as u32;
    let best = best_streak(p.marks);
    ctx.text("Milestones", PAD, 48.0, 26.0, true, col(C_WHITE, 1.0));

    // ---- ring + hexagon ----
    let cx = LOGICAL_W / 2.0;
    let cy = 172.0;
    // soft glow blob behind ring when streak is going
    ctx.fill_circle(
        cx,
        cy,
        104.0,
        col(C_MINT, if streak >= 3 { 0.07 } else { 0.03 }),
    );
    ctx.stroke_circle(cx, cy, 92.0, col(C_WHITE, 0.09), 7.0);
    let pct = (streak as f32 / 30.0).min(1.0);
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
    let face = ctx.poly_path(&hex_pts, true);
    ctx.fill(&face, col(C_WHITE, 0.35));
    let grad_stops: [(u8, u8, u8); 3] = [C_MINT, (0x4a, 0x8c, 0xff), (0xb0, 0x6b, 0xff)];
    for k in 0..6 {
        let a = hex_pts[k];
        let b = hex_pts[(k + 1) % 6];
        let t = k as f32 / 5.0;
        let c1 = t * 2.0;
        let seg = if c1 < 1.0 {
            lerp_color(grad_stops[0], grad_stops[1], c1)
        } else {
            lerp_color(grad_stops[1], grad_stops[2], c1 - 1.0)
        };
        // weight vertex colours around the loop back toward mint
        let cc = if k == 5 {
            lerp_color(grad_stops[2], grad_stops[0], 0.5)
        } else {
            seg
        };
        ctx.line(a.0, a.1, b.0, b.1, col(cc, 1.0), 2.5);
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

    let headline = if streak >= 30 {
        "30+ Day Streak".to_string()
    } else {
        format!("{streak} Day Streak")
    };
    let sub = if streak >= 30 {
        "Legendary. You did it!"
    } else if streak >= 20 {
        "Almost there\u{2026}"
    } else if streak > 0 {
        "You\u{2019}re on a roll!"
    } else {
        "Your streak starts today."
    };
    ctx.text_cx(&headline, cx, 310.0, 20.0, true, col(C_WHITE, 1.0));
    ctx.text_cx(sub, cx, 332.0, 13.0, false, col(C_MUTED, 0.95));

    // ---- rung cards 7 / 14 / 21 / 30 ----
    let rungs = [7u32, 14, 21, 30];
    let card_w = (CONTENT_W - 7.0 * 3.0) / 4.0;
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
            ctx.glass_tint(x0, y0, w, h, 16.0, col(C_MINT, 0.14), 0.24);
            let path = ctx.rr_path(x0, y0, w, h, 16.0);
            ctx.stroke(&path, col(C_MINT, 0.55), 1.0);
        } else {
            ctx.glass(x0, y0, w, h, 16.0, 0.14);
        }
        let ccx = x + card_w / 2.0;
        if got {
            ctx.text_cx("\u{2713}", ccx, ry + 28.0, 16.0, true, col(C_MINT, 1.0));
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
        true,
        col(C_WHITE, 1.0),
    );
    ctx.text(
        "Reach a 30 day streak",
        PAD + 16.0,
        gy + 44.0,
        12.0,
        false,
        col(C_MUTED, 0.9),
    );
    ctx.text_right(
        &format!("{}", streak.min(30)),
        LOGICAL_W - PAD - 44.0,
        gy + 36.0,
        24.0,
        true,
        col(C_WHITE, 1.0),
    );
    ctx.text(
        "/ 30",
        LOGICAL_W - PAD - 16.0,
        gy + 36.0,
        12.0,
        false,
        col(C_MUTED, 0.9),
    );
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
    // dock panel: crystal glass with dim 0.42 (0.23 top -> 0.42 bottom)
    let dock_path = ctx.rr_path(x, y, w, h, 24.0);
    ctx.fill_grad_v(
        &dock_path,
        x,
        y,
        h,
        &[(0.0, col((0, 0, 0), 0.23)), (1.0, col((0, 0, 0), 0.42))],
    );
    let dock_inner = ctx.rr_path(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 23.0);
    ctx.fill_grad_v(
        &dock_inner,
        x,
        y,
        h,
        &[
            (0.0, col(C_WHITE, 0.032)),
            (0.5, col(C_WHITE, 0.01)),
            (1.0, col(C_WHITE, 0.02)),
        ],
    );
    ctx.stroke_rr(x, y, w, h, 24.0, col(C_WHITE, 0.5), 1.0);
    let inner_w = w - 10.0;
    let pill_w = inner_w / 3.0;
    let frac = p.anim.tab_fraction(p.now, p.tab);
    let pill_x = x + 5.0 + frac * pill_w;
    // Raised white pill (iOS segmented style) with a soft fake shadow.
    let shadow = ctx.rr_path(pill_x, y + 7.0, pill_w, h - 10.0, 16.0);
    ctx.fill(&shadow, col((0, 0, 0), 0.35));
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
            // star
            let cx = x + 8.0;
            let r_out = 8.0;
            let r_in = 3.4;
            let mut pts = Vec::new();
            for k in 0..10 {
                let a = (-90.0 + k as f32 * 36.0).to_radians();
                let r = if k % 2 == 0 { r_out } else { r_in };
                pts.push((cx + r * a.cos(), cy + r * a.sin()));
            }
            let path = ctx.poly_path(&pts, true);
            ctx.fill(&path, c);
        }
    }
}
