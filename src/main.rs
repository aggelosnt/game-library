#![cfg_attr(windows, windows_subsystem = "windows")]

mod covers;
mod icons;
mod launcher;
mod library;
mod scanner;

use covers::{CoverLoader, TexState};
use eframe::egui;
use egui::{Color32, RichText, Rounding, Stroke};
use library::{Category, Entry, Kind, Library};
use std::collections::{HashMap, HashSet};

pub const CARD_W_PX: u32 = 150;
pub const CARD_H_PX: u32 = 225;
pub const CARD_W: f32 = CARD_W_PX as f32;
pub const CARD_H: f32 = CARD_H_PX as f32;
const LABEL_H: f32 = 36.0;
const CARD_ROUNDING: f32 = 16.0;
const IMG_INSET: f32 = 5.0;

// ── Theme ────────────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
struct Theme {
    dark: bool,
    text: Color32,
    text_dim: Color32,
    text_faint: Color32,
    accent: Color32,
    on_accent: Color32,
    // glass surfaces
    toolbar_fill: Color32,
    card_fill: Color32,
    card_stroke: Color32,
    pill_fill: Color32,
    pill_hover: Color32,
    pill_stroke: Color32,
    seg_fill: Color32,
    // solid glass badge (like "GLASS" in the reference)
    badge_fill: Color32,
    badge_text: Color32,
    badge_stroke: Color32,
    // misc
    hairline: Color32,
}

impl Theme {
    fn light() -> Self {
        Self {
            dark: false,
            text: Color32::from_rgb(28, 30, 38),
            text_dim: Color32::from_rgb(96, 100, 112),
            text_faint: Color32::from_rgb(168, 172, 182),
            accent: Color32::from_rgb(0, 113, 227),
            on_accent: Color32::WHITE,

            toolbar_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 130),
            card_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 135),
            card_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 230),
            pill_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 80),
            pill_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 170),
            pill_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 220),
            seg_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 90),

            badge_fill: Color32::WHITE,
            badge_text: Color32::from_rgb(18, 20, 26),
            badge_stroke: Color32::from_black_alpha(18),

            hairline: Color32::from_rgba_unmultiplied(0, 0, 0, 22),
        }
    }

    fn dark() -> Self {
        Self {
            dark: true,
            text: Color32::from_rgb(240, 244, 252),
            text_dim: Color32::from_rgb(158, 170, 196),
            text_faint: Color32::from_rgb(108, 120, 148),
            accent: Color32::from_rgb(96, 172, 255),
            on_accent: Color32::from_rgb(9, 18, 38),

            toolbar_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
            card_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
            card_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 55),
            pill_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
            pill_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 44),
            pill_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 60),
            seg_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 16),

            badge_fill: Color32::from_rgb(245, 248, 255),
            badge_text: Color32::from_rgb(14, 20, 36),
            badge_stroke: Color32::from_white_alpha(70),

            hairline: Color32::from_rgba_unmultiplied(255, 255, 255, 28),
        }
    }
}

fn install_theme(ctx: &egui::Context, t: &Theme) {
    let mut v = if t.dark { egui::Visuals::dark() } else { egui::Visuals::light() };

    // All default panels/widgets are transparent — we paint our own glass.
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = if t.dark {
        Color32::from_rgba_unmultiplied(20, 24, 38, 240)
    } else {
        Color32::from_rgba_unmultiplied(250, 250, 252, 240)
    };
    v.extreme_bg_color = t.seg_fill;
    v.override_text_color = Some(t.text);
    v.selection.bg_fill = t.accent.linear_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, t.accent);

    let r = Rounding::same(7.0);
    let hover_fill = if t.dark { Color32::from_white_alpha(18) } else { Color32::from_black_alpha(10) };
    let active_fill = if t.dark { Color32::from_white_alpha(30) } else { Color32::from_black_alpha(18) };

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = Color32::TRANSPARENT;
    w.noninteractive.bg_stroke = Stroke::NONE;
    w.noninteractive.rounding = r;
    w.noninteractive.fg_stroke = Stroke::new(1.0, t.text);

    w.inactive.bg_fill = Color32::TRANSPARENT;
    w.inactive.weak_bg_fill = Color32::TRANSPARENT;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.rounding = r;
    w.inactive.fg_stroke = Stroke::new(1.0, t.text);

    w.hovered.bg_fill = hover_fill;
    w.hovered.weak_bg_fill = hover_fill;
    w.hovered.bg_stroke = Stroke::NONE;
    w.hovered.rounding = r;
    w.hovered.fg_stroke = Stroke::new(1.0, t.text);

    w.active.bg_fill = active_fill;
    w.active.weak_bg_fill = active_fill;
    w.active.bg_stroke = Stroke::NONE;
    w.active.rounding = r;
    w.active.fg_stroke = Stroke::new(1.0, t.text);

    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 5.0);
    ctx.set_style(style);
}

