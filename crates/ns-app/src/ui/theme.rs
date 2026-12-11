//! Glass look: colour tokens, fonts and frames (spec 9.6, appendix A.5).
//!
//! The only place in `src/ui/` where colour literals, fonts, radii and shadows are defined.

use eframe::egui::epaint::Shadow;
use eframe::egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, LayerId,
    Margin, Mesh, Painter, Rect, RichText, Stroke, Style, TextStyle, Theme, Ui,
};
use std::sync::Arc;

/// Gap between panels, in points.
pub const GUTTER: f32 = 8.0;
/// Corner radius of panels and the document surface, in points.
pub const RADIUS: u8 = 12;
const CHIP_RADIUS: u8 = 8;
/// Side of a square top bar button, in points.
pub const BAR_BUTTON: f32 = 28.0;
/// Inner padding of a backlink card in the right panel.
pub const CARD_PAD: f32 = 8.0;
/// Height of a row of the file tree.
pub const TREE_ROW: f32 = 28.0;
/// Size of the chevron glyph in a file tree row.
pub const TREE_CHEVRON: f32 = 12.0;
/// The narrowest the sidebar's search field gets before the two buttons move to their own row.
pub const SEARCH_MIN: f32 = 80.0;
/// Horizontal margin inside the search field, on each side. The field's frame adds it to the
/// width asked for, so the header takes it off the width it hands out.
pub const SEARCH_MARGIN: i8 = 4;
/// Corner radius of a file tree row's hover and selection fill.
pub const TREE_ROW_RADIUS: u8 = 8;
/// Height of a segment of the view control and of the sync pill, in points.
pub const BAR_SEGMENT: f32 = 24.0;
/// Diameter of the sync pill's dot, in points.
pub const BAR_DOT: f32 = 8.0;
/// The widest the vault name grows in the top bar, in points.
pub const BAR_VAULT_NAME_MAX: f32 = 150.0;
/// The same when only «New note» and «Search» are icons.
pub const BAR_VAULT_NAME_MAX_COMPACT: f32 = 140.0;
/// Gap between the segments of the view control, in points.
pub const BAR_SEGMENT_GAP: f32 = 2.0;
/// Padding around the segments inside their frame, in points.
pub const BAR_SEGMENT_MARGIN: i8 = 2;
/// Corner radius of the sync pill.
pub const BAR_PILL_RADIUS: u8 = 14;
/// Width of the outline of the selected view segment, in points.
pub const BAR_OUTLINE: f32 = 1.0;
/// Space between top bar controls when every one of them is an icon, in points.
pub const BAR_TINY_SPACING: f32 = 4.0;
/// Space between groups of items in a menu, in points.
pub const MENU_GAP: f32 = 4.0;
/// Width of the inline device-name field in the sync window, in points.
pub const NAME_FIELD_WIDTH: f32 = 160.0;
/// Room kept between a modal window and the screen edge, in points.
pub const SCREEN_MARGIN: f32 = 24.0;
/// Small gap above a lone action in a window, in points.
pub const ACTION_GAP: f32 = 4.0;
/// Width of the note dialogs (new note, rename, new folder), in points.
pub const DIALOG_WIDTH: f32 = 340.0;
/// Vertical margin inside the search field, in points.
pub const SEARCH_MARGIN_Y: i8 = 2;
/// Vertical padding of the thin strips under the top bar, in points.
pub const STRIP_PADDING_Y: i8 = 4;
/// Size of the invite code shown in the sync window.
pub const INVITE_CODE_SIZE: f32 = 28.0;
/// The widest the note's text column grows, in points (spec 5.3).
pub const EDITOR_COLUMN_MAX: f32 = 720.0;
/// Padding inside the document surface, on every side, in points: the only inset of the note's
/// text column.
pub const DOCUMENT_PADDING: i8 = 32;

/// Width of a welcome card in the one-column layout, in points.
pub const CARD_WIDTH: f32 = 420.0;
/// Space between welcome cards, in points.
pub const CARD_GAP: f32 = 16.0;
/// Padding inside a welcome card, in points.
pub const CARD_PADDING: i8 = 24;
/// Side of the logo on the welcome screen, in points: 4 physical pixels per art pixel at zoom 1.
pub const LOGO_SIZE: f32 = 128.0;
/// Window width from which the three welcome cards sit in one row, in points.
pub const WELCOME_ROW_MIN: f32 = 900.0;
/// Widest the row of three welcome cards grows, in points.
pub const WELCOME_ROW_MAX: f32 = 1200.0;
/// Padding inside every dialog and modal window, in points.
pub const DIALOG_PADDING: i8 = 20;

/// The type scale of spec 5.1, in points at zoom 1.0.
pub struct TypeScale;

impl TypeScale {
    /// UI small text.
    pub const SMALL: f32 = 12.0;
    /// UI body text; also the emphasis size (drawn in the bold family).
    pub const BODY: f32 = 13.5;
    /// Section headers: 12 pt, bold family, sentence case.
    pub const SECTION_HEADER: f32 = 12.0;
    /// Editor body text.
    pub const EDITOR_BODY: f32 = 16.0;
    /// Editor line height as a multiple of the font size.
    pub const EDITOR_LINE_HEIGHT: f32 = 1.55;
    /// Heading 1 (writer bold family).
    pub const H1: f32 = 26.0;
    /// Heading 2 (writer bold family).
    pub const H2: f32 = 21.0;
    /// Heading 3 (writer bold family: Quattro has no 600 weight).
    pub const H3: f32 = 18.0;
    /// Code spans and blocks.
    pub const CODE: f32 = 14.5;
    /// The note title area (bold family).
    pub const TITLE: f32 = 20.0;
    /// Icons.
    pub const ICON: f32 = 16.0;
}

