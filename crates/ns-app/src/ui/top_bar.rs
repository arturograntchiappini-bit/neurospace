//! The controls of the top bar (spec 5.3): icon buttons, the vault switcher, the segmented view
//! control and the sync pill. `shell` places them in a row.

use std::path::{Path, PathBuf};

use eframe::egui::{
    Atom, Atoms, Button, Color32, FontId, IdSalt, Margin, Popup, Response, RichText, Stroke, Ui,
    vec2,
};

use crate::state::panels::ViewMode;
use crate::state::sync_panel::{PillTone, SyncPill};
use crate::ui::theme::{self, Palette, TypeScale, glyphs};

/// Below this width in points «New note» and «Search» are icons.
pub const COMPACT_BELOW: f32 = 900.0;
/// Below this width in points everything else is an icon too.
pub const TINY_BELOW: f32 = 700.0;

/// How much of each label the top bar can afford.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Density {
    /// Icons with labels.
    Full,
    /// «New note», «Search» and the view segments are icons.
    Compact,
    /// Every control is an icon.
    Tiny,
}

impl Density {
    /// The density for a window `width` points wide.
    pub fn of(width: f32) -> Density {
        if width < TINY_BELOW {
            Density::Tiny
        } else if width < COMPACT_BELOW {
            Density::Compact
        } else {
            Density::Full
        }
    }
}

/// What the vault switcher menu chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultChoice {
    /// Open this recent vault.
    Recent(PathBuf),
    /// Go back to the welcome screen to pick a folder.
    Another,
}

/// Names `response` for screen readers and shows `name` (and the shortcut) on hover.
pub fn named(response: Response, name: &str, shortcut: Option<&str>) -> Response {
    let tip = shortcut.map_or_else(|| name.to_owned(), |keys| format!("{name} ({keys})"));
    with_tip(response, name, &tip)
}

/// Names `response` for screen readers and shows `tip` on hover: the only tooltip it gets.
fn with_tip(response: Response, name: &str, tip: &str) -> Response {
    response.accessible_name(name).on_hover_text(tip)
}

fn side_button(ui: &mut Ui, icon: RichText) -> Response {
    let button = Button::new(icon).frame_when_inactive(false);
    ui.add(button.min_size(vec2(theme::BAR_BUTTON, theme::BAR_BUTTON)))
}

/// A flat square button showing `glyph`.
pub fn icon_button(ui: &mut Ui, glyph: char, name: &str, shortcut: Option<&str>) -> Response {
    let icon = theme::icon(ui, glyph, TypeScale::ICON);
    named(side_button(ui, icon), name, shortcut)
}

/// A flat button that is only an icon when `iconic`, otherwise the icon and `name`.
pub fn action_button(
    ui: &mut Ui,
    (glyph, name, shortcut): (char, &str, &str),
    iconic: bool,
) -> Response {
    let icon = theme::icon(ui, glyph, TypeScale::ICON);
    if iconic {
        return named(side_button(ui, icon), name, Some(shortcut));
    }
    let button = Button::new((icon, name)).frame_when_inactive(false);
    named(
        ui.add(button.min_size(vec2(0.0, theme::BAR_BUTTON))),
        name,
        Some(shortcut),
    )
}

/// The vault name with a chevron; its menu lists the other recent vaults and «Open another
/// vault…».
pub fn vault_switcher(
    ui: &mut Ui,
    (p, density): (&Palette, Density),
    (name, root): (&str, &Path),
    recent: &[PathBuf],
) -> Option<VaultChoice> {
    let response = match density {
        Density::Tiny => {
            let icon = theme::icon(ui, glyphs::FOLDER_OPEN, TypeScale::ICON);
            side_button(ui, icon)
        }
        _ => name_button(ui, name, density),
    };
    let response = response.accessible_name(format!("Switch vault: {name}"));
    let response = response.on_hover_text("Switch vault");
    Popup::menu(&response)
        .show(|ui| vault_menu(ui, p, root, recent))
        .and_then(|shown| shown.inner)
}

fn name_button(ui: &mut Ui, name: &str, density: Density) -> Response {
    let max = if density == Density::Full {
        theme::BAR_VAULT_NAME_MAX
    } else {
        theme::BAR_VAULT_NAME_MAX_COMPACT
    };
    let chevron = theme::icon(ui, glyphs::CHEVRON_DOWN, TypeScale::ICON);
    let label = RichText::new(name).font(FontId::new(TypeScale::BODY, theme::medium_family()));
    ui.scope(|ui| {
        ui.set_max_width(max);
        let button = Button::new((label, chevron))
            .frame_when_inactive(false)
            .truncate();
        ui.add(button.min_size(vec2(0.0, theme::BAR_BUTTON)))
    })
    .inner
}

fn vault_menu(ui: &mut Ui, p: &Palette, root: &Path, recent: &[PathBuf]) -> Option<VaultChoice> {
    let mut choice = None;
    let others: Vec<&PathBuf> = recent
        .iter()
        .filter(|path| path.as_path() != root)
        .collect();
    for path in &others {
        let clash = others
            .iter()
            .filter(|o| folder_name(o) == folder_name(path));
        let item = ui.add(Button::new(vault_row(p, path, clash.count() > 1)));
        if item.on_hover_text(path.display().to_string()).clicked() {
            choice = Some(VaultChoice::Recent((*path).clone()));
        }
    }
    // Both lead to the welcome screen, where the open, create and join cards are.
    for label in ["Open another vault…", "Create vault…"] {
        if ui.button(label).clicked() {
            choice = Some(VaultChoice::Another);
        }
    }
    if choice.is_some() {
        ui.close();
    }
    choice
}