// ── Backdrop: only faint glows + rings, no solid fill ────────────────────

/// Cheap radial glow: one triangle fan. `color` at center → transparent edge.
fn radial_glow(painter: &egui::Painter, center: egui::Pos2, radius: f32, color: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, color);
    let edge = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 0);
    let seg: u32 = 48;
    for i in 0..=seg {
        let a = (i as f32 / seg as f32) * std::f32::consts::TAU;
        mesh.colored_vertex(center + egui::vec2(a.cos(), a.sin()) * radius, edge);
    }
    for i in 0..seg {
        mesh.add_triangle(0, i + 1, i + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn paint_backdrop(ctx: &egui::Context, t: &Theme) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let o = screen.min;
    let w = screen.width().max(1.0);
    let h = screen.height().max(1.0);

    // Color blobs — keep alpha moderate so the desktop still shows through.
    if t.dark {
        radial_glow(&painter, o + egui::vec2(w * 0.18, h * 0.10), w * 0.55,
            Color32::from_rgba_unmultiplied(80, 140, 255, 95));
        radial_glow(&painter, o + egui::vec2(w * 0.86, h * 0.85), w * 0.55,
            Color32::from_rgba_unmultiplied(255, 200, 60, 90));
        radial_glow(&painter, o + egui::vec2(w * 0.06, h * 0.88), w * 0.48,
            Color32::from_rgba_unmultiplied(60, 110, 220, 75));
        radial_glow(&painter, o + egui::vec2(w * 0.55, h * 0.55), w * 0.40,
            Color32::from_rgba_unmultiplied(160, 70, 220, 55));
    } else {
        radial_glow(&painter, o + egui::vec2(w * 0.16, h * 0.10), w * 0.55,
            Color32::from_rgba_unmultiplied(150, 190, 255, 85));
        radial_glow(&painter, o + egui::vec2(w * 0.88, h * 0.86), w * 0.55,
            Color32::from_rgba_unmultiplied(255, 215, 130, 85));
        radial_glow(&painter, o + egui::vec2(w * 0.55, h * 0.55), w * 0.38,
            Color32::from_rgba_unmultiplied(200, 140, 255, 40));
    }

    // Hairline decorative rings.
    let ring_white = if t.dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 30)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 160)
    };
    let ring_warm = if t.dark {
        Color32::from_rgba_unmultiplied(255, 220, 90, 45)
    } else {
        Color32::from_rgba_unmultiplied(255, 200, 90, 95)
    };

    painter.circle_stroke(o + egui::vec2(w * 0.18, h * 0.10), w * 0.28,
        Stroke::new(1.0, ring_white));
    painter.circle_stroke(o + egui::vec2(w * 0.18, h * 0.10), w * 0.15,
        Stroke::new(1.0, ring_white));
    painter.circle_stroke(o + egui::vec2(w * 0.86, h * 0.85), w * 0.32,
        Stroke::new(1.0, ring_warm));
}

// ── Glass primitives ─────────────────────────────────────────────────────

fn glass_panel(
    painter: &egui::Painter,
    rect: egui::Rect,
    rounding: Rounding,
    fill: Color32,
    stroke: Color32,
) {
    painter.rect_filled(rect, rounding, fill);
    painter.rect_stroke(rect, rounding, Stroke::new(1.0, stroke));
}