/// A colour with straight (not premultiplied) alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha, 255 is opaque.
    pub a: u8,
}

/// Builds an [`Rgba`].
pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba { r, g, b, a }
}

impl Rgba {
    /// The same colour as an egui (premultiplied) colour.
    pub fn to_color32(self) -> Color32 {
        Color32::from_rgba_unmultiplied(self.r, self.g, self.b, self.a)
    }
}

/// What sits behind the glass panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    /// The Windows Mica material behind a transparent window.
    Mica,
    /// A neutral gradient painted by the app.
    Simulated,
    /// The same gradient, with every glass panel fully opaque.
    Opaque,
}

/// Every colour of one theme and material (spec 9.6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Fill of glass panels.
    pub glass: Rgba,
    /// Fill of the solid document surface.
    pub document: Rgba,
    /// Primary text.
    pub text_primary: Rgba,
    /// Secondary text.
    pub text_secondary: Rgba,
    /// Quiet text for the document surface only: Markdown syntax characters in the editor, the
    /// status bar and backlink excerpts on the document-coloured panel (at least 4.5 : 1 on the
    /// document). On any glass area use `text_secondary`: tertiary is not asserted on Mica.
    pub text_tertiary: Rgba,
    /// Links and selected items.
    pub accent: Rgba,
    /// Fill of the primary button.
    pub accent_fill: Rgba,
    /// Text and icons on `accent_fill`.
    pub on_accent: Rgba,
    /// Synced, online.
    pub success: Rgba,
    /// Syncing, attention.
    pub warning: Rgba,
    /// Errors and destructive actions.
    pub danger: Rgba,
    /// 1 px border of glass panels.
    pub hairline: Rgba,
    /// 1 px line along the top edge of glass panels.
    pub highlight: Rgba,
    /// Fill of a hovered widget.
    pub hover: Rgba,
    /// Fill of the selected item.
    pub selection: Rgba,
    /// The 1 px indentation guides of the file tree: at least 1.5 : 1 on the glass (decorative, the
    /// indent carries the structure too).
    pub guide: Rgba,
    /// Links drawn in the graph: at least 3 : 1 against the document surface (WCAG 1.4.11).
    pub edge: Rgba,
    /// Top of the simulated backdrop gradient.
    pub backdrop_top: Rgba,
    /// Bottom of the simulated backdrop gradient.
    pub backdrop_bottom: Rgba,
    /// Shadow of the document surface.
    pub shadow: Shadow,
}

const SELECTION: Rgba = rgba(0x0A, 0x84, 0xFF, 46);

fn shadow(alpha: u8) -> Shadow {
    Shadow {
        offset: [0, 6],
        blur: 24,
        spread: 0,
        color: rgba(0, 0, 0, alpha).to_color32(),
    }
}

/// The colour tokens of spec 9.6 for `theme` and `material`.
pub fn palette(theme: Theme, material: Material) -> Palette {
    match theme {
        Theme::Light => light(match material {
            Material::Mica => 194,
            Material::Simulated => 153,
            Material::Opaque => 255,
        }),
        Theme::Dark => dark(match material {
            Material::Mica => 209,
            Material::Simulated => 153,
            Material::Opaque => 255,
        }),
    }
}

fn light(glass_alpha: u8) -> Palette {
    Palette {
        glass: rgba(0xFF, 0xFF, 0xFF, glass_alpha),
        document: rgba(0xFF, 0xFF, 0xFF, 255),
        text_primary: rgba(0x1C, 0x1C, 0x1E, 255),
        text_secondary: rgba(0x3C, 0x3C, 0x43, 255),
        text_tertiary: rgba(0x60, 0x60, 0x6A, 255),
        accent: rgba(0x09, 0x40, 0xA0, 255),
        accent_fill: rgba(0x09, 0x40, 0xA0, 255),
        on_accent: rgba(0xFF, 0xFF, 0xFF, 255),
        success: rgba(0x14, 0x56, 0x2A, 255),
        warning: rgba(0x66, 0x42, 0x00, 255),
        danger: rgba(0x9A, 0x1B, 0x15, 255),
        hairline: rgba(255, 255, 255, 89),
        guide: rgba(0, 0, 0, 64),
        highlight: rgba(255, 255, 255, 128),
        hover: rgba(0, 0, 0, 15),
        selection: SELECTION,
        edge: rgba(0x8A, 0x8A, 0x90, 255),
        backdrop_top: rgba(0xF2, 0xF2, 0xF4, 255),
        backdrop_bottom: rgba(0xE9, 0xE9, 0xEC, 255),
        shadow: shadow(20),
    }
}

