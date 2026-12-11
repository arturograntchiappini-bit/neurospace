//! The «Sync» window (spec 8.8 and 9.5): a modal that shows the sync engine and drives it.

use std::iter;
use std::mem;
use std::time::{Duration, Instant};

use eframe::egui::{
    Align, Button, CollapsingHeader, Color32, Context, Id, Image, Key, Layout, Margin, Modal,
    Modifiers, Rect, RichText, ScrollArea, Sense, TextEdit, TextStyle, Ui, UiBuilder, Vec2, vec2,
};
use ns_sync::{InviteState, MAX_NAME_CHARS, NetMode, Status};

use crate::state::sync_panel::{InviteView, Renaming, Request, SyncPanel, SyncState};
use crate::ui::dialogs::{ButtonKind, dialog_button, error_line};
use crate::ui::qr::qr_texture;
use crate::ui::theme::{self, Palette, Rgba, TypeScale};
use crate::ui::top_bar;

const WIDTH: f32 = 440.0;
const TICKET_ROWS: usize = 3;
const TICKET_WARNING: &str = "Anyone with this ticket can join your notes. Share it privately.";
const JOIN_NOTE: &str = "Where a note here differs from the group's, both versions are kept.";
const MODE_NOTE: &str = "Internet mode contacts the public discovery and relay servers of the \
    iroh project: they see device ids and network addresses, never your notes. \
    LAN only contacts nothing outside your network.";
const ELSEWHERE_NOTE: &str = "Sync is handled by another process (for example `ns sync run`).";
const JOIN_HINT: &str = "Paste an invite code or ticket";
const WRONG_ATTEMPT: &str =
    "Someone tried a wrong code; the invite was cancelled. Create a new one.";
const QR_SIZE: f32 = 220.0;
const COUNTDOWN_REPAINT: Duration = Duration::from_secs(1);

/// What the user did in the window this frame.
pub struct SyncWindowOutcome {
    /// What to ask the sync worker for.
    pub request: Option<Request>,
    /// The window should close (Escape, or a click outside it).
    pub close: bool,
}

/// Shows the window over the application.
pub fn show(
    ctx: &Context,
    p: &Palette,
    panel: &mut SyncPanel,
    reduce_motion: bool,
) -> SyncWindowOutcome {
    let frame = theme::document_frame(p).inner_margin(Margin::same(theme::DIALOG_PADDING));
    // The modal is centred on its own size, so its top moves as it grows: the limit comes from
    // the screen (a margin and the frame's padding on each side), never from where the top is.
    let frame_padding = 2.0 * f32::from(theme::DIALOG_PADDING);
    let height = ctx.content_rect().height() - 2.0 * theme::SCREEN_MARGIN - frame_padding;
    let modal = Modal::new(Id::unique("sync_window"))
        .frame(frame)
        .show(ctx, |ui| {
            // At a large zoom the screen is narrower than the window: never run past it.
            ui.set_width(WIDTH.min(ctx.content_rect().width() - 2.0 * theme::SCREEN_MARGIN));
            // The modal's ui is capped at the size it had last frame, so a scroll area inside it
            // could never grow: give it the whole room instead; it shrinks to its content.
            let room = Rect::from_min_size(
                ui.next_widget_position(),
                vec2(ui.available_width(), height),
            );
            ui.scope_builder(UiBuilder::new().max_rect(room), |ui| {
                ScrollArea::vertical()
                    .max_height(height)
                    .show(ui, |ui| contents(ui, p, panel, reduce_motion))
                    .inner
            })
            .inner
        });
    let close = modal.should_close();
    SyncWindowOutcome {
        request: modal.inner,
        close,
    }
}