fn drop_shadow(painter: &egui::Painter, rect: egui::Rect, rounding: f32, hover: f32) {
    if hover <= 0.01 {
        return;
    }
    for i in 0..4 {
        let t = i as f32 / 3.0;
        let expand = 1.0 + t * 8.0;
        let alpha = ((22.0 * (1.0 - t)) * hover) as u8;
        if alpha > 0 {
            painter.rect_filled(
                rect.translate(egui::vec2(0.0, 2.5 + t * 3.5)).expand(expand),
                Rounding::same(rounding + expand),
                Color32::from_black_alpha(alpha),
            );
        }
    }
}

/// Solid white pill with bold dark text — the "GLASS" badge from the reference.
fn glass_badge(ui: &mut egui::Ui, label: &str, font_size: f32, t: &Theme) -> egui::Response {
    let font = egui::FontId::proportional(font_size);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, Color32::BLACK);
    let size = galley.size() + egui::vec2(26.0, 12.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    let rounding = Rounding::same(size.y * 0.5);

    // tiny shadow
    ui.painter().rect_filled(
        rect.translate(egui::vec2(0.0, 1.0)),
        rounding,
        Color32::from_black_alpha(28),
    );
    ui.painter().rect_filled(rect, rounding, t.badge_fill);
    ui.painter().rect_stroke(rect, rounding, Stroke::new(1.0, t.badge_stroke));
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, t.badge_text);
    resp
}

/// Translucent glass pill — used for Scan / Dark / Close-on-launch.
fn glass_pill(ui: &mut egui::Ui, label: &str, t: &Theme, salt: &str) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, Color32::BLACK);
    let size = galley.size() + egui::vec2(24.0, 12.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let rounding = Rounding::same(size.y * 0.5);

    let hover = ui.ctx().animate_bool_with_time(
        egui::Id::new(("pill_hover", salt, label)),
        resp.hovered(),
        0.10,
    );

    // interpolate between pill_fill and pill_hover
    let lerp = |a: Color32, b: Color32, k: f32| -> Color32 {
        Color32::from_rgba_unmultiplied(
            (a.r() as f32 + (b.r() as f32 - a.r() as f32) * k) as u8,
            (a.g() as f32 + (b.g() as f32 - a.g() as f32) * k) as u8,
            (a.b() as f32 + (b.b() as f32 - a.b() as f32) * k) as u8,
            (a.a() as f32 + (b.a() as f32 - a.a() as f32) * k) as u8,
        )
    };
    let fill = lerp(t.pill_fill, t.pill_hover, hover);

    ui.painter().rect_filled(rect, rounding, fill);
    ui.painter().rect_stroke(rect, rounding, Stroke::new(1.0, t.pill_stroke));
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, t.text);
    resp
}

/// Accent-filled pill — primary action (+ Add).
fn accent_pill(ui: &mut egui::Ui, label: &str, t: &Theme) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, Color32::BLACK);
    let size = galley.size() + egui::vec2(28.0, 12.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let rounding = Rounding::same(size.y * 0.5);

    let hover = ui.ctx().animate_bool_with_time(
        egui::Id::new(("accent_pill", label)),
        resp.hovered(),
        0.10,
    );

    let base = t.accent;
    let bg = if hover > 0.01 {
        let f = 1.0 - 0.10 * hover;
        Color32::from_rgb(
            (base.r() as f32 * f) as u8,
            (base.g() as f32 * f) as u8,
            (base.b() as f32 * f) as u8,
        )
    } else {
        base
    };
    // outer glow ring
    ui.painter().rect_filled(
        rect.expand(2.0),
        Rounding::same(size.y * 0.5 + 2.0),
        Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 40),
    );
    ui.painter().rect_filled(rect, rounding, bg);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, t.on_accent);
    resp
}

