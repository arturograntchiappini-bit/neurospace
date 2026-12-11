//! The welcome launcher: open a folder, create a vault or join a shared one, then the recent
//! vaults (spec 5.3).

use std::path::{Path, PathBuf};

use eframe::egui::load::SizedTexture;
use eframe::egui::{
    Align, Button, CentralPanel, Checkbox, FontId, Image, Key, Label, Layout, Margin, Response,
    RichText, ScrollArea, Spinner, TextEdit, Ui, vec2,
};

use crate::state::join_flow::JoinForm;
use crate::state::welcome::{CreateForm, WelcomeForm};
use crate::ui::dialogs::{ButtonKind, dialog_button, error_line};
use crate::ui::logo::Logo;
use crate::ui::theme::{self, Palette, TypeScale, glyphs};
use crate::ui::top_bar::named;

/// What the user asked for on the welcome card.
pub enum WelcomeAction {
    /// Open this vault folder.
    Open(PathBuf),
    /// Take this vault out of the recent list.
    Forget(PathBuf),
    /// Start joining the shared vault described on the join card.
    Join,
}

/// What the welcome card draws besides its own form.
pub struct WelcomeInputs<'a> {
    /// The logo above the card text.
    pub logo: &'a Logo,
    /// Recently opened vaults, most recent first.
    pub recent: &'a [PathBuf],
}

/// Draws the welcome screen; returns what the user asked for, if anything.
pub fn show(
    ui: &mut Ui,
    p: &Palette,
    form: &mut WelcomeForm,
    inputs: WelcomeInputs<'_>,
) -> Option<WelcomeAction> {
    let mut chosen = form.poll_picker().map(WelcomeAction::Open);
    form.create.poll_picker();
    CentralPanel::no_frame().show(ui, |ui| {
        // Scrolls when the cards (eight recent vaults, an error) are taller than the window.
        ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(theme::CARD_GAP);
            ui.vertical_centered(|ui| {
                show_logo(ui, inputs.logo);
                title(ui, "Neurospace");
                ui.add_space(theme::CARD_GAP);
                chosen = cards(ui, p, form, inputs.recent).or(chosen.take());
            });
        });
    });
    chosen
}

/// Widths of the cards: three equal ones in a row when the window is wide, else one column.
/// Returns the width of one card and of the whole block, both including padding and outline.
fn card_widths(available: f32) -> (f32, f32) {
    let gap = theme::CARD_GAP;
    if available >= theme::WELCOME_ROW_MIN {
        let block = available.min(theme::WELCOME_ROW_MAX) - 2.0 * gap;
        return ((block - 2.0 * gap) / 3.0, block);
    }
    let one = theme::CARD_WIDTH.min(available - 2.0 * gap).max(0.0);
    (one, one)
}

fn cards(
    ui: &mut Ui,
    p: &Palette,
    form: &mut WelcomeForm,
    recent: &[PathBuf],
) -> Option<WelcomeAction> {
    let (width, block) = card_widths(ui.available_width());
    // A block-wide child of the centred column, so the row and Recent are centred together.
    let layout = Layout::top_down(Align::Min);
    ui.allocate_ui_with_layout(vec2(block, 0.0), layout, |ui| {
        block_of_cards(ui, p, form, (width, block, recent))
    })
    .inner
}

fn block_of_cards(
    ui: &mut Ui,
    p: &Palette,
    form: &mut WelcomeForm,
    (width, block, recent): (f32, f32, &[PathBuf]),
) -> Option<WelcomeAction> {
    let wide = block > width;
    let (open, create, join) = if wide {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = theme::CARD_GAP;
            three_cards(ui, p, form, (width, false))
        })
        .inner
    } else {
        three_cards(ui, p, form, (width, true))
    };
    if wide {
        ui.add_space(theme::CARD_GAP);
    }
    let recent = show_recent(ui, p, form, (recent, block));
    ui.add_space(theme::CARD_GAP);
    open.or(create.map(WelcomeAction::Open)).or(join).or(recent)
}

type Picks = (
    Option<WelcomeAction>,
    Option<PathBuf>,
    Option<WelcomeAction>,
);

/// Open, Create and Join; `stacked` adds the gap a column needs between cards (a row has its own
/// spacing).
fn three_cards(
    ui: &mut Ui,
    p: &Palette,
    form: &mut WelcomeForm,
    (width, stacked): (f32, bool),
) -> Picks {
    let gap = |ui: &mut Ui| {
        if stacked {
            ui.add_space(theme::CARD_GAP);
        }
    };
    let open = card(ui, p, width, |ui| open_card(ui, p, form));
    gap(ui);
    let create = card(ui, p, width, |ui| create_card(ui, p, &mut form.create));
    gap(ui);
    let join = card(ui, p, width, |ui| join_card(ui, p, &mut form.join));
    gap(ui);
    (open, create, join)
}

