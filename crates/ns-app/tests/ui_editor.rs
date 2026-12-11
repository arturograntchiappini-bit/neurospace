#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

#[allow(dead_code)] // this file uses only part of the shared helpers
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::App;
use eframe::egui::{
    Event, Key, Modifiers, OutputCommand, PointerButton, Pos2, ViewportCommand, ViewportEvent,
    ViewportId,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ns_app::app::NeurospaceApp;
use tempfile::TempDir;

use common::{harness, run_until};

const EDITOR: &str = "Write your note";
const QUICK_OPEN_FIELD: &str = "Find a note";

fn make_vault(parent: &Path) -> PathBuf {
    let vault = parent.join("vault");
    fs::create_dir_all(&vault).unwrap();
    fs::write(vault.join("a.md"), "# A\n\n[[b]] [[new one]] ![[p.png]]").unwrap();
    fs::write(vault.join("b.md"), "B").unwrap();
    fs::write(vault.join("c.md"), "[[bad:name]]").unwrap();
    let links =
        "[x](file:///C:/secret) [web](https://example.org) [rel](other.md) [[report.pdf]] [[ ]]";
    fs::write(vault.join("d.md"), links).unwrap();
    let syntaxes = concat!(
        "note[^1]\n\n[^1]: [foot](file:///foot)\n\n",
        "| h |\n|---|\n| [cell](file:///cell) |\n\n",
        "- [ ] [task](file:///task)\n\n",
        "term\n: [def](file:///def)\n\n",
        "[upper](NS-NOTE:foo)",
    );
    fs::write(vault.join("e.md"), syntaxes).unwrap();
    vault
}

struct Fixture {
    harness: Harness<'static, NeurospaceApp>,
    vault: PathBuf,
    _dirs: (TempDir, TempDir),
}

fn open_fixture() -> Fixture {
    open_fixture_with(&[])
}

/// The standard vault plus the notes in `extra`.
fn open_fixture_with(extra: &[(&str, &str)]) -> Fixture {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    for (name, text) in extra {
        fs::write(vault.join(name), text).unwrap();
    }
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

/// A fixture with `a.md` open and both side panels closed, so a link text is unique on screen.
fn open_note_fixture(name: &str) -> Fixture {
    open_note_fixture_with(name, &[])
}

fn open_note_fixture_with(name: &str, extra: &[(&str, &str)]) -> Fixture {
    let mut f = open_fixture_with(extra);
    f.harness.get_by_label(name).click();
    f.harness.run();
    f.harness.get_by_label("Toggle sidebar").click();
    f.harness.get_by_label("Menu").click();
    f.harness.run();
    f.harness.get_by_label("Links panel").click();
    f.harness.key_press(Key::Escape);
    f.harness.run();
    f
}

fn open_path(harness: &Harness<'static, NeurospaceApp>) -> Option<String> {
    let workspace = harness.state().workspace()?;
    Some(workspace.open_note()?.path.to_string())
}

fn press_command(harness: &mut Harness<'static, NeurospaceApp>, key: Key) {
    harness.key_press_modifiers(Modifiers::COMMAND, key);
    harness.run();
}

fn type_into(harness: &mut Harness<'static, NeurospaceApp>, field: &str, text: &str) {
    harness.get_by_label(field).focus();
    harness.run();
    harness.get_by_label(field).type_text(text);
    harness.run();
}

/// Makes `file` read-only; false (and writable again) when this user can write to it anyway, as
/// root can: the test must then return.
fn lock_note(file: &Path) -> bool {
    set_readonly(file, true);
    if fs::OpenOptions::new().append(true).open(file).is_err() {
        return true;
    }
    set_readonly(file, false);
    eprintln!("skipped: read-only files are not enforced for this user");
    false
}

/// A note whose conflict note cannot be created: «<stem> (conflict xxxxxxxx).md» is over 255 bytes.
fn long_note() -> (String, String) {
    let stem = "n".repeat(245);
    (format!("{stem}.md"), stem)
}

fn conflict_copies(vault: &Path) -> Vec<String> {
    let names = fs::read_dir(vault)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned());
    names.filter(|name| name.contains("(conflict ")).collect()
}

#[test]
fn should_autosave_typed_text() {
    let mut f = open_note_fixture("a");
    type_into(&mut f.harness, EDITOR, " more");
    let on_disk = || fs::read_to_string(f.vault.join("a.md")).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !on_disk().ends_with(" more") {
        assert!(
            Instant::now() < deadline,
            "the typed text never reached disk"
        );
        f.harness.step();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(on_disk(), "# A\n\n[[b]] [[new one]] ![[p.png]] more");
}

#[test]
fn should_save_when_window_loses_focus() {
    let mut f = open_note_fixture("a");
    type_into(&mut f.harness, EDITOR, " more");
    f.harness.input_mut().focused = false;
    f.harness.run();
    let text = fs::read_to_string(f.vault.join("a.md")).unwrap();
    assert!(text.ends_with(" more"), "{text:?}");
}

#[test]
fn should_save_typed_text_when_the_application_exits() {
    let mut f = open_note_fixture("a");
    type_into(&mut f.harness, EDITOR, " more");
    f.harness.state_mut().on_exit(None);
    let text = fs::read_to_string(f.vault.join("a.md")).unwrap();
    assert!(text.ends_with(" more"), "{text:?}");
}

#[test]
fn should_toggle_preview_with_ctrl_e() {
    let mut f = open_note_fixture("a");
    assert!(!f.harness.state().is_previewing());
    f.harness.get_by_label(EDITOR);
    f.harness.get_by_label("Preview");
    press_command(&mut f.harness, Key::E);
    assert!(f.harness.state().is_previewing());
    assert!(f.harness.query_by_label(EDITOR).is_none());
    f.harness.get_by_label("Edit");
    press_command(&mut f.harness, Key::E);
    assert!(!f.harness.state().is_previewing());
    f.harness.get_by_label(EDITOR);
}

#[test]
fn should_toggle_graph_flag_with_ctrl_g() {
    let mut f = open_fixture();
    assert!(!f.harness.state().graph_shown());
    press_command(&mut f.harness, Key::G);
    assert!(f.harness.state().graph_shown());
    f.harness.get_by_label("Edit").click();
    f.harness.run();
    assert!(!f.harness.state().graph_shown());
}

#[test]
fn should_open_note_when_link_clicked_in_preview() {
    let mut f = open_note_fixture("a");
    press_command(&mut f.harness, Key::E);
    f.harness.get_by_label("b").click();
    f.harness.run();
    assert_eq!(open_path(&f.harness).as_deref(), Some("b.md"));
    assert!(f.harness.state().is_previewing());
}

#[test]
fn should_create_note_when_unresolved_link_clicked() {
    let mut f = open_note_fixture("a");
    press_command(&mut f.harness, Key::E);
    f.harness.get_by_label("new one").click();
    f.harness.run();
    assert!(f.vault.join("new one.md").is_file());
    assert_eq!(open_path(&f.harness).as_deref(), Some("new one.md"));
}

#[test]
fn should_not_create_attachment_note() {
    let mut f = open_note_fixture("a");
    press_command(&mut f.harness, Key::E);
    f.harness.get_by_label_contains("p.png").click();
    f.harness.run();
    assert!(!f.vault.join("p.png.md").exists());
    assert!(!f.vault.join("p.png").exists());
    assert_eq!(open_path(&f.harness).as_deref(), Some("a.md"));
}

#[test]
fn should_show_error_in_strip_when_link_cannot_be_followed() {
    let mut f = open_note_fixture("c");
    press_command(&mut f.harness, Key::E);
    f.harness.get_by_label("bad:name").click();
    f.harness.run();
    f.harness.get_by_label_contains("Error:");
    assert_eq!(open_path(&f.harness).as_deref(), Some("c.md"));
    assert_eq!(fs::read_dir(&f.vault).unwrap().count(), 5);
}

#[test]
fn should_show_external_edit_of_open_note() {
    let mut f = open_note_fixture("a");
    fs::write(f.vault.join("a.md"), "changed").unwrap();
    run_until(&mut f.harness, "the editor to adopt the file", |app| {
        let workspace = app.workspace().unwrap();
        workspace.open_note().unwrap().buffer() == "changed"
    });
    f.harness.run();
    let editor = f.harness.get_by_label(EDITOR);
    assert_eq!(editor.value().as_deref(), Some("changed"));
}

#[test]
fn should_keep_typed_text_in_conflict_note_when_file_changed_under_it() {
    let mut f = open_note_fixture("a");
    type_into(&mut f.harness, EDITOR, " mine");
    fs::write(f.vault.join("a.md"), "theirs").unwrap();
    run_until(&mut f.harness, "the conflict copy", |_| {
        !conflict_copies(&f.vault).is_empty()
    });
    let copies = conflict_copies(&f.vault);
    assert_eq!(copies.len(), 1, "{copies:?}");
    let kept = fs::read_to_string(f.vault.join(&copies[0])).unwrap();
    assert_eq!(kept, "# A\n\n[[b]] [[new one]] ![[p.png]] mine");
    run_until(&mut f.harness, "the editor to show the file", |app| {
        app.workspace().unwrap().open_note().unwrap().buffer() == "theirs"
    });
    assert_eq!(fs::read_to_string(f.vault.join("a.md")).unwrap(), "theirs");
}

#[test]
fn should_open_first_match_with_quick_open() {
    let mut f = open_fixture();
    press_command(&mut f.harness, Key::O);
    type_into(&mut f.harness, QUICK_OPEN_FIELD, "b");
    f.harness.key_press(Key::Enter);
    f.harness.run();
    assert_eq!(open_path(&f.harness).as_deref(), Some("b.md"));
    assert!(f.harness.query_by_label(QUICK_OPEN_FIELD).is_none());
}

#[test]
fn should_open_highlighted_match_after_arrow_down() {
    let mut f = open_fixture();
    press_command(&mut f.harness, Key::O);
    type_into(&mut f.harness, QUICK_OPEN_FIELD, "md");
    f.harness.key_press(Key::ArrowDown);
    f.harness.run();
    f.harness.key_press(Key::Enter);
    f.harness.run();
    assert_eq!(open_path(&f.harness).as_deref(), Some("b.md"));
}

#[test]
fn should_close_quick_open_with_escape_without_changing_the_note() {
    let mut f = open_note_fixture("a");
    press_command(&mut f.harness, Key::O);
    type_into(&mut f.harness, QUICK_OPEN_FIELD, "b");
    f.harness.key_press(Key::Escape);
    f.harness.run();
    assert!(f.harness.query_by_label(QUICK_OPEN_FIELD).is_none());
    assert_eq!(open_path(&f.harness).as_deref(), Some("a.md"));
}

#[test]
fn should_open_quick_open_from_the_top_bar() {
    let mut f = open_fixture();
    f.harness.get_by_label("Search").click();
    f.harness.run();
    f.harness.get_by_label(QUICK_OPEN_FIELD);
}

fn buffer(harness: &Harness<'static, NeurospaceApp>) -> String {
    let workspace = harness.state().workspace().unwrap();
    workspace.open_note().unwrap().buffer().to_owned()
}

fn set_readonly(file: &Path, readonly: bool) {
    let mut permissions = fs::metadata(file).unwrap().permissions();
    permissions.set_readonly(readonly);
    fs::set_permissions(file, permissions).unwrap();
}

fn root_output<'a>(
    harness: &'a Harness<'static, NeurospaceApp>,
) -> &'a eframe::egui::ViewportOutput {
    &harness.output().viewport_output[&ViewportId::ROOT]
}

