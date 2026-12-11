//! The left panel: search field, folder tree and search results (spec 9.2).

use std::collections::BTreeSet;
use std::time::Instant;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Align2, Atom, AtomExt, Atoms, Button, Color32, CornerRadius, FontId, Id, IdSalt, Key,
    KeyboardShortcut, Margin, Modifiers, Popup, Rect, Response, RichText, Role, ScrollArea,
    SetOpenCommand, Stroke, TextEdit, TextStyle, Ui, WidgetInfo, vec2,
};
use ns_core::NotePath;

use crate::state::tree_rows::{RowKind, TreeRow, visible_rows};
use crate::state::{FilesPanel, NoteAction, SearchBox, Workspace, counted};
use crate::ui::theme::{self, Palette, Rgba, TypeScale, glyphs};
use crate::ui::top_bar;

/// Text on the search field's hint and its accessible name.
const SEARCH_HINT: &str = "Search notes";

const RENAME_KEY: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F2);
const DELETE_KEY: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Delete);
const MENU_KEYS: [KeyboardShortcut; 2] = [
    KeyboardShortcut::new(Modifiers::NONE, Key::Menu),
    KeyboardShortcut::new(Modifiers::SHIFT, Key::F10),
];

/// The id of the search field, so Ctrl+F can focus it.
pub fn search_field_id() -> Id {
    Id::unique("sidebar_search")
}

/// A flat, full-width button whose text is `parts` (text and colour) in one wrapping block.
///
/// Its accessible label is the concatenated text, so words, not colour, carry the meaning.
pub fn row_button(ui: &mut Ui, parts: &[(&str, Rgba)]) -> Response {
    let font = TextStyle::Button.resolve(ui.style());
    let mut job = LayoutJob::default();
    for (text, color) in parts {
        let format = TextFormat::simple(font.clone(), color.to_color32());
        job.append(text, 0.0, format);
    }
    let width = ui.available_width();
    ui.add(
        Button::new(job)
            .frame_when_inactive(false)
            .min_size(vec2(width, 0.0)),
    )
}

/// Draws «Files», the header (search, new note, new folder) and the tree or the results; returns
/// what the user asked for.
pub fn show(
    ui: &mut Ui,
    p: &Palette,
    workspace: &Workspace,
    files: &mut FilesPanel,
) -> Option<NoteAction> {
    theme::section_label(ui, p, "Files");
    let created = header(ui, &mut files.search);
    if let Some(wait) = files.search.update(workspace, Instant::now()) {
        ui.ctx().request_repaint_after(wait);
    }
    let shown = if files.search.text.is_empty() {
        tree_view(ui, p, workspace, &mut files.expanded)
    } else {
        let results = ScrollArea::vertical().auto_shrink(false);
        results
            .show(ui, |ui| results_view(ui, p, &files.search))
            .inner
    };
    created.or(shown)
}

/// The search field and the two creation buttons. In a panel too narrow for all three the
/// buttons take a row under the field, so nothing overlaps at any zoom.
fn header(ui: &mut Ui, search: &mut SearchBox) -> Option<NoteAction> {
    let gap = ui.spacing().item_spacing.x;
    let buttons = 2.0 * theme::BAR_BUTTON + 2.0 * gap;
    if ui.available_width() >= theme::SEARCH_MIN + buttons {
        let row = ui.horizontal(|ui| {
            // The field's frame adds its margin to the width asked for; leave room for it.
            let width = ui.available_width() - buttons - 2.0 * f32::from(theme::SEARCH_MARGIN);
            search_field(ui, search, width);
            header_buttons(ui)
        });
        return row.inner;
    }
    search_field(ui, search, f32::INFINITY);
    ui.horizontal(header_buttons).inner
}

fn header_buttons(ui: &mut Ui) -> Option<NoteAction> {
    let mut action = None;
    let note = top_bar::icon_button(ui, glyphs::NOTE_PLUS, "New note in vault", Some("Ctrl+N"));
    if note.clicked() {
        action = Some(NoteAction::NewNote);
    }
    if top_bar::icon_button(ui, glyphs::FOLDER_PLUS, "New folder", None).clicked() {
        action = Some(NoteAction::NewFolder);
    }
    action
}