/// One glass card of the launcher, `width` points wide in all.
fn card<R>(ui: &mut Ui, p: &Palette, width: f32, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let pad = f32::from(theme::CARD_PADDING);
    let frame = theme::glass_frame(p).inner_margin(Margin::same(theme::CARD_PADDING));
    let shown = frame.show(ui, |ui| {
        // The outline takes a point on each side.
        ui.set_width((width - 2.0 * pad - 2.0).max(0.0));
        ui.with_layout(Layout::top_down(Align::Min), contents).inner
    });
    shown.inner
}

/// A card or page title: 20 pt, bold.
fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(FontId::new(TypeScale::TITLE, theme::bold_family())));
}

/// A line of explanation under a card title, in secondary text.
fn hint(ui: &mut Ui, p: &Palette, text: &str) {
    let text = RichText::new(text)
        .size(TypeScale::SMALL)
        .color(p.text_secondary.to_color32());
    ui.label(text);
}

fn show_logo(ui: &mut Ui, logo: &Logo) {
    let Some(texture) = logo.texture(ui.ctx()) else {
        return;
    };
    let image = Image::from_texture(SizedTexture::from(texture));
    let size = vec2(theme::LOGO_SIZE, theme::LOGO_SIZE);
    ui.add(image.fit_to_exact_size(size).alt_text("Neurospace"));
    ui.add_space(theme::GUTTER);
}

fn open_card(ui: &mut Ui, p: &Palette, form: &mut WelcomeForm) -> Option<WelcomeAction> {
    title(ui, "Open folder");
    hint(ui, p, "Choose the folder that holds your notes.");
    ui.add_space(theme::GUTTER);
    let mut chosen = None;
    let pick = ui.add_enabled(!form.is_picking(), Button::new("Open a folder"));
    if pick.clicked() {
        let ctx = ui.ctx().clone();
        let dialog = || rfd::FileDialog::new().pick_folder();
        form.start_picker(dialog, move || ctx.request_repaint());
    }
    let field = TextEdit::singleline(&mut form.path)
        .hint_text("Vault folder path")
        .desired_width(f32::INFINITY);
    let field = ui.add(field).accessible_name("Vault folder path");
    let typed = !form.path.trim().is_empty();
    let enter = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    let open = primary(ui, p, typed, "Open");
    if typed && (open || enter) {
        chosen = Some(WelcomeAction::Open(PathBuf::from(form.path.trim())));
    }
    show_problems(ui, p, form).or(chosen)
}

/// «Create vault»: a parent folder and a name; nothing but an empty folder is made.
fn create_card(ui: &mut Ui, p: &Palette, form: &mut CreateForm) -> Option<PathBuf> {
    title(ui, "Create vault");
    hint(ui, p, "Make a new, empty folder for your notes.");
    ui.add_space(theme::GUTTER);
    let parent = TextEdit::singleline(&mut form.parent)
        .hint_text("Parent folder")
        .desired_width(f32::INFINITY);
    ui.add(parent).accessible_name("Parent folder");
    let pick = ui.add_enabled(!form.is_picking(), Button::new("Choose parent folder"));
    if pick.clicked() {
        let ctx = ui.ctx().clone();
        let dialog = || rfd::FileDialog::new().pick_folder();
        form.start_picker(dialog, move || ctx.request_repaint());
    }
    let name = TextEdit::singleline(&mut form.name)
        .hint_text("Vault name")
        .desired_width(f32::INFINITY);
    let name = ui.add(name).accessible_name("Vault name");
    let enter = name.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    let typed = !form.name.trim().is_empty();
    let clicked = primary(ui, p, typed, "Create");
    if let Some(error) = &form.error {
        error_line(ui, p, error);
    }
    if typed && (clicked || enter) {
        return form.create();
    }
    None
}

/// The card's one primary action, enabled while `enabled`; true when pressed.
fn primary(ui: &mut Ui, p: &Palette, enabled: bool, label: &str) -> bool {
    let button = ui.add_enabled_ui(enabled, |ui| {
        dialog_button(ui, p, ButtonKind::Primary, label)
    });
    button.inner.clicked()
}

/// The last error with its Retry button, and the settings notice.
fn show_problems(ui: &mut Ui, p: &Palette, form: &WelcomeForm) -> Option<WelcomeAction> {
    let dim = p.text_secondary.to_color32();
    if let Some(notice) = &form.notice {
        ui.label(RichText::new(notice).color(dim));
    }
    let error = form.error.as_ref()?;
    error_line(ui, p, error);
    let failed = form.failed.as_ref()?;
    ui.button("Retry")
        .clicked()
        .then(|| WelcomeAction::Open(failed.clone()))
}