fn contents(
    ui: &mut Ui,
    p: &Palette,
    panel: &mut SyncPanel,
    reduce_motion: bool,
) -> Option<Request> {
    ui.heading("Sync");
    header(ui, p, panel, reduce_motion);
    let read_only = panel.state == SyncState::HandledElsewhere;
    let enabled = panel.busy.is_none() && panel.state != SyncState::Starting;
    let guide = if read_only {
        None
    } else {
        ui.add_enabled_ui(enabled, |ui| guide(ui, p, panel)).inner
    };
    let renamed = match panel.status.clone() {
        Some(status) => {
            let renamed = devices_section(ui, p, panel, &status);
            status_notes(ui, p, &status);
            renamed
        }
        None => None,
    };
    let mode = details_section(ui, p, panel, Access { read_only, enabled });
    guide
        .or(renamed)
        .or(mode)
        .or_else(|| off_section(ui, p, panel))
}

/// The state pill (the same words and dot as the top bar), what it means, and what is going on.
fn header(ui: &mut Ui, p: &Palette, panel: &SyncPanel, reduce_motion: bool) {
    let pill = panel.pill();
    ui.horizontal(|ui| {
        if let Some(color) = top_bar::dot_color(p, pill.tone) {
            dot(ui, color);
        }
        ui.label(RichText::new(pill.label).strong())
            .on_hover_text(&pill.tooltip);
    });
    match &panel.state {
        SyncState::Error(error) => error_line(ui, p, &format!("Sync is not running: {error}")),
        SyncState::HandledElsewhere => note(ui, p, ELSEWHERE_NOTE),
        // The pill already says it.
        SyncState::Off | SyncState::Starting | SyncState::On => {}
    }
    if let Some(error) = &panel.error {
        error_line(ui, p, &format!("Error: {error}"));
    }
    if let Some(busy) = panel.busy {
        ui.horizontal(|ui| {
            if !reduce_motion {
                ui.spinner();
            }
            ui.label(busy);
        });
    }
}

fn dot(ui: &mut Ui, color: Color32) {
    let size = vec2(theme::BAR_DOT, theme::BAR_DOT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), theme::BAR_DOT / 2.0, color);
}

/// The two ways in, then what the chosen one needs: the invite and the join form.
fn guide(ui: &mut Ui, p: &Palette, panel: &mut SyncPanel) -> Option<Request> {
    let gap = ui.spacing().item_spacing.x;
    let width = ((ui.available_width() - gap) / 2.0).max(0.0);
    let size = vec2(width, theme::BAR_SEGMENT);
    let (invite, join) = ui
        .horizontal(|ui| {
            let invite = half_width(ui, p, (ButtonKind::Primary, "Invite a device"), size);
            let join = half_width(ui, p, (ButtonKind::Secondary, "Join"), size);
            (invite, join)
        })
        .inner;
    panel.join_open ^= join;
    let mut request = invite.then_some(Request::InviteCode);
    request = request.or(invite_area(ui, p, panel));
    if panel.join_open {
        request = request.or(join_form(ui, p, &mut panel.join_text));
    }
    request
}

/// A dialog button of `kind` filling `size`; true when pressed.
fn half_width(ui: &mut Ui, p: &Palette, (kind, label): (ButtonKind, &str), size: Vec2) -> bool {
    let layout = Layout::top_down_justified(Align::Center);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.spacing_mut().interact_size.y = size.y;
        dialog_button(ui, p, kind, label).clicked()
    })
    .inner
}

fn note(ui: &mut Ui, p: &Palette, text: &str) {
    let text = RichText::new(text)
        .size(TypeScale::SMALL)
        .color(p.text_secondary.to_color32());
    ui.label(text);
}

/// A «Copy» button whose accessible name says what it copies; true when pressed.
fn copy_button(ui: &mut Ui, name: &str) -> bool {
    ui.button("Copy")
        .on_hover_text(name)
        .accessible_name(name)
        .clicked()
}