fn search_field(ui: &mut Ui, search: &mut SearchBox, width: f32) {
    let field = TextEdit::singleline(&mut search.text)
        .id(search_field_id())
        .hint_text(SEARCH_HINT)
        .margin(Margin::symmetric(
            theme::SEARCH_MARGIN,
            theme::SEARCH_MARGIN_Y,
        ))
        .desired_width(width);
    ui.add(field).accessible_name(SEARCH_HINT);
}

/// What the visible tree rows asked for in one frame.
#[derive(Default)]
struct RowsOutcome {
    action: Option<NoteAction>,
    toggled: Option<String>,
}

enum RowEvent {
    Toggle(String),
    Act(NoteAction),
}

/// The tree as a scroll area that draws only the rows in view.
fn tree_view(
    ui: &mut Ui,
    p: &Palette,
    workspace: &Workspace,
    expanded: &mut BTreeSet<String>,
) -> Option<NoteAction> {
    let rows = visible_rows(workspace.tree(), expanded);
    if rows.is_empty() {
        let hint = "No notes yet \u{2014} New note (Ctrl+N)";
        let hint = RichText::new(hint).size(TypeScale::BODY);
        ui.label(hint.color(p.text_secondary.to_color32()));
        return None;
    }
    let selected = workspace.open_note().map(|open| &open.path);
    // Rows touch, so the indentation guides run unbroken from row to row.
    ui.spacing_mut().item_spacing.y = 0.0;
    let area = ScrollArea::vertical().auto_shrink(false);
    let outcome = area
        .show_rows(ui, theme::TREE_ROW, rows.len(), |ui, range| {
            draw_rows(ui, p, &rows[range], selected)
        })
        .inner;
    if let Some(path) = outcome.toggled {
        if !expanded.remove(&path) {
            expanded.insert(path);
        }
        ui.ctx().request_repaint();
    }
    outcome.action
}

/// Hover, selection and focus fills of the rows are rounded.
fn round_row_fills(ui: &mut Ui) {
    let radius = CornerRadius::same(theme::TREE_ROW_RADIUS);
    let widgets = &mut ui.visuals_mut().widgets;
    for state in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        state.corner_radius = radius;
    }
}

fn draw_rows(
    ui: &mut Ui,
    p: &Palette,
    rows: &[TreeRow],
    selected: Option<&NotePath>,
) -> RowsOutcome {
    round_row_fills(ui);
    let mut outcome = RowsOutcome::default();
    for row in rows {
        let indent = ui.spacing().indent;
        let shown = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(row.depth as f32 * indent);
            tree_row(ui, p, row, selected)
        });
        paint_guides(ui, p, shown.response.rect, row.depth);
        match shown.inner {
            Some(RowEvent::Toggle(path)) => outcome.toggled = Some(path),
            Some(RowEvent::Act(action)) => outcome.action = Some(action),
            None => {}
        }
    }
    outcome
}

/// One 1 px hairline per ancestor level, under the chevron of that ancestor's folder row.
fn paint_guides(ui: &Ui, p: &Palette, row: Rect, depth: usize) {
    let spacing = ui.spacing();
    let stroke = Stroke::new(1.0, p.guide.to_color32());
    for level in 0..depth {
        let x = row.left()
            + level as f32 * spacing.indent
            + spacing.button_padding.x
            + spacing.icon_width / 2.0;
        ui.painter().vline(x, row.top()..=row.bottom(), stroke);
    }
}

/// The tree marks a note as open by its key, not its spelling: the open path may differ in letter
/// case from the tree's (a link written in another case, a case-only rename).
fn is_selected(selected: Option<&NotePath>, note: &NotePath) -> bool {
    selected.is_some_and(|open| open.key() == note.key())
}

/// One row. Row ids follow the row's position, so they hold while scrolling and change when rows
/// above appear or disappear.
fn tree_row(
    ui: &mut Ui,
    p: &Palette,
    row: &TreeRow,
    selected: Option<&NotePath>,
) -> Option<RowEvent> {
    match &row.kind {
        RowKind::Folder {
            path,
            name,
            expanded,
            notes,
        } => {
            let info = FolderInfo {
                path,
                name,
                expanded: *expanded,
                notes: *notes,
            };
            folder_row(ui, p, &info)
        }
        RowKind::Note(note) => note_row(ui, p, note, is_selected(selected, note)),
    }
}