fn dark(glass_alpha: u8) -> Palette {
    Palette {
        glass: rgba(0x2C, 0x2C, 0x30, glass_alpha),
        document: rgba(0x23, 0x23, 0x25, 255),
        text_primary: rgba(0xF5, 0xF5, 0xF7, 255),
        text_secondary: rgba(0xD8, 0xD8, 0xE2, 255),
        text_tertiary: rgba(0x9A, 0x9A, 0xA4, 255),
        accent: rgba(0xB8, 0xD3, 0xFF, 255),
        accent_fill: rgba(0x1A, 0x6A, 0xE0, 255),
        on_accent: rgba(0xFF, 0xFF, 0xFF, 255),
        success: rgba(0x86, 0xE0, 0xA0, 255),
        warning: rgba(0xF0, 0xC0, 0x60, 255),
        danger: rgba(0xFF, 0xB8, 0xB0, 255),
        hairline: rgba(255, 255, 255, 20),
        guide: rgba(255, 255, 255, 51),
        highlight: rgba(255, 255, 255, 26),
        hover: rgba(255, 255, 255, 15),
        selection: SELECTION,
        edge: rgba(0x77, 0x77, 0x7D, 255),
        backdrop_top: rgba(0x1E, 0x1E, 0x20, 255),
        backdrop_bottom: rgba(0x18, 0x18, 0x1A, 255),
        shadow: shadow(77),
    }
}

/// `top` drawn over `bottom` (source-over); the result is opaque.
pub fn composite(top: Rgba, bottom: Rgba) -> Rgba {
    let alpha = f64::from(top.a) / 255.0;
    let mix = |t: u8, b: u8| (f64::from(t) * alpha + f64::from(b) * (1.0 - alpha)).round() as u8;
    rgba(
        mix(top.r, bottom.r),
        mix(top.g, bottom.g),
        mix(top.b, bottom.b),
        255,
    )
}

fn relative_luminance(c: Rgba) -> f64 {
    let linear = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

/// WCAG 2 contrast ratio between two opaque colours, from 1 to 21.
pub fn contrast_ratio(a: Rgba, b: Rgba) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Installs the text styles and visuals of `palette` for `theme`.
pub fn apply(ctx: &Context, theme: Theme, palette: &Palette) {
    ctx.style_mut_of(theme, |style| {
        set_text_styles(style);
        set_visuals(style, palette);
    });
}

fn set_text_styles(style: &mut Style) {
    let ui_font = |size| FontId::new(size, FontFamily::Proportional);
    let styles = &mut style.text_styles;
    styles.insert(TextStyle::Body, ui_font(TypeScale::BODY));
    styles.insert(TextStyle::Button, ui_font(TypeScale::BODY));
    styles.insert(TextStyle::Small, ui_font(TypeScale::SMALL));
    styles.insert(
        TextStyle::Heading,
        FontId::new(TypeScale::TITLE, bold_family()),
    );
    styles.insert(
        TextStyle::Monospace,
        FontId::new(TypeScale::BODY, FontFamily::Monospace),
    );
}

fn set_visuals(style: &mut Style, p: &Palette) {
    let v = &mut style.visuals;
    v.panel_fill = Color32::TRANSPARENT;
    // Menus, context menus and dialogs draw on this: solid like the document surface.
    v.window_fill = p.document.to_color32();
    v.hyperlink_color = p.accent.to_color32();
    v.selection.bg_fill = p.selection.to_color32();
    // Also the text colour of a selected label and the focus ring of text fields (appendix A.5).
    v.selection.stroke = Stroke::new(2.0, p.accent.to_color32());
    v.widgets.noninteractive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.hovered.expansion = 0.0;
    v.widgets.hovered.weak_bg_fill = p.hover.to_color32();
    v.widgets.hovered.bg_fill = p.hover.to_color32();
    // egui draws keyboard focus with the `active` visuals: the ring is a 2 px accent stroke.
    v.widgets.active.bg_stroke = Stroke::new(2.0, p.accent.to_color32());
    v.widgets.active.weak_bg_fill = p.selection.to_color32();
    v.widgets.open.weak_bg_fill = p.selection.to_color32();
    let text = p.text_primary.to_color32();
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.fg_stroke.color = text;
    }
}

/// The size of a Markdown heading of `level` (1 to 6) in the editor.
pub fn heading_size(level: u8) -> f32 {
    match level {
        1 => TypeScale::H1,
        2 => TypeScale::H2,
        3 => TypeScale::H3,
        _ => TypeScale::EDITOR_BODY,
    }
}

/// The text styles the preview draws with: iA Writer body, JetBrains Mono code, Inter SemiBold
/// headings. The Markdown viewer draws H1 straight from the Heading style and derives H2 and H3
/// from the Body and Heading sizes (at 83.5 % and 66.8 % of the way from one to the other).
///
/// shortcut: H2 and H3 come out near 24 and 23 pt, not 21 and 18, and below H3 headings use the
/// body face: the viewer has no per-level size or font; upgrade by rendering headings ourselves.
pub fn preview_text_styles(style: &mut Style) {
    let body = TypeScale::EDITOR_BODY;
    let styles = &mut style.text_styles;
    styles.insert(TextStyle::Body, FontId::new(body, writer_family()));
    styles.insert(
        TextStyle::Heading,
        FontId::new(TypeScale::H1, bold_family()),
    );
    styles.insert(
        TextStyle::Monospace,
        FontId::new(TypeScale::CODE, FontFamily::Monospace),
    );
}

/// The font family that holds Inter SemiBold.
pub fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// The font family that holds Inter Medium.
pub fn medium_family() -> FontFamily {
    FontFamily::Name("medium".into())
}

/// The font family that holds iA Writer Quattro S Regular (editor and preview body).
pub fn writer_family() -> FontFamily {
    FontFamily::Name("writer".into())
}

/// The font family that holds iA Writer Quattro S Bold.
pub fn writer_bold_family() -> FontFamily {
    FontFamily::Name("writer-bold".into())
}