/// Asks the window to close and runs one frame; true when the application cancelled the close.
fn request_close(harness: &mut Harness<'static, NeurospaceApp>) -> bool {
    let root = harness.input_mut().viewports.get_mut(&ViewportId::ROOT);
    root.unwrap().events.push(ViewportEvent::Close);
    harness.step();
    let commands = &root_output(harness).commands;
    commands
        .iter()
        .any(|command| matches!(command, ViewportCommand::CancelClose))
}

fn click_at(harness: &Harness<'static, NeurospaceApp>, pos: Pos2) {
    harness.event(Event::PointerMoved(pos));
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
}

fn opened_url(harness: &Harness<'static, NeurospaceApp>) -> bool {
    let commands = &harness.output().platform_output.commands;
    commands
        .iter()
        .any(|command| matches!(command, OutputCommand::OpenUrl(_)))
}

#[test]
fn should_keep_typed_text_in_conflict_note_and_close_when_file_changed_before_close() {
    let mut f = open_note_fixture("a");
    type_into(&mut f.harness, EDITOR, " mine");
    fs::write(f.vault.join("a.md"), "theirs").unwrap();
    assert!(!request_close(&mut f.harness), "the close was cancelled");
    let copies = conflict_copies(&f.vault);
    assert_eq!(copies.len(), 1, "{copies:?}");
    let kept = fs::read_to_string(f.vault.join(&copies[0])).unwrap();
    assert_eq!(kept, "# A\n\n[[b]] [[new one]] ![[p.png]] mine");
    assert_eq!(fs::read_to_string(f.vault.join("a.md")).unwrap(), "theirs");
}

