//! The note in the centre pane: the editor with light Markdown colouring, or the preview
//! with clickable wikilinks (spec 9.2, 9.6, appendix A.3).

use std::sync::Arc;
use std::time::Instant;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    FontFamily, FontId, Frame, Galley, Id, Label, Rect, RichText, ScrollArea, Sense, Stroke,
    TextBuffer, TextEdit, Ui, UiBuilder, pos2, vec2,
};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use ns_core::NoteKey;

use crate::state::markup::{self, SpanKind};
use crate::state::{NoteAction, Workspace};
use crate::ui::theme::{
    EDITOR_COLUMN_MAX, EDITOR_PADDING, Palette, Rgba, TypeScale, bold_family, heading_size,
    preview_text_styles, writer_bold_family, writer_family,
};

const EDITOR_HINT: &str = "Write your note";
const LINK_UNDERLINE: f32 = 1.0;
const WEB_LINKS_ONLY: &str = "Only web links open from a note";

/// Whether the note is shown rendered, and the preview's cache.
#[derive(Default)]
pub struct EditorState {
    /// True while the preview replaces the editor.
    pub preview: bool,
    cache: CommonMarkCache,
    /// The note the editor last drew and the id of its `TextEdit`.
    drawn: Option<(NoteKey, Id)>,
}

/// Draws the open note (or a hint when none is open); returns the link the user followed.
pub fn show(
    ui: &mut Ui,
    p: &Palette,
    workspace: &mut Workspace,
    state: &mut EditorState,
) -> Option<NoteAction> {
    if workspace.open_note().is_none() {
        ui.label(RichText::new(NO_NOTE_HINT).color(p.text_secondary.to_color32()));
        return None;
    }
    let key = workspace.open_note().map(|open| open.path.key());
    ScrollArea::vertical()
        .id_salt((key, state.preview))
        .auto_shrink(false)
        .show(ui, |ui| {
            centred_column(ui, |ui| {
                let renamed = title(ui, p, workspace);
                let followed = if state.preview {
                    preview(ui, workspace, &mut state.cache)
                } else {
                    edit(ui, p, workspace, state);
                    None
                };
                renamed.or(followed)
            })
        })
        .inner
}

const NO_NOTE_HINT: &str =
    "No note is open. Pick one in the list, press Ctrl+O to find one, or Ctrl+N to create one.";

/// The note's name on one line, ellipsised when too long; a double click asks to rename it, as
/// the tree does.
fn title(ui: &mut Ui, p: &Palette, workspace: &Workspace) -> Option<NoteAction> {
    let path = &workspace.open_note()?.path;
    let text = RichText::new(path.stem())
        .font(FontId::new(TypeScale::TITLE, bold_family()))
        .color(p.text_primary.to_color32());
    let response = ui.add(Label::new(text).truncate().sense(Sense::click()));
    ui.add_space(TypeScale::TITLE / 2.0);
    response
        .double_clicked()
        .then(|| NoteAction::Rename(path.clone()))
}

/// Runs `add` in a column at most `EDITOR_COLUMN_MAX` wide with `EDITOR_PADDING` kept free on
/// each side, centred in the space left.
fn centred_column<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let space = ui.available_rect_before_wrap();
    let width = (space.width() - 2.0 * EDITOR_PADDING).clamp(0.0, EDITOR_COLUMN_MAX);
    let left = space.left() + (space.width() - width) / 2.0;
    let column = Rect::from_min_size(pos2(left, space.top()), vec2(width, space.height()));
    ui.scope_builder(UiBuilder::new().max_rect(column), add)
        .inner
}

/// The text of the open note in a plain-text editor. The buffer is the workspace's own, read
/// afresh every frame, so a text the reload adopted shows at once. The editor takes the focus
/// when another note opens, and keeps it when the workspace replaces the text under it. Its id
/// changes with the note and with every such replacement, so Ctrl+Z cannot bring back older text.
///
/// shortcut: the buffer is cloned each frame (up to the 4 MiB note limit); upgrade to editing in
/// place if profiling ever shows it.
fn edit(ui: &mut Ui, p: &Palette, workspace: &mut Workspace, state: &mut EditorState) {
    let Some(open) = workspace.open_note() else {
        return;
    };
    let (key, mut text) = (open.path.key(), open.buffer().to_owned());
    let id = Id::unique(("editor", &key, workspace.buffer_generation()));
    let focus = take_focus(ui, state, &key, id);
    let mut layouter = |ui: &Ui, buffer: &dyn TextBuffer, wrap_width: f32| {
        colour(ui, p, buffer.as_str(), wrap_width)
    };
    let editor = TextEdit::multiline(&mut text)
        .id(id)
        .frame(Frame::NONE)
        .font(FontId::new(TypeScale::EDITOR_BODY, writer_family()))
        .hint_text(EDITOR_HINT)
        .desired_width(f32::INFINITY)
        .min_size(vec2(0.0, ui.clip_rect().height()))
        .layouter(&mut layouter);
    let response = ui.add(editor).accessible_name(EDITOR_HINT);
    if focus {
        response.request_focus();
    }
    if response.changed() {
        workspace.edit(text, Instant::now());
    }
}