/// The font family that holds the Lucide icons; draw them with [`icon`].
pub fn icons_family() -> FontFamily {
    FontFamily::Name("icons".into())
}

/// Registers every font family (see `assets/FONTS.md`).
pub fn install_fonts(ctx: &Context) {
    ctx.set_fonts(font_definitions());
}

/// Every embedded face under the name the families refer to.
fn font_faces() -> [(&'static str, &'static [u8]); 7] {
    [
        ("Inter", include_bytes!("../../assets/Inter-Regular.ttf")),
        (
            "Inter-Medium",
            include_bytes!("../../assets/Inter-Medium.ttf"),
        ),
        (
            "Inter-SemiBold",
            include_bytes!("../../assets/Inter-SemiBold.ttf"),
        ),
        (
            "iA-Writer-Quattro-S",
            include_bytes!("../../assets/iAWriterQuattroS-Regular.ttf"),
        ),
        (
            "iA-Writer-Quattro-S-Bold",
            include_bytes!("../../assets/iAWriterQuattroS-Bold.ttf"),
        ),
        (
            "JetBrains-Mono",
            include_bytes!("../../assets/JetBrainsMono-Regular.ttf"),
        ),
        ("Lucide", include_bytes!("../../assets/lucide.ttf")),
    ]
}

/// One family per weight, each led by its own face and followed by the fallbacks of the
/// proportional family (symbols, emoji). The regular face must not be among them, or a glyph the
/// weight lacks would silently come out light.
fn add_weight_families(fonts: &mut FontDefinitions) {
    let proportional = &fonts.families[&FontFamily::Proportional];
    let fallbacks: Vec<String> = proportional
        .iter()
        .filter(|name| *name != "Inter")
        .cloned()
        .collect();
    let weights = [
        (bold_family(), "Inter-SemiBold"),
        (medium_family(), "Inter-Medium"),
        (writer_family(), "iA-Writer-Quattro-S"),
        (writer_bold_family(), "iA-Writer-Quattro-S-Bold"),
    ];
    for (family, face) in weights {
        let mut names = vec![face.to_owned()];
        names.extend(fallbacks.iter().cloned());
        fonts.families.insert(family, names);
    }
}

fn font_definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in font_faces() {
        let data = FontData::from_static(bytes);
        fonts.font_data.insert(name.into(), Arc::new(data));
    }
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Inter".into());
    add_weight_families(&mut fonts);
    fonts
        .families
        .insert(icons_family(), vec!["Lucide".to_owned()]);
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "JetBrains-Mono".into());
    fonts
}

/// An icon of [`glyphs`] as text, `size` points tall, in the text colour of `ui`.
pub fn icon(ui: &Ui, glyph: char, size: f32) -> RichText {
    RichText::new(glyph.to_string())
        .font(FontId::new(size, icons_family()))
        .color(ui.visuals().text_color())
}

/// Lucide codepoints (private use area) of every icon the UI draws. Each one must be in
/// `assets/lucide.ttf`: see `assets/FONTS.md` to add one.
pub mod glyphs {
    /// Sidebar toggle (`panel-left`).
    pub const SIDEBAR: char = '\u{E12A}';
    /// `chevron-down`.
    pub const CHEVRON_DOWN: char = '\u{E06D}';
    /// `chevron-right`.
    pub const CHEVRON_RIGHT: char = '\u{E06F}';
    /// `file`.
    pub const FILE: char = '\u{E0C0}';
    /// A note (`file-text`).
    pub const NOTE: char = '\u{E0CC}';
    /// New note (`file-plus`).
    pub const NOTE_PLUS: char = '\u{E0C9}';
    /// `folder`.
    pub const FOLDER: char = '\u{E0D7}';
    /// `folder-open`.
    pub const FOLDER_OPEN: char = '\u{E247}';
    /// New folder (`folder-plus`).
    pub const FOLDER_PLUS: char = '\u{E0D9}';
    /// `search`.
    pub const SEARCH: char = '\u{E151}';
    /// Edit mode (`pencil`).
    pub const EDIT: char = '\u{E1F9}';
    /// Preview mode (`eye`).
    pub const PREVIEW: char = '\u{E0BA}';
    /// Graph view (`network`).
    pub const GRAPH: char = '\u{E125}';
    /// More actions (`ellipsis`).
    pub const MORE: char = '\u{E0B6}';
    /// Close (`x`).
    pub const CLOSE: char = '\u{E1B2}';
    /// `check`.
    pub const CHECK: char = '\u{E06C}';
    /// `copy`.
    pub const COPY: char = '\u{E09E}';
    /// `qr-code`.
    pub const QR: char = '\u{E1DF}';
    /// Sync now (`refresh-cw`).
    pub const REFRESH: char = '\u{E145}';
    /// `info`.
    pub const INFO: char = '\u{E0F9}';
    /// Warning (`triangle-alert`).
    pub const ALERT_TRIANGLE: char = '\u{E193}';
    /// Error (`circle-alert`).
    pub const CIRCLE_ALERT: char = '\u{E077}';
    /// Success (`circle-check`).
    pub const CIRCLE_CHECK: char = '\u{E226}';
    /// Delete (`trash-2`).
    pub const TRASH: char = '\u{E18E}';
    /// Devices of a group (`users`).
    pub const USERS: char = '\u{E1A4}';
    /// One device (`monitor`).
    pub const DEVICE: char = '\u{E11D}';
    /// `link`.
    pub const LINK: char = '\u{E102}';
    /// `settings`.
    pub const SETTINGS: char = '\u{E154}';
    /// `plus`.
    pub const PLUS: char = '\u{E13D}';