/// The «Recent» card, `width` points wide: name, full path and a remove button for each; a
/// vault that is gone is dimmed and cannot be opened.
fn show_recent(
    ui: &mut Ui,
    p: &Palette,
    form: &mut WelcomeForm,
    (recent, width): (&[PathBuf], f32),
) -> Option<WelcomeAction> {
    if recent.is_empty() {
        return None;
    }
    form.check_recent(recent);
    card(ui, p, width, |ui| {
        title(ui, "Recent");
        let mut action = None;
        for path in recent {
            action = recent_row(ui, p, form, path).or(action);
        }
        action
    })
}

fn folder_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn recent_row(
    ui: &mut Ui,
    p: &Palette,
    form: &mut WelcomeForm,
    path: &PathBuf,
) -> Option<WelcomeAction> {
    let name = folder_name(path);
    let mut action = None;
    ui.horizontal(|ui| {
        let room = ui.available_width() - theme::BAR_BUTTON - ui.spacing().item_spacing.x;
        ui.allocate_ui(vec2(room.max(0.0), 0.0), |ui| {
            let missing = form.is_missing(path);
            action = ui
                .vertical(|ui| {
                    // Fill the room, so the remove button sits at the card's right edge.
                    ui.set_min_width(room.max(0.0));
                    recent_text(ui, p, path, (&name, missing))
                })
                .inner;
        });
        if remove_button(ui, &name).clicked() {
            form.forget_missing();
            action = Some(WelcomeAction::Forget(path.clone()));
        }
    });
    action
}

/// The name (a button, or dimmed with «Not found»), then the full path in secondary text.
fn recent_text(
    ui: &mut Ui,
    p: &Palette,
    path: &Path,
    (name, missing): (&str, bool),
) -> Option<WelcomeAction> {
    let dim = p.text_secondary.to_color32();
    let mut action = None;
    if missing {
        ui.add(Label::new(RichText::new(name).color(dim)).truncate())
            .on_hover_text(name);
        ui.label(RichText::new("Not found").size(TypeScale::SMALL).color(dim));
    } else if ui
        .add(Button::new(name).truncate())
        .on_hover_text(name)
        .clicked()
    {
        action = Some(WelcomeAction::Open(path.to_path_buf()));
    }
    let shown = RichText::new(path.display().to_string())
        .size(TypeScale::SMALL)
        .color(dim);
    ui.add(Label::new(shown).truncate());
    action
}

/// The icon button that takes one vault off the list; its name says which vault.
fn remove_button(ui: &mut Ui, name: &str) -> Response {
    let icon = theme::icon(ui, glyphs::CLOSE, TypeScale::ICON);
    let size = vec2(theme::BAR_BUTTON, theme::BAR_BUTTON);
    let button = ui.add(Button::new(icon).frame_when_inactive(false).min_size(size));
    named(button, &format!("Remove {name} from recent"), None)
}

/// The «Join a shared vault» card: what to paste, where the vault goes, and Join.
fn join_card(ui: &mut Ui, p: &Palette, join: &mut JoinForm) -> Option<WelcomeAction> {
    title(ui, "Join a shared vault");
    let busy = join.is_joining();
    let action = ui
        .add_enabled_ui(!busy, |ui| join_fields(ui, p, join))
        .inner;
    if busy {
        ui.horizontal(|ui| {
            ui.add(Spinner::new());
            ui.label("Finding the other device…");
        });
    }
    if let Some(error) = &join.error {
        error_line(ui, p, error);
    }
    action
}

fn join_fields(ui: &mut Ui, p: &Palette, join: &mut JoinForm) -> Option<WelcomeAction> {
    ui.label("Invite code or ticket");
    let field = TextEdit::singleline(&mut join.input)
        .hint_text("4821-tiger-lamp")
        .desired_width(f32::INFINITY);
    let field = ui.add(field).accessible_name("Invite code or ticket");
    let enter = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    ui.label("Folder for shared vaults");
    let parent = TextEdit::singleline(&mut join.parent).desired_width(f32::INFINITY);
    ui.add(parent).accessible_name("Folder for shared vaults");
    let pick = ui.add_enabled(!join.is_picking(), Button::new("Choose folder"));
    if pick.clicked() {
        let ctx = ui.ctx().clone();
        let dialog = || rfd::FileDialog::new().pick_folder();
        join.start_picker(dialog, move || ctx.request_repaint());
    }
    ui.add(Checkbox::new(&mut join.lan_only, "LAN only"));
    let typed = !join.input.trim().is_empty();
    let clicked = primary(ui, p, typed, "Join");
    (typed && (clicked || enter)).then_some(WelcomeAction::Join)
}