#[test]
fn should_keep_the_text_in_a_conflict_note_when_the_close_cannot_save() {
    let mut f = open_note_fixture("a");
    let file = f.vault.join("a.md");
    if !lock_note(&file) {
        return;
    }
    type_into(&mut f.harness, EDITOR, " mine");
    let cancelled = request_close(&mut f.harness);
    set_readonly(&file, false);
    assert!(
        !cancelled,
        "the close was cancelled although the text was kept"
    );
    let kept = conflict_copies(&f.vault);
    assert_eq!(kept.len(), 1, "{kept:?}");
    let text = fs::read_to_string(f.vault.join(&kept[0])).unwrap();
    assert_eq!(text, "# A\n\n[[b]] [[new one]] ![[p.png]] mine");
}

#[test]
fn should_cancel_close_then_write_a_recovered_file_when_nothing_can_keep_the_text() {
    let (name, stem) = long_note();
    let mut f = open_note_fixture_with(&stem, &[(&name, "old")]);
    let file = f.vault.join(&name);
    if !lock_note(&file) {
        return;
    }
    type_into(&mut f.harness, EDITOR, " mine");
    let cancelled = request_close(&mut f.harness);
    f.harness
        .get_by_label_contains("your text could not be kept in a conflict note either");
    let second = request_close(&mut f.harness);
    set_readonly(&file, false);
    assert!(cancelled, "the first close was not cancelled");
    assert!(!second, "the second close was cancelled too");
    assert_eq!(buffer(&f.harness), "old mine");
    let recovered = f._dirs.1.path().join("state").join("recovered");
    let files: Vec<_> = fs::read_dir(recovered).unwrap().collect();
    assert_eq!(files.len(), 1);
    let path = files[0].as_ref().unwrap().path();
    let file_name = path.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        file_name.ends_with(&format!(" {}.md", &stem[..50])),
        "{file_name}"
    );
    assert_eq!(fs::read_to_string(path).unwrap(), "old mine");
}