    /// Every glyph with its name, for the test that checks the font.
    #[cfg(test)]
    pub const ALL: [(&str, char); 29] = [
        ("SIDEBAR", SIDEBAR),
        ("CHEVRON_DOWN", CHEVRON_DOWN),
        ("CHEVRON_RIGHT", CHEVRON_RIGHT),
        ("FILE", FILE),
        ("NOTE", NOTE),
        ("NOTE_PLUS", NOTE_PLUS),
        ("FOLDER", FOLDER),
        ("FOLDER_OPEN", FOLDER_OPEN),
        ("FOLDER_PLUS", FOLDER_PLUS),
        ("SEARCH", SEARCH),
        ("EDIT", EDIT),
        ("PREVIEW", PREVIEW),
        ("GRAPH", GRAPH),
        ("MORE", MORE),
        ("CLOSE", CLOSE),
        ("CHECK", CHECK),
        ("COPY", COPY),
        ("QR", QR),
        ("REFRESH", REFRESH),
        ("INFO", INFO),
        ("ALERT_TRIANGLE", ALERT_TRIANGLE),
        ("CIRCLE_ALERT", CIRCLE_ALERT),
        ("CIRCLE_CHECK", CIRCLE_CHECK),
        ("TRASH", TRASH),
        ("USERS", USERS),
        ("DEVICE", DEVICE),
        ("LINK", LINK),
        ("SETTINGS", SETTINGS),
        ("PLUS", PLUS),
    ];
}

/// Frame of a glass panel: translucent fill, hairline, no shadow.
pub fn glass_frame(p: &Palette) -> Frame {
    Frame::NONE
        .fill(p.glass.to_color32())
        .stroke(Stroke::new(1.0, p.hairline.to_color32()))
        .corner_radius(CornerRadius::same(RADIUS))
}

/// Font of section headers: 12 pt in the bold family, no letter spacing.
pub fn section_header_font() -> FontId {
    FontId::new(TypeScale::SECTION_HEADER, bold_family())
}

/// Draws a section header such as «Backlinks» in the secondary colour.
pub fn section_label(ui: &mut Ui, p: &Palette, text: &str) {
    let label = RichText::new(text)
        .font(section_header_font())
        .color(p.text_secondary.to_color32());
    ui.label(label);
}

/// Frame of a tag chip: a hover-coloured pill.
pub fn chip_frame(p: &Palette) -> Frame {
    Frame::NONE
        .fill(p.hover.to_color32())
        .corner_radius(CornerRadius::same(CHIP_RADIUS))
        .inner_margin(Margin::symmetric(8, 2))
}

/// Frame of the slim status strip: the glass fill, no border, no radius, no shadow.
pub fn strip_frame(p: &Palette) -> Frame {
    Frame::NONE.fill(p.glass.to_color32())
}

/// Frame of the solid document surface: opaque fill, soft shadow, no border.
pub fn document_frame(p: &Palette) -> Frame {
    Frame::NONE
        .fill(p.document.to_color32())
        .corner_radius(CornerRadius::same(RADIUS))
        .shadow(p.shadow)
}

/// Draws the 1 px highlight along the top edge of a glass panel, inset by the corner radius.
pub fn paint_top_highlight(painter: &Painter, rect: Rect, p: &Palette) {
    let y = rect.top() + 1.5;
    let inset = f32::from(RADIUS);
    let line = [
        (rect.left() + inset, y).into(),
        (rect.right() - inset, y).into(),
    ];
    painter.line_segment(line, Stroke::new(1.0, p.highlight.to_color32()));
}

