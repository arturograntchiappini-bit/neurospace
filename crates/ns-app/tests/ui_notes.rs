#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

#[allow(dead_code)] // this file uses only part of the shared helpers
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{Color32, Key, Modifiers, Rect, Role, Shape, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ns_app::app::{AppOptions, NeurospaceApp};
use ns_app::state::settings::Settings;
use ns_app::ui::theme::glyphs;
use tempfile::TempDir;

use common::{harness, harness_from, run_until};

fn make_vault(parent: &Path) -> PathBuf {
    let vault = parent.join("vault");
    fs::create_dir_all(vault.join("sub")).unwrap();
    fs::write(vault.join("a.md"), "Link to [[b]] and [[ghost]] #tag").unwrap();
    fs::write(vault.join("b.md"), "Back to [[a]]").unwrap();
    fs::write(vault.join("sub/c.md"), "Deep note").unwrap();
    vault
}

struct Fixture {
    harness: Harness<'static, NeurospaceApp>,
    vault: PathBuf,
    _dirs: (TempDir, TempDir),
}

fn open_fixture() -> Fixture {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let (mut harness, dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    Fixture {
        harness,
        vault,
        _dirs: (scratch, dir),
    }
}

fn open_path(harness: &Harness<'static, NeurospaceApp>) -> Option<String> {
    let workspace = harness.state().workspace()?;
    Some(workspace.open_note()?.path.to_string())
}

fn click_label(harness: &mut Harness<'static, NeurospaceApp>, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

/// Opens the vault switcher (named after the open vault's folder) and picks «Open another vault…».
fn open_another_vault(harness: &mut Harness<'static, NeurospaceApp>) {
    let root = harness
        .state()
        .workspace()
        .unwrap()
        .vault()
        .root()
        .to_path_buf();
    let name = root.file_name().unwrap().to_string_lossy().into_owned();
    harness
        .get_by_label(&format!("Switch vault: {name}"))
        .click();
    harness.run();
    harness.get_by_label("Open another vault…").click();
    harness.run();
}

fn type_into(harness: &mut Harness<'static, NeurospaceApp>, field: &str, text: &str) {
    harness.get_by_label(field).focus();
    harness.run();
    harness.get_by_label(field).type_text(text);
    harness.run();
}

fn press_enter(harness: &mut Harness<'static, NeurospaceApp>) {
    harness.key_press(Key::Enter);
    harness.run();
}

#[test]
fn should_open_note_when_clicked_in_tree() {
    let mut f = open_fixture();
    click_label(&mut f.harness, "a");
    assert_eq!(open_path(&f.harness).as_deref(), Some("a.md"));
}

#[test]
fn should_open_a_note_of_a_large_folder_after_expanding_it() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    fs::create_dir_all(vault.join("big")).unwrap();
    for number in 0..3000 {
        fs::write(vault.join(format!("big/n{number:04}.md")), "x").unwrap();
    }
    let (mut harness, _dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    assert!(harness.query_by_label("n0000").is_none());
    click_label(&mut harness, "big");
    click_label(&mut harness, "n0000");
    assert_eq!(open_path(&harness).as_deref(), Some("big/n0000.md"));
    assert!(harness.query_by_label("n2999").is_none(), "drew every row");
}

#[test]
fn should_toggle_a_focused_folder_with_enter() {
    let mut f = open_fixture();
    assert!(f.harness.query_by_label("c").is_none());
    focus_row(&mut f.harness, "sub");
    press_enter(&mut f.harness);
    f.harness.get_by_label("c");
    press_enter(&mut f.harness);
    assert!(f.harness.query_by_label("c").is_none());
}

/// The folder row's role, whether it reads as expanded, and whether it carries a toggle state.
fn folder_node(harness: &Harness<'static, NeurospaceApp>) -> (Role, Option<bool>, bool) {
    let node = harness.get_by_label("sub").accesskit_node();
    let data = node.data();
    (data.role(), data.is_expanded(), data.toggled().is_some())
}

#[test]
fn should_announce_a_folder_row_as_a_disclosure_row_without_a_toggle_state() {
    let mut f = open_fixture();
    focus_row(&mut f.harness, "sub");
    assert_eq!(
        folder_node(&f.harness),
        (Role::DisclosureTriangle, Some(false), false)
    );
    press_enter(&mut f.harness);
    assert_eq!(
        folder_node(&f.harness),
        (Role::DisclosureTriangle, Some(true), false)
    );
    f.harness.key_press(Key::Space);
    f.harness.run();
    assert_eq!(
        folder_node(&f.harness),
        (Role::DisclosureTriangle, Some(false), false)
    );
}

#[test]
fn should_close_every_folder_when_another_vault_opens() {
    let mut f = open_fixture();
    click_label(&mut f.harness, "sub");
    f.harness.get_by_label("c");
    open_another_vault(&mut f.harness);
    assert_eq!(f.harness.state().screen_name(), "welcome");
    type_into(
        &mut f.harness,
        "Vault folder path",
        &f.vault.to_string_lossy(),
    );
    f.harness.get_by_label("Open").click();
    run_until(&mut f.harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    f.harness.run();
    f.harness.get_by_label("sub");
    assert!(
        f.harness.query_by_label("c").is_none(),
        "folder stayed open"
    );
}

#[test]
fn should_create_note_with_ctrl_n() {
    let mut f = open_fixture();
    f.harness.key_press_modifiers(Modifiers::COMMAND, Key::N);
    f.harness.run();
    type_into(&mut f.harness, "Note name", "fresh");
    press_enter(&mut f.harness);
    assert!(f.vault.join("fresh.md").is_file());
    assert_eq!(open_path(&f.harness).as_deref(), Some("fresh.md"));
    assert!(f.harness.query_by_label("Note name").is_none());
}

#[test]
fn should_show_error_in_dialog_when_name_taken() {
    let mut f = open_fixture();
    f.harness.key_press_modifiers(Modifiers::COMMAND, Key::N);
    f.harness.run();
    type_into(&mut f.harness, "Note name", "a");
    press_enter(&mut f.harness);
    f.harness.get_by_label("Note name");
    f.harness.get_by_label_contains("already exists");
    assert!(f.harness.get_by_label("Note name").is_focused());
    let text = fs::read_to_string(f.vault.join("a.md")).unwrap();
    assert_eq!(text, "Link to [[b]] and [[ghost]] #tag");
}

#[test]
fn should_keep_dialog_and_files_when_rename_target_exists() {
    let mut f = open_fixture();
    f.harness.get_by_label("b").click_secondary();
    f.harness.run();
    click_label(&mut f.harness, "Rename…");
    type_into(&mut f.harness, "New name", "a");
    press_enter(&mut f.harness);
    f.harness.get_by_label("New name");
    f.harness.get_by_label_contains("already exists");
    let text = fs::read_to_string(f.vault.join("a.md")).unwrap();
    assert_eq!(text, "Link to [[b]] and [[ghost]] #tag");
    assert!(f.vault.join("b.md").is_file());
}

#[test]
fn should_not_move_focus_to_search_with_ctrl_f_while_dialog_is_open() {
    let mut f = open_fixture();
    f.harness.key_press_modifiers(Modifiers::COMMAND, Key::N);
    f.harness.run();
    f.harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    f.harness.run();
    assert!(!f.harness.get_by_label("Search notes").is_focused());
    assert!(f.harness.get_by_label("Note name").is_focused());
}

#[test]
fn should_keep_tab_focus_inside_open_dialog() {
    let mut f = open_fixture();
    f.harness.key_press_modifiers(Modifiers::COMMAND, Key::N);
    f.harness.run();
    f.harness.get_by_label("Cancel").focus();
    f.harness.run();
    let inside = ["Note name", "Create", "Cancel"];
    for _ in 0..5 {
        f.harness.key_press(Key::Tab);
        f.harness.run();
        assert!(
            inside
                .iter()
                .any(|l| f.harness.get_by_label(l).is_focused())
        );
    }
}

#[test]
fn should_close_dialog_on_escape_without_creating_anything() {
    let mut f = open_fixture();
    f.harness.key_press_modifiers(Modifiers::COMMAND, Key::N);
    f.harness.run();
    type_into(&mut f.harness, "Note name", "never");
    f.harness.key_press(Key::Escape);
    f.harness.run();
    assert!(f.harness.query_by_label("Note name").is_none());
    assert!(!f.vault.join("never.md").exists());
}

#[test]
fn should_create_note_in_folder_from_context_menu() {
    let mut f = open_fixture();
    f.harness.get_by_label("sub").click_secondary();
    f.harness.run();
    click_label(&mut f.harness, "New note here…");
    type_into(&mut f.harness, "Note name", "inner");
    press_enter(&mut f.harness);
    assert!(f.vault.join("sub/inner.md").is_file());
}

#[test]
fn should_rename_note_from_context_menu() {
    let mut f = open_fixture();
    f.harness.get_by_label("b").click_secondary();
    f.harness.run();
    click_label(&mut f.harness, "Rename…");
    type_into(&mut f.harness, "New name", "b2");
    press_enter(&mut f.harness);
    assert!(f.vault.join("b2.md").is_file());
    assert!(!f.vault.join("b.md").exists());
}

#[test]
fn should_delete_note_to_trash_from_context_menu() {
    let mut f = open_fixture();
    f.harness.get_by_label("b").click_secondary();
    f.harness.run();
    click_label(&mut f.harness, "Delete");
    assert!(!f.vault.join("b.md").exists());
    let trash = f.vault.join(".neurospace/trash");
    assert_eq!(fs::read_dir(trash).unwrap().count(), 1);
    f.harness.get_by_label("Moved to trash: b.md");
    assert!(f.harness.query_by_label("b").is_none());
}

/// Steps the harness every 20 ms until a label containing `text` shows; fails after 10 s.
fn wait_for_label(harness: &mut Harness<'static, NeurospaceApp>, text: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while harness.query_by_label_contains(text).is_none() {
        assert!(Instant::now() < deadline, "timed out waiting for `{text}`");
        thread::sleep(Duration::from_millis(20));
        harness.step();
    }
}

#[test]
fn should_show_search_results_and_open_one() {
    let mut f = open_fixture();
    type_into(&mut f.harness, "Search notes", "back");
    wait_for_label(&mut f.harness, "Back to [[a]]");
    assert!(f.harness.query_by_label("sub").is_none());
    f.harness.get_by_label_contains("Back to [[a]]").click();
    f.harness.run();
    assert_eq!(open_path(&f.harness).as_deref(), Some("b.md"));
}

#[test]
fn should_focus_search_field_with_ctrl_f() {
    let mut f = open_fixture();
    f.harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    f.harness.run();
    assert!(f.harness.get_by_label("Search notes").is_focused());
}

#[test]
fn should_list_backlinks_and_open_source() {
    let mut f = open_fixture();
    click_label(&mut f.harness, "a");
    f.harness.get_by_label("Backlinks 1");
    f.harness.get_by_label("Outgoing links 2");
    f.harness.get_by_label("Tags 1");
    f.harness.get_by_label("#tag");
    f.harness.get_by_label_contains("Back to a").click();
    f.harness.run();
    assert_eq!(open_path(&f.harness).as_deref(), Some("b.md"));
}

#[test]
fn should_mark_unresolved_link_and_create_it_on_click() {
    let mut f = open_fixture();
    click_label(&mut f.harness, "a");
    f.harness.get_by_label_contains("not created yet").click();
    f.harness.run();
    assert!(f.vault.join("ghost.md").is_file());
    assert_eq!(open_path(&f.harness).as_deref(), Some("ghost.md"));
}

#[test]
fn should_mark_attachment_links_and_not_create_them() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    fs::write(vault.join("pics.md"), "![[photo.png]]").unwrap();
    let (mut harness, _dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    click_label(&mut harness, "pics");
    harness.get_by_label_contains("attachment").click();
    harness.run();
    assert!(!vault.join("photo.png.md").exists());
    assert_eq!(open_path(&harness).as_deref(), Some("pics.md"));
}

#[test]
fn should_show_word_count_and_ignored_files() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    fs::write(vault.join("bad.md"), [0xFF, 0xFE, 0xFD]).unwrap();
    let (mut harness, _dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    harness.get_by_label("1 file ignored");
    click_label(&mut harness, "a");
    harness.get_by_label("6 words");
    harness.get_by_label("Sync off");
}

fn focus_row(harness: &mut Harness<'static, NeurospaceApp>, label: &str) {
    harness.get_by_label(label).focus();
    harness.run();
}

/// Where the text `text` was painted inside `row`: the left edge of the first matching glyph run.
fn painted_text_x(harness: &Harness<'static, NeurospaceApp>, text: &str, row: Rect) -> f32 {
    fn find(shape: &Shape, text: &str, row: Rect) -> Option<f32> {
        match shape {
            Shape::Text(run) if run.galley.text() == text && row.contains(run.pos) => {
                Some(run.pos.x)
            }
            Shape::Vec(shapes) => shapes.iter().find_map(|inner| find(inner, text, row)),
            _ => None,
        }
    }
    let shapes = &harness.output().shapes;
    shapes
        .iter()
        .find_map(|clipped| find(&clipped.shape, text, row))
        .unwrap_or_else(|| panic!("no text {text:?} painted in the row {row:?}"))
}

#[test]
fn should_align_row_names_to_the_left_one_indent_per_level() {
    let mut f = open_fixture();
    click_label(&mut f.harness, "sub");
    let spacing = f.harness.ctx.global_style().spacing.clone();
    let name_offset = |f: &Fixture, label: &str| {
        let row = f.harness.get_by_label(label).rect();
        painted_text_x(&f.harness, label, row) - row.min.x
    };
    // Inside a row: button padding, the chevron slot, the icon slot, a gap after each, the name.
    let before_name = spacing.button_padding.x
        + spacing.icon_width
        + spacing.icon_spacing
        + ns_app::ui::theme::TypeScale::ICON
        + spacing.icon_spacing;
    for label in ["a", "sub", "c"] {
        let offset = name_offset(&f, label);
        assert!(
            (offset - before_name).abs() < 1.0,
            "{label}: name starts {offset} into its row, expected {before_name}"
        );
    }
    let row_x = |f: &Fixture, label: &str| f.harness.get_by_label(label).rect().min.x;
    let indent = row_x(&f, "c") - row_x(&f, "sub");
    assert!((indent - spacing.indent).abs() < 1.0, "indent {indent}");
}

#[test]
fn should_rename_focused_note_with_f2() {
    let mut f = open_fixture();
    focus_row(&mut f.harness, "b");
    f.harness.key_press(Key::F2);
    f.harness.run();
    type_into(&mut f.harness, "New name", "b2");
    press_enter(&mut f.harness);
    assert!(f.vault.join("b2.md").is_file());
    assert!(!f.vault.join("b.md").exists());
}

#[test]
fn should_trash_focused_note_with_delete_key() {
    let mut f = open_fixture();
    focus_row(&mut f.harness, "b");
    f.harness.key_press(Key::Delete);
    f.harness.run();
    assert!(!f.vault.join("b.md").exists());
    f.harness.get_by_label("Moved to trash: b.md");
}

#[test]
fn should_open_note_menu_with_menu_key() {
    let mut f = open_fixture();
    focus_row(&mut f.harness, "b");
    f.harness.key_press(Key::Menu);
    f.harness.run();
    click_label(&mut f.harness, "Rename…");
    f.harness.get_by_label("New name");
}

#[test]
fn should_choose_a_menu_item_with_arrow_down_and_enter_after_the_menu_key() {
    let mut f = open_fixture();
    focus_row(&mut f.harness, "b");
    f.harness.key_press(Key::Menu);
    f.harness.run();
    f.harness.key_press(Key::ArrowDown);
    f.harness.run();
    press_enter(&mut f.harness);
    f.harness.get_by_label("New name");
}

#[test]
fn should_return_the_focus_to_the_row_when_its_menu_closes_with_escape() {
    let mut f = open_fixture();
    focus_row(&mut f.harness, "b");
    f.harness.key_press(Key::Menu);
    f.harness.run();
    f.harness.key_press(Key::Escape);
    f.harness.run();
    assert!(
        f.harness.query_by_label("Rename…").is_none(),
        "menu still open"
    );
    assert!(f.harness.get_by_label("b").accesskit_node().is_focused());
}

#[test]
fn should_open_folder_menu_with_shift_f10() {
    let mut f = open_fixture();
    focus_row(&mut f.harness, "sub");
    f.harness.key_press_modifiers(Modifiers::SHIFT, Key::F10);
    f.harness.run();
    click_label(&mut f.harness, "New note here…");
    type_into(&mut f.harness, "Note name", "inner");
    press_enter(&mut f.harness);
    assert!(f.vault.join("sub/inner.md").is_file());
}

#[test]
fn should_list_ignored_files_when_label_is_clicked() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    fs::write(vault.join("bad.md"), [0xFF, 0xFE, 0xFD]).unwrap();
    let (mut harness, _dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    click_label(&mut harness, "1 file ignored");
    harness.get_by_label("bad.md: not UTF-8 text");
}

#[test]
fn should_label_search_hit_without_snippet_by_its_title_only() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    fs::write(vault.join("zebra.md"), "stripes").unwrap();
    let (mut harness, _dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    type_into(&mut harness, "Search notes", "zebra");
    wait_for_label(&mut harness, "zebra");
    harness.get_by_label("zebra");
}

// ---- Task 4: sidebar header, icons, guides, counts, empty state ----

const SIDEBAR_RIGHT: f32 = 400.0;

fn sidebar_rect(harness: &Harness<'static, NeurospaceApp>, label: &str) -> Rect {
    harness.get_by_label(label).rect()
}

#[test]
fn should_show_search_and_the_two_creation_buttons_in_the_sidebar_header_in_tab_order() {
    let mut f = open_fixture();
    for label in ["Search notes", "New note in vault", "New folder"] {
        assert!(
            sidebar_rect(&f.harness, label).right() < SIDEBAR_RIGHT,
            "{label}"
        );
    }
    f.harness.get_by_label("Search notes").focus();
    f.harness.run();
    f.harness.key_press(Key::Tab);
    f.harness.run();
    assert!(f.harness.get_by_label("New note in vault").is_focused());
    f.harness.key_press(Key::Tab);
    f.harness.run();
    assert!(f.harness.get_by_label("New folder").is_focused());
    f.harness.get_by_label("New note in vault").hover();
    f.harness.run();
    f.harness.get_by_label("New note in vault (Ctrl+N)");
}

#[test]
fn should_create_a_note_from_the_sidebar_button() {
    let mut f = open_fixture();
    click_label(&mut f.harness, "New note in vault");
    type_into(&mut f.harness, "Note name", "fresh");
    press_enter(&mut f.harness);
    assert!(f.vault.join("fresh.md").is_file());
}

#[test]
fn should_create_folder_slash_untitled_and_select_it_from_the_new_folder_dialog() {
    let mut f = open_fixture();
    click_label(&mut f.harness, "New folder");
    f.harness
        .get_by_label_contains("Folders exist through the notes inside them");
    type_into(&mut f.harness, "Folder name", "ideas");
    press_enter(&mut f.harness);
    assert!(f.vault.join("ideas/Untitled.md").is_file());
    assert_eq!(open_path(&f.harness).as_deref(), Some("ideas/Untitled.md"));
}

#[test]
fn should_refuse_a_folder_name_the_path_rules_refuse_and_keep_the_dialog() {
    let mut f = open_fixture();
    click_label(&mut f.harness, "New folder");
    type_into(&mut f.harness, "Folder name", "../out");
    press_enter(&mut f.harness);
    f.harness.get_by_label("Folder name");
    assert!(!f.vault.parent().unwrap().join("out").exists());
}

/// Every text painted inside `row`.
fn painted_texts(harness: &Harness<'static, NeurospaceApp>, row: Rect) -> Vec<String> {
    fn walk(shape: &Shape, row: Rect, out: &mut Vec<String>) {
        match shape {
            Shape::Text(run) if row.contains(run.pos) => out.push(run.galley.text().to_owned()),
            Shape::Vec(shapes) => shapes.iter().for_each(|inner| walk(inner, row, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, row, &mut out);
    }
    out
}

/// Every vertical 1 px line segment painted inside `row`.
fn guide_lines(harness: &Harness<'static, NeurospaceApp>, row: Rect) -> usize {
    fn walk(shape: &Shape, row: Rect, count: &mut usize) {
        match shape {
            Shape::LineSegment { points, stroke }
                if stroke.width == 1.0
                    && (points[0].x - points[1].x).abs() < 0.01
                    && row.contains(points[0].lerp(points[1], 0.5)) =>
            {
                *count += 1;
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|inner| walk(inner, row, count)),
            _ => {}
        }
    }
    let mut count = 0;
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, row, &mut count);
    }
    count
}

#[test]
fn should_draw_28_point_rows_with_folder_and_note_icons_and_chevrons() {
    let mut f = open_fixture();
    let folder = f.harness.get_by_label("sub").rect();
    assert!((folder.height() - 28.0).abs() < 0.5, "{folder:?}");
    let texts = painted_texts(&f.harness, folder);
    assert!(texts.contains(&glyphs::FOLDER.to_string()), "{texts:?}");
    assert!(
        texts.contains(&glyphs::CHEVRON_RIGHT.to_string()),
        "{texts:?}"
    );
    let note = f.harness.get_by_label("a").rect();
    assert!((note.height() - 28.0).abs() < 0.5, "{note:?}");
    assert!(painted_texts(&f.harness, note).contains(&glyphs::NOTE.to_string()));
    click_label(&mut f.harness, "sub");
    let texts = painted_texts(&f.harness, f.harness.get_by_label("sub").rect());
    assert!(
        texts.contains(&glyphs::FOLDER_OPEN.to_string()),
        "{texts:?}"
    );
    assert!(
        texts.contains(&glyphs::CHEVRON_DOWN.to_string()),
        "{texts:?}"
    );
}

#[test]
fn should_draw_one_indentation_guide_per_level_only_inside_folders() {
    let mut f = open_fixture();
    click_label(&mut f.harness, "sub");
    // The guide runs in the indent, left of the row's button.
    let button = f.harness.get_by_label("c").rect();
    let inner = Rect::from_min_max(button.min - vec2(20.0, 0.0), button.max);
    assert_eq!(guide_lines(&f.harness, inner), 1);
    let top = f.harness.get_by_label("a").rect();
    assert_eq!(guide_lines(&f.harness, top), 0);
}

#[test]
fn should_show_the_note_count_of_a_collapsed_folder_recursively_and_hide_it_when_open() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    fs::create_dir_all(vault.join("sub/deep")).unwrap();
    fs::write(vault.join("sub/deep/d.md"), "x").unwrap();
    let (mut harness, _dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    let row = harness.get_by_label("sub").rect();
    assert!(painted_texts(&harness, row).contains(&"2".to_owned()));
    click_label(&mut harness, "sub");
    let row = harness.get_by_label("sub").rect();
    assert!(!painted_texts(&harness, row).contains(&"2".to_owned()));
}

#[test]
fn should_explain_an_empty_vault() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = scratch.path().join("empty");
    fs::create_dir_all(&vault).unwrap();
    let (mut harness, _dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    harness.get_by_label("No notes yet \u{2014} New note (Ctrl+N)");
}

#[test]
fn should_ellipsise_very_long_and_emoji_names_inside_a_28_point_row() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let long = "x".repeat(200);
    fs::write(vault.join(format!("{long}.md")), "x").unwrap();
    fs::write(vault.join("\u{1F680}\u{1F4DA} plan.md"), "x").unwrap();
    let (mut harness, _dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    for name in [long.as_str(), "\u{1F680}\u{1F4DA} plan"] {
        let row = harness.get_by_label(name).rect();
        assert!((row.height() - 28.0).abs() < 0.5, "{row:?}");
        assert!(row.right() < SIDEBAR_RIGHT, "{row:?}");
    }
    let row = harness.get_by_label(long.as_str()).rect();
    let widest = painted_texts_width(&harness, row);
    assert!(widest <= row.width(), "{widest} in {row:?}");
}

/// The widest painted text run inside `row`, in points.
fn painted_texts_width(harness: &Harness<'static, NeurospaceApp>, row: Rect) -> f32 {
    fn walk(shape: &Shape, row: Rect, widest: &mut f32) {
        match shape {
            Shape::Text(run) if row.contains(run.pos) => {
                *widest = widest.max(run.galley.size().x);
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|inner| walk(inner, row, widest)),
            _ => {}
        }
    }
    let mut widest = 0.0;
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, row, &mut widest);
    }
    widest
}

/// The harness and the temporary folders it needs, which must outlive it.
fn zoomed_vault_harness(zoom: f32) -> (Harness<'static, NeurospaceApp>, (TempDir, TempDir)) {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("app.json");
    let settings = Settings {
        zoom,
        ..Settings::default()
    };
    settings.save(&settings_path).unwrap();
    let options = AppOptions {
        settings_path,
        state_base: dir.path().join("state"),
        vault: Some(vault),
    };
    let mut harness = harness_from(options);
    harness.set_size(vec2(720.0, 480.0));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    harness.run();
    (harness, (scratch, dir))
}

fn header_fits_at_zoom(zoom: f32) {
    let (harness, _dirs) = zoomed_vault_harness(zoom);
    let rects: Vec<Rect> = ["Search notes", "New note in vault", "New folder"]
        .iter()
        .map(|label| harness.get_by_label(label).rect())
        .collect();
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            assert!(!a.intersects(*b), "zoom {zoom}: {a:?} overlaps {b:?}");
        }
    }
    let panel = harness.ctx.content_rect().width() * ns_app::ui::shell::SIDE_PANEL_MAX_FRACTION;
    assert!(
        rects.iter().all(|r| r.right() < panel),
        "zoom {zoom}: {rects:?}"
    );
}