#[test]
fn should_write_a_recovered_file_on_exit_when_nothing_can_keep_the_text() {
    let (name, stem) = long_note();
    let mut f = open_note_fixture_with(&stem, &[(&name, "old")]);
    let file = f.vault.join(&name);
    if !lock_note(&file) {
        return;
    }
    type_into(&mut f.harness, EDITOR, " mine");
    eframe::App::on_exit(f.harness.state_mut(), None);
    set_readonly(&file, false);
    let recovered = f._dirs.1.path().join("state").join("recovered");
    let files: Vec<_> = fs::read_dir(recovered).unwrap().collect();
    assert_eq!(files.len(), 1);
    let path = files[0].as_ref().unwrap().path();
    assert_eq!(fs::read_to_string(path).unwrap(), "old mine");
}

#[test]
fn should_close_at_once_when_nothing_is_unsaved() {
    let mut f = open_note_fixture("a");
    assert!(!request_close(&mut f.harness));
}

#[test]
fn should_type_into_an_empty_note_created_with_ctrl_n() {
    let mut f = open_fixture();
    press_command(&mut f.harness, Key::N);
    type_into(&mut f.harness, "Note name", "fresh");
    f.harness.key_press(Key::Enter);
    f.harness.run();
    f.harness.get_by_label(EDITOR).type_text("hi");
    f.harness.run();
    assert_eq!(open_path(&f.harness).as_deref(), Some("fresh.md"));
    assert_eq!(buffer(&f.harness), "hi");
}