/// Paints the vertical backdrop gradient over the whole screen, behind every panel.
pub fn paint_backdrop(ctx: &Context, p: &Palette) {
    let screen = ctx.content_rect();
    let (top, bottom) = (p.backdrop_top.to_color32(), p.backdrop_bottom.to_color32());
    let mut mesh = Mesh::default();
    mesh.colored_vertex(screen.left_top(), top);
    mesh.colored_vertex(screen.right_top(), top);
    mesh.colored_vertex(screen.right_bottom(), bottom);
    mesh.colored_vertex(screen.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ctx.layer_painter(LayerId::background()).add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Theme;

    const WHITE: Rgba = rgba(255, 255, 255, 255);
    const BLACK: Rgba = rgba(0, 0, 0, 255);
    const THEMES: [Theme; 2] = [Theme::Light, Theme::Dark];
    const MATERIALS: [Material; 3] = [Material::Mica, Material::Simulated, Material::Opaque];

    #[test]
    fn should_size_every_ui_text_style_from_the_type_scale() {
        let mut style = Style::default();
        set_text_styles(&mut style);
        let size = |t: TextStyle| style.text_styles[&t].size;
        assert_eq!(size(TextStyle::Body), TypeScale::BODY);
        assert_eq!(size(TextStyle::Button), TypeScale::BODY);
        assert_eq!(size(TextStyle::Small), TypeScale::SMALL);
        assert_eq!(size(TextStyle::Heading), TypeScale::TITLE);
        assert_eq!(size(TextStyle::Monospace), TypeScale::BODY);
    }

    #[test]
    fn should_draw_the_preview_in_writer_body_and_mono_code() {
        let mut style = Style::default();
        preview_text_styles(&mut style);
        let body = &style.text_styles[&TextStyle::Body];
        assert_eq!((body.size, &body.family), (16.0, &writer_family()));
        let code = &style.text_styles[&TextStyle::Monospace];
        assert_eq!((code.size, &code.family), (14.5, &FontFamily::Monospace));
        // The viewer draws H1 straight from the Heading style.
        let heading = &style.text_styles[&TextStyle::Heading];
        assert_eq!((heading.size, &heading.family), (26.0, &bold_family()));
    }

    #[test]
    fn should_match_spec_tokens_when_building_palettes() {
        let light_simulated = palette(Theme::Light, Material::Simulated);
        assert_eq!(light_simulated.glass, rgba(255, 255, 255, 153));
        assert_eq!(
            palette(Theme::Dark, Material::Mica).glass,
            rgba(0x2C, 0x2C, 0x30, 209)
        );
        assert_eq!(palette(Theme::Light, Material::Opaque).glass.a, 255);
        assert_eq!(
            palette(Theme::Dark, Material::Simulated).document,
            rgba(0x23, 0x23, 0x25, 255)
        );
        assert_eq!(light_simulated.accent, rgba(0x09, 0x40, 0xA0, 255));
        assert_eq!(
            palette(Theme::Dark, Material::Opaque).backdrop_bottom,
            rgba(0x18, 0x18, 0x1A, 255)
        );
    }

    #[test]
    fn should_compute_known_contrast_ratios() {
        assert!((contrast_ratio(BLACK, WHITE) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(WHITE, WHITE) - 1.0).abs() < 1e-9);
        let grey = rgba(0x77, 0x77, 0x77, 255);
        assert!((contrast_ratio(grey, WHITE) - 4.48).abs() < 0.01);
    }

    /// Opaque surfaces a glass panel can show text on, with a name for failure messages.
    fn glass_surfaces(p: &Palette, material: Material) -> Vec<(&'static str, Rgba)> {
        let backgrounds = match material {
            Material::Mica => [("white", WHITE), ("black", BLACK)],
            _ => [
                ("backdrop top", p.backdrop_top),
                ("backdrop bottom", p.backdrop_bottom),
            ],
        };
        backgrounds
            .iter()
            .map(|&(name, below)| (name, composite(p.glass, below)))
            .collect()
    }

    /// Every (description, text, surface) combination spec 9.6 requires to reach 4.5 : 1.
    fn text_pairs(theme: Theme, material: Material) -> Vec<(String, Rgba, Rgba)> {
        let p = palette(theme, material);
        let glass = glass_surfaces(&p, material);
        let texts = [
            ("primary", p.text_primary),
            ("secondary", p.text_secondary),
            ("accent", p.accent),
        ];
        let mut pairs = Vec::new();
        for (text_name, text) in texts {
            pairs.push((format!("{text_name} on document"), text, p.document));
            for &(name, surface) in &glass {
                pairs.push((format!("{text_name} on glass over {name}"), text, surface));
            }
        }
        for &(name, surface) in &glass {
            let description = format!("accent on selection over glass over {name}");
            pairs.push((description, p.accent, composite(p.selection, surface)));
            let description = format!("primary on selection over glass over {name}");
            pairs.push((description, p.text_primary, composite(p.selection, surface)));
        }
        let on_document = composite(p.selection, p.document);
        let description = "primary on selection over document".to_owned();
        pairs.push((description, p.text_primary, on_document));
        pairs
    }

    #[test]
    fn should_draw_every_widget_state_text_in_primary_colour() {
        let ctx = Context::default();
        for theme in THEMES {
            for material in MATERIALS {
                let p = palette(theme, material);
                apply(&ctx, theme, &p);
                let style = ctx.style_of(theme);
                let widgets = &style.visuals.widgets;
                for (state, widget) in [
                    ("noninteractive", &widgets.noninteractive),
                    ("inactive", &widgets.inactive),
                    ("hovered", &widgets.hovered),
                    ("active", &widgets.active),
                    ("open", &widgets.open),
                ] {
                    assert_eq!(
                        widget.fg_stroke.color,
                        p.text_primary.to_color32(),
                        "{theme:?} {material:?}: {state} text is outside the palette"
                    );
                }
            }
        }
    }

    #[test]
    fn should_keep_the_stroke_widths_of_every_widget_state() {
        let ctx = Context::default();
        for theme in THEMES {
            apply(&ctx, theme, &palette(theme, Material::Opaque));
            let widgets = ctx.style_of(theme).visuals.widgets.clone();
            let defaults = theme.default_style().visuals.widgets;
            for (state, got, wanted) in [
                (
                    "noninteractive",
                    &widgets.noninteractive,
                    &defaults.noninteractive,
                ),
                ("inactive", &widgets.inactive, &defaults.inactive),
                ("hovered", &widgets.hovered, &defaults.hovered),
                ("active", &widgets.active, &defaults.active),
                ("open", &widgets.open, &defaults.open),
            ] {
                let widths = (got.fg_stroke.width, wanted.fg_stroke.width);
                assert_eq!(widths.0, widths.1, "{theme:?}: {state} text stroke width");
            }
        }
    }

    #[test]
    fn should_keep_inter_regular_out_of_the_bold_family() {
        let fonts = font_definitions();
        let bold = &fonts.families[&bold_family()];
        assert_eq!(bold[0], "Inter-SemiBold");
        assert!(!bold.iter().any(|name| name == "Inter"), "{bold:?}");
        assert_eq!(fonts.families[&FontFamily::Proportional][0], "Inter");
    }

    #[test]
    fn should_draw_focus_ring_and_pressed_fills_from_the_palette() {
        let ctx = Context::default();
        for theme in THEMES {
            let p = palette(theme, Material::Simulated);
            apply(&ctx, theme, &p);
            let style = ctx.style_of(theme);
            let widgets = &style.visuals.widgets;
            let ring = Stroke::new(2.0, p.accent.to_color32());
            assert_eq!(widgets.active.bg_stroke, ring, "{theme:?}: focus ring");
            let fill = p.selection.to_color32();
            assert_eq!(widgets.active.weak_bg_fill, fill, "{theme:?}: focused fill");
            assert_eq!(widgets.open.weak_bg_fill, fill, "{theme:?}: open menu fill");
        }
    }

    #[test]
    fn should_fill_popups_and_dialogs_with_the_opaque_document_colour() {
        let ctx = Context::default();
        for theme in THEMES {
            let p = palette(theme, Material::Mica);
            apply(&ctx, theme, &p);
            let fill = ctx.style_of(theme).visuals.window_fill;
            assert_eq!(fill, p.document.to_color32(), "{theme:?}");
        }
    }

    #[test]
    fn should_draw_graph_edges_with_non_text_contrast_of_three_on_the_document() {
        for theme in THEMES {
            for material in MATERIALS {
                let p = palette(theme, material);
                assert_eq!(p.edge.a, 255, "{theme:?} {material:?}: edges are opaque");
                let ratio = contrast_ratio(p.edge, p.document);
                assert!(
                    ratio >= 3.0,
                    "{theme:?} {material:?}: edge contrast {ratio:.2}"
                );
            }
        }
    }

    #[test]
    fn should_pass_wcag_aa_for_every_text_pair() {
        for theme in THEMES {
            for material in MATERIALS {
                for (description, text, surface) in text_pairs(theme, material) {
                    let ratio = contrast_ratio(text, surface);
                    assert!(
                        ratio >= 4.5,
                        "{theme:?} {material:?}: {description} has contrast {ratio:.2}, needs 4.5"
                    );
                }
            }
        }
    }

    /// Whether the cmap of a TrueType font maps `ch` (formats 4 and 12 only: what the fonts use).
    fn font_has_glyph(font: &[u8], ch: char) -> bool {
        let u16_at = |at: usize| u16::from_be_bytes([font[at], font[at + 1]]) as usize;
        let u32_at = |at: usize| u16_at(at) << 16 | u16_at(at + 2);
        let tables = (0..u16_at(4)).map(|i| 12 + 16 * i);
        let cmap = tables
            .filter(|&at| &font[at..at + 4] == b"cmap")
            .map(|at| u32_at(at + 8))
            .next()
            .expect("font has a cmap table");
        let code = ch as usize;
        (0..u16_at(cmap + 2)).any(|i| {
            let sub = cmap + u32_at(cmap + 4 + 8 * i + 4);
            match u16_at(sub) {
                4 => {
                    let segments = u16_at(sub + 6) / 2;
                    let ends = sub + 14;
                    let starts = ends + 2 * segments + 2;
                    (0..segments)
                        .any(|s| u16_at(ends + 2 * s) >= code && u16_at(starts + 2 * s) <= code)
                }
                12 => (0..u32_at(sub + 12)).any(|g| {
                    let group = sub + 16 + 12 * g;
                    u32_at(group) <= code && code <= u32_at(group + 4)
                }),
                _ => false,
            }
        })
    }

    #[test]
    fn should_register_every_family() {
        let fonts = font_definitions();
        let first = |family: FontFamily| fonts.families[&family][0].clone();
        assert_eq!(first(FontFamily::Proportional), "Inter");
        assert_eq!(first(medium_family()), "Inter-Medium");
        assert_eq!(first(bold_family()), "Inter-SemiBold");
        assert_eq!(first(writer_family()), "iA-Writer-Quattro-S");
        assert_eq!(first(writer_bold_family()), "iA-Writer-Quattro-S-Bold");
        assert_eq!(first(FontFamily::Monospace), "JetBrains-Mono");
        assert_eq!(fonts.families[&icons_family()], ["Lucide"]);
        for (family, names) in &fonts.families {
            for name in names {
                assert!(
                    fonts.font_data.contains_key(name),
                    "{family:?}: {name} has no data"
                );
            }
        }
    }

    #[test]
    fn should_keep_regular_out_of_the_medium_and_writer_bold_families() {
        let fonts = font_definitions();
        assert!(!fonts.families[&medium_family()].contains(&"Inter".to_owned()));
        assert!(!fonts.families[&writer_bold_family()].contains(&"iA-Writer-Quattro-S".to_owned()));
    }

    #[test]
    fn should_match_the_type_scale_of_the_spec() {
        assert_eq!(
            [TypeScale::SMALL, TypeScale::BODY, TypeScale::SECTION_HEADER],
            [12.0, 13.5, 12.0]
        );
        assert_eq!(
            [TypeScale::EDITOR_BODY, TypeScale::EDITOR_LINE_HEIGHT],
            [16.0, 1.55]
        );
        assert_eq!(
            [TypeScale::H1, TypeScale::H2, TypeScale::H3],
            [26.0, 21.0, 18.0]
        );
        assert_eq!(
            [TypeScale::CODE, TypeScale::TITLE, TypeScale::ICON],
            [14.5, 20.0, 16.0]
        );
    }

    #[test]
    fn should_keep_section_headers_in_sentence_case_style() {
        let font = section_header_font();
        assert_eq!(font.size, 12.0);
        assert_eq!(font.family, bold_family());
    }

    #[test]
    fn should_find_every_named_glyph_in_the_icon_font() {
        let font = include_bytes!("../../assets/lucide.ttf");
        let mut seen = std::collections::HashSet::new();
        for (name, ch) in glyphs::ALL {
            assert!(seen.insert(ch), "{name}: codepoint {ch:?} is used twice");
            assert!(
                font_has_glyph(font, ch),
                "{name}: U+{:04X} is not in lucide.ttf",
                ch as u32
            );
        }
        assert!(
            !font_has_glyph(font, 'A'),
            "the reader must say no for a missing glyph"
        );
    }

    /// Fails unless `colour` reaches `wanted` against `below`.
    fn assert_contrast(what: &str, colour: Rgba, below: Rgba, wanted: f64) {
        let ratio = contrast_ratio(colour, below);
        assert!(ratio >= wanted, "{what}: {ratio:.2}, needs {wanted}");
    }

    #[test]
    fn should_meet_contrast_for_new_tokens_in_every_theme_and_material() {
        for theme in THEMES {
            for material in MATERIALS {
                let p = palette(theme, material);
                let glass = glass_surfaces(&p, material);
                let mut surfaces = vec![("document", p.document)];
                surfaces.extend(glass.iter().copied());
                let status = [
                    ("success", p.success),
                    ("warning", p.warning),
                    ("danger", p.danger),
                ];
                for (name, colour) in status {
                    for &(surface, below) in &surfaces {
                        let what = format!("{theme:?} {material:?}: {name} on {surface}");
                        assert_contrast(&what, colour, below, 4.5);
                    }
                }
                let what = format!("{theme:?} {material:?}: tertiary on document");
                assert_contrast(&what, p.text_tertiary, p.document, 4.5);
                // Tertiary text belongs to the document surface only. The other materials also
                // clear 4.5 : 1 on their glass, but that is a margin, not a licence: over the
                // Mica worst case (dark theme over a white wallpaper) it would have to equal the
                // secondary colour, so Mica is exempt and glass areas use `text_secondary`.
                for &(surface, below) in glass.iter().filter(|_| material != Material::Mica) {
                    let what = format!("{theme:?} {material:?}: tertiary on {surface}");
                    assert_contrast(&what, p.text_tertiary, below, 4.5);
                }
                let what = format!("{theme:?} {material:?}: on_accent on accent_fill");
                assert_contrast(&what, p.on_accent, p.accent_fill, 4.5);
                let wanted = if theme == Theme::Dark { 3.0 } else { 4.5 };
                let what = format!("{theme:?} {material:?}: accent_fill on document");
                assert_contrast(&what, p.accent_fill, p.document, wanted);
            }
        }
    }

    #[test]
    fn should_read_hovered_cards_over_every_glass_surface() {
        for theme in THEMES {
            for material in MATERIALS {
                let p = palette(theme, material);
                for (surface, below) in glass_surfaces(&p, material) {
                    let hovered = composite(p.hover, below);
                    let what = format!("{theme:?} {material:?}: card text on hovered {surface}");
                    assert_contrast(&what, p.text_primary, hovered, 4.5);
                }
            }
        }
    }

    #[test]
    fn should_read_secondary_text_on_every_hover_fill() {
        for theme in THEMES {
            for material in MATERIALS {
                let p = palette(theme, material);
                let mut surfaces = glass_surfaces(&p, material);
                surfaces.push(("document", p.document));
                for (surface, below) in surfaces {
                    let what = format!("{theme:?} {material:?}: secondary on hovered {surface}");
                    assert_contrast(&what, p.text_secondary, composite(p.hover, below), 4.5);
                }
            }
        }
    }

    #[test]
    fn should_meet_graphics_contrast_in_the_top_bar_in_every_theme_and_material() {
        for theme in THEMES {
            for material in MATERIALS {
                assert_bar_graphics_contrast(theme, material);
            }
        }
    }

    /// The pill dot and the outline of the selected segment sit on `hover` over the glass of the
    /// top bar. `accent_fill` itself reaches only about 2.5 : 1 there in the dark theme (it must
    /// stay dark enough for white text), so the outline in `text_secondary` carries the state.
    fn assert_bar_graphics_contrast(theme: Theme, material: Material) {
        let p = palette(theme, material);
        for (surface, glass) in glass_surfaces(&p, material) {
            let below = composite(p.hover, glass);
            let graphics = [
                ("segment outline", p.text_secondary),
                ("success", p.success),
                ("warning", p.warning),
                ("danger", p.danger),
                ("offline dot", p.text_secondary),
            ];
            for (name, colour) in graphics {
                let what = format!("{theme:?} {material:?}: {name} on hover over {surface}");
                assert_contrast(&what, colour, below, 3.0);
            }
        }
    }

    #[test]
    fn should_keep_the_indentation_guides_visible_on_glass_in_every_theme_and_material() {
        for theme in THEMES {
            for material in MATERIALS {
                let p = palette(theme, material);
                for (surface, glass) in glass_surfaces(&p, material) {
                    let what = format!("{theme:?} {material:?}: guide over {surface}");
                    assert_contrast(&what, composite(p.guide, glass), glass, 1.5);
                }
            }
        }
    }
}