fn segmented(ui: &mut egui::Ui, labels: &[&str], current: usize, t: &Theme) -> Option<usize> {
    let font = egui::FontId::proportional(13.0);
    let pad_x = 14.0;
    let pad_y = 5.0;
    let gap = 2.0;

    let galleys: Vec<_> = labels
        .iter()
        .map(|l| ui.painter().layout_no_wrap(l.to_string(), font.clone(), Color32::BLACK))
        .collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + pad_x * 2.0).collect();
    let total_w: f32 = widths.iter().sum::<f32>() + gap * labels.len().saturating_sub(1) as f32;
    let height = galleys[0].size().y + pad_y * 2.0;

    let (outer_rect, _) =
        ui.allocate_exact_size(egui::vec2(total_w + 4.0, height + 4.0), egui::Sense::hover());
    let outer_round = Rounding::same((height + 4.0) * 0.5);
    ui.painter().rect_filled(outer_rect, outer_round, t.seg_fill);
    ui.painter()
        .rect_stroke(outer_rect, outer_round, Stroke::new(1.0, t.pill_stroke));

    let mut clicked = None;
    let mut x = outer_rect.left() + 2.0;
    let inner_round = Rounding::same(height * 0.5);

    for (i, label) in labels.iter().enumerate() {
        let w = widths[i];
        let tab_rect = egui::Rect::from_min_size(
            egui::pos2(x, outer_rect.top() + 2.0),
            egui::vec2(w, height),
        );
        let resp = ui.interact(tab_rect, egui::Id::new(("seg", label)), egui::Sense::click());

        let active = i == current;
        let anim = ui
            .ctx()
            .animate_bool_with_time(egui::Id::new(("seg_anim", label)), active, 0.15);
        let hover = ui.ctx().animate_bool_with_time(
            egui::Id::new(("seg_hover", label)),
            resp.hovered() && !active,
            0.10,
        );

        if anim > 0.01 {
            // raised glass "thumb"
            ui.painter().rect_filled(
                tab_rect.translate(egui::vec2(0.0, 0.5)).expand(0.5),
                inner_round,
                Color32::from_black_alpha((12.0 * anim) as u8),
            );
            let fill = if t.dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, (60.0 * anim) as u8)
            } else {
                Color32::from_white_alpha((255.0 * anim) as u8)
            };
            ui.painter().rect_filled(tab_rect, inner_round, fill);
            ui.painter().rect_stroke(
                tab_rect,
                inner_round,
                Stroke::new(1.0, Color32::from_white_alpha((120.0 * anim) as u8)),
            );
        } else if hover > 0.01 {
            let a = if t.dark { (18.0 * hover) as u8 } else { (8.0 * hover) as u8 };
            let col = if t.dark {
                Color32::from_white_alpha(a)
            } else {
                Color32::from_black_alpha(a)
            };
            ui.painter().rect_filled(tab_rect, inner_round, col);
        }

        let color = if active { t.text } else { t.text_dim };
        let galley = &galleys[i];
        ui.painter()
            .galley(tab_rect.center() - galley.size() / 2.0, galley.clone(), color);

        if resp.clicked() {
            clicked = Some(i);
        }
        x += w + gap;
    }
    clicked
}

fn search_field(ui: &mut egui::Ui, text: &mut String, t: &Theme) -> bool {
    let h = 28.0;
    let w = 220.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let rounding = Rounding::same(h * 0.5);
    ui.painter().rect_filled(rect, rounding, t.seg_fill);
    ui.painter()
        .rect_stroke(rect, rounding, Stroke::new(1.0, t.pill_stroke));

    let icon_rect = rect.shrink2(egui::vec2(11.0, 8.0));
    ui.painter().text(
        icon_rect.left_center(),
        egui::Align2::LEFT_CENTER,
        "🔍",
        egui::FontId::proportional(11.0),
        t.text_dim,
    );

    let text_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 30.0, rect.top() + 5.0),
        egui::pos2(rect.right() - 12.0, rect.bottom() - 5.0),
    );

    let mut child_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let resp = child_ui.add(
        egui::TextEdit::singleline(text)
            .frame(false)
            .hint_text(RichText::new("Search…").color(t.text_faint))
            .margin(egui::vec2(0.0, 0.0)),
    );
    resp.changed()
}

// ── App ──────────────────────────────────────────────────────────────────