#[test]
fn should_not_overlap_header_controls_at_zoom_0_75_and_2() {
    header_fits_at_zoom(0.75);
    header_fits_at_zoom(2.0);
}

#[test]
fn should_collapse_a_section_and_remember_it() {
    let mut f = open_fixture();
    click_label(&mut f.harness, "a");
    f.harness.get_by_label_contains("Back to a");
    click_label(&mut f.harness, "Backlinks 1");
    assert!(f.harness.query_by_label_contains("Back to a").is_none());
    f.harness.get_all_by_label("b").next().unwrap().click();
    f.harness.run();
    assert_eq!(open_path(&f.harness).as_deref(), Some("b.md"));
    f.harness.get_by_label("Backlinks 1");
    assert!(f.harness.query_by_label_contains("Link to b").is_none());
    click_label(&mut f.harness, "Backlinks 1");
    f.harness.get_by_label_contains("Link to b");
}

#[test]
fn should_keep_a_long_emoji_backlink_card_inside_the_panel_at_both_zoom_levels() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let long = "😀".repeat(50);
    fs::write(
        vault.join(format!("{long}.md")),
        format!("see [[a]] {long}"),
    )
    .unwrap();
    let (mut harness, _dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    click_label(&mut harness, "a");
    for zoom in [0.75, 2.0] {
        harness.ctx.set_zoom_factor(zoom);
        harness.run();
        let screen = harness.ctx.content_rect();
        let card = harness.get_by_label_contains("see a");
        let rect = card.rect();
        assert!(screen.contains_rect(rect), "{rect:?} outside at {zoom}");
        assert!(rect.width() < screen.width() * 0.6, "too wide at {zoom}");
        assert_eq!(elided_texts(&harness, rect), 2, "elision at {zoom}");
    }
}

