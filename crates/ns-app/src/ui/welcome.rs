//! The welcome screen: pick a folder or type its path (spec 9.1).

use std::path::PathBuf;

use eframe::egui::load::SizedTexture;
use eframe::egui::{
    Button, CentralPanel, Checkbox, Image, Key, Margin, RichText, ScrollArea, Spinner, TextEdit,
    Ui, vec2,
};

use crate::state::join_flow::JoinForm;
use crate::state::welcome::WelcomeForm;
use crate::ui::logo::Logo;
use crate::ui::theme::{self, Palette};

const CARD_WIDTH: f32 = 420.0;
const LOGO_SIZE: f32 = 96.0;
const CARD_HEIGHT: f32 = 640.0;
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

/// Draws the welcome card; returns what the user asked for, if anything.
pub fn show(
    ui: &mut Ui,
    p: &Palette,
    form: &mut WelcomeForm,
    inputs: WelcomeInputs<'_>,
) -> Option<WelcomeAction> {
    let mut chosen = form.poll_picker().map(WelcomeAction::Open);
    CentralPanel::no_frame().show(ui, |ui| {
        // Scrolls when the card (eight recent vaults, an error) is taller than a small window.
        ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(((ui.available_height() - CARD_HEIGHT) / 2.0).max(0.0));
            ui.vertical_centered(|ui| {
                let card = theme::glass_frame(p).inner_margin(Margin::same(CARD_PADDING));
                card.show(ui, |ui| {
                    ui.set_width(CARD_WIDTH);
                    show_logo(ui, inputs.logo);
                    chosen = card_contents(ui, p, form, inputs.recent).or(chosen.take());
                });
                ui.add_space(CARD_GAP);
                let card = theme::glass_frame(p).inner_margin(Margin::same(CARD_PADDING));
                card.show(ui, |ui| {
                    ui.set_width(CARD_WIDTH);
                    chosen = join_card(ui, p, &mut form.join).or(chosen.take());
                });
            });
        });
    });
    chosen
}

fn show_logo(ui: &mut Ui, logo: &Logo) {
    let Some(texture) = logo.texture(ui.ctx()) else {
        return;
    };
    ui.vertical_centered(|ui| {
        let image = Image::from_texture(SizedTexture::from(texture));
        ui.add(
            image
                .fit_to_exact_size(vec2(LOGO_SIZE, LOGO_SIZE))
                .alt_text("Neurospace"),
        );
    });
    ui.add_space(8.0);
}

fn card_contents(
    ui: &mut Ui,
    p: &Palette,
    form: &mut WelcomeForm,
    recent: &[PathBuf],
) -> Option<WelcomeAction> {
    ui.heading("Neurospace");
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
    chosen = show_problems(ui, p, form).or(chosen);
    show_recent(ui, p, form, recent).or(chosen)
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

/// The recent vaults: a button each; one that is gone is dimmed and can be removed.
fn show_recent(
    ui: &mut Ui,
    p: &Palette,
    form: &mut WelcomeForm,
    recent: &[PathBuf],
) -> Option<WelcomeAction> {
    if recent.is_empty() {
        return None;
    }
    ui.add_space(8.0);
    ui.label("Recent vaults");
    form.check_recent(recent);
    let mut action = None;
    for path in recent {
        let row = ui.horizontal(|ui| recent_row(ui, p, form, path));
        action = row.inner.or(action);
    }
    action
}

fn recent_row(
    ui: &mut Ui,
    p: &Palette,
    form: &mut WelcomeForm,
    path: &PathBuf,
) -> Option<WelcomeAction> {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let shown = path.display().to_string();
    if !form.is_missing(path) {
        let open = ui.button(name).on_hover_text(shown).clicked();
        return open.then(|| WelcomeAction::Open(path.clone()));
    }
    let text = RichText::new(format!("{name} (not found)"));
    ui.label(text.color(p.text_secondary.to_color32()))
        .on_hover_text(shown);
    let label = format!("Remove {name} from recent vaults");
    if !ui.button("Remove").accessible_name(label).clicked() {
        return None;
    }
    form.forget_missing();
    Some(WelcomeAction::Forget(path.clone()))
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