struct App {
    lib: Library,
    theme: Theme,
    tab: Category,
    search: String,
    status: String,
    status_until: f64,
    covers: CoverLoader,
    textures: HashMap<String, TexState>,
    visible: HashSet<String>,
    filtered: Vec<usize>,
    filter_dirty: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let lib = Library::load();
        let theme = if lib.dark_mode { Theme::dark() } else { Theme::light() };
        install_theme(&cc.egui_ctx, &theme);
        Self {
            lib,
            theme,
            tab: Category::Game,
            search: String::new(),
            status: String::new(),
            status_until: 0.0,
            covers: CoverLoader::new(),
            textures: HashMap::new(),
            visible: HashSet::new(),
            filtered: Vec::new(),
            filter_dirty: true,
        }
    }

    fn set_status(&mut self, msg: impl Into<String>, now: f64) {
        self.status = msg.into();
        self.status_until = now + 3.0;
    }

    fn rebuild_filter(&mut self) {
        let q = self.search.to_lowercase();
        self.filtered = self
            .lib
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                e.category == self.tab && (q.is_empty() || e.name.to_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect();
        self.filter_dirty = false;
    }

    fn add_from_path(&mut self, p: std::path::PathBuf, now: f64) {
        let name = p
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".into());
        let cover = icons::cache_icon(&p);
        let n = self.lib.merge(vec![Entry {
            name,
            kind: Kind::Exe {
                path: p.to_string_lossy().into_owned(),
            },
            category: self.tab,
            cover,
        }]);
        if n > 0 {
            self.filter_dirty = true;
            self.set_status("Added 1 title", now);
        }
        self.lib.save();
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Fully transparent: the window shows whatever is behind it.
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.covers.poll(ctx, &mut self.textures) {
            ctx.request_repaint();
        }

        paint_backdrop(ctx, &self.theme);

        let now = ctx.input(|i| i.time);
        let prev_tab = self.tab;
        let prev_search = self.search.clone();
        let theme = self.theme;

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(egui::Margin::symmetric(20.0, 18.0)),
            )
            .show(ctx, |ui| {
                // ── Floating glass toolbar ─────────────────────────────
                let avail_w = ui.available_width();
                let toolbar_h = 56.0;
                let (toolbar_rect, _) = ui.allocate_exact_size(
                    egui::vec2(avail_w, toolbar_h),
                    egui::Sense::hover(),
                );
                let toolbar_rounding = Rounding::same(toolbar_h * 0.5);

                // shadow
                for i in 0..3 {
                    let t = i as f32 / 2.0;
                    let expand = 1.0 + t * 6.0;
                    let alpha = ((16.0 * (1.0 - t)) as u8).max(1);
                    ui.painter().rect_filled(
                        toolbar_rect
                            .translate(egui::vec2(0.0, 2.0 + t * 2.0))
                            .expand(expand),
                        Rounding::same(toolbar_h * 0.5 + expand),
                        Color32::from_black_alpha(alpha),
                    );
                }
                glass_panel(
                    ui.painter(),
                    toolbar_rect,
                    toolbar_rounding,
                    theme.toolbar_fill,
                    theme.pill_stroke,
                );

                let inner = toolbar_rect.shrink2(egui::vec2(16.0, 8.0));
                let mut tb_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                tb_ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);

                // "Library" badge — the liquid-glass title text
                glass_badge(&mut tb_ui, "Library", 15.0, &theme);
                tb_ui.add_space(10.0);

                let seg_labels = ["Games", "Apps"];
                let current = if self.tab == Category::Game { 0 } else { 1 };
                if let Some(i) = segmented(&mut tb_ui, &seg_labels, current, &theme) {
                    self.tab = if i == 0 { Category::Game } else { Category::App };
                }

                tb_ui.add_space(10.0);
                search_field(&mut tb_ui, &mut self.search, &theme);

                // right-side actions
                tb_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_pill(ui, "+ Add", &theme).clicked() {
                        #[cfg(target_os = "macos")]
                        let dialog = rfd::FileDialog::new().add_filter("Apps", &["app"]);
                        #[cfg(not(target_os = "macos"))]
                        let dialog =
                            rfd::FileDialog::new().add_filter("Programs", &["exe", "lnk"]);

                        if let Some(p) = dialog.pick_file() {
                            self.add_from_path(p, now);
                        }
                    }
                    ui.add_space(4.0);
                    if glass_pill(ui, "Scan", &theme, "scan").clicked() {
                        let mut found = scanner::scan_steam();
                        found.extend(scanner::scan_epic());
                        let n = self.lib.merge(found);
                        self.lib.save();
                        self.set_status(format!("Added {} new title(s)", n), now);
                        if n > 0 {
                            self.filter_dirty = true;
                        }
                    }
                    ui.add_space(4.0);
                    let dm_label = if theme.dark { "☀ Light" } else { "☾ Dark" };
                    if glass_pill(ui, dm_label, &theme, "dm").clicked() {
                        let new_dark = !theme.dark;
                        self.lib.dark_mode = new_dark;
                        self.theme = if new_dark { Theme::dark() } else { Theme::light() };
                        install_theme(ctx, &self.theme);
                        self.lib.save();
                        ctx.request_repaint();
                    }
                    ui.add_space(4.0);
                    let close_label = if self.lib.close_on_launch {
                        "Close: on"
                    } else {
                        "Close: off"
                    };
                    if glass_pill(ui, close_label, &theme, "close").clicked() {
                        self.lib.close_on_launch = !self.lib.close_on_launch;
                        self.lib.save();
                    }

                    if self.status_until > now && !self.status.is_empty() {
                        let remaining = (self.status_until - now).max(0.0);
                        let alpha = if remaining > 0.5 { 1.0 } else { remaining / 0.5 };
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(&self.status)
                                .color(Color32::from_rgba_unmultiplied(
                                    theme.accent.r(),
                                    theme.accent.g(),
                                    theme.accent.b(),
                                    (255.0 * alpha) as u8,
                                ))
                                .size(12.5),
                        );
                    }
                });

                if self.tab != prev_tab || self.search != prev_search {
                    self.filter_dirty = true;
                }
                if self.filter_dirty {
                    self.rebuild_filter();
                }

                ui.add_space(16.0);

                // ── Empty state ────────────────────────────────────────
                if self.filtered.is_empty() {
                    let center = ui.available_rect_before_wrap().center();
                    let panel = egui::Rect::from_center_size(center, egui::vec2(360.0, 140.0));
                    drop_shadow(ui.painter(), panel, 18.0, 1.0);
                    glass_panel(
                        ui.painter(),
                        panel,
                        Rounding::same(18.0),
                        theme.toolbar_fill,
                        theme.pill_stroke,
                    );
                    ui.painter().text(
                        panel.center() - egui::vec2(0.0, 18.0),
                        egui::Align2::CENTER_CENTER,
                        "No items",
                        egui::FontId::proportional(22.0),
                        theme.text,
                    );
                    ui.painter().text(
                        panel.center() + egui::vec2(0.0, 14.0),
                        egui::Align2::CENTER_CENTER,
                        "Click \"Scan\" or \"+ Add\" to get started",
                        egui::FontId::proportional(13.0),
                        theme.text_dim,
                    );
                    return;
                }

                // ── Grid ───────────────────────────────────────────────
                let spacing = egui::vec2(16.0, 20.0);
                let cols = (((ui.available_width() + spacing.x) / (CARD_W + spacing.x)) as usize)
                    .max(1);
                let rows = self.filtered.len().div_ceil(cols);
                let row_h = CARD_H + LABEL_H + spacing.y;

                self.visible.clear();
                let mut to_launch: Option<usize> = None;
                let mut to_remove: Option<usize> = None;

                {
                    let filtered = &self.filtered;
                    let lib = &self.lib;
                    let textures = &mut self.textures;
                    let covers = &mut self.covers;
                    let visible = &mut self.visible;

                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show_rows(ui, row_h, rows, |ui, range| {
                            for r in range {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = spacing;
                                    for c in 0..cols {
                                        let Some(&idx) = filtered.get(r * cols + c) else {
                                            break;
                                        };
                                        let entry = &lib.entries[idx];

                                        ui.vertical(|ui| {
                                            ui.set_width(CARD_W);
                                            let (rect, resp) = ui.allocate_exact_size(
                                                egui::vec2(CARD_W, CARD_H),
                                                egui::Sense::click(),
                                            );

                                            let hover = ui.ctx().animate_bool_with_time(
                                                egui::Id::new(("card_hover", idx)),
                                                resp.hovered(),
                                                0.12,
                                            );

                                            drop_shadow(
                                                ui.painter(),
                                                rect,
                                                CARD_ROUNDING,
                                                hover.max(0.35),
                                            );

                                            // glass card
                                            glass_panel(
                                                ui.painter(),
                                                rect,
                                                Rounding::same(CARD_ROUNDING),
                                                theme.card_fill,
                                                theme.card_stroke,
                                            );

                                            // subtle top sheen strip
                                            let sheen = egui::Rect::from_min_size(
                                                rect.min
                                                    + egui::vec2(CARD_ROUNDING * 0.7, 2.0),
                                                egui::vec2(
                                                    rect.width() - CARD_ROUNDING * 1.4,
                                                    18.0,
                                                ),
                                            );
                                            ui.painter().rect_filled(
                                                sheen,
                                                Rounding::same(9.0),
                                                Color32::from_white_alpha(if theme.dark {
                                                    16
                                                } else {
                                                    55
                                                }),
                                            );

                                            // request / track cover
                                            if let Some(path) = entry.cover.as_ref() {
                                                visible.insert(path.clone());
                                                if !textures.contains_key(path) {
                                                    if covers.request(path) {
                                                        textures
                                                            .insert(path.clone(), TexState::Loading);
                                                    } else {
                                                        textures.insert(
                                                            path.clone(),
                                                            TexState::Ready(None),
                                                        );
                                                    }
                                                }
                                            }

                                            let tex_state =
                                                entry.cover.as_ref().and_then(|p| textures.get(p));
                                            let is_ready =
                                                matches!(tex_state, Some(TexState::Ready(Some(_))));

                                            let fade = if let Some(path) = entry.cover.as_ref() {
                                                ui.ctx().animate_bool_with_time(
                                                    egui::Id::new(("tex_fade", path)),
                                                    is_ready,
                                                    0.25,
                                                )
                                            } else {
                                                1.0
                                            };

                                            let handle = match tex_state {
                                                Some(TexState::Ready(Some(h))) => Some(h),
                                                _ => None,
                                            };

                                            let img_rect = rect.shrink(IMG_INSET);
                                            if let Some(t_img) = handle {
                                                let alpha = (255.0 * fade) as u8;
                                                ui.painter().image(
                                                    t_img.id(),
                                                    img_rect,
                                                    egui::Rect::from_min_max(
                                                        egui::pos2(0.0, 0.0),
                                                        egui::pos2(1.0, 1.0),
                                                    ),
                                                    Color32::from_white_alpha(alpha),
                                                );
                                            } else {
                                                let letter = entry
                                                    .name
                                                    .chars()
                                                    .next()
                                                    .unwrap_or('?')
                                                    .to_string();
                                                ui.painter().text(
                                                    img_rect.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    letter,
                                                    egui::FontId::proportional(56.0),
                                                    theme.text_faint,
                                                );
                                            }

                                            // accent hairline on hover
                                            if hover > 0.01 {
                                                ui.painter().rect_stroke(
                                                    rect,
                                                    Rounding::same(CARD_ROUNDING),
                                                    Stroke::new(
                                                        1.5,
                                                        Color32::from_rgba_unmultiplied(
                                                            theme.accent.r(),
                                                            theme.accent.g(),
                                                            theme.accent.b(),
                                                            (200.0 * hover) as u8,
                                                        ),
                                                    ),
                                                );
                                            }

                                            ui.add_space(6.0);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&entry.name)
                                                        .size(12.5)
                                                        .color(theme.text),
                                                )
                                                .wrap_mode(egui::TextWrapMode::Truncate),
                                            );

                                            if resp.clicked() {
                                                to_launch = Some(idx);
                                            }
                                            resp.context_menu(|ui| {
                                                if ui.button("Remove").clicked() {
                                                    to_remove = Some(idx);
                                                    ui.close_menu();
                                                }
                                            });
                                        });
                                    }
                                });
                            }
                        });

                    textures.retain(|k, _| visible.contains(k));
                }

                if let Some(i) = to_launch {
                    launcher::launch(&self.lib.entries[i].kind);
                    if self.lib.close_on_launch {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                if let Some(i) = to_remove {
                    self.lib.entries.remove(i);
                    self.lib.save();
                    self.filter_dirty = true;
                }
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([600.0, 400.0])
            .with_title("Library")
            .with_transparent(true),
        ..Default::default()
    };
    eframe::run_native(
        "Library",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}