/// The folder name, followed by its parent in secondary text when `clash`.
fn vault_row<'a>(p: &Palette, path: &Path, clash: bool) -> Atoms<'a> {
    let mut atoms = Atoms::new(folder_name(path));
    if clash {
        let parent = path.parent().map(|dir| dir.display().to_string());
        let hint = RichText::new(parent.unwrap_or_default()).color(p.text_secondary.to_color32());
        atoms.push_right(hint);
    }
    atoms
}

fn folder_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// `Edit · Preview · Graph`; the current view is filled with the accent. Returns the view
/// the user pressed.
pub fn segmented(
    ui: &mut Ui,
    p: &Palette,
    current: ViewMode,
    density: Density,
) -> Option<ViewMode> {
    let frame = theme::chip_frame(p).inner_margin(Margin::same(theme::BAR_SEGMENT_MARGIN));
    frame
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = theme::BAR_SEGMENT_GAP;
            ui.horizontal(|ui| segments(ui, p, current, density != Density::Full))
                .inner
        })
        .inner
}

fn segments(ui: &mut Ui, p: &Palette, current: ViewMode, iconic: bool) -> Option<ViewMode> {
    let views = [
        (ViewMode::Edit, glyphs::EDIT, "Edit", "Ctrl+E"),
        (ViewMode::Preview, glyphs::PREVIEW, "Preview", "Ctrl+E"),
        (ViewMode::Graph, glyphs::GRAPH, "Graph", "Ctrl+G"),
    ];
    let mut picked = None;
    for (view, glyph, name, keys) in views {
        let selected = view == current;
        let button = segment_button(ui, p, (glyph, name), (selected, iconic));
        if named(ui.add(button), name, Some(keys)).clicked() {
            picked = Some(view);
        }
    }
    picked
}

/// One segment; `state` is (selected, icon only). The selected one is filled and outlined.
fn segment_button<'a>(
    ui: &Ui,
    p: &Palette,
    (glyph, name): (char, &'a str),
    (selected, iconic): (bool, bool),
) -> Button<'a> {
    let mut icon = theme::icon(ui, glyph, TypeScale::ICON);
    let mut text = RichText::new(name);
    if selected {
        icon = icon.color(p.on_accent.to_color32());
        text = text.color(p.on_accent.to_color32());
    }
    let mut atoms = Atoms::new(icon);
    if !iconic {
        atoms.push_right(text);
    }
    let button = Button::new(atoms)
        .selected(selected)
        .min_size(vec2(0.0, theme::BAR_SEGMENT));
    if !selected {
        return button.frame_when_inactive(false);
    }
    let button = button.fill(p.accent_fill.to_color32()).frame(true);
    // A stroke set here would replace the style's 2 pt focus ring, so a focused segment keeps
    // the ring and goes without the outline.
    let focused = ui.memory(|memory| memory.has_focus(ui.next_auto_id()));
    if focused {
        return button;
    }
    button.stroke(Stroke::new(
        theme::BAR_OUTLINE,
        p.text_secondary.to_color32(),
    ))
}

pub(crate) fn dot_color(p: &Palette, tone: PillTone) -> Option<Color32> {
    let color = match tone {
        PillTone::Success => p.success,
        PillTone::Warning => p.warning,
        PillTone::Quiet => p.text_secondary,
        PillTone::Danger => p.danger,
        PillTone::None => return None,
    };
    Some(color.to_color32())
}

/// The sync state as a word with a coloured dot; pressing it opens the Sync window. Below
/// `TINY_BELOW` it is a single icon in the colour of the dot.
pub fn sync_pill(ui: &mut Ui, p: &Palette, pill: &SyncPill, density: Density) -> Response {
    let color = dot_color(p, pill.tone);
    let response = if density == Density::Tiny {
        let tint = color.unwrap_or(p.text_secondary.to_color32());
        let icon = theme::icon(ui, glyphs::REFRESH, TypeScale::ICON).color(tint);
        side_button(ui, icon)
    } else {
        word_pill(ui, p, pill.label, color)
    };
    with_tip(response, &pill.accessible_name(), &pill.tooltip)
}

fn word_pill(ui: &mut Ui, p: &Palette, label: &str, dot: Option<Color32>) -> Response {
    let dot_id = IdSalt::new("sync_pill_dot");
    let mut atoms = eframe::egui::Atoms::new(());
    if dot.is_some() {
        atoms.push_right(Atom::custom(dot_id, vec2(theme::BAR_DOT, theme::BAR_DOT)));
    }
    atoms.push_right(RichText::new(label));
    let button = Button::new(atoms)
        .fill(p.hover.to_color32())
        .corner_radius(theme::BAR_PILL_RADIUS)
        .min_size(vec2(0.0, theme::BAR_SEGMENT));
    let shown = button.atom_ui(ui);
    if let (Some(color), Some(rect)) = (dot, shown.rect(dot_id)) {
        ui.painter()
            .circle_filled(rect.center(), theme::BAR_DOT / 2.0, color);
    }
    shown.response
}