/// Records the note and id being drawn; true when the editor should take the focus now: a
/// different note, or the same one with the focus on the id it replaces.
fn take_focus(ui: &Ui, state: &mut EditorState, key: &NoteKey, id: Id) -> bool {
    let previous = state.drawn.replace((key.clone(), id));
    let Some((old_key, old_id)) = previous else {
        return true;
    };
    old_key != *key || (old_id != id && ui.memory(|memory| memory.has_focus(old_id)))
}

/// How a span of `kind` is drawn: body in iA Writer, headings bold and larger, syntax characters
/// quiet, code in JetBrains Mono.
fn span_format(kind: SpanKind, p: &Palette) -> TextFormat {
    let body = |family, size, color: Rgba| TextFormat {
        line_height: Some(size * TypeScale::EDITOR_LINE_HEIGHT),
        ..TextFormat::simple(FontId::new(size, family), color.to_color32())
    };
    let size = TypeScale::EDITOR_BODY;
    match kind {
        SpanKind::Plain => body(writer_family(), size, p.text_primary),
        SpanKind::Syntax => body(writer_family(), size, p.text_tertiary),
        SpanKind::Strong => body(writer_bold_family(), size, p.text_primary),
        SpanKind::Heading(level) => body(writer_bold_family(), heading_size(level), p.text_primary),
        SpanKind::Link => TextFormat {
            underline: Stroke::new(LINK_UNDERLINE, p.accent.to_color32()),
            ..body(writer_family(), size, p.accent)
        },
        SpanKind::Code => TextFormat {
            background: p.hover.to_color32(),
            ..body(FontFamily::Monospace, TypeScale::CODE, p.text_secondary)
        },
    }
}

/// Lays `text` out span by span with `span_format`.
fn colour(ui: &Ui, p: &Palette, text: &str, wrap_width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    for (range, kind) in markup::highlight(text) {
        job.append(&text[range], 0.0, span_format(kind, p));
    }
    if job.sections.is_empty() {
        // An empty layout has no height, and the caret would be invisible.
        job.append("", 0.0, span_format(SpanKind::Plain, p));
    }
    job.wrap.max_width = wrap_width;
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// The rendered note. Wikilinks became links to `ns-note:` destinations; those and every link
/// that must not open (anything but http and https) are registered as link hooks, so that a click
/// is reported to us instead of opening a browser or a file.
fn preview(ui: &mut Ui, workspace: &Workspace, cache: &mut CommonMarkCache) -> Option<NoteAction> {
    let open = workspace.open_note()?;
    let markdown = markup::wikilinks_to_markdown(open.buffer());
    let destinations = markup::note_link_destinations(&markdown);
    let blocked = markup::blocked_link_destinations(&markdown);
    cache.link_hooks_clear();
    for destination in destinations.iter().chain(&blocked) {
        cache.add_link_hook(destination.clone());
    }
    ui.scope(|ui| {
        preview_text_styles(ui.style_mut());
        CommonMarkViewer::new().show(ui, cache, &markdown);
    });
    let clicked = |destination: &&String| cache.get_link_hook(destination) == Some(true);
    if let Some(destination) = destinations.iter().find(clicked) {
        return markup::note_link_target(destination).map(NoteAction::Follow);
    }
    blocked
        .iter()
        .any(|destination| clicked(&destination))
        .then(|| NoteAction::Inform(WEB_LINKS_ONLY.to_owned()))
}

#[cfg(test)]
mod tests {
    use eframe::egui::{CentralPanel, Context, Theme};

    use super::*;
    use crate::ui::theme::{Material, palette};

    #[test]
    fn should_format_spans_by_kind() {
        let p = palette(Theme::Light, Material::Opaque);
        let of = |kind| span_format(kind, &p);
        let plain = of(SpanKind::Plain);
        assert_eq!(plain.font_id, FontId::new(16.0, writer_family()));
        assert_eq!(plain.line_height, Some(16.0 * 1.55));
        for (level, size) in [(1, 26.0), (2, 21.0), (3, 18.0)] {
            let font = of(SpanKind::Heading(level)).font_id;
            assert_eq!(font, FontId::new(size, writer_bold_family()));
        }
        assert_eq!(of(SpanKind::Syntax).color, p.text_tertiary.to_color32());
        let code = of(SpanKind::Code).font_id;
        assert_eq!(code, FontId::new(14.5, FontFamily::Monospace));
    }

    #[test]
    fn should_lay_out_an_empty_note_with_a_visible_caret_height() {
        let ctx = Context::default();
        let p = palette(Theme::Light, Material::Opaque);
        let mut height = 0.0;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            CentralPanel::default().show(ui, |ui| {
                height = colour(ui, &p, "", 300.0).size().y;
            });
        });
        output.textures_delta.clear();
        assert!(height > 0.0, "an empty note lays out {height} high");
    }
}