#[test]
fn should_focus_the_editor_when_a_note_opens_from_the_tree() {
    let mut f = open_fixture();
    f.harness.get_by_label("b").click();
    f.harness.run();
    f.harness.get_by_label(EDITOR).type_text("!");
    f.harness.run();
    assert_eq!(buffer(&f.harness), "B!");
}

#[test]
fn should_focus_the_editor_when_a_note_opens_from_quick_open() {
    let mut f = open_fixture();
    press_command(&mut f.harness, Key::O);
    type_into(&mut f.harness, QUICK_OPEN_FIELD, "b");
    f.harness.key_press(Key::Enter);
    f.harness.run();
    f.harness.get_by_label(EDITOR).type_text("!");
    f.harness.run();
    assert_eq!(buffer(&f.harness), "B!");
}

#[test]
fn should_focus_the_editor_when_a_note_opens_from_the_graph() {
    let mut f = open_fixture();
    press_command(&mut f.harness, Key::G);
    run_until(&mut f.harness, "the graph to settle", |app| {
        app.graph_shown() && app.graph_settled()
    });
    let rect = f.harness.state().graph_node_rect("b.md").unwrap();
    click_at(&f.harness, rect.center());
    f.harness.run();
    assert_eq!(open_path(&f.harness).as_deref(), Some("b.md"));
    f.harness.get_by_label(EDITOR).type_text("!");
    f.harness.run();
    assert_eq!(buffer(&f.harness), "B!");
}

#[test]
fn should_not_bring_back_text_from_before_an_external_edit_with_undo() {
    let mut f = open_note_fixture("a");
    type_into(&mut f.harness, EDITOR, " x");
    run_until(&mut f.harness, "the autosave", |_| {
        fs::read_to_string(f.vault.join("a.md"))
            .unwrap()
            .ends_with(" x")
    });
    fs::write(f.vault.join("a.md"), "remote").unwrap();
    run_until(&mut f.harness, "the editor to adopt the file", |app| {
        app.workspace().unwrap().open_note().unwrap().buffer() == "remote"
    });
    f.harness.run();
    press_command(&mut f.harness, Key::Z);
    assert_eq!(buffer(&f.harness), "remote");
    f.harness.get_by_label(EDITOR).type_text("!");
    f.harness.run();
    assert_eq!(buffer(&f.harness), "remote!");
}

#[test]
fn should_tell_the_user_and_reload_when_a_save_finds_the_file_changed() {
    let mut f = open_note_fixture("a");
    type_into(&mut f.harness, EDITOR, " mine");
    fs::write(f.vault.join("a.md"), "theirs").unwrap();
    f.harness.input_mut().focused = false;
    f.harness.step();
    f.harness
        .get_by_label_contains("a.md changed on disk; reloading");
    run_until(&mut f.harness, "the conflict copy", |_| {
        !conflict_copies(&f.vault).is_empty()
    });
    assert_eq!(fs::read_to_string(f.vault.join("a.md")).unwrap(), "theirs");
}

