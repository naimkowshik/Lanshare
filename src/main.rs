#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod server;

use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicU64, AtomicU8, Ordering},
        Arc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use eframe::egui::{
    self, epaint::Mesh, epaint::Shadow, epaint::Vertex, pos2, vec2, Align2, Color32, CursorIcon, FontData, FontDefinitions,
    FontFamily, FontId, Id, Margin, Pos2, Rect, RichText, Sense, Shape, Stroke, TextureHandle, Vec2,
};
use qrcode::QrCode;
use server::AppState;

const PORT: u16 = 8080;

// ───────────────────────── shadcn/ui "zinc" tokens ─────────────────────────

#[derive(Clone, Copy)]
struct Pal {
    dark: bool,
    bg: Color32,
    fg: Color32,
    card: Color32,
    muted: Color32,
    muted_fg: Color32,
    border: Color32,
    primary: Color32,
    primary_fg: Color32,
    secondary: Color32,
    accent: Color32,
    destructive: Color32,
    danger_text: Color32,
    ok: Color32,
    ring: Color32,
    ring_soft: Color32,
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}
fn hex(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

impl Pal {
    fn new(dark: bool) -> Self {
        if dark {
            Pal {
                dark,
                bg: hex(0x09090b),
                fg: hex(0xfafafa),
                card: hex(0x09090b),
                muted: hex(0x27272a),
                muted_fg: hex(0xa1a1aa),
                border: hex(0x27272a),
                primary: hex(0x6366f1),
                primary_fg: hex(0xffffff),
                secondary: hex(0x27272a),
                accent: hex(0x27272a),
                destructive: hex(0xb91c1c),
                danger_text: hex(0xf87171),
                ok: hex(0x22c55e),
                ring: hex(0x818cf8),
                ring_soft: rgba(129, 140, 248, 80),
            }
        } else {
            Pal {
                dark,
                bg: hex(0xffffff),
                fg: hex(0x09090b),
                card: hex(0xffffff),
                muted: hex(0xf4f4f5),
                muted_fg: hex(0x71717a),
                border: hex(0xe4e4e7),
                primary: hex(0x4f46e5),
                primary_fg: hex(0xffffff),
                secondary: hex(0xf4f4f5),
                accent: hex(0xf4f4f5),
                destructive: hex(0xef4444),
                danger_text: hex(0xef4444),
                ok: hex(0x16a34a),
                ring: hex(0x6366f1),
                ring_soft: rgba(99, 102, 241, 80),
            }
        }
    }
}

// ───────────────────────── helpers ─────────────────────────

/// Light brand tone used for icons on dark backgrounds.
fn brand_l(pal: Pal) -> Color32 {
    if pal.dark { mix(pal.primary, hex(0xffffff), 0.45) } else { pal.primary }
}
/// (icon/text colour, soft background) for a colour tile.
fn tint(pal: Pal, h: u32) -> (Color32, Color32) {
    let base = hex(h);
    if pal.dark { (base, fade(base, 0.16)) } else { (mix(base, hex(0x000000), 0.28), fade(base, 0.14)) }
}
fn ext_hue(e: &str) -> u32 {
    match e {
        "mp4" | "mkv" | "mov" | "avi" | "webm" => 0xf43f5e,
        "mp3" | "wav" | "flac" | "m4a" | "ogg" => 0xd946ef,
        "zip" | "rar" | "7z" | "gz" | "tar" => 0xf59e0b,
        "pdf" => 0xef4444,
        "doc" | "docx" | "txt" | "md" | "rtf" => 0x3b82f6,
        "xls" | "xlsx" | "csv" => 0x10b981,
        "jpg" | "jpeg" | "png" | "gif" | "webp" => 0x0ea5e9,
        "apk" | "exe" | "msi" => 0x14b8a6,
        _ => 0x818cf8,
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let a = a.to_srgba_unmultiplied();
    let b = b.to_srgba_unmultiplied();
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), l(a[3], b[3]))
}
fn fade(c: Color32, k: f32) -> Color32 {
    let a = c.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(a[0], a[1], a[2], (a[3] as f32 * k).clamp(0.0, 255.0) as u8)
}

fn fid(size: f32, fam: &str) -> FontId {
    match fam {
        "regular" => FontId::new(size, FontFamily::Proportional),
        n => FontId::new(size, FontFamily::Name(n.into())),
    }
}

fn fmt_size(n: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (n as f64, 0);
    while v >= 1024.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{} B", n) } else { format!("{:.1} {}", v, units[i]) }
}

fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn ago(t: SystemTime) -> String {
    let secs = SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
    if secs < 60 {
        "just now".into()
    } else if secs < 3600 {
        format!("{} min ago", secs / 60)
    } else if secs < 86400 {
        format!("{} h ago", secs / 3600)
    } else {
        let days = t.duration_since(UNIX_EPOCH).map(|d| d.as_secs() / 86400).unwrap_or(0) as i64;
        let (y, m, d) = civil(days);
        format!("{m}/{d}/{y}")
    }
}

