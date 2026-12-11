//! Layout of the main window (spec 9.2) on the surfaces of spec 9.6.

use std::path::Path;
use std::time::Instant;

use eframe::egui::{
    Align, Button, CentralPanel, Frame, Label, Layout, Margin, Panel, Popup, Response, RichText,
    Ui, UiBuilder, vec2,
};

use crate::state::notice::{Notice, NoticeBoard, NoticeKind};
use crate::state::panels::ViewMode;
use crate::state::settings::Settings;
use crate::state::sync_panel::SyncPill;
use crate::state::{Workspace, panels};
use crate::ui::menu::{self, MenuOutcome};
use crate::ui::theme::{self, DOCUMENT_PADDING, GUTTER, Palette, TypeScale, glyphs};
use crate::ui::top_bar::{self, Density, VaultChoice};

/// A side panel never takes more than this fraction of the window width.
pub const SIDE_PANEL_MAX_FRACTION: f32 = 0.3;
const GAP: i8 = GUTTER as i8;
const PADDING_X: i8 = 12;
const PADDING_Y: i8 = 8;
const LEFT_PANEL_WIDTH: f32 = 240.0;
const LEFT_PANEL_MIN: f32 = 180.0;
const RIGHT_PANEL_WIDTH: f32 = 260.0;
const RIGHT_PANEL_MIN: f32 = 200.0;

/// Which side panels are open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sidebars {
    /// The file panel on the left.
    pub left: bool,
    /// The links panel on the right.
    pub right: bool,
}

impl Default for Sidebars {
    fn default() -> Sidebars {
        Sidebars {
            left: true,
            right: true,
        }
    }
}

/// What the top bar shows and may change.
pub struct TopBar<'a> {
    /// Name and folder of the open vault.
    pub vault: (&'a str, &'a Path),
    /// Open state of the side panels, toggled by «Toggle sidebar» and «Links panel».
    pub sidebars: &'a mut Sidebars,
    /// Settings the «Menu» menu edits; its recent vaults fill the vault switcher.
    pub settings: &'a mut Settings,
    /// The view shown now.
    pub mode: ViewMode,
    /// The sync pill.
    pub sync: &'a SyncPill,
}

fn glass_panel_frame(p: &Palette, outer: Margin) -> Frame {
    theme::glass_frame(p)
        .inner_margin(Margin::symmetric(PADDING_X, PADDING_Y))
        .outer_margin(outer)
}

/// Draws the highlight along the top edge of the glass panel `ui` is the content of.
fn paint_panel_highlight(ui: &Ui, p: &Palette) {
    let padding = vec2(f32::from(PADDING_X), f32::from(PADDING_Y));
    theme::paint_top_highlight(ui.painter(), ui.max_rect().expand2(padding), p);
}

fn flat_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(Button::new(text).frame_when_inactive(false))
}

/// What the user asked for in the top bar this frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TopBarOutcome {
    /// What the «Menu» menu did.
    pub menu: MenuOutcome,
    /// «New note» was pressed.
    pub new_note: bool,
    /// «Search» was pressed.
    pub quick_open: bool,
    /// A segment of the view control was pressed.
    pub set_view: Option<ViewMode>,
    /// The sync pill was pressed.
    pub open_sync: bool,
    /// The vault switcher chose something.
    pub vault: Option<VaultChoice>,
}

/// The top bar: sidebar toggle and vault switcher, the view control, then the actions, the sync
/// pill and the menu.
pub fn top_bar(ui: &mut Ui, p: &Palette, bar: TopBar<'_>) -> TopBarOutcome {
    let outer = Margin {
        left: GAP,
        right: GAP,
        top: GAP,
        bottom: 0,
    };
    let panel = Panel::top("top_bar")
        .show_separator_line(false)
        .frame(glass_panel_frame(p, outer));
    panel
        .show(ui, |ui| {
            paint_panel_highlight(ui, p);
            ui.horizontal(|ui| top_bar_row(ui, p, bar)).inner
        })
        .inner
}