/// Opens the vault switcher (named after the open vault's folder) and picks «Open another vault…».
fn choose_open_another_vault(f: &mut Fixture) {
    let root = f
        .harness
        .state()
        .workspace()
        .unwrap()
        .vault()
        .root()
        .to_path_buf();
    let name = root.file_name().unwrap().to_string_lossy().into_owned();
    f.harness
        .get_by_label(&format!("Switch vault: {name}"))
        .click();
    f.harness.run();
    f.harness.get_by_label("Open another vault…").click();
    f.harness.run();
}

#[test]
fn should_leave_the_vault_and_keep_the_text_when_the_save_fails() {
    let mut f = open_note_fixture("a");
    let file = f.vault.join("a.md");
    if !lock_note(&file) {
        return;
    }
    type_into(&mut f.harness, EDITOR, " mine");
    choose_open_another_vault(&mut f);
    set_readonly(&file, false);
    assert_eq!(f.harness.state().screen_name(), "welcome");
    assert_eq!(conflict_copies(&f.vault).len(), 1);
}

#[test]
fn should_stay_on_the_vault_when_leaving_and_nothing_can_keep_the_text() {
    let (name, stem) = long_note();
    let mut f = open_note_fixture_with(&stem, &[(&name, "old")]);
    let file = f.vault.join(&name);
    if !lock_note(&file) {
        return;
    }
    type_into(&mut f.harness, EDITOR, " mine");
    choose_open_another_vault(&mut f);
    set_readonly(&file, false);
    assert_eq!(f.harness.state().screen_name(), "vault");
    f.harness.get_by_label_contains("conflict note either");
    assert_eq!(buffer(&f.harness), "old mine");
}

#[test]
fn should_leave_shortcuts_alone_while_a_popup_is_open() {
    let mut f = open_note_fixture("a");
    press_command(&mut f.harness, Key::O);
    press_command(&mut f.harness, Key::E);
    press_command(&mut f.harness, Key::G);
    assert!(!f.harness.state().is_previewing());
    assert!(!f.harness.state().graph_shown());
    f.harness.key_press(Key::Escape);
    f.harness.run();
    press_command(&mut f.harness, Key::N);
    press_command(&mut f.harness, Key::E);
    assert!(!f.harness.state().is_previewing());
    f.harness.key_press(Key::Escape);
    f.harness.run();
    press_command(&mut f.harness, Key::E);
    assert!(f.harness.state().is_previewing());
}

fn follow_from_preview(label: &str) -> Option<String> {
    let links = "[go](b.md#top) [space](My%20Note.md)";
    let mut f = open_note_fixture_with("m", &[("m.md", links), ("My Note.md", "N")]);
    press_command(&mut f.harness, Key::E);
    f.harness.get_by_label(label).click();
    f.harness.step();
    assert!(
        !opened_url(&f.harness),
        "{label} was opened outside the app"
    );
    f.harness.run();
    open_path(&f.harness)
}

#[test]
fn should_follow_a_markdown_link_to_a_note_from_the_preview() {
    assert_eq!(follow_from_preview("go").as_deref(), Some("b.md"));
}

#[test]
fn should_decode_the_destination_of_a_markdown_link_to_a_note() {
    assert_eq!(follow_from_preview("space").as_deref(), Some("My Note.md"));
}

#[test]
fn should_not_open_links_that_are_not_web_links() {
    let mut f = open_note_fixture("d");
    press_command(&mut f.harness, Key::E);
    f.harness.get_by_label("x").click();
    f.harness.step();
    assert!(!opened_url(&f.harness), "x was opened");
    f.harness.run();
    f.harness
        .get_by_label_contains("Only web links open from a note");
    f.harness.get_by_label("web").click();
    f.harness.step();
    assert!(opened_url(&f.harness));
}