fn ext_of(name: &str) -> String {
    Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

#[derive(Clone)]
struct Entry {
    name: String,
    size: u64,
    modified: SystemTime,
}

fn scan(dir: &Path) -> Vec<Entry> {
    let mut v: Vec<Entry> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let m = e.metadata().ok()?;
                    m.is_file().then(|| Entry {
                        name: e.file_name().to_string_lossy().to_string(),
                        size: m.len(),
                        modified: m.modified().unwrap_or(UNIX_EPOCH),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.modified.cmp(&a.modified));
    v
}

fn unique(dir: &Path, name: &str) -> PathBuf {
    let mut p = dir.join(name);
    let pp = Path::new(name);
    let stem = pp.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = pp.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let mut i = 1;
    while p.exists() {
        p = dir.join(format!("{stem} ({i}){ext}"));
        i += 1;
    }
    p
}

// ───────────────────────── fonts & theme ─────────────────────────

/// Segoe UI (Regular / Semibold / Bold) + Consolas from the Windows font folder,
/// the closest built-in match to shadcn's Inter + Geist Mono.
fn setup_fonts(ctx: &egui::Context) {
    let mut fd = FontDefinitions::default();
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let load = |files: &[&str]| -> Option<Vec<u8>> { files.iter().find_map(|f| std::fs::read(format!("{win}\\Fonts\\{f}")).ok()) };
    let prop_base = fd.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mono_base = fd.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let specs: [(&str, &[&str], bool); 4] = [
        ("regular", &["segoeui.ttf"], false),
        ("medium", &["seguisb.ttf", "segoeui.ttf"], false),
        ("bold", &["segoeuib.ttf"], false),
        ("mono", &["consola.ttf"], true),
    ];
    for (name, files, mono) in specs {
        let mut list = if mono { mono_base.clone() } else { prop_base.clone() };
        if let Some(bytes) = load(files) {
            let key = format!("ls-{name}");
            fd.font_data.insert(key.clone(), FontData::from_owned(bytes).into());
            list.insert(0, key);
        }
        if name == "regular" {
            fd.families.insert(FontFamily::Proportional, list);
        } else {
            fd.families.insert(FontFamily::Name(name.into()), list);
        }
    }
    ctx.set_fonts(fd);
}

/// (name, dark colour, light colour, text on accent)
const ACCENTS: [(&str, u32, u32, u32); 6] = [
    ("Indigo", 0x6366f1, 0x4f46e5, 0xffffff),
    ("Violet", 0x8b5cf6, 0x7c3aed, 0xffffff),
    ("Rose", 0xf43f5e, 0xe11d48, 0xffffff),
    ("Amber", 0xf59e0b, 0xd97706, 0x1c1917),
    ("Emerald", 0x10b981, 0x059669, 0xffffff),
    ("Sky", 0x0ea5e9, 0x0284c7, 0xffffff),
];
/// theme: 0 Light, 1 Dark, 2 Midnight, 3 Black
fn make_pal(theme: usize, accent: usize) -> Pal {
    let mut p = Pal::new(theme != 0);
    match theme {
        2 => {
            p.bg = hex(0x0b1120);
            p.card = hex(0x0b1120);
            p.muted = hex(0x1e293b);
            p.secondary = hex(0x1e293b);
            p.accent = hex(0x1e293b);
            p.border = hex(0x1e293b);
            p.muted_fg = hex(0x94a3b8);
            p.fg = hex(0xf1f5f9);
        }
        3 => {
            p.bg = hex(0x000000);
            p.card = hex(0x000000);
            p.muted = hex(0x18181b);
            p.secondary = hex(0x18181b);
            p.accent = hex(0x18181b);
        }
        _ => {}
    }
    let a = ACCENTS[accent.min(5)];
    let c = hex(if p.dark { a.1 } else { a.2 });
    p.primary = c;
    p.primary_fg = hex(a.3);
    p.ring = c;
    p.ring_soft = fade(c, 0.3);
    p
}
fn save_theme(theme: usize, accent: usize) {
    if let Some(f) = theme_file() {
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(f, format!("{theme} {accent}"));
    }
}
fn load_theme() -> (usize, usize) {
    let s = theme_file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let mut it = s.split_whitespace();
    let theme = match it.next().unwrap_or("") {
        "light" => 0,
        "dark" => 1,
        n => n.parse::<usize>().unwrap_or(0).min(3),
    };
    let accent = it.next().and_then(|x| x.parse::<usize>().ok()).unwrap_or(0).min(5);
    (theme, accent)
}
fn ic_sliders() -> Paths {
    vec![
        vec![(4., 6.), (20., 6.)],
        vec![(4., 12.), (20., 12.)],
        vec![(4., 18.), (20., 18.)],
        arc(9., 6., 2.2, 0., 360.),
        arc(15., 12., 2.2, 0., 360.),
        arc(8., 18., 2.2, 0., 360.),
    ]
}
fn apply_theme(ctx: &egui::Context, pal: Pal) {
    let mut v = if pal.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = pal.bg;
    v.window_fill = pal.card;
    v.window_stroke = Stroke::new(1.0_f32, pal.border);
    v.window_rounding = 12.0.into();
    v.window_shadow = Shadow { offset: vec2(0.0, 12.0), blur: 36.0, spread: 0.0, color: rgba(0, 0, 0, if pal.dark { 150 } else { 50 }) };
    v.extreme_bg_color = pal.bg;
    v.selection.bg_fill = fade(pal.ring, 0.5);
    v.selection.stroke = Stroke::new(1.0_f32, pal.fg);
    v.widgets.noninteractive.fg_stroke.color = pal.fg;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    v.widgets.inactive.rounding = 6.0.into();
    v.widgets.hovered.rounding = 6.0.into();
    v.widgets.active.rounding = 6.0.into();
    ctx.set_visuals(v);
}

fn theme_file() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(|a| PathBuf::from(a).join("LanShare").join("theme"))
}

// ───────────────────────── drawing primitives ─────────────────────────

fn rr_points(rect: Rect, r: f32, seg: usize) -> Vec<Pos2> {
    let r = r.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    let corners = [
        (rect.max.x - r, rect.min.y + r, -90.0_f32),
        (rect.max.x - r, rect.max.y - r, 0.0),
        (rect.min.x + r, rect.max.y - r, 90.0),
        (rect.min.x + r, rect.min.y + r, 180.0),
    ];
    let mut v = Vec::with_capacity(4 * (seg + 1));
    for (cx, cy, a0) in corners {
        for i in 0..=seg {
            let a = (a0 + 90.0 * i as f32 / seg as f32).to_radians();
            v.push(pos2(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    v
}

fn fill_tex(p: &egui::Painter, rect: Rect, r: f32, tex: egui::TextureId, uv: Rect) {
    let pts = rr_points(rect, r, 6);
    let uv_of = |q: Pos2| {
        pos2(
            uv.min.x + (q.x - rect.min.x) / rect.width() * uv.width(),
            uv.min.y + (q.y - rect.min.y) / rect.height() * uv.height(),
        )
    };
    let mut m = Mesh::with_texture(tex);
    m.vertices.push(Vertex { pos: rect.center(), uv: uv_of(rect.center()), color: Color32::WHITE });
    for &q in &pts {
        m.vertices.push(Vertex { pos: q, uv: uv_of(q), color: Color32::WHITE });
    }
    let n = pts.len() as u32;
    for i in 0..n {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(m));
}

fn text_w(p: &egui::Painter, s: &str, f: &FontId) -> f32 {
    p.layout_no_wrap(s.to_string(), f.clone(), Color32::WHITE).size().x
}

// ───────────────────────── icons (lucide-style, 24×24) ─────────────────────────

type Paths = Vec<Vec<(f32, f32)>>;

fn icon(p: &egui::Painter, rect: Rect, paths: &Paths, color: Color32, w: f32) {
    let s = rect.width() / 24.0;
    for path in paths {
        let pts: Vec<Pos2> = path.iter().map(|&(x, y)| rect.min + vec2(x * s, y * s)).collect();
        p.add(Shape::line(pts, Stroke::new(w * s, color)));
    }
}
fn arc(cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> Vec<(f32, f32)> {
    (0..=28)
        .map(|i| {
            let a = (a0 + (a1 - a0) * i as f32 / 28.0).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}
fn ic_upload() -> Paths {
    vec![
        vec![(12., 16.), (12., 4.)],
        vec![(7., 9.), (12., 4.), (17., 9.)],
        vec![(4., 16.), (4., 19.), (5., 20.), (19., 20.), (20., 19.), (20., 16.)],
    ]
}
fn ic_folder() -> Paths {
    vec![vec![(2., 7.), (2., 5.), (3., 4.), (8., 4.), (10., 6.), (21., 6.), (22., 7.), (22., 19.), (21., 20.), (3., 20.), (2., 19.), (2., 7.)]]
}
fn ic_disk() -> Paths {
    vec![
        vec![(3., 14.), (21., 14.), (21., 19.), (20., 20.), (4., 20.), (3., 19.), (3., 14.)],
        vec![(3., 14.), (6., 5.), (7., 4.), (17., 4.), (18., 5.), (21., 14.)],
        vec![(7., 17.), (7.5, 17.)],
    ]
}
fn ic_bolt() -> Paths {
    vec![vec![(13., 2.), (4., 14.), (12., 14.), (11., 22.), (20., 10.), (12., 10.), (13., 2.)]]
}
fn ic_trash() -> Paths {
    vec![
        vec![(3., 6.), (21., 6.)],
        vec![(10., 11.), (10., 17.)],
        vec![(14., 11.), (14., 17.)],
        vec![(5., 6.), (6., 19.), (7., 21.), (17., 21.), (18., 19.), (19., 6.)],
        vec![(8., 6.), (8., 4.), (9., 3.), (15., 3.), (16., 4.), (16., 6.)],
    ]
}
fn ic_refresh() -> Paths {
    vec![arc(12., 12., 9., 0., 312.), vec![(21., 4.), (21., 9.), (16., 9.)]]
}
fn ic_brand() -> Paths {
    vec![
        vec![(7., 4.), (7., 18.)],
        vec![(3., 14.), (7., 18.), (11., 14.)],
        vec![(17., 20.), (17., 6.)],
        vec![(13., 10.), (17., 6.), (21., 10.)],
    ]
}
fn ic_sun() -> Paths {
    let mut v = vec![arc(12., 12., 4., 0., 360.)];
    for k in 0..8 {
        let a = (k as f32 * 45.0).to_radians();
        v.push(vec![(12. + 8. * a.cos(), 12. + 8. * a.sin()), (12. + 10.5 * a.cos(), 12. + 10.5 * a.sin())]);
    }
    v
}
fn ic_moon() -> Paths {
    vec![arc(16.5, 7.5, 6.364, 225., 45.), arc(12., 12., 9., 0., 270.)]
}
fn ic_search() -> Paths {
    vec![arc(11., 11., 8., 0., 360.), vec![(21., 21.), (16.65, 16.65)]]
}
fn sq(x: f32, y: f32, s: f32) -> Vec<(f32, f32)> {
    vec![(x, y), (x + s, y), (x + s, y + s), (x, y + s), (x, y)]
}
fn ic_qr() -> Paths {
    vec![
        sq(3., 3., 7.),
        sq(14., 3., 7.),
        sq(3., 14., 7.),
        vec![(14., 14.), (14., 17.)],
        vec![(17., 17.), (21., 17.)],
        vec![(14., 21.), (17., 21.)],
        vec![(21., 14.), (21., 14.5)],
        vec![(21., 21.), (21., 21.5)],
    ]
}
fn ic_check() -> Paths {
    vec![vec![(20., 6.), (9., 17.), (4., 12.)]]
}

// ───────────────────────── shadcn components ─────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Var {
    Primary,
    Outline,
    Ghost,
    GhostMuted,
    GhostDanger,
    Destructive,
}

fn var_colors(pal: Pal, var: Var, hov: bool) -> (Color32, Color32, Option<Color32>) {
    match var {
        Var::Primary => (if hov { mix(pal.primary, pal.bg, 0.1) } else { pal.primary }, pal.primary_fg, None),
        Var::Outline => (if hov { pal.accent } else { pal.bg }, pal.fg, Some(pal.border)),
        Var::Ghost => (if hov { pal.accent } else { Color32::TRANSPARENT }, pal.fg, None),
        Var::GhostMuted => (if hov { pal.accent } else { Color32::TRANSPARENT }, if hov { pal.fg } else { pal.muted_fg }, None),
        Var::GhostDanger => (if hov { pal.accent } else { Color32::TRANSPARENT }, if hov { pal.danger_text } else { pal.muted_fg }, None),
        Var::Destructive => (if hov { mix(pal.destructive, pal.bg, 0.1) } else { pal.destructive }, Color32::WHITE, None),
    }
}

fn btn_w(p: &egui::Painter, label: &str, has_icon: bool, h: f32) -> f32 {
    if label.is_empty() {
        return h;
    }
    32.0 + text_w(p, label, &fid(13.5, "medium")) + if has_icon { 24.0 } else { 0.0 }
}

fn draw_btn(ui: &egui::Ui, pal: Pal, id: Id, rect: Rect, var: Var, label: &str, ic: Option<&Paths>) -> egui::Response {
    let r = ui.interact(rect, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let (bg, fg, border) = var_colors(pal, var, r.hovered());
    let p = ui.painter();
    p.rect_filled(rect, 6.0, bg);
    if let Some(b) = border {
        p.rect_stroke(rect, 6.0, Stroke::new(1.0_f32, b));
    }
    let f = fid(13.5, "medium");
    let tw = if label.is_empty() { 0.0 } else { text_w(p, label, &f) };
    let iw = if ic.is_some() { 16.0 } else { 0.0 };
    let gap = if ic.is_some() && !label.is_empty() { 8.0 } else { 0.0 };
    let mut x = rect.center().x - (iw + gap + tw) / 2.0;
    if let Some(ic) = ic {
        let ic_col = match var {
            Var::Outline if label.is_empty() => brand_l(pal),
            Var::GhostMuted if r.hovered() => brand_l(pal),
            _ => fg,
        };
        icon(p, Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(16.0)), ic, ic_col, 2.0);
        x += iw + gap;
    }
    if !label.is_empty() {
        p.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, label, f, fg);
    }
    r
}

fn eg_btn(pal: Pal, t: &str, var: Var) -> egui::Button<'static> {
    let (bg, fg, border) = var_colors(pal, var, false);
    egui::Button::new(RichText::new(t.to_string()).font(fid(13.5, "medium")).color(fg))
        .fill(bg)
        .stroke(border.map(|b| Stroke::new(1.0_f32, b)).unwrap_or(Stroke::NONE))
        .rounding(6.0)
        .min_size(vec2(0.0, 34.0))
}

fn card(ui: &mut egui::Ui, pal: Pal, margin: f32, add: impl FnOnce(&mut egui::Ui)) {
    let shadow = Shadow { offset: vec2(0.0, 1.0), blur: 3.0, spread: 0.0, color: rgba(0, 0, 0, if pal.dark { 0 } else { 14 }) };
    egui::Frame::none()
        .fill(pal.card)
        .rounding(12.0)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .inner_margin(margin)
        .shadow(shadow)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn card_header(ui: &mut egui::Ui, pal: Pal, title: &str, desc: &str) -> Rect {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 42.0), Sense::hover());
    let p = ui.painter();
    p.text(pos2(r.left(), r.top() + 9.0), Align2::LEFT_CENTER, title, fid(16.0, "bold"), pal.fg);
    p.text(pos2(r.left(), r.top() + 31.0), Align2::LEFT_CENTER, desc, fid(13.5, "regular"), pal.muted_fg);
    r
}

fn draw_qr(ui: &mut egui::Ui, pal: Pal, url: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter_at(rect.expand(2.0));
    p.rect_filled(rect, 8.0, Color32::WHITE);
    p.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, pal.border));
    if let Ok(code) = QrCode::new(url.as_bytes()) {
        let n = code.width();
        let colors = code.to_colors();
        let pad = size * 0.06;
        let cell = (size - 2.0 * pad) / n as f32;
        for y in 0..n {
            for x in 0..n {
                if colors[y * n + x] == qrcode::Color::Dark {
                    let r = Rect::from_min_size(rect.min + vec2(pad + x as f32 * cell, pad + y as f32 * cell), Vec2::splat(cell + 0.6));
                    p.rect_filled(r, 0.0, hex(0x09090b));
                }
            }
        }
    }
}

fn load_thumb(ctx: &egui::Context, path: &Path) -> Option<TextureHandle> {
    if std::fs::metadata(path).ok()?.len() > 12_000_000 {
        return None;
    }
    let img = image::open(path).ok()?.thumbnail(160, 160).into_rgba8();
    let (w, h) = img.dimensions();
    let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    Some(ctx.load_texture(format!("th:{}", path.display()), ci, egui::TextureOptions::LINEAR))
}

fn stat_row(ui: &mut egui::Ui, pal: Pal, items: &[(&str, String, &str)]) {
    let w = ui.available_width();
    let gap = 16.0;
    let cw = (w - 2.0 * gap) / 3.0;
    let narrow = w < 560.0;
    let (row, _) = ui.allocate_exact_size(vec2(w, 104.0), Sense::hover());
    let p = ui.painter().clone();
    let pad = if narrow { 14.0 } else { 20.0 };
    let vs = if narrow { 20.0 } else { 28.0 };
    for (i, (lab, val, cap)) in items.iter().enumerate() {
        let r = Rect::from_min_size(pos2(row.left() + i as f32 * (cw + gap), row.top()), vec2(cw, 104.0));
        p.rect_filled(r, 12.0, pal.card);
        p.rect_stroke(r, 12.0, Stroke::new(1.0_f32, pal.border));
        let pc = p.with_clip_rect(r.shrink(1.0));
        pc.text(pos2(r.left() + pad, r.top() + pad + 8.0), Align2::LEFT_CENTER, *lab, fid(13.5, "medium"), pal.muted_fg);
        pc.text(pos2(r.left() + pad, r.top() + pad + 38.0), Align2::LEFT_CENTER, val, fid(vs, "bold"), pal.fg);
        pc.text(pos2(r.left() + pad, r.top() + pad + 64.0), Align2::LEFT_CENTER, *cap, fid(12.5, "regular"), pal.muted_fg);
        if cw > 150.0 {
            let (hx, ico) = match i {
                0 => (0x38bdf8u32, ic_folder()),
                1 => (0xa78bfa, ic_disk()),
                _ => (0xfbbf24, ic_bolt()),
            };
            let (tc, tb) = tint(pal, hx);
            let chip = Rect::from_min_size(pos2(r.right() - pad - 32.0, r.top() + pad), Vec2::splat(32.0));
            p.rect_filled(chip, 8.0, tb);
            icon(&p, Rect::from_center_size(chip.center(), Vec2::splat(16.0)), &ico, tc, 2.0);
        }
    }
}

/// Large file tile for dialogs: image thumbnail when available, otherwise a colour-coded type tile.
fn draw_preview(p: &egui::Painter, pal: Pal, r: Rect, name: &str, tex: Option<&TextureHandle>) {
    if let Some(tex) = tex {
        let [tw, th] = tex.size();
        let (tw, th) = (tw as f32, th as f32);
        let uv = if tw > th {
            let m = (1.0 - th / tw) / 2.0;
            Rect::from_min_max(pos2(m, 0.0), pos2(1.0 - m, 1.0))
        } else {
            let m = (1.0 - tw / th) / 2.0;
            Rect::from_min_max(pos2(0.0, m), pos2(1.0, 1.0 - m))
        };
        fill_tex(p, r, 12.0, tex.id(), uv);
        p.rect_stroke(r, 12.0, Stroke::new(1.0_f32, pal.border));
        return;
    }
    let e = ext_of(name);
    let (tc, tb) = tint(pal, ext_hue(&e));
    p.rect_filled(r, 12.0, tb);
    p.rect_stroke(r, 12.0, Stroke::new(1.0_f32, fade(tc, 0.35)));
    let label = if e.is_empty() { "FILE".to_string() } else { e.chars().take(4).collect::<String>().to_uppercase() };
    p.text(r.center(), Align2::CENTER_CENTER, label, fid(24.0, "mono"), tc);
}

// ───────────────────────── app ─────────────────────────

struct Job {
    name: String,
    total: u64,
    done: Arc<AtomicU64>,
    state: Arc<AtomicU8>, // 0 running, 1 done, 2 failed
    started: Instant,
    finished: Option<Instant>,
}

struct App {
    state: Arc<AppState>,
    url: String,
    files: Vec<Entry>,
    last_scan: Instant,
    search: String,
    jobs: Vec<Job>,
    show_qr: bool,
    confirm: Option<String>,
    toast: Option<(String, Instant)>,
    theme: usize,
    accent: usize,
    last_dark: usize,
    applied: Option<(usize, usize)>,
    show_settings: bool,
    clip_input: String,
    thumbs: HashMap<String, Option<TextureHandle>>,
    speed: Option<f64>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, state: Arc<AppState>, url: String) -> Self {
        setup_fonts(&cc.egui_ctx);
        let mut st = (*cc.egui_ctx.style()).clone();
        st.spacing.item_spacing = vec2(10.0, 10.0);
        st.spacing.button_padding = vec2(14.0, 8.0);
        st.spacing.window_margin = Margin::same(24.0);
        cc.egui_ctx.set_style(st);
        let (theme, accent) = load_theme();
        *state.accent.write().unwrap() = format!("#{:06x}", ACCENTS[accent].1);
        let files = scan(&state.dir());
        Self {
            state,
            url,
            files,
            last_scan: Instant::now(),
            search: String::new(),
            jobs: vec![],
            show_qr: false,
            confirm: None,
            toast: None,
            theme,
            accent,
            last_dark: if theme == 0 { 1 } else { theme },
            applied: None,
            show_settings: false,
            clip_input: String::new(),
            thumbs: HashMap::new(),
            speed: None,
        }
    }

    fn say(&mut self, m: impl Into<String>) {
        self.toast = Some((m.into(), Instant::now()));
    }

    fn rescan(&mut self) {
        self.files = scan(&self.state.dir());
        self.last_scan = Instant::now();
    }

    fn start_copy(&mut self, src: PathBuf) {
        let name = match src.file_name() {
            Some(n) => n.to_string_lossy().to_string(),
            None => return,
        };
        let dest = unique(&self.state.dir(), &name);
        let total = std::fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
        let done = Arc::new(AtomicU64::new(0));
        let state = Arc::new(AtomicU8::new(0));
        let (d2, s2, st, n2) = (done.clone(), state.clone(), self.state.clone(), name.clone());
        std::thread::spawn(move || {
            let r = (|| -> std::io::Result<()> {
                let mut i = File::open(&src)?;
                let mut o = File::create(&dest)?;
                let mut buf = vec![0u8; 1 << 20];
                loop {
                    let n = i.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    o.write_all(&buf[..n])?;
                    d2.fetch_add(n as u64, Ordering::Relaxed);
                }
                Ok(())
            })();
            s2.store(if r.is_ok() { 1 } else { 2 }, Ordering::Relaxed);
            if r.is_ok() {
                st.log(format!("Added  {n2}"));
            }
        });
        self.jobs.push(Job { name, total, done, state, started: Instant::now(), finished: None });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        // --- housekeeping ---
        for d in ctx.input(|i| i.raw.dropped_files.clone()) {
            if let Some(p) = d.path {
                if p.is_file() {
                    self.start_copy(p);
                }
            }
        }
        let mut msgs = vec![];
        let mut live_speed = None;
        let mut final_speed = None;
        for j in self.jobs.iter_mut() {
            let s = j.state.load(Ordering::Relaxed);
            let el = j.started.elapsed().as_secs_f64().max(0.05);
            if s == 0 {
                live_speed = Some(j.done.load(Ordering::Relaxed) as f64 / el);
            }
            if s != 0 && j.finished.is_none() {
                j.finished = Some(Instant::now());
                if s == 1 {
                    final_speed = Some(j.total as f64 / el);
                }
                msgs.push(if s == 1 { format!("Uploaded {}", j.name) } else { format!("Failed to upload {}", j.name) });
            }
        }
        if let Some(s) = final_speed.or(live_speed) {
            self.speed = Some(s);
        }
        for m in msgs {
            self.say(m);
            self.rescan();
        }
        self.jobs.retain(|j| j.finished.map(|t| t.elapsed() < Duration::from_secs(7)).unwrap_or(true));
        if self.last_scan.elapsed() > Duration::from_millis(1000) {
            self.rescan();
        }
        let running = self.jobs.iter().any(|j| j.finished.is_none());
        ctx.request_repaint_after(Duration::from_millis(if running { 16 } else { 1000 }));

        let pal = make_pal(self.theme, self.accent);
        if self.applied != Some((self.theme, self.accent)) {
            apply_theme(ctx, pal);
            self.applied = Some((self.theme, self.accent));
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.confirm = None;
            self.show_qr = false;
        }
        let err = self.state.error.lock().unwrap().clone();
        let total: u64 = self.files.iter().map(|f| f.size).sum();
        let dragging = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let dir = self.state.dir();

        let mut to_delete = None;
        let mut to_open = None;
        let mut to_show = None;
        let mut add_files = false;
        let mut toggle_theme = false;
        let mut open_settings = false;
        let mut open_qr = false;
        let mut refresh = false;
        let mut thumb_budget = 2;

        // --- header ---
        egui::TopBottomPanel::top("hdr").exact_height(61.0).frame(egui::Frame::none().fill(pal.bg)).show(ctx, |ui| {
            let rect = ui.max_rect();
            let p = ui.painter().clone();
            p.line_segment([pos2(rect.left(), rect.bottom() - 0.5), pos2(rect.right(), rect.bottom() - 0.5)], Stroke::new(1.0_f32, pal.border));
            let cw = (rect.width() - 48.0).min(880.0).max(280.0);
            let x0 = rect.center().x - cw / 2.0;
            let x1 = x0 + cw;
            let cy = rect.center().y - 0.5;

            // brand
            let logo = Rect::from_min_size(pos2(x0, cy - 16.0), Vec2::splat(32.0));
            p.rect_filled(logo, 8.0, pal.primary);
            p.rect_filled(Rect::from_min_size(logo.min, vec2(32.0, 16.0)), egui::Rounding { nw: 8.0, ne: 8.0, sw: 0.0, se: 0.0 }, fade(hex(0xa855f7), 0.55));
            icon(&p, Rect::from_center_size(logo.center(), Vec2::splat(18.0)), &ic_brand(), pal.primary_fg, 2.2);
            let t = p.text(pos2(logo.right() + 10.0, cy), Align2::LEFT_CENTER, "LanShare", fid(17.0, "bold"), pal.fg);
            let pro = Rect::from_min_size(pos2(t.right() + 8.0, cy - 10.0), vec2(34.0, 20.0));
            p.rect_filled(pro, 10.0, fade(pal.primary, 0.18));
            p.text(pro.center(), Align2::CENTER_CENTER, "Pro", fid(11.5, "medium"), brand_l(pal));

            // right side: status badge · connect · theme
            let set_r = Rect::from_min_size(pos2(x1 - 36.0, cy - 18.0), Vec2::splat(36.0));
            let theme_r = set_r.translate(vec2(-44.0, 0.0));
            let qr_r = theme_r.translate(vec2(-44.0, 0.0));
            let label = if err.is_none() { "Connected" } else { "Offline" };
            let bf = fid(12.0, "medium");
            let bw = text_w(&p, label, &bf) + 20.0 + 12.0;
            let badge = Rect::from_min_size(pos2(qr_r.left() - 12.0 - bw, cy - 12.0), vec2(bw, 24.0));
            if cw > 460.0 {
                let sc = if err.is_none() { pal.ok } else { pal.destructive };
                p.rect_filled(badge, 12.0, fade(sc, 0.10));
                p.rect_stroke(badge, 12.0, Stroke::new(1.0_f32, fade(sc, 0.35)));
                p.circle_filled(pos2(badge.left() + 13.0, badge.center().y), 6.0, fade(sc, 0.25));
                p.circle_filled(pos2(badge.left() + 13.0, badge.center().y), 3.0, sc);
                p.text(pos2(badge.left() + 24.0, badge.center().y), Align2::LEFT_CENTER, label, bf, pal.fg);
            }
            if draw_btn(ui, pal, Id::new("qr_btn"), qr_r, Var::Outline, "", Some(&ic_qr())).on_hover_text("Connect phone").clicked() {
                open_qr = true;
            }
            let theme_ic = if pal.dark { ic_sun() } else { ic_moon() };
            if draw_btn(ui, pal, Id::new("theme_btn"), theme_r, Var::Outline, "", Some(&theme_ic)).on_hover_text("Toggle theme").clicked() {
                toggle_theme = true;
            }
            if draw_btn(ui, pal, Id::new("set_btn"), set_r, Var::Outline, "", Some(&ic_sliders())).on_hover_text("Settings").clicked() {
                open_settings = true;
            }
        });

        // --- page ---
        egui::CentralPanel::default().frame(egui::Frame::none().fill(pal.bg)).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let avail = ui.available_width();
                let cw = (avail - 48.0).min(880.0).max(280.0);
                let side = ((avail - cw) / 2.0).max(0.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_width(cw);
                        ui.add_space(32.0);

                        // title row
                        {
                            let w = ui.available_width();
                            let (r, _) = ui.allocate_exact_size(vec2(w, 52.0), Sense::hover());
                            let p = ui.painter().clone();
                            let bw = btn_w(&p, "Upload", true, 36.0);
                            let br = Rect::from_min_size(pos2(r.right() - bw, r.top() + 8.0), vec2(bw, 36.0));
                            let pc = p.with_clip_rect(Rect::from_min_max(r.min, pos2(br.left() - 12.0, r.bottom())));
                            pc.text(pos2(r.left(), r.top() + 16.0), Align2::LEFT_CENTER, "Files", fid(28.0, "bold"), pal.fg);
                            pc.text(pos2(r.left(), r.top() + 42.0), Align2::LEFT_CENTER, "Send files between your phone and this PC over Wi-Fi.", fid(14.0, "regular"), pal.muted_fg);
                            if draw_btn(ui, pal, Id::new("add_btn"), br, Var::Primary, "Upload", Some(&ic_upload())).clicked() {
                                add_files = true;
                            }
                        }
                        ui.add_space(24.0);

                        // stats
                        let sp = self.speed.map(|s| format!("{}/s", fmt_size(s as u64))).unwrap_or_else(|| "–".into());
                        stat_row(
                            ui,
                            pal,
                            &[
                                ("Total files", format!("{}", self.files.len()), "In the shared folder"),
                                ("Storage used", fmt_size(total), "On this PC"),
                                ("Transfer speed", sp, "Last upload"),
                            ],
                        );
                        ui.add_space(16.0);

                        let cm = if cw < 520.0 { 16.0 } else { 24.0 };

                        // ── upload ──
                        card(ui, pal, cm, |ui| {
                            card_header(ui, pal, "Upload", "Add files to the shared folder so they show up on your phone.");
                            ui.add_space(16.0);
                            let w = ui.available_width();
                            let (zr, _) = ui.allocate_exact_size(vec2(w, 176.0), Sense::hover());
                            let resp = ui.interact(zr, Id::new("drop"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                            let active = resp.hovered() || dragging;
                            let p = ui.painter().clone();
                            if active {
                                p.rect_filled(zr, 8.0, fade(pal.primary, 0.08));
                            }
                            let mut pts = rr_points(zr, 8.0, 6);
                            pts.push(pts[0]);
                            p.extend(Shape::dashed_line(&pts, Stroke::new(1.0_f32, if active { pal.primary } else { pal.border }), 6.0, 4.0));
                            let oc = pos2(zr.center().x, zr.top() + 52.0);
                            p.circle_filled(oc, 22.0, fade(pal.primary, if active { 0.28 } else { 0.16 }));
                            icon(&p, Rect::from_center_size(oc, Vec2::splat(20.0)), &ic_upload(), brand_l(pal), 2.0);
                            p.text(pos2(zr.center().x, zr.top() + 98.0), Align2::CENTER_CENTER, "Click to upload or drag and drop", fid(14.0, "medium"), pal.fg);
                            p.text(pos2(zr.center().x, zr.top() + 120.0), Align2::CENTER_CENTER, "Any file type, any size", fid(12.5, "regular"), pal.muted_fg);
                            if resp.clicked() {
                                add_files = true;
                            }

                            // queue
                            for j in self.jobs.iter().rev() {
                                ui.add_space(14.0);
                                let (qr, _) = ui.allocate_exact_size(vec2(w, 54.0), Sense::hover());
                                let p = ui.painter().clone();
                                let st = j.state.load(Ordering::Relaxed);
                                let done = j.done.load(Ordering::Relaxed);
                                let frac = if st == 1 || j.total == 0 { 1.0 } else { (done as f32 / j.total as f32).clamp(0.0, 1.0) };
                                let (ptxt, pcol) = match st {
                                    0 => (format!("{:.0}%", frac * 100.0), pal.muted_fg),
                                    1 => ("Done".to_string(), pal.ok),
                                    _ => ("Failed".to_string(), pal.danger_text),
                                };
                                let pw = text_w(&p, &ptxt, &fid(12.5, "medium")) + if st == 1 { 20.0 } else { 0.0 };
                                p.text(pos2(qr.right(), qr.top() + 9.0), Align2::RIGHT_CENTER, &ptxt, fid(12.5, "medium"), pcol);
                                if st == 1 {
                                    icon(&p, Rect::from_center_size(pos2(qr.right() - pw + 7.0, qr.top() + 9.0), Vec2::splat(14.0)), &ic_check(), pal.ok, 2.4);
                                }
                                let clip = Rect::from_min_max(qr.min, pos2(qr.right() - pw - 12.0, qr.top() + 20.0));
                                p.with_clip_rect(clip).text(pos2(qr.left(), qr.top() + 9.0), Align2::LEFT_CENTER, &j.name, fid(14.0, "medium"), pal.fg);
                                let bar = Rect::from_min_size(pos2(qr.left(), qr.top() + 24.0), vec2(w, 8.0));
                                p.rect_filled(bar, 4.0, fade(if st == 2 { pal.destructive } else { pal.primary }, 0.2));
                                let fill = Rect::from_min_size(bar.min, vec2((w * frac).max(0.0), 8.0));
                                if fill.width() > 1.0 {
                                    p.rect_filled(fill, 4.0, match st { 1 => pal.ok, 2 => pal.destructive, _ => mix(pal.primary, hex(0xa855f7), frac) });
                                }
                                let el = j.started.elapsed().as_secs_f64().max(0.05);
                                let stat = match st {
                                    0 if done == 0 => "Waiting…".to_string(),
                                    0 => format!("{} of {} · {}/s", fmt_size(done), fmt_size(j.total), fmt_size((done as f64 / el) as u64)),
                                    1 => format!("Saved to PC · {}", fmt_size(j.total)),
                                    _ => "Upload failed".to_string(),
                                };
                                p.text(pos2(qr.left(), qr.top() + 44.0), Align2::LEFT_CENTER, stat, fid(12.0, "regular"), pal.muted_fg);
                            }
                        });
                        ui.add_space(16.0);

                        // ── files on PC ──
                        card(ui, pal, cm, |ui| {
                            let head = card_header(ui, pal, "Files on this PC", &format!("{} files · {}", self.files.len(), fmt_size(total)));
                            {
                                let p = ui.painter().clone();
                                let bw = btn_w(&p, "Refresh", true, 32.0);
                                let br = Rect::from_min_size(pos2(head.right() - bw, head.center().y - 16.0), vec2(bw, 32.0));
                                if draw_btn(ui, pal, Id::new("refresh"), br, Var::Outline, "Refresh", Some(&ic_refresh())).clicked() {
                                    refresh = true;
                                }
                            }
                            ui.add_space(16.0);

                            // search input
                            let sid = Id::new("search_box");
                            let focused = ui.memory(|m| m.has_focus(sid));
                            let fr = egui::Frame::none()
                                .rounding(6.0)
                                .stroke(Stroke::new(1.0_f32, if focused { pal.ring } else { pal.border }))
                                .inner_margin(Margin { left: 36.0, right: 12.0, top: 8.0, bottom: 8.0 })
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.search)
                                            .id(sid)
                                            .frame(false)
                                            .hint_text(RichText::new("Search files…").color(pal.muted_fg))
                                            .font(fid(14.0, "regular"))
                                            .text_color(pal.fg)
                                            .desired_width(f32::INFINITY),
                                    );
                                });
                            let sr = fr.response.rect;
                            if focused {
                                ui.painter().rect_stroke(sr.expand(1.5), 7.5, Stroke::new(3.0_f32, pal.ring_soft));
                            }
                            icon(ui.painter(), Rect::from_center_size(pos2(sr.left() + 18.0, sr.center().y), Vec2::splat(16.0)), &ic_search(), pal.muted_fg, 2.0);
                            ui.add_space(8.0);

                            let q = self.search.to_lowercase();
                            let view: Vec<Entry> = self.files.iter().filter(|f| f.name.to_lowercase().contains(&q)).cloned().collect();
                            if view.is_empty() {
                                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 110.0), Sense::hover());
                                let p = ui.painter();
                                p.text(pos2(r.center().x, r.center().y - 10.0), Align2::CENTER_CENTER, if self.files.is_empty() { "No files yet" } else { "No results" }, fid(15.0, "medium"), pal.fg);
                                p.text(
                                    pos2(r.center().x, r.center().y + 12.0),
                                    Align2::CENTER_CENTER,
                                    if self.files.is_empty() { "Upload a file to get started." } else { "Try a different search term." },
                                    fid(13.0, "regular"),
                                    pal.muted_fg,
                                );
                            }
                            let count = view.len();
                            for (idx, f) in view.iter().enumerate() {
                                let rw = ui.available_width();
                                let (row, _) = ui.allocate_exact_size(vec2(rw, 60.0), Sense::hover());
                                let hov = ui.rect_contains_pointer(row);
                                let p = ui.painter().clone();
                                if hov {
                                    p.rect_filled(row.expand2(vec2(8.0, -2.0)), 6.0, fade(pal.primary, 0.07));
                                }
                                if idx + 1 < count {
                                    p.line_segment([pos2(row.left(), row.bottom() - 0.5), pos2(row.right(), row.bottom() - 0.5)], Stroke::new(1.0_f32, pal.border));
                                }

                                // tile: thumbnail or extension
                                let th = Rect::from_min_size(pos2(row.left(), row.center().y - 18.0), Vec2::splat(36.0));
                                let mut drew = false;
                                if matches!(ext_of(&f.name).as_str(), "jpg" | "jpeg" | "png" | "gif" | "webp") {
                                    let key = format!("{}|{}", f.name, f.size);
                                    if !self.thumbs.contains_key(&key) && thumb_budget > 0 {
                                        thumb_budget -= 1;
                                        ctx.request_repaint();
                                        let tex = load_thumb(ctx, &dir.join(&f.name));
                                        self.thumbs.insert(key.clone(), tex);
                                    }
                                    if let Some(Some(tex)) = self.thumbs.get(&key) {
                                        let [tw, tht] = tex.size();
                                        let (tw, tht) = (tw as f32, tht as f32);
                                        let uv = if tw > tht {
                                            let m = (1.0 - tht / tw) / 2.0;
                                            Rect::from_min_max(pos2(m, 0.0), pos2(1.0 - m, 1.0))
                                        } else {
                                            let m = (1.0 - tw / tht) / 2.0;
                                            Rect::from_min_max(pos2(0.0, m), pos2(1.0, 1.0 - m))
                                        };
                                        fill_tex(&p, th, 6.0, tex.id(), uv);
                                        p.rect_stroke(th, 6.0, Stroke::new(1.0_f32, pal.border));
                                        drew = true;
                                    }
                                }
                                if !drew {
                                    let e = ext_of(&f.name);
                                    let (tc, tb) = tint(pal, ext_hue(&e));
                                    p.rect_filled(th, 8.0, tb);
                                    p.rect_stroke(th, 8.0, Stroke::new(1.0_f32, fade(tc, 0.35)));
                                    let label = if e.is_empty() { "FILE".to_string() } else { e.chars().take(4).collect::<String>().to_uppercase() };
                                    p.text(th.center(), Align2::CENTER_CENTER, label, fid(9.5, "mono"), tc);
                                }

                                // actions
                                let del = Rect::from_min_size(pos2(row.right() - 32.0, row.center().y - 16.0), Vec2::splat(32.0));
                                let fold = del.translate(vec2(-36.0, 0.0));
                                if draw_btn(ui, pal, Id::new(("folder", &f.name)), fold, Var::GhostMuted, "", Some(&ic_folder())).on_hover_text("Show in folder").clicked() {
                                    to_show = Some(f.name.clone());
                                }
                                if draw_btn(ui, pal, Id::new(("del", &f.name)), del, Var::GhostDanger, "", Some(&ic_trash())).on_hover_text("Delete").clicked() {
                                    to_delete = Some(f.name.clone());
                                }

                                // name (click = open) + meta
                                let tx = th.right() + 12.0;
                                let area = Rect::from_min_max(pos2(tx, row.top() + 6.0), pos2(fold.left() - 12.0, row.bottom() - 6.0));
                                let pc = p.with_clip_rect(area);
                                pc.text(pos2(tx, row.center().y - 9.0), Align2::LEFT_CENTER, &f.name, fid(14.0, "medium"), pal.fg);
                                pc.text(pos2(tx, row.center().y + 11.0), Align2::LEFT_CENTER, format!("{} · {}", fmt_size(f.size), ago(f.modified)), fid(12.0, "regular"), pal.muted_fg);
                                let nr = ui.interact(area, Id::new(("open", &f.name)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                                if nr.clicked() {
                                    to_open = Some(f.name.clone());
                                }
                            }
                        });
                        // ── connected devices ──
                        ui.add_space(16.0);
                        let st = self.state.clone();
                        let (mut kick, mut allow): (Option<std::net::IpAddr>, Option<std::net::IpAddr>) = (None, None);
                        card(ui, pal, cm, |ui| {
                            card_header(ui, pal, "Connected devices", "Phones and browsers using your share right now.");
                            ui.add_space(8.0);
                            let now = Instant::now();
                            let mut live: Vec<(std::net::IpAddr, String, u64)> = st.devices.lock().unwrap().iter().filter(|(_, d)| now.duration_since(d.last).as_secs() < 15).map(|(ip, d)| (*ip, d.ua.clone(), now.duration_since(d.last).as_secs())).collect();
                            live.sort_by_key(|x| x.0.to_string());
                            let blocked: Vec<std::net::IpAddr> = st.blocked.lock().unwrap().iter().cloned().collect();
                            if live.is_empty() && blocked.is_empty() {
                                ui.label(RichText::new("No devices yet. Scan the QR code with your phone.").font(fid(13.5, "regular")).color(pal.muted_fg));
                            }
                            let rows: Vec<(std::net::IpAddr, String, String, bool)> = live
                                .iter()
                                .map(|(ip, ua, t)| (*ip, ua.clone(), if *t < 6 { "active now".to_string() } else { format!("seen {t}s ago") }, false))
                                .chain(blocked.iter().map(|ip| (*ip, "Blocked device".to_string(), "no access".to_string(), true)))
                                .collect();
                            for (ip, name, sub, is_blocked) in rows {
                                let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
                                let p = ui.painter().clone();
                                let col = if is_blocked { pal.destructive } else { pal.ok };
                                let dc = pos2(row.left() + 6.0, row.center().y);
                                p.circle_filled(dc, 7.0, fade(col, 0.25));
                                p.circle_filled(dc, 3.5, col);
                                let who = if ip.is_loopback() { "This PC".to_string() } else { ip.to_string() };
                                p.text(pos2(row.left() + 24.0, row.center().y - 9.0), Align2::LEFT_CENTER, &name, fid(14.0, "medium"), pal.fg);
                                p.text(pos2(row.left() + 24.0, row.center().y + 11.0), Align2::LEFT_CENTER, format!("{who} · {sub}"), fid(12.0, "regular"), pal.muted_fg);
                                let label = if is_blocked { "Allow" } else { "Disconnect" };
                                let bw = btn_w(&p, label, false, 32.0);
                                let br = Rect::from_min_size(pos2(row.right() - bw, row.center().y - 16.0), vec2(bw, 32.0));
                                if draw_btn(ui, pal, Id::new(("dev", ip.to_string())), br, Var::Outline, label, None).clicked() {
                                    if is_blocked { allow = Some(ip); } else { kick = Some(ip); }
                                }
                            }
                        });
                        if let Some(ip) = kick {
                            st.blocked.lock().unwrap().insert(ip);
                            st.devices.lock().unwrap().remove(&ip);
                            self.say("Device disconnected");
                        }
                        if let Some(ip) = allow {
                            st.blocked.lock().unwrap().remove(&ip);
                            self.say("Device allowed again");
                        }

                        // ── shared text ──
                        ui.add_space(16.0);
                        let (mut send_clip, mut copy_clip, mut del_clip): (bool, Option<String>, Option<u64>) = (false, None, None);
                        card(ui, pal, cm, |ui| {
                            card_header(ui, pal, "Shared text", "Send a link or note to your phone. Text sent from the phone appears here.");
                            ui.add_space(8.0);
                            ui.add(egui::TextEdit::multiline(&mut self.clip_input).hint_text("Type or paste text...").desired_rows(3).desired_width(f32::INFINITY));
                            ui.add_space(8.0);
                            let (b0, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
                            let sb = Rect::from_min_size(pos2(b0.right() - 140.0, b0.top()), vec2(140.0, 36.0));
                            if draw_btn(ui, pal, Id::new("clip_send"), sb, Var::Primary, "Send to phone", None).clicked() {
                                send_clip = true;
                            }
                            let clips: Vec<server::Clip> = st.clips.lock().unwrap().iter().rev().take(6).cloned().collect();
                            for c in &clips {
                                let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
                                let p = ui.painter().clone();
                                p.line_segment([pos2(row.left(), row.top() + 0.5), pos2(row.right(), row.top() + 0.5)], Stroke::new(1.0_f32, pal.border));
                                let del = Rect::from_min_size(pos2(row.right() - 32.0, row.center().y - 16.0), Vec2::splat(32.0));
                                let cpw = btn_w(&p, "Copy", false, 32.0);
                                let cp = Rect::from_min_size(pos2(del.left() - 8.0 - cpw, del.top()), vec2(cpw, 32.0));
                                let area = Rect::from_min_max(pos2(row.left(), row.top() + 4.0), pos2(cp.left() - 12.0, row.bottom() - 4.0));
                                let pc = p.with_clip_rect(area);
                                pc.text(pos2(row.left(), row.center().y - 9.0), Align2::LEFT_CENTER, c.text.replace('\n', " "), fid(13.5, "regular"), pal.fg);
                                pc.text(pos2(row.left(), row.center().y + 11.0), Align2::LEFT_CENTER, format!("From {} · {} chars", c.from, c.text.chars().count()), fid(11.5, "regular"), pal.muted_fg);
                                if draw_btn(ui, pal, Id::new(("clip_copy", c.id)), cp, Var::Outline, "Copy", None).clicked() {
                                    copy_clip = Some(c.text.clone());
                                }
                                if draw_btn(ui, pal, Id::new(("clip_del", c.id)), del, Var::GhostDanger, "", Some(&ic_trash())).on_hover_text("Remove").clicked() {
                                    del_clip = Some(c.id);
                                }
                            }
                        });
                        if send_clip {
                            let t = self.clip_input.trim().to_string();
                            if !t.is_empty() {
                                st.add_clip(t, "PC");
                                self.clip_input.clear();
                                self.say("Sent to phone");
                            }
                        }
                        if let Some(t) = copy_clip {
                            ctx.copy_text(t);
                            self.say("Copied to clipboard");
                        }
                        if let Some(id) = del_clip {
                            st.remove_clip(id);
                        }

                        ui.add_space(48.0);
                    });
                });
            });
        });

        // --- actions ---
        if toggle_theme {
            if self.theme == 0 {
                self.theme = self.last_dark;
            } else {
                self.last_dark = self.theme;
                self.theme = 0;
            }
            save_theme(self.theme, self.accent);
        }
        if open_settings {
            self.show_settings = true;
        }
        if open_qr {
            self.show_qr = true;
        }
        if refresh {
            self.rescan();
        }
        if add_files {
            if let Some(paths) = rfd::FileDialog::new().pick_files() {
                for p in paths {
                    self.start_copy(p);
                }
            }
        }
        if let Some(n) = to_open {
            let _ = Command::new("explorer").arg(dir.join(n)).spawn();
        }
        if let Some(n) = to_show {
            let _ = Command::new("explorer").arg(format!("/select,{}", dir.join(n).display())).spawn();
        }
        if let Some(n) = to_delete {
            self.confirm = Some(n);
        }

        // --- alert dialog: delete (with file preview) ---
        if let Some(name) = self.confirm.clone() {
            let (mut yes, mut no) = (false, false);
            let size = self.files.iter().find(|f| f.name == name).map(|f| f.size).unwrap_or(0);
            let key = format!("{}|{}", name, size);
            let tex = self.thumbs.get(&key).and_then(|t| t.as_ref());
            let shown = if name.chars().count() > 34 {
                let head: String = name.chars().take(20).collect();
                let tail: String = name.chars().rev().take(10).collect::<Vec<_>>().into_iter().rev().collect();
                format!("{head}…{tail}")
            } else {
                name.clone()
            };
            egui::Window::new("delete_dialog").title_bar(false).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.set_width(340.0);
                ui.label(RichText::new("Delete file?").font(fid(18.0, "bold")).color(pal.fg));
                ui.label(RichText::new("This will permanently delete the file from your PC. This action cannot be undone.").font(fid(13.5, "regular")).color(pal.muted_fg));
                ui.add_space(4.0);
                egui::Frame::none().fill(fade(pal.muted, 0.5)).rounding(12.0).stroke(Stroke::new(1.0_f32, pal.border)).inner_margin(16.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(132.0), Sense::hover());
                        draw_preview(ui.painter(), pal, r, &name, tex);
                        ui.add_space(6.0);
                        ui.label(RichText::new(&shown).font(fid(14.5, "medium")).color(pal.fg));
                        ui.label(RichText::new(fmt_size(size)).font(fid(12.0, "mono")).color(pal.muted_fg));
                    });
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 10.0) / 2.0;
                    if ui.add_sized([w, 36.0], eg_btn(pal, "Cancel", Var::Outline)).clicked() {
                        no = true;
                    }
                    if ui.add_sized([w, 36.0], eg_btn(pal, "Delete", Var::Destructive)).clicked() {
                        yes = true;
                    }
                });
            });
            if yes {
                let _ = std::fs::remove_file(dir.join(&name));
                self.state.log(format!("Deleted  {name}"));
                self.say("File deleted");
                self.rescan();
            }
            if yes || no {
                self.confirm = None;
            }
        }

        // --- dialog: settings ---
        if self.show_settings {
            let before = (self.theme, self.accent);
            let (mut close, mut change, mut open_dir) = (false, false, false);
            let dir_s = self.state.dir().display().to_string();
            egui::Window::new("settings_dialog").title_bar(false).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(RichText::new("Settings").font(fid(18.0, "bold")).color(pal.fg));
                ui.label(RichText::new("Appearance and storage.").font(fid(13.5, "regular")).color(pal.muted_fg));
                ui.add_space(6.0);
                ui.label(RichText::new("Theme").font(fid(13.5, "medium")).color(pal.fg));
                ui.horizontal(|ui| {
                    for (i, n) in ["Light", "Dark", "Midnight", "Black"].iter().enumerate() {
                        if ui.add(eg_btn(pal, n, if self.theme == i { Var::Primary } else { Var::Outline })).clicked() {
                            self.theme = i;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.label(RichText::new("Accent color").font(fid(13.5, "medium")).color(pal.fg));
                ui.horizontal(|ui| {
                    for (i, a) in ACCENTS.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(a.0);
                        let c = hex(if pal.dark { a.1 } else { a.2 });
                        let p = ui.painter();
                        p.circle_filled(r.center(), 11.0, c);
                        if self.accent == i {
                            p.circle_stroke(r.center(), 14.5, Stroke::new(2.0_f32, c));
                            icon(p, Rect::from_center_size(r.center(), Vec2::splat(14.0)), &ic_check(), hex(a.3), 2.6);
                        }
                        if resp.clicked() {
                            self.accent = i;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.label(RichText::new("Shared folder").font(fid(13.5, "medium")).color(pal.fg));
                ui.label(RichText::new(&dir_s).font(fid(12.0, "mono")).color(pal.muted_fg));
                ui.horizontal(|ui| {
                    if ui.add(eg_btn(pal, "Change folder", Var::Outline)).clicked() {
                        change = true;
                    }
                    if ui.add(eg_btn(pal, "Open folder", Var::Outline)).clicked() {
                        open_dir = true;
                    }
                });
                ui.add_space(6.0);
                if ui.add_sized([ui.available_width(), 36.0], eg_btn(pal, "Done", Var::Primary)).clicked() {
                    close = true;
                }
            });
            if (self.theme, self.accent) != before {
                if self.theme != 0 {
                    self.last_dark = self.theme;
                }
                save_theme(self.theme, self.accent);
                *self.state.accent.write().unwrap() = format!("#{:06x}", ACCENTS[self.accent].1);
                ctx.request_repaint();
            }
            if change {
                if let Some(p) = rfd::FileDialog::new().set_directory(self.state.dir()).pick_folder() {
                    *self.state.dir.write().unwrap() = p;
                    self.rescan();
                }
            }
            if open_dir {
                let _ = Command::new("explorer").arg(self.state.dir()).spawn();
            }
            if close {
                self.show_settings = false;
            }
        }

        // --- dialog: connect phone ---
        if self.show_qr {
            let url = self.url.clone();
            let (mut copy, mut browse, mut close) = (false, false, false);
            egui::Window::new("connect_dialog").title_bar(false).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.set_width(320.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Connect your phone").font(fid(18.0, "bold")).color(pal.fg));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(eg_btn(pal, "Close", Var::GhostMuted)).clicked() {
                            close = true;
                        }
                    });
                });
                ui.label(RichText::new("Scan the code with your phone camera. Both devices must be on the same Wi-Fi or hotspot.").font(fid(13.5, "regular")).color(pal.muted_fg));
                ui.add_space(4.0);
                ui.vertical_centered(|ui| draw_qr(ui, pal, &url, 220.0));
                egui::Frame::none().fill(pal.muted).rounding(6.0).inner_margin(Margin::symmetric(12.0, 9.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(&url).font(fid(14.0, "mono")).color(pal.fg));
                    });
                });
                if let Some(e) = &err {
                    ui.label(RichText::new(format!("{e} — is the app already open?")).font(fid(12.5, "regular")).color(pal.danger_text));
                }
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 10.0) / 2.0;
                    if ui.add_sized([w, 36.0], eg_btn(pal, "Copy link", Var::Primary)).clicked() {
                        copy = true;
                    }
                    if ui.add_sized([w, 36.0], eg_btn(pal, "Open in browser", Var::Outline)).clicked() {
                        browse = true;
                    }
                });
            });
            if copy {
                ctx.copy_text(self.url.clone());
                self.say("Link copied to clipboard");
            }
            if browse {
                ctx.open_url(egui::OpenUrl::new_tab(self.url.clone()));
            }
            if close {
                self.show_qr = false;
            }
        }

        // --- drag overlay ---
        if dragging {
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::new("dz")));
            let r = ctx.screen_rect();
            p.rect_filled(r, 0.0, rgba(0, 0, 0, 170));
            let inner = r.shrink(20.0);
            let mut pts = rr_points(inner, 12.0, 8);
            pts.push(pts[0]);
            p.extend(Shape::dashed_line(&pts, Stroke::new(2.0_f32, Color32::WHITE), 8.0, 6.0));
            p.text(pos2(r.center().x, r.center().y - 8.0), Align2::CENTER_CENTER, "Drop files to upload", fid(26.0, "bold"), Color32::WHITE);
            p.text(pos2(r.center().x, r.center().y + 24.0), Align2::CENTER_CENTER, "They will be added to the shared folder", fid(14.0, "regular"), rgba(255, 255, 255, 190));
        }

        // --- toast (sonner style, bottom-right): slide + fade in, hold, fade out ---
        if let Some(age) = self.toast.as_ref().map(|(_, t)| t.elapsed().as_secs_f32()) {
            const T_IN: f32 = 0.38;
            const T_HOLD: f32 = 2.6;
            const T_OUT: f32 = 0.45;
            if age >= T_IN + T_HOLD + T_OUT {
                self.toast = None;
            } else {
                ctx.request_repaint();
                let k = if age < T_IN {
                    let u = age / T_IN;
                    1.0 - (1.0 - u).powi(3) // ease-out cubic
                } else if age < T_IN + T_HOLD {
                    1.0
                } else {
                    let u = (age - T_IN - T_HOLD) / T_OUT;
                    1.0 - u * u * u // ease-in cubic
                };
                if let Some((m, _)) = self.toast.clone() {
                    let bad = m.starts_with("Failed");
                    let ic_col = if bad { pal.danger_text } else { pal.ok };
                    egui::Area::new(Id::new("toast"))
                        .anchor(Align2::RIGHT_BOTTOM, [-16.0 + (1.0 - k) * 44.0, -16.0])
                        .order(egui::Order::Foreground)
                        .interactable(false)
                        .show(ctx, |ui| {
                            egui::Frame::none()
                                .fill(fade(pal.card, k))
                                .rounding(10.0)
                                .stroke(Stroke::new(1.0_f32, fade(pal.border, k)))
                                .shadow(Shadow { offset: vec2(0.0, 8.0), blur: 24.0, spread: 0.0, color: rgba(0, 0, 0, ((if pal.dark { 120.0 } else { 36.0 }) * k) as u8) })
                                .inner_margin(Margin::symmetric(16.0, 13.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                        if bad {
                                            ui.painter().circle_filled(r.center(), 4.0, fade(ic_col, k));
                                        } else {
                                            icon(ui.painter(), r, &ic_check(), fade(ic_col, k), 2.4);
                                        }
                                        ui.label(RichText::new(m).font(fid(14.0, "medium")).color(fade(pal.fg, k)));
                                    });
                                });
                        });
                }
            }
        }
    }
}

