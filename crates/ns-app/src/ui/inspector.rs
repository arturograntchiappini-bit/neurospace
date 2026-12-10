//! The right panel: backlinks, outgoing links and tags of the open note (spec 5.3).

use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    Atom, AtomExt, Atoms, Button, Color32, CornerRadius, FontId, Galley, IdSalt, Response,
    RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, TextStyle, Ui, WidgetInfo, vec2,
};
use std::sync::Arc;

use ns_core::{Backlink, OutLink};

use crate::state::{InspectorCache, NoteAction, Workspace};
use crate::ui::sidebar::{paint_glyph, row_button};
use crate::ui::theme::{self, Palette, TypeScale, glyphs};

/// Draws the three sections; returns what the user clicked.
pub fn show(
    ui: &mut Ui,
    p: &Palette,
    workspace: &Workspace,
    cache: &mut InspectorCache,
) -> Option<NoteAction> {
    let mut collapsed = cache.collapsed;
    let data = cache.data(workspace);
    let action = ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            let counts = [data.backlinks.len(), data.outgoing.len(), data.tags.len()];
            let titles = ["Backlinks", "Outgoing links", "Tags"];
            let mut action = None;
            for (i, title) in titles.into_iter().enumerate() {
                if section_header(ui, p, &format!("{title} {}", counts[i]), collapsed[i]) {
                    collapsed[i] = !collapsed[i];
                }
                if collapsed[i] {
                    continue;
                }
                let shown = match i {
                    0 => backlinks(ui, p, &data.backlinks),
                    1 => outgoing(ui, p, &data.outgoing),
                    _ => tags(ui, p, &data.tags),
                };
                action = action.or(shown);
            }
            action
        })
        .inner;
    cache.collapsed = collapsed;
    action
}

/// A full-width header button: chevron, then «Title 5» in the section-header font; true when
/// clicked.
fn section_header(ui: &mut Ui, p: &Palette, text: &str, collapsed: bool) -> bool {
    let chevron = IdSalt::new("chevron");
    let side = ui.spacing().icon_width;
    let title = RichText::new(text)
        .font(theme::section_header_font())
        .color(p.text_secondary.to_color32());
    let atoms = Atoms::new((
        Atom::custom(chevron, vec2(side, side)),
        title.atom_shrink(true),
    ));
    let size = vec2(ui.available_width(), theme::TREE_ROW);
    let shown = Button::new(atoms)
        .frame_when_inactive(false)
        .truncate()
        .min_size(size)
        .atom_ui(ui);
    let glyph = if collapsed {
        glyphs::CHEVRON_RIGHT
    } else {
        glyphs::CHEVRON_DOWN
    };
    let color = p.text_secondary.to_color32();
    paint_glyph(ui, shown.rect(chevron), (glyph, TypeScale::SMALL), color);
    shown.response.clicked()
}

fn none_label(ui: &mut Ui, p: &Palette) {
    ui.label(RichText::new("None").color(p.text_secondary.to_color32()));
}

fn backlinks(ui: &mut Ui, p: &Palette, backlinks: &[Backlink]) -> Option<NoteAction> {
    if backlinks.is_empty() {
        none_label(ui, p);
    }
    let mut action = None;
    for backlink in backlinks {
        if card(ui, p, backlink.from.stem(), &backlink.context) {
            action = Some(NoteAction::Open(backlink.from.clone()));
        }
    }
    action
}

/// A backlink card: the source note's name over a one-line excerpt, both cut to the width with
/// «…»; the full name shows on hover. True when clicked.
fn card(ui: &mut Ui, p: &Palette, name: &str, excerpt: &str) -> bool {
    let width = ui.available_width();
    let inner = width - 2.0 * theme::CARD_PAD;
    let title = line(
        ui,
        name,
        (FontId::new(TypeScale::BODY, theme::bold_family()), p.accent),
        inner,
    );
    let small = FontId::proportional(TypeScale::SMALL);
    let body = line(ui, excerpt, (small, p.text_secondary), inner);
    let height = title.size().y + body.size().y + 2.0 * theme::CARD_PAD;
    let (_, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let label = format!("{name} {excerpt}");
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
    paint_card(ui, p, &response, [title, body]);
    response.on_hover_text(name).clicked()
}

/// The card's hover fill, focus ring and its two lines.
fn paint_card(ui: &Ui, p: &Palette, response: &Response, lines: [Arc<Galley>; 2]) {
    let rect = response.rect;
    let fill = if response.hovered() || response.has_focus() {
        p.hover.to_color32()
    } else {
        Color32::TRANSPARENT
    };
    let radius = CornerRadius::same(theme::TREE_ROW_RADIUS);
    ui.painter().rect_filled(rect, radius, fill);
    if response.has_focus() {
        let ring = ui.visuals().selection.stroke;
        let stroke = Stroke::new(ring.width, ring.color);
        ui.painter()
            .rect_stroke(rect, radius, stroke, StrokeKind::Inside);
    }
    let [title, body] = lines;
    let origin = rect.min + vec2(theme::CARD_PAD, theme::CARD_PAD);
    let below = origin + vec2(0.0, title.size().y);
    ui.painter().galley(origin, title, p.accent.to_color32());
    ui.painter()
        .galley(below, body, p.text_secondary.to_color32());
}

/// `text` laid out on one row of `width`, ending in «…» when it does not fit.
fn line(ui: &Ui, text: &str, (font, color): (FontId, theme::Rgba), width: f32) -> Arc<Galley> {
    let format = TextFormat::simple(font, color.to_color32());
    let mut job = LayoutJob::single_section(text.to_owned(), format);
    job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

fn outgoing(ui: &mut Ui, p: &Palette, links: &[OutLink]) -> Option<NoteAction> {
    if links.is_empty() {
        none_label(ui, p);
    }
    let mut action = None;
    for out in links {
        let target = out.link.target.as_str();
        if out.link.is_attachment() {
            attachment_row(ui, p, target);
        } else if out.resolved.is_none() {
            let parts = [(target, p.accent), ("  not created yet", p.text_secondary)];
            action = follow_if_clicked(ui, &parts, target).or(action);
        } else {
            action = follow_if_clicked(ui, &[(target, p.accent)], target).or(action);
        }
    }
    action
}

fn follow_if_clicked(
    ui: &mut Ui,
    parts: &[(&str, theme::Rgba)],
    target: &str,
) -> Option<NoteAction> {
    row_button(ui, parts)
        .clicked()
        .then(|| NoteAction::Follow(target.to_owned()))
}

/// An attachment is shown but cannot be followed: it is a file, not a note.
fn attachment_row(ui: &mut Ui, p: &Palette, target: &str) {
    let font = TextStyle::Body.resolve(ui.style());
    let mut job = LayoutJob::default();
    let primary = TextFormat::simple(font.clone(), p.text_primary.to_color32());
    let secondary = TextFormat::simple(font, p.text_secondary.to_color32());
    job.append(target, 0.0, primary);
    job.append("  attachment", 0.0, secondary);
    ui.label(job);
}

fn tags(ui: &mut Ui, p: &Palette, tags: &[String]) -> Option<NoteAction> {
    if tags.is_empty() {
        none_label(ui, p);
    }
    ui.horizontal_wrapped(|ui| {
        for tag in tags {
            theme::chip_frame(p).show(ui, |ui| ui.label(format!("#{tag}")));
        }
    });
    None
}