#[test]
fn should_not_open_links_hidden_in_footnotes_tables_task_lists_and_definition_lists() {
    let mut f = open_note_fixture("e");
    press_command(&mut f.harness, Key::E);
    for label in ["foot", "cell", "task", "def", "upper"] {
        f.harness.get_by_label(label).click();
        f.harness.step();
        assert!(!opened_url(&f.harness), "{label} was opened");
        f.harness.run();
        f.harness
            .get_by_label_contains("Only web links open from a note");
        f.harness.get_by_label("Menu").click();
        f.harness.key_press(Key::Escape);
        f.harness.run();
    }
}

#[test]
fn should_show_attachment_and_blank_wikilinks_as_text_in_the_preview() {
    let mut f = open_note_fixture("d");
    press_command(&mut f.harness, Key::E);
    // `[[ ]]` stays literal: the preview draws its brackets as separate text pieces.
    assert_eq!(f.harness.get_all_by_label("[").count(), 2);
    assert_eq!(f.harness.get_all_by_label("]").count(), 2);
    f.harness.get_by_label_contains("report.pdf").click();
    f.harness.run();
    assert!(!f.vault.join("report.pdf.md").exists());
    assert!(!f.vault.join("report.pdf").exists());
    assert_eq!(open_path(&f.harness).as_deref(), Some("d.md"));
    assert!(!opened_url(&f.harness));
}

fn editor_rect(f: &Fixture) -> eframe::egui::Rect {
    f.harness.get_by_label(EDITOR).rect()
}

#[test]
fn should_centre_the_editor_in_a_720_wide_column() {
    let f = open_note_fixture("a");
    let rect = editor_rect(&f);
    assert!((rect.width() - 720.0).abs() < 1.0, "{rect:?}");
    let (left, right) = (rect.left(), 1200.0 - rect.right());
    assert!((left - right).abs() < 1.0, "{left} vs {right}");
}

#[test]
fn should_inset_the_column_by_exactly_the_document_padding() {
    let mut f = open_note_fixture("a");
    f.harness.set_size(eframe::egui::vec2(600.0, 800.0));
    f.harness.run();
    let rect = editor_rect(&f);
    // 8 pt window margin and 8 pt gutter, then the single 32 pt document padding.
    let inset = 8.0 + 8.0 + 32.0;
    assert!((rect.left() - inset).abs() < 1.0, "{rect:?}");
    assert!((600.0 - rect.right() - inset).abs() < 1.0, "{rect:?}");
}

#[test]
fn should_keep_a_very_long_line_inside_the_column() {
    let line = "word ".repeat(600);
    let f = open_note_fixture_with("long", &[("long.md", line.as_str())]);
    assert!(editor_rect(&f).width() <= 721.0);
}

#[test]
fn should_show_the_note_name_above_the_text() {
    let f = open_note_fixture("a");
    let title = f.harness.get_by_label("a");
    assert!(title.rect().bottom() <= editor_rect(&f).top() + 1.0);
}

#[test]
fn should_start_rename_when_the_title_is_double_clicked() {
    let mut f = open_note_fixture("a");
    let at = f.harness.get_by_label("a").rect().center();
    // One frame holds both clicks: the harness advances the clock between its own frames.
    let press = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    f.harness.input_mut().events.extend([
        Event::PointerMoved(at),
        press(true),
        press(false),
        press(true),
        press(false),
    ]);
    f.harness.step();
    f.harness.run();
    f.harness.get_by_label("New name");
}

#[test]
fn should_ellipsise_a_200_character_name_on_one_line() {
    let name = format!("{}{}", "n".repeat(190), "😀".repeat(10));
    assert_eq!(name.chars().count(), 200);
    let file = format!("{name}.md");
    let f = open_note_fixture_with(&name, &[(file.as_str(), "text")]);
    let title = f.harness.get_by_label(&name).rect();
    let editor = editor_rect(&f);
    assert!(title.width() <= 721.0, "{title:?}");
    assert!(title.height() < 40.0, "title wrapped: {title:?}");
    assert!(title.bottom() <= editor.top() + 1.0, "{title:?} {editor:?}");
}
