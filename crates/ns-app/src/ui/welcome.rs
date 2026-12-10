//! The welcome launcher: open a folder, create a vault or join a shared one, then the recent
//! vaults (spec 5.3).

use std::path::PathBuf;

use eframe::egui::load::SizedTexture;
use eframe::egui::{
    Align, Button, CentralPanel, Checkbox, Image, Key, Label, Layout, Margin, RichText, ScrollArea,
    Spinner, TextEdit, Ui, vec2,
};

use crate::state::join_flow::JoinForm;
use crate::state::welcome::{CreateForm, WelcomeForm};
use crate::ui::logo::Logo;
use crate::ui::theme::{self, Palette, TypeScale, glyphs};
use crate::ui::top_bar::named;

const CARD_WIDTH: f32 = 420.0;
const LOGO_SIZE: f32 = 96.0;
const CARD_GAP: f32 = 16.0;
const CARD_PADDING: i8 = 24;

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
            ui.add_space(CARD_GAP);
            ui.vertical_centered(|ui| {
                show_logo(ui, inputs.logo);
                ui.heading("Neurospace");
                ui.add_space(CARD_GAP);
                let open = card(ui, p, |ui| open_card(ui, p, form));
                let create = card(ui, p, |ui| create_card(ui, p, &mut form.create));
                let join = card(ui, p, |ui| join_card(ui, p, &mut form.join));
                let recent = show_recent(ui, p, form, inputs.recent);
                let created = create.map(WelcomeAction::Open);
                chosen = open.or(created).or(join).or(recent).or(chosen.take());
            });
        });
    });
    chosen
}

/// One glass card of the launcher, all the same width.
fn card<R>(ui: &mut Ui, p: &Palette, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = theme::glass_frame(p).inner_margin(Margin::same(CARD_PADDING));
    let shown = frame.show(ui, |ui| {
        ui.set_width(CARD_WIDTH);
        ui.with_layout(Layout::top_down(Align::Min), contents).inner
    });
    ui.add_space(CARD_GAP);
    shown.inner
}

fn show_logo(ui: &mut Ui, logo: &Logo) {
    let Some(texture) = logo.texture(ui.ctx()) else {
        return;
    };
    let image = Image::from_texture(SizedTexture::from(texture));
    ui.add(
        image
            .fit_to_exact_size(vec2(LOGO_SIZE, LOGO_SIZE))
            .alt_text("Neurospace"),
    );
    ui.add_space(8.0);
}

fn open_card(ui: &mut Ui, p: &Palette, form: &mut WelcomeForm) -> Option<WelcomeAction> {
    ui.heading("Open folder");
    ui.label("Choose the folder that holds your notes.");
    ui.add_space(8.0);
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
    let open = ui.add_enabled(typed, Button::new("Open")).clicked();
    if typed && (open || enter) {
        chosen = Some(WelcomeAction::Open(PathBuf::from(form.path.trim())));
    }
    show_problems(ui, p, form).or(chosen)
}

/// «Create vault»: a parent folder and a name; nothing but an empty folder is made.
fn create_card(ui: &mut Ui, p: &Palette, form: &mut CreateForm) -> Option<PathBuf> {
    ui.heading("Create vault");
    ui.label("Make a new, empty folder for your notes.");
    ui.add_space(8.0);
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
    let clicked = ui.add_enabled(typed, Button::new("Create")).clicked();
    if let Some(error) = &form.error {
        ui.label(RichText::new(error).color(p.text_secondary.to_color32()));
    }
    if typed && (clicked || enter) {
        return form.create();
    }
    None
}

/// The last error with its Retry button, and the settings notice.
fn show_problems(ui: &mut Ui, p: &Palette, form: &WelcomeForm) -> Option<WelcomeAction> {
    let dim = p.text_secondary.to_color32();
    if let Some(notice) = &form.notice {
        ui.label(RichText::new(notice).color(dim));
    }
    let error = form.error.as_ref()?;
    ui.label(RichText::new(error).color(dim));
    let failed = form.failed.as_ref()?;
    ui.button("Retry")
        .clicked()
        .then(|| WelcomeAction::Open(failed.clone()))
}

/// The «Recent» card: name, full path and a remove button for each; a vault that is gone is
/// dimmed and cannot be opened.
fn show_recent(
    ui: &mut Ui,
    p: &Palette,
    form: &mut WelcomeForm,
    recent: &[PathBuf],
) -> Option<WelcomeAction> {
    if recent.is_empty() {
        return None;
    }
    form.check_recent(recent);
    card(ui, p, |ui| {
        ui.heading("Recent");
        let mut action = None;
        for path in recent {
            action = recent_row(ui, p, form, path).or(action);
        }
        action
    })
}

fn recent_row(
    ui: &mut Ui,
    p: &Palette,
    form: &mut WelcomeForm,
    path: &PathBuf,
) -> Option<WelcomeAction> {
    let dim = p.text_secondary.to_color32();
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let missing = form.is_missing(path);
    let mut action = None;
    ui.horizontal(|ui| {
        let room = ui.available_width() - theme::BAR_BUTTON - ui.spacing().item_spacing.x;
        ui.allocate_ui(vec2(room.max(0.0), 0.0), |ui| {
            ui.vertical(|ui| {
                if missing {
                    ui.label(RichText::new(name).color(dim));
                    ui.label(RichText::new("Not found").color(dim));
                } else if ui.button(name).clicked() {
                    action = Some(WelcomeAction::Open(path.clone()));
                }
                let shown = path.display().to_string();
                ui.add(Label::new(RichText::new(shown).color(dim)).truncate());
            });
        });
        let icon = theme::icon(ui, glyphs::CLOSE, TypeScale::ICON);
        let size = vec2(theme::BAR_BUTTON, theme::BAR_BUTTON);
        let button = ui.add(Button::new(icon).frame_when_inactive(false).min_size(size));
        if named(button, "Remove from recent", None).clicked() {
            form.forget_missing();
            action = Some(WelcomeAction::Forget(path.clone()));
        }
    });
    action
}

/// The «Join a shared vault» card: what to paste, where the vault goes, and Join.
fn join_card(ui: &mut Ui, p: &Palette, join: &mut JoinForm) -> Option<WelcomeAction> {
    ui.heading("Join a shared vault");
    let busy = join.is_joining();
    let action = ui.add_enabled_ui(!busy, |ui| join_fields(ui, join)).inner;
    if busy {
        ui.horizontal(|ui| {
            ui.add(Spinner::new());
            ui.label("Finding the other device…");
        });
    }
    if let Some(error) = &join.error {
        ui.label(RichText::new(error).color(p.text_secondary.to_color32()));
    }
    action
}

fn join_fields(ui: &mut Ui, join: &mut JoinForm) -> Option<WelcomeAction> {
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
    let clicked = ui.add_enabled(typed, Button::new("Join")).clicked();
    (typed && (clicked || enter)).then_some(WelcomeAction::Join)
}