/// Runs `add` in a cluster whose width is remembered from the previous frame; `pad` turns that
/// width into the space to leave before it. Widgets are created in visual order (left to right)
/// so that Tab follows the eye. Until the width is known the cluster is measured unseen, so it
/// never flashes in the wrong place for a frame.
fn measured<R>(
    ui: &mut Ui,
    key: &str,
    pad: impl FnOnce(&Ui, f32) -> f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let id = ui.scope_id().with(key);
    let known: Option<f32> = ui.data(|data| data.get_temp(id));
    let space = pad(ui, known.unwrap_or(0.0));
    ui.add_space(space.max(0.0));
    let start = ui.cursor().left();
    let builder = if known.is_some() {
        UiBuilder::new()
    } else {
        UiBuilder::new().invisible()
    };
    let result = ui.scope_builder(builder, add).inner;
    let width = ui.cursor().left() - start;
    if (width - known.unwrap_or(0.0)).abs() > 0.5 {
        ui.data_mut(|data| data.insert_temp(id, width));
        ui.ctx().request_repaint();
    }
    result
}

const RIGHT_KEY: &str = "right_cluster_width";

/// Adds `add` at the right end of the row.
fn right_aligned<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let pad = |ui: &Ui, width: f32| ui.available_width() - width;
    measured(ui, RIGHT_KEY, pad, add)
}

/// Adds `add` centred on `centre_x`, but never so far right that the right cluster (whose
/// width is remembered from the last frame) no longer fits, and never left of what is there.
fn centred<R>(ui: &mut Ui, centre_x: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let right_id = ui.scope_id().with(RIGHT_KEY);
    let right: f32 = ui.data(|data| data.get_temp(right_id)).unwrap_or(0.0);
    let pad = |ui: &Ui, width: f32| {
        let room = ui.available_width() - width - right - ui.spacing().item_spacing.x * 2.0;
        (centre_x - width / 2.0 - ui.cursor().left()).min(room)
    };
    measured(ui, "centre_cluster_width", pad, add)
}

fn top_bar_row(ui: &mut Ui, p: &Palette, bar: TopBar<'_>) -> TopBarOutcome {
    let density = Density::of(ui.ctx().content_rect().width());
    if density == Density::Tiny {
        ui.spacing_mut().item_spacing.x = theme::BAR_TINY_SPACING;
    }
    let toggle = top_bar::icon_button(ui, glyphs::SIDEBAR, "Toggle sidebar", None);
    if toggle.clicked() {
        bar.sidebars.left = !bar.sidebars.left;
    }
    let recent = &bar.settings.recent_vaults;
    let vault = top_bar::vault_switcher(ui, (p, density), bar.vault, recent);
    let middle = ui.max_rect().center().x;
    let view = |ui: &mut Ui| top_bar::segmented(ui, p, bar.mode, density);
    let set_view = centred(ui, middle, view);
    let right = right_aligned(ui, |ui| right_cluster(ui, p, bar, density));
    TopBarOutcome {
        vault,
        set_view,
        ..right
    }
}

fn right_cluster(ui: &mut Ui, p: &Palette, bar: TopBar<'_>, density: Density) -> TopBarOutcome {
    let mut outcome = TopBarOutcome::default();
    let iconic = density != Density::Full;
    let new = (glyphs::NOTE_PLUS, "New note", "Ctrl+N");
    outcome.new_note = top_bar::action_button(ui, new, iconic).clicked();
    let search = (glyphs::SEARCH, "Search", "Ctrl+O");
    outcome.quick_open = top_bar::action_button(ui, search, iconic).clicked();
    outcome.open_sync = top_bar::sync_pill(ui, p, bar.sync, density).clicked();
    let links = &mut bar.sidebars.right;
    outcome.menu = menu::menu_button(ui, p, bar.settings, links);
    outcome
}