/// The QR code, the ticket and its warning; the ticket is made when the section is first opened.
fn ticket_body(ui: &mut Ui, p: &Palette, panel: &SyncPanel) {
    let Some(ticket) = &panel.ticket else {
        note(ui, p, "Creating the ticket…");
        return;
    };
    if let Some(texture) = qr_texture(ui.ctx(), ticket) {
        let image = Image::new(&texture)
            .fit_to_exact_size(vec2(QR_SIZE, QR_SIZE))
            .alt_text("QR code of the invite ticket");
        ui.add(image);
    }
    let mut shown = ticket.as_str();
    let field = TextEdit::multiline(&mut shown)
        .font(TextStyle::Monospace)
        .desired_rows(TICKET_ROWS)
        .desired_width(f32::INFINITY);
    ui.add(field).accessible_name("Invite ticket");
    if copy_button(ui, "Copy ticket") {
        ui.ctx().copy_text(ticket.clone());
    }
    note(ui, p, TICKET_WARNING);
}

fn invite_area(ui: &mut Ui, p: &Palette, panel: &mut SyncPanel) -> Option<Request> {
    let mut request = None;
    if let Some(view) = &panel.invite {
        request = invite_view(ui, p, view);
    }
    let open = panel.ticket_open;
    let header = CollapsingHeader::new("Show QR and full ticket")
        .id_salt("ticket")
        .open(Some(open))
        .show(ui, |ui| ticket_body(ui, p, panel));
    if header.header_response.clicked() {
        panel.ticket_open = !open;
        let wanted = panel.ticket_open && panel.ticket.is_none() && panel.busy.is_none();
        return request.or(wanted.then_some(Request::Invite));
    }
    request
}

fn invite_view(ui: &mut Ui, p: &Palette, view: &InviteView) -> Option<Request> {
    ui.label(
        RichText::new(&view.code)
            .monospace()
            .size(theme::INVITE_CODE_SIZE)
            .strong(),
    );
    if copy_button(ui, "Copy code") {
        ui.ctx().copy_text(view.code.clone());
    }
    if view.state == InviteState::Waiting {
        let left = view.expires_at.saturating_duration_since(Instant::now());
        note(ui, p, &format!("Expires in {}", countdown(left)));
        ui.ctx().request_repaint_after(COUNTDOWN_REPAINT);
    }
    ui.label(invite_state_line(&view.state));
    dialog_button(ui, p, ButtonKind::Secondary, "Cancel")
        .clicked()
        .then_some(Request::CancelInvite)
}