/// The slots of a row: chevron, icon.
struct Slots {
    chevron: IdSalt,
    icon: IdSalt,
}

/// A full-width row button, `TREE_ROW` tall: a chevron slot, an icon slot, then `name` cut to fit
/// and, when given, a count at the right. `selected` is `None` for a folder row.
fn name_button<'a>(
    ui: &Ui,
    p: &Palette,
    selected: Option<bool>,
    (name, count): (&'a str, Option<usize>),
) -> (Button<'a>, Slots) {
    let slots = Slots {
        chevron: IdSalt::new("chevron"),
        icon: IdSalt::new("icon"),
    };
    let side = ui.spacing().icon_width;
    let mut atoms = Atoms::new((
        Atom::custom(slots.chevron, vec2(side, side)),
        Atom::custom(slots.icon, vec2(TypeScale::ICON, TypeScale::ICON)),
        RichText::new(name).size(TypeScale::BODY).atom_shrink(true),
        Atom::grow(),
    ));
    if let Some(count) = count {
        let small = RichText::new(count.to_string())
            .size(TypeScale::SMALL)
            .color(p.text_secondary.to_color32());
        atoms.push_right(small.atom_shrink(false));
    }
    let button = match selected {
        Some(selected) => Button::selectable(selected, atoms),
        None => Button::new(atoms).frame_when_inactive(false).frame(true),
    };
    let size = vec2(ui.available_width(), theme::TREE_ROW);
    (button.truncate().min_size(size), slots)
}

/// What a folder row shows.
struct FolderInfo<'a> {
    path: &'a str,
    name: &'a str,
    expanded: bool,
    notes: usize,
}

fn folder_row(ui: &mut Ui, p: &Palette, info: &FolderInfo) -> Option<RowEvent> {
    // A count stands in for the hidden notes of a closed folder.
    let count = (!info.expanded).then_some(info.notes);
    let (button, slots) = name_button(ui, p, None, (info.name, count));
    let shown = button.atom_ui(ui);
    let response = &shown.response;
    folder_a11y(ui, response, info);
    let color = ui.style().interact(response).fg_stroke.color;
    let secondary = p.text_secondary.to_color32();
    let (chevron, folder) = if info.expanded {
        (glyphs::CHEVRON_DOWN, glyphs::FOLDER_OPEN)
    } else {
        (glyphs::CHEVRON_RIGHT, glyphs::FOLDER)
    };
    paint_glyph(
        ui,
        shown.rect(slots.chevron),
        (chevron, theme::TREE_CHEVRON),
        secondary,
    );
    paint_glyph(ui, shown.rect(slots.icon), (folder, TypeScale::ICON), color);
    folder_event(response, info.path)
}

/// A click toggles the folder; its menu offers a new note inside it.
fn folder_event(response: &Response, path: &str) -> Option<RowEvent> {
    let mut event = response
        .clicked()
        .then(|| RowEvent::Toggle(path.to_owned()));
    row_menu(response, |ui| {
        if ui.button("New note here…").clicked() {
            event = Some(RowEvent::Act(NoteAction::NewIn(path.to_owned())));
            ui.close();
        }
    });
    event
}

/// The folder row's tooltip and accessible name keep the whole name (the row may cut it short),
/// and its state and note count are announced.
fn folder_a11y(ui: &Ui, response: &Response, info: &FolderInfo) {
    let name = info.name;
    response.clone().on_hover_text(name);
    response.widget_info(|| WidgetInfo::labeled(Role::DisclosureTriangle, true, name));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_expanded(info.expanded);
        node.set_description(counted(info.notes, "note", "notes"));
    });
}

/// Draws the icon `glyph` centred in `slot`, when the row laid the slot out.
pub(crate) fn paint_glyph(ui: &Ui, slot: Option<Rect>, (glyph, size): (char, f32), color: Color32) {
    let Some(slot) = slot else { return };
    let font = FontId::new(size, theme::icons_family());
    ui.painter()
        .text(slot.center(), Align2::CENTER_CENTER, glyph, font, color);
}

