//! The right panel: backlinks, outgoing links and tags of the open note (spec 5.3).

use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    Atom, AtomExt, Atoms, Button, Color32, CornerRadius, FontId, Galley, Id, IdSalt, Response,
    RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, TextStyle, Ui, WidgetInfo, vec2,
};
use std::sync::Arc;

use ns_core::{Backlink, OutLink};

use crate::state::{InspectorCache, InspectorData, NoteAction, Section, Workspace};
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
            let mut action = None;
            for section in Section::ALL {
                let i = section as usize;
                if section_header(ui, p, &header_text(section, data), collapsed[i]) {
                    collapsed[i] = !collapsed[i];
                }
                if !collapsed[i] {
                    action = action.or(section_body(ui, p, section, data));
                }
            }
            action
        })
        .inner;
    cache.collapsed = collapsed;
    action
}

/// «Backlinks 5»: the section title and how many entries it holds.
fn header_text(section: Section, data: &InspectorData) -> String {
    let count = match section {
        Section::Backlinks => data.backlinks.len(),
        Section::Outgoing => data.outgoing.len(),
        Section::Tags => data.tags.len(),
    };
    format!("{} {count}", section.title())
}

fn section_body(
    ui: &mut Ui,
    p: &Palette,
    section: Section,
    data: &InspectorData,
) -> Option<NoteAction> {
    match section {
        Section::Backlinks => backlinks(ui, p, &data.backlinks),
        Section::Outgoing => outgoing(ui, p, &data.outgoing),
        Section::Tags => {
            tags(ui, p, &data.tags);
            None
        }
    }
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
    let response = &shown.response;
    response.widget_info(|| WidgetInfo::labeled(Role::DisclosureTriangle, true, text));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_expanded(!collapsed);
    });
    response.clicked()
}

fn none_label(ui: &mut Ui, p: &Palette) {
    ui.label(RichText::new("None").color(p.text_secondary.to_color32()));
}

fn backlinks(ui: &mut Ui, p: &Palette, backlinks: &[Backlink]) -> Option<NoteAction> {
    if backlinks.is_empty() {
        none_label(ui, p);
    }
    let height = card_height(ui);
    let step = height + ui.spacing().item_spacing.y;
    // Cards have one fixed height, so only those in view are built: the rest is empty space.
    let top = ui.cursor().min.y;
    let view = ui.clip_rect();
    let first = ((view.min.y - top) / step).floor().max(0.0) as usize;
    let last = ((view.max.y - top) / step).ceil().max(0.0) as usize;
    let focused = focused_card(ui);
    let mut action = None;
    let mut next = 0;
    for i in built_cards(backlinks.len(), (first, last), focused) {
        ui.add_space((i - next) as f32 * step);
        let Some(backlink) = backlinks.get(i) else {
            break;
        };
        if card(ui, p, (i, backlink), height) {
            action = Some(NoteAction::Open(backlink.from.clone()));
        }
        next = i + 1;
    }
    ui.add_space((backlinks.len() - next) as f32 * step);
    action
}

/// The cards to build out of `len`: those in the visible range `first..last` and one more on
/// each side (so Tab can enter a neighbour and egui scrolls it into view), plus the focused card
/// and its neighbours (egui drops focus from ids not built in a pass). In ascending order.
fn built_cards(len: usize, (first, last): (usize, usize), focused: Option<usize>) -> Vec<usize> {
    let mut wanted: Vec<usize> =
        (first.saturating_sub(1)..last.saturating_add(1).min(len)).collect();
    if let Some(at) = focused {
        wanted.extend((at.saturating_sub(1)..=at + 1).filter(|&i| i < len));
    }
    wanted.sort_unstable();
    wanted.dedup();
    wanted
}

fn card_id(ui: &Ui, index: usize) -> Id {
    ui.make_persistent_id(("card", index))
}

/// The index of the card that holds the keyboard focus, remembered from the last pass.
fn focused_card(ui: &Ui) -> Option<usize> {
    let remembered =
        ui.data(|data| data.get_temp::<usize>(ui.make_persistent_id("focused_card")))?;
    let focus = ui.memory(|memory| memory.focused());
    (focus == Some(card_id(ui, remembered))).then_some(remembered)
}