fn countdown(left: Duration) -> String {
    let secs = left.as_secs();
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn invite_state_line(state: &InviteState) -> String {
    match state {
        InviteState::Waiting => "Waiting…".to_owned(),
        InviteState::Joined => "Joined ✓".to_owned(),
        InviteState::WrongCode => WRONG_ATTEMPT.to_owned(),
        InviteState::Expired => "The invite expired. Create a new one.".to_owned(),
        InviteState::Cancelled => "The invite was cancelled.".to_owned(),
        InviteState::Failed(reason) => format!("The invite failed: {reason}"),
    }
}

fn join_form(ui: &mut Ui, p: &Palette, text: &mut String) -> Option<Request> {
    let field = TextEdit::singleline(text)
        .hint_text(JOIN_HINT)
        .desired_width(f32::INFINITY);
    let response = ui.add(field).accessible_name(JOIN_HINT);
    let entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    let ready = !text.trim().is_empty();
    let join = ui.add_enabled_ui(ready, |ui| {
        dialog_button(ui, p, ButtonKind::Primary, "Join with this code")
    });
    let clicked = join.inner.clicked();
    note(ui, p, JOIN_NOTE);
    ((clicked || entered) && ready).then(|| Request::Join(text.trim().to_owned()))
}

fn mode_section(ui: &mut Ui, p: &Palette, current: NetMode) -> Option<Request> {
    let mut chosen = None;
    ui.horizontal(|ui| {
        for (mode, name) in [(NetMode::Internet, "Internet"), (NetMode::Lan, "LAN only")] {
            let clicked = ui.selectable_label(current == mode, name).clicked();
            if clicked && current != mode {
                chosen = Some(Request::SetMode(mode));
            }
        }
    });
    note(ui, p, MODE_NOTE);
    chosen
}

/// «Turn sync off», which asks first; an engine that failed to start or ended still leaves a
/// group the user may want to leave.
fn off_section(ui: &mut Ui, p: &Palette, panel: &mut SyncPanel) -> Option<Request> {
    if !matches!(panel.state, SyncState::On | SyncState::Error(_)) || panel.busy.is_some() {
        return None;
    }
    ui.add_space(theme::ACTION_GAP);
    if !panel.confirm_off {
        panel.confirm_off =
            dialog_button(ui, p, ButtonKind::Destructive, "Turn sync off").clicked();
        return None;
    }
    // Escape cancels the question, not the whole window: take it before the window's own check.
    let escape = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
    ui.label("Stop syncing this vault? Your notes stay on this device.");
    // Enter keeps sync on (the primary answer); turning it off is never the default.
    let enter = ui.input(|input| input.key_pressed(Key::Enter));
    let (confirm, keep) = ui
        .horizontal_wrapped(|ui| {
            let off = dialog_button(ui, p, ButtonKind::Destructive, "Turn off").clicked();
            let keep = dialog_button(ui, p, ButtonKind::Primary, "Keep sync on").clicked();
            (off, keep || enter)
        })
        .inner;
    panel.confirm_off = !(confirm || keep || escape);
    confirm.then_some(Request::Leave)
}

fn devices_section(
    ui: &mut Ui,
    p: &Palette,
    panel: &mut SyncPanel,
    status: &Status,
) -> Option<Request> {
    theme::section_label(ui, p, "Devices");
    let this = Device {
        id: &status.device_id,
        online: None,
    };
    let mut request = device_row(ui, p, panel, &this);
    for peer in &status.peers {
        let device = Device {
            id: &peer.id,
            online: Some(peer.connected),
        };
        request = request.or(device_row(ui, p, panel, &device));
    }
    if status.peers.is_empty() {
        note(ui, p, "No other devices yet");
    }
    if let Some(names_note) = panel.names_note {
        note(ui, p, names_note);
    }
    request
}

/// A device of the list: `online` is `None` for this device.
struct Device<'a> {
    id: &'a str,
    online: Option<bool>,
}

/// The dot of a device: green (this device, or online) only while this process runs the engine;
/// a stale status from before a failure must not look alive.
fn device_dot(p: &Palette, state: &SyncState, online: Option<bool>) -> Rgba {
    match (state, online) {
        (SyncState::On, Some(true) | None) => p.success,
        _ => p.text_secondary,
    }
}

/// One device: dot, nickname (editable in place), and «online» or «offline».
fn device_row(ui: &mut Ui, p: &Palette, panel: &mut SyncPanel, device: &Device) -> Option<Request> {
    let name = panel.display_name(device.id);
    ui.horizontal_wrapped(|ui| {
        dot(ui, device_dot(p, &panel.state, device.online).to_color32());
        if panel.renaming.as_ref().is_some_and(|r| r.id == device.id) {
            return rename_field(ui, panel, device.id);
        }
        ui.label(&name);
        let label = match device.online {
            None => "this device",
            Some(true) => "online",
            Some(false) => "offline",
        };
        note(ui, p, label);
        rename_button(ui, panel, device.id, &name);
        None
    })
    .inner
}

fn rename_button(ui: &mut Ui, panel: &mut SyncPanel, id: &str, name: &str) {
    let rename = ui
        .add(Button::new("Rename").frame_when_inactive(false))
        .accessible_name(format!("Rename {name}"));
    if rename.clicked() {
        panel.renaming = Some(Renaming {
            id: id.to_owned(),
            text: panel.names.get(id).cloned().unwrap_or_default(),
            focus_pending: true,
        });
    }
}