#[test]
fn should_keep_the_sidebar_width_constant_over_many_frames_at_every_zoom() {
    for zoom in [0.75, 1.0, 2.0] {
        let (mut harness, _dirs) = zoomed_vault_harness(zoom);
        let width = |h: &Harness<'static, NeurospaceApp>| h.get_by_label("New folder").rect().max.x;
        let first = width(&harness);
        for _ in 0..6 {
            harness.run();
            assert!((width(&harness) - first).abs() < 0.01, "zoom {zoom}");
        }
    }
}

#[test]
fn should_name_the_new_folder_button_in_a_tooltip() {
    let mut f = open_fixture();
    f.harness.get_by_label("New folder").hover();
    f.harness.run();
    assert_eq!(f.harness.query_all_by_label("New folder").count(), 2);
}

fn long_name_vault() -> (TempDir, PathBuf, String) {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let long = "y".repeat(200);
    fs::create_dir_all(vault.join(&long)).unwrap();
    fs::write(vault.join(&long).join("n.md"), "x").unwrap();
    fs::write(vault.join(format!("{}.md", "z".repeat(200))), "x").unwrap();
    (scratch, vault, long)
}

#[test]
fn should_show_the_full_name_on_hover_and_keep_the_count_of_a_long_collapsed_folder() {
    let (_scratch, vault, long) = long_name_vault();
    let (mut harness, _dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    let folders = harness.query_all_by_role(Role::DisclosureTriangle).count();
    let row = harness
        .query_all_by_role(Role::DisclosureTriangle)
        .find(|node| node.accesskit_node().label().as_deref() == Some(long.as_str()))
        .unwrap()
        .rect();
    assert!(folders >= 2);
    assert!((row.height() - 28.0).abs() < 0.5 && row.right() < SIDEBAR_RIGHT);
    assert!(
        painted_texts(&harness, row).contains(&"1".to_owned()),
        "count cut off"
    );
    harness.get_by_label(&long).hover();
    harness.run();
    assert!(
        harness.query_all_by_label(&long).count() >= 2,
        "no tooltip with the full name"
    );
}

#[test]
fn should_announce_the_note_count_of_a_folder_in_its_description() {
    let f = open_fixture();
    let node = f.harness.get_by_label("sub");
    assert_eq!(
        node.accesskit_node().description().as_deref(),
        Some("1 note")
    );
}

/// The font size of the first text painted inside `row` that reads `text`.
fn painted_font_size(harness: &Harness<'static, NeurospaceApp>, text: &str, row: Rect) -> f32 {
    fn walk(shape: &Shape, text: &str, row: Rect) -> Option<f32> {
        match shape {
            Shape::Text(run) if run.galley.text() == text && row.contains(run.pos) => run
                .galley
                .job
                .sections
                .first()
                .map(|s| s.format.font_id.size),
            Shape::Vec(shapes) => shapes.iter().find_map(|inner| walk(inner, text, row)),
            _ => None,
        }
    }
    let shapes = &harness.output().shapes;
    shapes
        .iter()
        .find_map(|clipped| walk(&clipped.shape, text, row))
        .unwrap_or_else(|| panic!("no text {text:?} in {row:?}"))
}

#[test]
fn should_draw_row_names_and_the_empty_message_at_the_body_size() {
    let f = open_fixture();
    let row = f.harness.get_by_label("a").rect();
    assert_eq!(painted_font_size(&f.harness, "a", row), 13.5);
    let scratch = tempfile::tempdir().unwrap();
    let vault = scratch.path().join("empty");
    fs::create_dir_all(&vault).unwrap();
    let (mut harness, _dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    let hint = "No notes yet \u{2014} New note (Ctrl+N)";
    let rect = harness.get_by_label(hint).rect();
    assert_eq!(painted_font_size(&harness, hint, rect), 13.5);
}

#[test]
fn should_announce_whether_a_section_is_expanded() {
    let mut f = open_fixture();
    click_label(&mut f.harness, "a");
    assert_eq!(
        f.harness
            .get_by_label("Backlinks 1")
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(true)
    );
    click_label(&mut f.harness, "Backlinks 1");
    assert_eq!(
        f.harness
            .get_by_label("Backlinks 1")
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(false)
    );
}

#[test]
fn should_open_a_backlink_card_from_the_keyboard_with_a_visible_focus_ring() {
    let mut f = open_fixture();
    click_label(&mut f.harness, "a");
    let card = f.harness.get_by_label_contains("Back to a");
    card.focus();
    f.harness.run();
    let card = f.harness.get_by_label_contains("Back to a");
    assert!(card.is_focused());
    let rect = card.rect();
    assert!(
        has_ring(&f.harness, rect),
        "no focus ring painted on the focused card"
    );
    f.harness.key_press(Key::Enter);
    f.harness.run();
    assert_eq!(open_path(&f.harness).as_deref(), Some("b.md"));
}

/// Whether a stroked rectangle matching `rect` is painted.
fn has_ring(harness: &Harness<'static, NeurospaceApp>, rect: Rect) -> bool {
    fn walk(shape: &Shape, rect: Rect) -> bool {
        match shape {
            Shape::Rect(r) => r.stroke.width > 0.0 && r.rect.intersects(rect),
            Shape::Vec(shapes) => shapes.iter().any(|inner| walk(inner, rect)),
            _ => false,
        }
    }
    harness.output().shapes.iter().any(|c| walk(&c.shape, rect))
}

#[test]
fn should_build_only_the_visible_backlink_cards() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    for i in 0..1000 {
        fs::write(vault.join(format!("n{i:04}.md")), "links to [[a]]").unwrap();
    }
    let (mut harness, _dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    click_label(&mut harness, "a");
    harness.get_by_label("Backlinks 1001");
    let built = harness.get_all_by_label_contains("links to a").count();
    assert!(built > 0 && built < 60, "{built} cards were built");
}

/// How many texts painted inside `row` were cut short with «…» by their layout.
fn elided_texts(harness: &Harness<'static, NeurospaceApp>, row: Rect) -> usize {
    fn walk(shape: &Shape, row: Rect) -> usize {
        match shape {
            Shape::Text(run) => usize::from(run.galley.elided && row.contains(run.pos)),
            Shape::Vec(shapes) => shapes.iter().map(|inner| walk(inner, row)).sum(),
            _ => 0,
        }
    }
    harness
        .output()
        .shapes
        .iter()
        .map(|c| walk(&c.shape, row))
        .sum()
}

/// A vault of `count` notes that each link to `a`, with `a` open.
fn many_backlinks(count: usize) -> (Harness<'static, NeurospaceApp>, (TempDir, TempDir)) {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    for i in 0..count {
        fs::write(vault.join(format!("n{i:04}.md")), "links to [[a]]").unwrap();
    }
    let (mut harness, dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    click_label(&mut harness, "a");
    (harness, (scratch, dir))
}

fn focused_card(harness: &Harness<'static, NeurospaceApp>) -> Option<String> {
    harness
        .get_all_by_label_contains("links to a")
        .find(|node| node.is_focused())
        .map(|node| node.accesskit_node().label().unwrap_or_default())
}

#[test]
fn should_tab_from_the_last_visible_card_to_the_next_card() {
    let (mut harness, _dirs) = many_backlinks(200);
    harness
        .get_all_by_label_contains("links to a")
        .next()
        .unwrap()
        .focus();
    harness.run();
    let visible = harness.get_all_by_label_contains("links to a").count();
    for _ in 0..visible + 3 {
        harness.key_press(Key::Tab);
        harness.run();
    }
    assert!(
        !harness.get_by_label_contains("Outgoing links").is_focused(),
        "Tab skipped the unbuilt cards"
    );
    let label = focused_card(&harness).expect("a card keeps the focus");
    assert!(
        label.starts_with(&format!("n{:04}", visible + 3)),
        "{label}"
    );
}

#[test]
fn should_keep_the_focus_of_a_card_scrolled_out_of_view_and_back() {
    let (mut harness, _dirs) = many_backlinks(200);
    harness
        .get_all_by_label_contains("links to a")
        .next()
        .unwrap()
        .focus();
    harness.run();
    let first = focused_card(&harness).unwrap();
    harness.hover_at(harness.get_by_label("Backlinks 201").rect().center());
    for _ in 0..30 {
        wheel(&harness, -200.0);
        harness.step();
    }
    let above = harness.get_by_label_contains(&first).rect();
    assert!(above.max.y < 50.0, "still in view: {above:?}");
    for _ in 0..30 {
        wheel(&harness, 200.0);
        harness.step();
    }
    assert_eq!(focused_card(&harness).as_deref(), Some(first.as_str()));
}

#[test]
fn should_reach_the_last_card_by_scrolling_to_the_end() {
    let (mut harness, _dirs) = many_backlinks(200);
    harness.hover_at(harness.get_by_label("Backlinks 201").rect().center());
    for _ in 0..200 {
        wheel(&harness, -400.0);
        harness.step();
    }
    harness.get_by_label_contains("n0199 links to a");
}

#[test]
fn should_paint_a_hovered_card_in_the_primary_colour_only() {
    let (mut harness, _dirs) = many_backlinks(1);
    let card = harness.get_by_label_contains("links to a");
    let rect = card.rect();
    assert!(override_colours(&harness, rect).is_empty(), "idle card");
    card.hover();
    harness.run();
    // The theme sets the text colour of every widget state to the primary text colour.
    let primary = harness.ctx.global_style().visuals.text_color();
    assert_eq!(
        override_colours(&harness, rect),
        [primary; 2],
        "hovered card"
    );
}

/// The override colour of each text inside `row`.
fn override_colours(harness: &Harness<'static, NeurospaceApp>, row: Rect) -> Vec<Color32> {
    fn walk(shape: &Shape, row: Rect, found: &mut Vec<Color32>) {
        match shape {
            Shape::Text(run) if row.contains(run.pos) => found.extend(run.override_text_color),
            Shape::Vec(shapes) => shapes.iter().for_each(|inner| walk(inner, row, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, row, &mut found);
    }
    found
}

#[test]
fn should_shift_tab_back_through_the_cards_and_out_of_the_first() {
    let (mut harness, _dirs) = many_backlinks(3);
    harness
        .get_all_by_label_contains("links to a")
        .nth(1)
        .unwrap()
        .focus();
    harness.run();
    assert!(focused_card(&harness).unwrap().starts_with("n0001"));
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert!(focused_card(&harness).unwrap().starts_with("n0000"));
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert_eq!(focused_card(&harness), None, "the focus stayed on a card");
}

fn wheel(harness: &Harness<'static, NeurospaceApp>, dy: f32) {
    harness.event(eframe::egui::Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: vec2(0.0, dy),
        modifiers: Modifiers::NONE,
        phase: eframe::egui::TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Wheel,
    });
}
