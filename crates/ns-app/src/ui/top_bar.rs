//! The controls of the top bar (spec 5.3): icon buttons, the vault switcher, the segmented view
//! control and the sync pill. `shell` places them in a row.

use std::path::{Path, PathBuf};

use eframe::egui::{Atom, Button, Color32, FontId, IdSalt, Popup, Response, RichText, Ui, vec2};

use crate::state::panels::ViewMode;
use crate::state::sync_panel::{PillTone, SyncPill};
use crate::ui::theme::{self, Palette, TypeScale, glyphs};

/// Below this width in points «New note» and «Search» are icons.
pub const COMPACT_BELOW: f32 = 900.0;
/// Below this width in points everything else is an icon too.
pub const TINY_BELOW: f32 = 700.0;
const BUTTON_SIDE: f32 = 28.0;
const DOT: f32 = 8.0;
const VAULT_NAME_MAX: f32 = 200.0;
const VAULT_NAME_MAX_COMPACT: f32 = 140.0;
const SEGMENT_GAP: f32 = 2.0;
const PILL_RADIUS: u8 = 14;

/// How much of each label the top bar can afford.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Density {
    /// Icons with labels.
    Full,
    /// «New note» and «Search» are icons.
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
    response.accessible_name(name).on_hover_text(tip)
}

fn side_button(ui: &mut Ui, icon: RichText) -> Response {
    let button = Button::new(icon).frame_when_inactive(false);
    ui.add(button.min_size(vec2(BUTTON_SIDE, BUTTON_SIDE)))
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
        ui.add(button.min_size(vec2(0.0, BUTTON_SIDE))),
        name,
        Some(shortcut),
    )
}

/// The vault name with a chevron; its menu lists the other recent vaults and «Open another
/// vault…».
pub fn vault_switcher(
    ui: &mut Ui,
    (name, root): (&str, &Path),
    recent: &[PathBuf],
    density: Density,
) -> Option<VaultChoice> {
    let response = match density {
        Density::Tiny => {
            let icon = theme::icon(ui, glyphs::FOLDER_OPEN, TypeScale::ICON);
            side_button(ui, icon).accessible_name(name)
        }
        _ => name_button(ui, name, density),
    };
    let response = response.on_hover_text("Switch vault");
    Popup::menu(&response)
        .show(|ui| vault_menu(ui, root, recent))
        .and_then(|shown| shown.inner)
}

fn name_button(ui: &mut Ui, name: &str, density: Density) -> Response {
    let max = if density == Density::Full {
        VAULT_NAME_MAX
    } else {
        VAULT_NAME_MAX_COMPACT
    };
    let chevron = theme::icon(ui, glyphs::CHEVRON_DOWN, TypeScale::ICON);
    let label = RichText::new(name).font(FontId::new(TypeScale::BODY, theme::medium_family()));
    ui.scope(|ui| {
        ui.set_max_width(max);
        let button = Button::new((label, chevron))
            .frame_when_inactive(false)
            .truncate();
        ui.add(button.min_size(vec2(0.0, BUTTON_SIDE)))
    })
    .inner
    .accessible_name(name)
}

fn vault_menu(ui: &mut Ui, root: &Path, recent: &[PathBuf]) -> Option<VaultChoice> {
    let mut choice = None;
    for path in recent.iter().filter(|path| path.as_path() != root) {
        let name = path.file_name().unwrap_or(path.as_os_str());
        let item = ui.button(name.to_string_lossy());
        if item.on_hover_text(path.display().to_string()).clicked() {
            choice = Some(VaultChoice::Recent(path.clone()));
        }
    }
    if ui.button("Open another vault…").clicked() {
        choice = Some(VaultChoice::Another);
    }
    if choice.is_some() {
        ui.close();
    }
    choice
}

/// `Edit · Preview · Graph`; the current view is filled with the accent. Returns the view
/// the user pressed.
pub fn segmented(
    ui: &mut Ui,
    p: &Palette,
    current: ViewMode,
    density: Density,
) -> Option<ViewMode> {
    let views = [
        (ViewMode::Edit, glyphs::EDIT, "Edit", "Ctrl+E"),
        (ViewMode::Preview, glyphs::PREVIEW, "Preview", "Ctrl+E"),
        (ViewMode::Graph, glyphs::GRAPH, "Graph", "Ctrl+G"),
    ];
    let frame = theme::chip_frame(p).inner_margin(eframe::egui::Margin::same(2));
    frame
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = SEGMENT_GAP;
            let mut picked = None;
            ui.horizontal(|ui| {
                for (view, glyph, name, keys) in views {
                    let selected = view == current;
                    if segment(
                        ui,
                        p,
                        (glyph, name, keys),
                        (selected, density == Density::Tiny),
                    )
                    .clicked()
                    {
                        picked = Some(view);
                    }
                }
            });
            picked
        })
        .inner
}

/// One segment; `state` is (selected, icon only).
fn segment(
    ui: &mut Ui,
    p: &Palette,
    (glyph, name, keys): (char, &str, &str),
    (selected, iconic): (bool, bool),
) -> Response {
    let mut icon = theme::icon(ui, glyph, TypeScale::ICON);
    let mut text = RichText::new(name);
    if selected {
        icon = icon.color(p.on_accent.to_color32());
        text = text.color(p.on_accent.to_color32());
    }
    let mut button = Button::new((icon, text)).selected(selected);
    if iconic {
        let icon = theme::icon(ui, glyph, TypeScale::ICON);
        let icon = if selected {
            icon.color(p.on_accent.to_color32())
        } else {
            icon
        };
        button = Button::new(icon).selected(selected);
    }
    button = if selected {
        button.fill(p.accent_fill.to_color32()).frame(true)
    } else {
        button.frame_when_inactive(false)
    };
    named(
        ui.add(button.min_size(vec2(0.0, BUTTON_SIDE - 4.0))),
        name,
        Some(keys),
    )
}

fn dot_color(p: &Palette, tone: PillTone) -> Option<Color32> {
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
    named(response, pill.label, None).on_hover_text(&pill.tooltip)
}

fn word_pill(ui: &mut Ui, p: &Palette, label: &str, dot: Option<Color32>) -> Response {
    let dot_id = IdSalt::new("sync_pill_dot");
    let mut atoms = eframe::egui::Atoms::new(());
    if dot.is_some() {
        atoms.push_right(Atom::custom(dot_id, vec2(DOT, DOT)));
    }
    atoms.push_right(RichText::new(label));
    let button = Button::new(atoms)
        .fill(p.hover.to_color32())
        .corner_radius(PILL_RADIUS)
        .min_size(vec2(0.0, BUTTON_SIDE - 4.0));
    let shown = button.atom_ui(ui);
    if let (Some(color), Some(rect)) = (dot, shown.rect(dot_id)) {
        ui.painter().circle_filled(rect.center(), DOT / 2.0, color);
    }
    shown.response
}