/// Height of every backlink card: a name row, an excerpt row and the padding.
fn card_height(ui: &Ui) -> f32 {
    let rows = ui.fonts_mut(|fonts| {
        let name = FontId::new(TypeScale::BODY, theme::bold_family());
        fonts.row_height(&name) + fonts.row_height(&FontId::proportional(TypeScale::SMALL))
    });
    rows + 2.0 * theme::CARD_PAD
}

/// A backlink card: the source note's name over a one-line excerpt, both cut to the width with
/// «…»; the full name shows on hover. True when clicked. `index` keys the widget id, so a card
/// keeps its focus while scrolled out of view.
fn card(ui: &mut Ui, p: &Palette, (index, backlink): (usize, &Backlink), height: f32) -> bool {
    let (name, excerpt) = (backlink.from.stem(), backlink.context.as_str());
    let width = ui.available_width();
    let inner = width - 2.0 * theme::CARD_PAD;
    let bold = FontId::new(TypeScale::BODY, theme::bold_family());
    let title = line(ui, name, (bold, p.accent), inner);
    let small = FontId::proportional(TypeScale::SMALL);
    let body = line(ui, excerpt, (small, p.text_secondary), inner);
    let (_, rect) = ui.allocate_space(vec2(width, height));
    let response = ui.interact(rect, card_id(ui, index), Sense::click());
    if response.has_focus() {
        ui.data_mut(|data| data.insert_temp(ui.make_persistent_id("focused_card"), index));
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{name} {excerpt}")));
    paint_card(ui, p, &response, [title, body]);
    response.on_hover_text(name).clicked()
}

/// The card's hover fill, focus ring and its two lines.
fn paint_card(ui: &Ui, p: &Palette, response: &Response, lines: [Arc<Galley>; 2]) {
    let ink = response.hovered() || response.has_focus();
    paint_frame(ui, p, response);
    let [title, body] = lines;
    let origin = response.rect.min + vec2(theme::CARD_PAD, theme::CARD_PAD);
    let below = origin + vec2(0.0, title.size().y);
    // On the hover fill both lines take the primary colour: it keeps AA over every glass.
    let paint = |at, galley: Arc<Galley>| {
        if ink {
            let color = p.text_primary.to_color32();
            ui.painter()
                .galley_with_override_text_color(at, galley, color);
        } else {
            ui.painter().galley(at, galley, Color32::PLACEHOLDER);
        }
    };
    paint(origin, title);
    paint(below, body);
}

/// Paints the hover fill of a backlink card and, while it has keyboard focus, the 2 pt focus
/// ring, under its text.
fn paint_frame(ui: &Ui, p: &Palette, response: &Response) {
    let fill = if response.hovered() || response.has_focus() {
        p.hover.to_color32()
    } else {
        Color32::TRANSPARENT
    };
    let radius = CornerRadius::same(theme::TREE_ROW_RADIUS);
    ui.painter().rect_filled(response.rect, radius, fill);
    if response.has_focus() {
        let ring = ui.visuals().selection.stroke;
        let stroke = Stroke::new(ring.width, ring.color);
        ui.painter()
            .rect_stroke(response.rect, radius, stroke, StrokeKind::Inside);
    }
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

fn tags(ui: &mut Ui, p: &Palette, tags: &[String]) {
    if tags.is_empty() {
        none_label(ui, p);
    }
    ui.horizontal_wrapped(|ui| {
        for tag in tags {
            theme::chip_frame(p).show(ui, |ui| ui.label(format!("#{tag}")));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::built_cards;

    #[test]
    fn should_build_the_visible_range_with_one_card_on_each_side() {
        assert_eq!(
            built_cards(100, (10, 14), None),
            (9..15).collect::<Vec<_>>()
        );
        assert_eq!(built_cards(5, (0, 50), None), (0..5).collect::<Vec<_>>());
    }

    #[test]
    fn should_always_build_the_focused_card_and_its_neighbours() {
        let built = built_cards(100, (10, 14), Some(60));
        assert_eq!(built, [9, 10, 11, 12, 13, 14, 59, 60, 61]);
        assert_eq!(built_cards(3, (0, 1), Some(2)), [0, 1, 2]);
    }
}