/// Window / taskbar icon, embedded into the exe at compile time.
fn load_icon() -> egui::IconData {
    match image::load_from_memory(include_bytes!("../assets/icon.png")) {
        Ok(img) => {
            let img = img.into_rgba8();
            let (width, height) = img.dimensions();
            egui::IconData { rgba: img.into_raw(), width, height }
        }
        Err(_) => egui::IconData { rgba: vec![0, 0, 0, 0], width: 1, height: 1 },
    }
}

fn main() -> eframe::Result<()> {
    let dir = std::env::var("USERPROFILE").map(|h| PathBuf::from(h).join("LanShare")).unwrap_or_else(|_| PathBuf::from("shared"));
    let _ = std::fs::create_dir_all(&dir);
    let state = AppState::new(dir);

    let ip = local_ip_address::local_ip().map(|i| i.to_string()).unwrap_or_else(|_| "127.0.0.1".into());
    let url = format!("http://{ip}:{PORT}");

    let st = state.clone();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            if let Err(e) = server::run(st.clone(), PORT).await {
                *st.error.lock().unwrap() = Some(e.to_string());
            }
        });
    });

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(load_icon())
            .with_title("LanShare Pro")
            .with_inner_size([1040.0, 760.0])
            .with_min_inner_size([380.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native("LanShare Pro", options, Box::new(move |cc| Ok(Box::new(App::new(cc, state, url)))))
}