/// What the status strip reports besides the notice.
pub struct Strip<'a> {
    /// The open vault: word count and ignored files.
    pub workspace: &'a Workspace,
    /// The time notices expire by; tests move it instead of sleeping.
    pub now: Instant,
}

/// The slim glass strip at the bottom: word count, ignored files and the notice.
pub fn status_strip(ui: &mut Ui, p: &Palette, notices: &mut NoticeBoard, strip: Strip<'_>) {
    let now = strip.now;
    let outer = Margin {
        left: GAP,
        right: GAP,
        top: 0,
        bottom: GAP,
    };
    let frame = theme::strip_frame(p)
        .inner_margin(Margin::symmetric(PADDING_X, theme::STRIP_PADDING_Y))
        .outer_margin(outer);
    if let Some(left) = notices.time_left(now) {
        ui.ctx().request_repaint_after(left);
    }
    let panel = Panel::bottom("status_strip")
        .show_separator_line(false)
        .frame(frame);
    panel.show(ui, |ui| {
        ui.set_min_height(ui.spacing().interact_size.y);
        ui.horizontal(|ui| strip_row(ui, p, strip, notices));
    });
}

fn strip_row(ui: &mut Ui, p: &Palette, strip: Strip<'_>, notices: &mut NoticeBoard) {
    let workspace = strip.workspace;
    if workspace.open_note().is_some() {
        ui.label(panels::counted(workspace.word_count(), "word", "words"));
    }
    ignored_label(ui, workspace);
    if let Some(notice) = notices.current(strip.now).cloned() {
        // Bottom right, next to the window edge: the dismiss button comes first.
        let layout = Layout::right_to_left(Align::Center);
        ui.with_layout(layout, |ui| notice_row(ui, p, &notice, notices));
    }
}

fn ignored_label(ui: &mut Ui, workspace: &Workspace) {
    let ignored = workspace.index().ignored();
    if ignored.is_empty() {
        return;
    }
    let text = panels::counted(ignored.len(), "file ignored", "files ignored");
    // A button, not a label: keyboard and screen-reader users open the list too.
    let button = flat_button(ui, &text);
    Popup::menu(&button).show(|ui| {
        for line in panels::ignored_lines(ignored) {
            ui.label(line);
        }
    });
}

/// A notice: icon by kind (an error's icon in the danger colour), text in secondary text (all of
/// it on hover), and a button that dismisses it. Errors stay until dismissed. Laid out right to
/// left: the button comes first, then the text in a box that leaves room for the icon, which is
/// added last and so sits leftmost.
fn notice_row(ui: &mut Ui, p: &Palette, notice: &Notice, notices: &mut NoticeBoard) {
    let dismiss = theme::icon(ui, glyphs::CLOSE, TypeScale::ICON);
    let dismiss = ui.add(Button::new(dismiss).frame_when_inactive(false));
    if top_bar::named(dismiss, "Dismiss", None).clicked() {
        notices.dismiss();
    }
    let (glyph, color, text) = match notice.kind {
        NoticeKind::Info => (glyphs::INFO, p.text_secondary, notice.text.clone()),
        NoticeKind::Error => (
            glyphs::CIRCLE_ALERT,
            p.danger,
            format!("Error: {}", notice.text),
        ),
    };
    // Right to left: the text goes in a box that leaves room for the icon, added after it.
    let icon = theme::icon(ui, glyph, TypeScale::ICON).color(color.to_color32());
    let room = ui.available_width() - TypeScale::ICON - 2.0 * ui.spacing().item_spacing.x;
    ui.scope(|ui| {
        ui.set_max_width(room.max(0.0));
        let text = RichText::new(&text)
            .size(TypeScale::BODY)
            .color(p.text_secondary.to_color32());
        ui.add(Label::new(text).truncate())
            .on_hover_text(&notice.text);
    });
    ui.label(icon);
}

