//! The «New note» and «Rename note» dialogs (spec 9.3), modal and closed by Escape.

use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{
    Button, Color32, Context, FontId, Id, Key, Margin, Modal, Response, RichText, Stroke, TextEdit,
    Ui,
};

use crate::state::{DialogKind, NoteDialog, Workspace};
use crate::ui::theme::{self, Palette, TypeScale, glyphs};

/// The three looks of a dialog button. Enter runs the primary one, Escape cancels, and a
/// destructive button is never the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    /// The expected answer: filled with the accent.
    Primary,
    /// Any other answer: the plain framed button.
    Secondary,
    /// Removes or discards something: danger-coloured text and outline.
    Destructive,
}

/// Fill, text and outline colours of a button kind; `None` keeps the theme's own.
#[derive(Debug, PartialEq, Eq)]
struct Look {
    fill: Option<Color32>,
    text: Option<Color32>,
    outline: Option<Color32>,
}

fn look(p: &Palette, kind: ButtonKind) -> Look {
    match kind {
        ButtonKind::Primary => Look {
            fill: Some(p.accent_fill.to_color32()),
            text: Some(p.on_accent.to_color32()),
            outline: None,
        },
        ButtonKind::Secondary => Look {
            fill: None,
            text: None,
            outline: None,
        },
        ButtonKind::Destructive => Look {
            fill: None,
            text: Some(p.danger.to_color32()),
            outline: Some(p.danger.to_color32()),
        },
    }
}

/// The outline to draw: none while the button is focused, because a stroke set on it would
/// replace the style's 2 pt focus ring.
fn outline(look: &Look, focused: bool) -> Option<Color32> {
    look.outline.filter(|_| !focused)
}

/// A dialog button of `kind`; every dialog in the app draws its buttons with this.
pub fn dialog_button(ui: &mut Ui, p: &Palette, kind: ButtonKind, label: &str) -> Response {
    let look = look(p, kind);
    let mut text = RichText::new(label);
    if let Some(color) = look.text {
        text = text.color(color);
    }
    let mut button = Button::new(text);
    if let Some(fill) = look.fill {
        button = button.fill(fill);
    }
    let focused = ui.memory(|memory| memory.has_focus(ui.next_auto_id()));
    if let Some(color) = outline(&look, focused) {
        button = button.stroke(Stroke::new(theme::BAR_OUTLINE, color));
    }
    ui.add(button)
}

/// An error: the circle-alert icon and the text, both in the danger colour, wrapping. Every error
/// in a dialog, card or window is drawn with this, so colour is never the only cue.
pub fn error_line(ui: &mut Ui, p: &Palette, text: &str) {
    let danger = p.danger.to_color32();
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::icon(ui, glyphs::CIRCLE_ALERT, TypeScale::ICON).color(danger));
        ui.label(RichText::new(text).color(danger));
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    Confirm,
    Cancel,
}

/// Shows the open dialog, if any, and carries out what the user chose. True when a note was
/// created or renamed.
pub fn show(
    ctx: &Context,
    p: &Palette,
    dialog: &mut Option<NoteDialog>,
    workspace: &mut Workspace,
) -> bool {
    let Some(open) = dialog.as_mut() else {
        return false;
    };
    let frame = theme::document_frame(p).inner_margin(Margin::same(theme::DIALOG_PADDING));
    let modal = Modal::new(Id::unique("note_dialog"))
        .frame(frame)
        .show(ctx, |ui| contents(ui, p, open));
    let choice = match modal.inner {
        Some(choice) => Some(choice),
        None => modal.should_close().then_some(Choice::Cancel),
    };
    let finished = match choice {
        Some(Choice::Confirm) => open.confirm(workspace),
        Some(Choice::Cancel) => true,
        None => false,
    };
    if finished {
        *dialog = None;
    }
    finished && choice == Some(Choice::Confirm)
}

fn contents(ui: &mut Ui, p: &Palette, dialog: &mut NoteDialog) -> Option<Choice> {
    ui.set_width(theme::DIALOG_WIDTH);
    let font = FontId::new(TypeScale::TITLE, theme::bold_family());
    ui.label(RichText::new(dialog.title()).font(font));
    let secondary = |text: &str| {
        RichText::new(text)
            .size(TypeScale::SMALL)
            .color(p.text_secondary.to_color32())
    };
    if let DialogKind::NewNote(Some(folder)) = &dialog.kind {
        ui.label(secondary(&format!("In {folder}")));
    }
    if dialog.kind == DialogKind::NewFolder {
        let note = "Folders exist through the notes inside them, so this also creates \
                    an empty note called Untitled in the new folder.";
        ui.label(secondary(note));
    }
    let entered = name_field(ui, dialog);
    if let Some(error) = &dialog.error {
        error_line(ui, p, error);
    }
    let clicked = buttons(ui, p, dialog);
    clicked.or(entered.then_some(Choice::Confirm))
}

/// Draws the name field; true when Enter was pressed in it.
fn name_field(ui: &mut Ui, dialog: &mut NoteDialog) -> bool {
    let name = dialog.field_name();
    let output = TextEdit::singleline(&mut dialog.name)
        .hint_text(name)
        .desired_width(f32::INFINITY)
        .show(ui);
    output.response.response.clone().accessible_name(name);
    if !dialog.focused {
        output.response.request_focus();
        dialog.focused = output.response.has_focus();
        if dialog.focused {
            let length = dialog.name.chars().count();
            select_all(ui.ctx(), output.state, output.response.id, length);
        }
    }
    output.response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))
}

/// Selects the whole text so typing replaces the prefilled name.
fn select_all(ctx: &Context, mut state: TextEditState, id: Id, length: usize) {
    let range = CCursorRange::two(CCursor::new(0), CCursor::new(length));
    state.cursor.set_char_range(Some(range));
    state.store(ctx, id);
}

fn buttons(ui: &mut Ui, p: &Palette, dialog: &NoteDialog) -> Option<Choice> {
    let mut choice = None;
    ui.horizontal(|ui| {
        if dialog_button(ui, p, ButtonKind::Primary, dialog.confirm_label()).clicked() {
            choice = Some(Choice::Confirm);
        }
        if dialog_button(ui, p, ButtonKind::Secondary, "Cancel").clicked() {
            choice = Some(Choice::Cancel);
        }
    });
    choice
}

#[cfg(test)]
mod tests {
    use eframe::egui::Theme;

    use super::*;
    use crate::ui::theme::{Material, palette};

    #[test]
    fn should_leave_the_focus_ring_alone_when_a_destructive_button_is_focused() {
        let p = palette(Theme::Light, Material::Mica);
        let danger = look(&p, ButtonKind::Destructive);
        assert_eq!(outline(&danger, false), Some(p.danger.to_color32()));
        assert_eq!(outline(&danger, true), None);
    }

    #[test]
    fn should_style_primary_with_accent_secondary_plain_and_destructive_with_danger() {
        for theme in [Theme::Light, Theme::Dark] {
            let p = palette(theme, Material::Mica);
            let primary = look(&p, ButtonKind::Primary);
            assert_eq!(primary.fill, Some(p.accent_fill.to_color32()));
            assert_eq!(primary.text, Some(p.on_accent.to_color32()));
            assert_eq!(look(&p, ButtonKind::Secondary).fill, None);
            assert_eq!(look(&p, ButtonKind::Secondary).text, None);
            let danger = look(&p, ButtonKind::Destructive);
            assert_eq!(danger.text, Some(p.danger.to_color32()));
            assert_eq!(danger.outline, Some(p.danger.to_color32()));
            assert_eq!(danger.fill, None);
        }
    }
}