/// The inline editor: Enter saves, Escape (or leaving the field) cancels.
fn rename_field(ui: &mut Ui, panel: &mut SyncPanel, id: &str) -> Option<Request> {
    // Escape ends the edit, not the window: take it before the window's own check.
    let escape = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
    let default_name = SyncPanel::default_name(id);
    let editing = panel.renaming.as_mut()?;
    let field = TextEdit::singleline(&mut editing.text)
        .hint_text(default_name)
        .char_limit(MAX_NAME_CHARS)
        .desired_width(theme::NAME_FIELD_WIDTH);
    let response = ui.add(field).accessible_name("Device name");
    if mem::take(&mut editing.focus_pending) {
        response.request_focus();
    }
    let entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    let text = editing.text.clone();
    if entered {
        panel.renaming = None;
        return Some(Request::SaveNames(panel.renamed(id, &text)));
    }
    if escape || response.lost_focus() {
        panel.renaming = None;
    }
    None
}

fn status_notes(ui: &mut Ui, p: &Palette, status: &Status) {
    if status.busy {
        note(ui, p, "Syncing now; this list may be a few seconds behind");
    }
    for notice in &status.notices {
        note(ui, p, notice);
    }
    blocked_section(ui, p, status);
}

/// What the details section may change: nothing when another process owns the engine, and only
/// while no request runs.
#[derive(Clone, Copy)]
struct Access {
    read_only: bool,
    enabled: bool,
}

/// Technical details, closed at first: device ids, the relay and the network mode.
fn details_section(
    ui: &mut Ui,
    p: &Palette,
    panel: &mut SyncPanel,
    access: Access,
) -> Option<Request> {
    let status = panel.status.clone().unwrap_or_default();
    CollapsingHeader::new("Details")
        .id_salt("details")
        .show(ui, |ui| {
            let ids = iter::once(&status.device_id).chain(status.peers.iter().map(|peer| &peer.id));
            for id in ids.filter(|id| !id.is_empty()) {
                detail_id(ui, p, &panel.display_name(id), id);
            }
            if let Some(relay) = &status.relay {
                ui.label(format!("Relay: {relay}"));
            }
            if access.read_only {
                return None;
            }
            ui.add_enabled_ui(access.enabled, |ui| mode_section(ui, p, panel.mode))
                .inner
        })
        .body_returned
        .flatten()
}

fn detail_id(ui: &mut Ui, p: &Palette, name: &str, id: &str) {
    note(ui, p, name);
    ui.label(RichText::new(id).monospace().size(TypeScale::SMALL));
    if copy_button(ui, &format!("Copy id of {name}")) {
        ui.ctx().copy_text(id.to_owned());
    }
}

fn blocked_section(ui: &mut Ui, p: &Palette, status: &Status) {
    if status.blocked.is_empty() {
        return;
    }
    theme::section_label(ui, p, "Not synced");
    for note in &status.blocked {
        ui.label(format!("{}: blocked ({})", note.path, note.reason));
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::Theme;

    use super::*;
    use crate::ui::theme::{Material, palette};

    #[test]
    fn should_colour_device_dots_only_while_sync_is_on() {
        let p = palette(Theme::Dark, Material::Simulated);
        for state in [
            SyncState::Off,
            SyncState::Starting,
            SyncState::Error("boom".into()),
        ] {
            for online in [None, Some(true)] {
                assert_eq!(
                    device_dot(&p, &state, online),
                    p.text_secondary,
                    "{state:?}"
                );
            }
        }
        assert_eq!(device_dot(&p, &SyncState::On, Some(true)), p.success);
        assert_eq!(device_dot(&p, &SyncState::On, None), p.success);
        assert_eq!(
            device_dot(&p, &SyncState::On, Some(false)),
            p.text_secondary
        );
    }
}