/// A bottom strip that shows only the notice, for screens without a status strip.
pub fn notice_strip(ui: &mut Ui, p: &Palette, notices: &mut NoticeBoard, now: Instant) {
    let Some(notice) = notices.current(now).cloned() else {
        return;
    };
    if let Some(left) = notices.time_left(now) {
        ui.ctx().request_repaint_after(left);
    }
    let frame = theme::strip_frame(p)
        .inner_margin(Margin::symmetric(PADDING_X, theme::STRIP_PADDING_Y))
        .outer_margin(Margin::same(GAP));
    Panel::bottom("notice_strip")
        .show_separator_line(false)
        .frame(frame)
        .show(ui, |ui| {
            let layout = Layout::right_to_left(Align::Center);
            ui.with_layout(layout, |ui| notice_row(ui, p, &notice, notices));
        });
}

/// The left glass panel; `content` draws inside it. `None` while it is collapsed.
pub fn left_panel<R>(
    ui: &mut Ui,
    p: &Palette,
    open: &mut bool,
    content: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let panel = sized(
        ui,
        Panel::left("left_panel"),
        LEFT_PANEL_WIDTH,
        LEFT_PANEL_MIN,
    )
    .frame(glass_panel_frame(p, side_margin(true)));
    show_side_panel(ui, panel, open, |ui| {
        paint_panel_highlight(ui, p);
        content(ui)
    })
}

/// The right glass panel; `content` draws inside it. `None` while it is collapsed.
pub fn right_panel<R>(
    ui: &mut Ui,
    p: &Palette,
    open: &mut bool,
    content: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let panel = sized(
        ui,
        Panel::right("right_panel"),
        RIGHT_PANEL_WIDTH,
        RIGHT_PANEL_MIN,
    )
    .frame(glass_panel_frame(p, side_margin(false)));
    show_side_panel(ui, panel, open, |ui| {
        paint_panel_highlight(ui, p);
        content(ui)
    })
}

/// Gives `panel` its default and minimum width, both capped so that it never takes more than
/// `SIDE_PANEL_MAX_FRACTION` of the window (the text size can make the window small in points).
fn sized(ui: &Ui, panel: Panel, default: f32, min: f32) -> Panel {
    let max = ui.ctx().content_rect().width() * SIDE_PANEL_MAX_FRACTION;
    // `default_size` widens the range to include itself, so the range comes last.
    panel.default_size(default).size_range(min.min(max)..=max)
}

/// Outer margin of a side panel: the window-edge gutter on its outer side only.
fn side_margin(on_left: bool) -> Margin {
    let (left, right) = if on_left { (GAP, 0) } else { (0, GAP) };
    Margin {
        left,
        right,
        top: GAP,
        bottom: GAP,
    }
}

fn show_side_panel<R>(
    ui: &mut Ui,
    panel: Panel,
    open: &mut bool,
    content: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let shown = panel
        .show_separator_line(false)
        .show_collapsible(ui, open, content);
    shown.map(|shown| shown.inner)
}

/// The solid document surface; `content` draws the note, the preview or the graph on it.
pub fn document_area<R>(ui: &mut Ui, p: &Palette, content: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = theme::document_frame(p)
        .inner_margin(Margin::same(DOCUMENT_PADDING))
        .outer_margin(Margin::same(GAP));
    CentralPanel::default().frame(frame).show(ui, content).inner
}

#[cfg(test)]
mod tests {
    use eframe::egui::{CentralPanel, Context};

    use super::*;

    /// Whether the cluster was drawn visible, in each of `frames` frames of one context.
    fn cluster_visibility(frames: usize) -> Vec<bool> {
        let ctx = Context::default();
        let mut seen = Vec::new();
        for _ in 0..frames {
            let mut output = ctx.run_ui(Default::default(), |ui| {
                CentralPanel::default().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        right_aligned(ui, |ui| seen.push(ui.is_visible()));
                    });
                });
            });
            output.textures_delta.clear();
        }
        seen
    }

    #[test]
    fn should_not_draw_the_right_cluster_before_its_width_is_known() {
        assert_eq!(cluster_visibility(3), [false, true, true]);
    }
}