fn note_row(ui: &mut Ui, p: &Palette, note: &NotePath, is_open: bool) -> Option<RowEvent> {
    let (button, slots) = name_button(ui, p, Some(is_open), (note.stem(), None));
    let shown = button.atom_ui(ui);
    let response = shown.response.clone().on_hover_text(note.stem());
    let color = ui.style().interact(&response).fg_stroke.color;
    paint_glyph(
        ui,
        shown.rect(slots.icon),
        (glyphs::NOTE, TypeScale::ICON),
        color,
    );
    let mut action = response.clicked().then(|| NoteAction::Open(note.clone()));
    if key_pressed(&response, &RENAME_KEY) {
        action = Some(NoteAction::Rename(note.clone()));
    }
    if key_pressed(&response, &DELETE_KEY) {
        action = Some(NoteAction::Delete(note.clone()));
    }
    row_menu(&response, |ui| {
        if ui.button("Rename…").clicked() {
            action = Some(NoteAction::Rename(note.clone()));
            ui.close();
        }
        if ui.button("Delete").clicked() {
            action = Some(NoteAction::Delete(note.clone()));
            ui.close();
        }
    });
    action.map(RowEvent::Act)
}

/// True when `shortcut` was pressed while the keyboard focus is on `response`.
fn key_pressed(response: &Response, shortcut: &KeyboardShortcut) -> bool {
    response.has_focus()
        && response
            .ctx
            .input_mut(|input| input.consume_shortcut(shortcut))
}

/// The context menu of a row: opened by a right click, or by the Menu key or Shift+F10 while the
/// row has the keyboard focus. It sits under the row.
fn row_menu(response: &Response, items: impl FnOnce(&mut Ui)) {
    let by_key = MENU_KEYS.iter().any(|keys| key_pressed(response, keys));
    let command = if response.secondary_clicked() || by_key {
        Some(SetOpenCommand::Bool(true))
    } else if response.clicked() {
        Some(SetOpenCommand::Bool(false))
    } else {
        None
    };
    let shown = Popup::menu(response).open_memory(command).show(items);
    return_focus_when_closed(response, shown.is_some());
}

/// A menu that just closed leaves the keyboard focus nowhere: give it back to its row, unless the
/// user already moved it elsewhere.
fn return_focus_when_closed(response: &Response, open: bool) {
    let id = response.id.with("menu_was_open");
    let was_open: bool = response.ctx.data(|data| data.get_temp(id)).unwrap_or(false);
    response.ctx.data_mut(|data| data.insert_temp(id, open));
    if was_open && !open && response.ctx.memory(|memory| memory.focused().is_none()) {
        response.request_focus();
    }
}

fn results_view(ui: &mut Ui, p: &Palette, search: &SearchBox) -> Option<NoteAction> {
    if search.has_answer() && search.hits().is_empty() {
        let none = RichText::new("No notes found").size(TypeScale::BODY);
        ui.label(none.color(p.text_secondary.to_color32()));
    }
    let mut action = None;
    for hit in search.hits() {
        let snippet = hit
            .snippets
            .first()
            .map_or("", |snippet| snippet.text.as_str());
        let parts = [
            (hit.title.as_str(), p.text_primary),
            ("\n", p.text_secondary),
            (snippet, p.text_secondary),
        ];
        // Without a snippet the row is the title alone: no blank line, no trailing newline.
        let shown = if snippet.is_empty() {
            &parts[..1]
        } else {
            &parts[..]
        };
        if row_button(ui, shown).clicked() {
            action = Some(NoteAction::Open(hit.path.clone()));
        }
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(raw: &str) -> NotePath {
        NotePath::parse(raw).unwrap()
    }

    #[test]
    fn should_mark_the_open_note_whatever_the_letter_case_of_its_path() {
        let open = path("notes/idea.MD");
        assert!(is_selected(Some(&open), &path("Notes/Idea.md")));
        assert!(!is_selected(Some(&open), &path("notes/other.md")));
        assert!(!is_selected(None, &path("Notes/Idea.md")));
    }
}
