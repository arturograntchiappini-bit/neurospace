#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

#[allow(dead_code)] // this file uses only part of the shared helpers
mod common;

use std::fs;
use std::path::{Path, PathBuf};

use eframe::App;
use eframe::egui::{self, Key, Modifiers, Role, Theme, Visuals, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ns_app::app::{AppOptions, NeurospaceApp};
use ns_app::state::settings::Settings;
use ns_app::ui::theme::{self, Material};
use tempfile::TempDir;

use common::{harness, harness_from, run_until, settle};

fn make_vault(parent: &Path) -> PathBuf {
    let vault = parent.join("my-vault");
    fs::create_dir_all(&vault).unwrap();
    fs::write(vault.join("Alpha.md"), "# Alpha\n").unwrap();
    fs::write(vault.join("Beta.md"), "see [[Alpha]]\n").unwrap();
    vault
}

/// A harness already showing a vault; the directories must outlive it.
fn open_vault_harness() -> (Harness<'static, NeurospaceApp>, TempDir, TempDir) {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let (mut harness, dir) = harness(Some(&vault));
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    (harness, dir, scratch)
}

fn type_path(harness: &mut Harness<'static, NeurospaceApp>, text: &str) {
    harness.get_by_label("Vault folder path").focus();
    harness.run();
    harness.get_by_label("Vault folder path").type_text(text);
    harness.run();
}

fn saved_json(dir: &TempDir) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(dir.path().join("app.json")).unwrap()).unwrap()
}

#[test]
fn should_show_welcome_when_no_vault_known() {
    let (mut harness, _dir) = harness(None);
    harness.run();
    assert_eq!(harness.state().screen_name(), "welcome");
    harness.get_by_label("Open a folder");
    harness.get_by_label("Open");
}

#[test]
fn should_show_named_logo_above_folder_picker_when_on_welcome() {
    let (mut harness, _dir) = harness(None);
    harness.run();
    let logo = harness.get_by_role_and_label(Role::Image, "Neurospace");
    let picker = harness.get_by_label("Open a folder");
    assert!(logo.rect().bottom() <= picker.rect().top());
    assert_eq!(logo.rect().height(), 128.0);
}

#[test]
fn should_open_vault_from_path_field() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let (mut harness, dir) = harness(None);
    harness.run();
    type_path(&mut harness, vault.to_str().unwrap());
    harness.get_by_label("Open").click();
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    harness.get_by_label("Switch vault: my-vault");
    let saved = Settings::load(&dir.path().join("app.json")).0;
    assert_eq!(saved.last_vault, Some(vault));
}

#[test]
fn should_show_error_and_stay_on_welcome_when_path_is_not_a_folder() {
    let scratch = tempfile::tempdir().unwrap();
    let missing = scratch.path().join("nothing-here");
    let (mut harness, _dir) = harness(None);
    harness.run();
    type_path(&mut harness, missing.to_str().unwrap());
    harness.get_by_label("Open").click();
    run_until(&mut harness, "failed open", |app| {
        app.screen_name() == "welcome" && app.welcome_error().is_some()
    });
    harness.run();
    let error = harness.state().welcome_error().unwrap().to_owned();
    assert!(error.starts_with("Could not open the vault"), "{error}");
    harness.get_by_label_contains("Could not open the vault");
}

#[test]
fn should_reopen_last_vault_on_start() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("app.json");
    let settings = Settings {
        last_vault: Some(vault),
        ..Settings::default()
    };
    settings.save(&settings_path).unwrap();
    let mut harness = harness_from(AppOptions {
        settings_path,
        state_base: dir.path().join("state"),
        vault: None,
    });
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    assert!(harness.state().workspace().is_some());
}

#[test]
fn should_switch_to_light_theme_from_menu() {
    let (mut harness, dir, _scratch) = open_vault_harness();
    harness.get_by_label("Menu").click();
    harness.run();
    harness.get_by_label("Light").click();
    harness.run();
    assert_eq!(harness.ctx.theme(), Theme::Light);
    assert_eq!(saved_json(&dir)["theme"], "light");
}

#[test]
fn should_use_opaque_material_when_reduce_transparency_is_on() {
    let (mut harness, dir, _scratch) = open_vault_harness();
    assert_eq!(harness.state().material(), Material::Simulated);
    harness.get_by_label("Menu").click();
    harness.run();
    harness.get_by_label("Reduce transparency").click();
    harness.run();
    assert_eq!(harness.state().material(), Material::Opaque);
    assert!(
        Settings::load(&dir.path().join("app.json"))
            .0
            .reduce_transparency
    );
}

#[test]
fn should_change_zoom_with_keyboard_and_remember_it() {
    let (mut harness, dir, _scratch) = open_vault_harness();
    for _ in 0..2 {
        harness.key_press_modifiers(Modifiers::COMMAND, Key::Plus);
        harness.run();
    }
    assert!((harness.ctx.zoom_factor() - 1.2).abs() < 1e-4);
    assert!((Settings::load(&dir.path().join("app.json")).0.zoom - 1.2).abs() < 1e-4);
}

#[test]
fn should_dismiss_error_notice() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let blocker = scratch.path().join("not-a-folder");
    fs::write(&blocker, "x").unwrap();
    // Saving settings fails: the parent of `app.json` is a file.
    let mut harness = harness_from(AppOptions {
        settings_path: blocker.join("app.json"),
        state_base: scratch.path().join("state"),
        vault: Some(vault),
    });
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    harness.get_by_label_contains("Could not save settings");
    harness.get_by_label("Dismiss").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Could not save settings")
            .is_none()
    );
}

fn toggle_hides_and_shows(toggle: &str, section: &str) {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    harness.get_by_label(section);
    harness.get_by_role_and_label(Role::Button, toggle).click();
    harness.run();
    assert!(
        harness.query_by_label(section).is_none(),
        "{section} still shown"
    );
    harness.get_by_role_and_label(Role::Button, toggle).click();
    harness.run();
    harness.get_by_label(section);
}

#[test]
fn should_hide_and_show_left_panel_with_sidebar_toggle() {
    toggle_hides_and_shows("Toggle sidebar", "Files");
}

#[test]
fn should_hide_and_show_right_panel_with_inspector_toggle() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    harness.get_by_label_contains("Outgoing links");
    for _ in 0..2 {
        harness.get_by_label("Menu").click();
        harness.run();
        harness.get_by_label("Links panel").click();
        harness.run();
        harness.key_press(Key::Escape);
        harness.run();
    }
    harness.get_by_label_contains("Outgoing links");
    harness.get_by_label("Menu").click();
    harness.run();
    harness.get_by_label("Links panel").click();
    harness.run();
    assert!(harness.query_by_label_contains("Outgoing links").is_none());
}

#[test]
fn should_open_new_note_dialog_from_top_bar_button() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    assert!(harness.query_by_label("Note name").is_none());
    harness.get_by_label("New note").click();
    harness.run();
    harness.get_by_label("Note name");
}

#[test]
fn should_choose_material_and_clear_colour_from_availability_and_setting() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    let dark = Visuals::dark();
    let backdrop = |theme, material| {
        let top = theme::palette(theme, material).backdrop_top;
        top.to_color32().to_normalized_gamma_f32()
    };
    let simulated = backdrop(Theme::Dark, Material::Simulated);
    assert_eq!(harness.state().clear_color(&dark), simulated);
    harness.state_mut().set_material_available(true);
    assert_eq!(harness.state().material(), Material::Mica);
    assert_eq!(harness.state().clear_color(&dark), [0.0; 4]);
    harness.get_by_label("Menu").click();
    harness.run();
    harness.get_by_label("Reduce transparency").click();
    harness.run();
    assert_eq!(harness.state().material(), Material::Opaque);
    let opaque = backdrop(Theme::Light, Material::Opaque);
    assert_eq!(harness.state().clear_color(&Visuals::light()), opaque);
}

/// A vault window at text size 200 % that is 360 x 240 points (720 x 480 px).
fn small_zoomed_harness() -> (Harness<'static, NeurospaceApp>, TempDir, TempDir) {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("app.json");
    let settings = Settings {
        zoom: 2.0,
        ..Settings::default()
    };
    settings.save(&settings_path).unwrap();
    let options = AppOptions {
        settings_path,
        state_base: dir.path().join("state"),
        vault: Some(vault),
    };
    let mut harness = harness_from(options);
    harness.set_size(vec2(360.0, 240.0));
    (harness, dir, scratch)
}

#[test]
fn should_keep_side_panels_within_thirty_percent_of_a_small_zoomed_window() {
    let (mut harness, _dir, _scratch) = small_zoomed_harness();
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    let width = harness.ctx.content_rect().width();
    // Node rectangles are in points, like `width`.
    let search = harness.get_by_label("Search notes").rect();
    let links = harness.get_by_label_contains("Outgoing links").rect();
    let (left_edge, right_edge) = (search.right(), links.left());
    assert!(
        left_edge <= 0.3 * width,
        "left panel too wide: {left_edge} of {width}"
    );
    assert!(
        right_edge >= 0.7 * width,
        "right panel too wide: {right_edge} of {width}"
    );
}

/// Options whose saved settings remember `recent` and reopen nothing.
fn recent_options(dir: &TempDir, recent: Vec<PathBuf>) -> AppOptions {
    let settings_path = dir.path().join("app.json");
    let settings = Settings {
        recent_vaults: recent,
        ..Settings::default()
    };
    settings.save(&settings_path).unwrap();
    AppOptions {
        settings_path,
        state_base: dir.path().join("state"),
        vault: None,
    }
}

#[test]
fn welcome_should_list_recent_vaults_and_open_one_on_click() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness_from(recent_options(&dir, vec![vault]));
    harness.run();
    assert_eq!(harness.state().screen_name(), "welcome");
    harness.get_by_label("my-vault").click();
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
}

#[test]
fn welcome_should_mark_a_missing_recent_vault_not_found() {
    let scratch = tempfile::tempdir().unwrap();
    let gone = scratch.path().join("gone-vault");
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness_from(recent_options(&dir, vec![gone]));
    harness.run();
    harness.get_by_label("gone-vault");
    harness.get_by_label("Not found");
}

#[test]
fn welcome_should_forget_a_missing_recent_vault_when_removed() {
    let scratch = tempfile::tempdir().unwrap();
    let gone = scratch.path().join("gone-vault");
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness_from(recent_options(&dir, vec![gone]));
    harness.run();
    harness.get_by_label(REMOVE_GONE).click();
    harness.run();
    assert!(harness.query_by_label_contains("gone-vault").is_none());
    let saved = Settings::load(&dir.path().join("app.json")).0;
    assert!(saved.recent_vaults.is_empty());
}

#[test]
fn welcome_should_show_retry_after_a_failed_reopen() {
    let scratch = tempfile::tempdir().unwrap();
    let target = scratch.path().join("later-vault");
    fs::write(&target, "a file, not a folder").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("app.json");
    let settings = Settings {
        last_vault: Some(target.clone()),
        ..Settings::default()
    };
    settings.save(&settings_path).unwrap();
    let mut harness = harness_from(AppOptions {
        settings_path,
        state_base: dir.path().join("state"),
        vault: None,
    });
    run_until(&mut harness, "failed reopen", |app| {
        app.screen_name() == "welcome" && app.welcome_error().is_some()
    });
    harness.run();
    harness.get_by_label_contains("Could not open the vault");
    harness.get_by_label("Retry");
    fs::remove_file(&target).unwrap();
    fs::create_dir_all(&target).unwrap();
    harness.get_by_label("Retry").click();
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
}

#[test]
fn should_keep_an_unreadable_app_json_untouched_when_closing_without_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("app.json");
    fs::write(&settings_path, "{ not json").unwrap();
    let mut harness = harness_from(AppOptions {
        settings_path: settings_path.clone(),
        state_base: dir.path().join("state"),
        vault: None,
    });
    harness.run();
    harness.state_mut().on_exit(None);
    assert_eq!(fs::read_to_string(&settings_path).unwrap(), "{ not json");
}

#[test]
fn welcome_should_say_why_the_settings_file_was_not_usable() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("app.json");
    fs::write(&settings_path, "{ not json").unwrap();
    let mut harness = harness_from(AppOptions {
        settings_path,
        state_base: dir.path().join("state"),
        vault: None,
    });
    harness.run();
    harness.get_by_label_contains("could not be read");
    harness.get_by_label_contains("line 1 column");
}

#[test]
fn should_clear_last_vault_when_the_forgotten_vault_was_the_last_one() {
    let scratch = tempfile::tempdir().unwrap();
    let gone = scratch.path().join("gone-vault");
    let dir = tempfile::tempdir().unwrap();
    let mut options = recent_options(&dir, vec![gone.clone()]);
    let mut settings = Settings::load(&options.settings_path).0;
    settings.last_vault = Some(gone);
    settings.save(&options.settings_path).unwrap();
    options.vault = None;
    let mut harness = harness_from(options);
    run_until(&mut harness, "failed reopen", |app| {
        app.screen_name() == "welcome" && app.welcome_error().is_some()
    });
    harness.run();
    harness.get_by_label(REMOVE_GONE).click();
    harness.run();
    let saved = Settings::load(&dir.path().join("app.json")).0;
    assert_eq!(saved.last_vault, None);
}

// ---- grouped top bar (spec 5.3) ----

fn is_selected(node: &egui_kittest::Node<'_>) -> bool {
    node.accesskit_node().data().toggled() == Some(egui::accesskit::Toggled::True)
}

#[test]
fn should_show_the_current_view_and_switch_it_from_the_segmented_control() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    assert!(is_selected(&harness.get_by_label("Edit")));
    harness.get_by_label("Preview").click();
    harness.run();
    assert!(harness.state().is_previewing() && !harness.state().graph_shown());
    assert!(is_selected(&harness.get_by_label("Preview")));
    harness.get_by_label("Graph").click();
    harness.run();
    assert!(harness.state().graph_shown());
    assert!(is_selected(&harness.get_by_label("Graph")));
    assert!(!is_selected(&harness.get_by_label("Preview")));
    harness.get_by_label("Edit").click();
    harness.run();
    assert!(!harness.state().graph_shown() && !harness.state().is_previewing());
    assert!(is_selected(&harness.get_by_label("Edit")));
}

#[test]
fn should_list_recent_vaults_and_offer_to_open_another_in_the_vault_switcher() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let other = scratch.path().join("other-vault");
    fs::create_dir_all(&other).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut options = recent_options(&dir, vec![vault.clone(), other.clone()]);
    options.vault = Some(vault);
    let mut harness = harness_from(options);
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    harness.get_by_label("Switch vault: my-vault").click();
    harness.run();
    harness.get_by_label("Open another vault…");
    harness.get_by_label("other-vault").click();
    run_until(&mut harness, "other vault", |app| {
        app.workspace()
            .is_some_and(|w| w.vault().root().ends_with("other-vault"))
    });
}

#[test]
fn should_open_the_welcome_screen_from_open_another_vault() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    harness.get_by_label("Switch vault: my-vault").click();
    harness.run();
    harness.get_by_label("Open another vault…").click();
    harness.run();
    assert_eq!(harness.state().screen_name(), "welcome");
}

fn bar_widths(harness: &Harness<'static, NeurospaceApp>) -> (f32, f32) {
    let width = |label| harness.get_by_label(label).rect().width();
    (width("New note"), width("Search"))
}

#[test]
fn should_turn_new_note_and_search_into_icons_with_tooltips_below_900_points() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    let wide = bar_widths(&harness);
    harness.set_size(vec2(880.0, 600.0));
    harness.run();
    let narrow = bar_widths(&harness);
    assert!(
        narrow.0 < wide.0 && narrow.1 < wide.1,
        "{wide:?} {narrow:?}"
    );
    settle(&mut harness, "New note");
    harness.get_by_label("New note").hover();
    harness.run();
    harness.get_by_label("New note (Ctrl+N)");
    settle(&mut harness, "Search");
    harness.get_by_label("Search").hover();
    harness.run();
    harness.get_by_label("Search (Ctrl+O)");
}

fn harness_at_zoom(zoom: f32, size: egui::Vec2) -> Harness<'static, NeurospaceApp> {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let dir = tempfile::tempdir().unwrap();
    let mut options = recent_options(&dir, vec![]);
    let mut settings = Settings::load(&options.settings_path).0;
    settings.zoom = zoom;
    settings.save(&options.settings_path).unwrap();
    options.vault = Some(vault);
    let mut harness = harness_from(options);
    harness.set_size(size);
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    harness.run();
    harness
}

fn assert_bar_fits(zoom: f32, size: egui::Vec2) {
    common::assert_top_bar_fits(&harness_at_zoom(zoom, size));
}

#[test]
fn should_not_overflow_the_top_bar_at_the_minimum_window_size() {
    assert_bar_fits(1.0, vec2(720.0, 480.0));
}

#[test]
fn should_not_overlap_top_bar_controls_at_zoom_0_75() {
    assert_bar_fits(0.75, vec2(720.0, 480.0));
}

#[test]
fn should_not_overlap_top_bar_controls_at_zoom_2() {
    assert_bar_fits(2.0, vec2(720.0, 480.0));
}

fn focused_bar_button(harness: &Harness<'static, NeurospaceApp>) -> Option<String> {
    let mut buttons = harness.query_all_by_role(Role::Button);
    let focused = buttons.find(|node| node.is_focused())?;
    focused.accesskit_node().label()
}

#[test]
fn should_tab_through_the_top_bar_in_reading_order() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    harness.get_by_label("Toggle sidebar").focus();
    harness.run();
    let mut order = vec![focused_bar_button(&harness).unwrap()];
    for _ in 0..8 {
        harness.key_press(Key::Tab);
        harness.run();
        order.extend(focused_bar_button(&harness));
    }
    let expected = [
        "Toggle sidebar",
        "Switch vault: my-vault",
        "Edit",
        "Preview",
        "Graph",
    ];
    assert_eq!(order[..5], expected, "{order:?}");
    assert_eq!(order[5..7], ["New note", "Search"], "{order:?}");
    assert_eq!(order.len(), 9, "{order:?}");
    assert!(order[7].contains("Sync"), "{order:?}");
    assert_eq!(order[8], "Menu", "{order:?}");
}

#[test]
fn should_name_the_vault_switcher_with_its_action_at_every_density() {
    for width in [1200.0, 760.0, 500.0] {
        let (mut harness, _dir, _scratch) = open_vault_harness();
        harness.set_size(vec2(width, 600.0));
        harness.run();
        harness.get_by_role_and_label(Role::Button, "Switch vault: my-vault");
    }
}

#[test]
fn should_toggle_the_links_panel_with_ctrl_shift_l() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    harness.get_by_label_contains("Outgoing links");
    let keys = Modifiers::COMMAND | Modifiers::SHIFT;
    harness.key_press_modifiers(keys, Key::L);
    harness.run();
    assert!(harness.query_by_label_contains("Outgoing links").is_none());
    harness.key_press_modifiers(keys, Key::L);
    harness.run();
    harness.get_by_label_contains("Outgoing links");
}

#[test]
fn should_show_the_links_shortcut_in_the_menu_row() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    harness.get_by_label("Menu").click();
    harness.run();
    harness.get_by_label_contains("Ctrl+Shift+L");
}

#[test]
fn should_tell_vaults_with_the_same_folder_name_apart_by_their_parent() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let (one, two) = (
        scratch.path().join("one/notes"),
        scratch.path().join("two/notes"),
    );
    fs::create_dir_all(&one).unwrap();
    fs::create_dir_all(&two).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut options = recent_options(&dir, vec![vault.clone(), one.clone(), two.clone()]);
    options.vault = Some(vault);
    let mut harness = harness_from(options);
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    harness.run();
    harness.get_by_label("Switch vault: my-vault").click();
    harness.run();
    harness.get_by_label_contains(&one.parent().unwrap().display().to_string());
    harness.get_by_label_contains(&two.parent().unwrap().display().to_string());
}

/// Whether a 2 pt rectangle outline was painted around `rect` in the last frame.
fn focus_ring_around<S>(harness: &Harness<'_, S>, rect: egui::Rect) -> bool {
    harness
        .output()
        .shapes
        .iter()
        .any(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) => {
                shape.stroke.width == 2.0 && shape.rect.expand(3.0).contains_rect(rect)
            }
            _ => false,
        })
}

#[test]
fn should_draw_the_focus_ring_on_the_selected_view_segment() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    harness.get_by_label("Edit").focus();
    harness.run();
    let edit = harness.get_by_label("Edit").rect();
    assert!(
        focus_ring_around(&harness, edit),
        "no focus ring on the selected segment"
    );
}

#[test]
fn should_name_icon_only_view_segments_with_their_tooltip_below_900_points() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    harness.set_size(vec2(800.0, 600.0));
    harness.run();
    harness.get_by_label("Preview").hover();
    harness.run();
    harness.get_by_label("Preview (Ctrl+E)");
    assert!(is_selected(&harness.get_by_label("Edit")));
}

fn type_into(harness: &mut Harness<'static, NeurospaceApp>, label: &str, text: &str) {
    harness.get_by_label(label).focus();
    harness.run();
    harness.get_by_label(label).type_text(text);
    harness.run();
}

#[test]
fn welcome_should_offer_three_cards_open_create_and_join() {
    let (mut harness, _dir) = harness(None);
    harness.run();
    for heading in ["Open folder", "Create vault", "Join a shared vault"] {
        harness.get_by_label(heading);
    }
    harness.get_by_label("Open a folder");
    harness.get_by_label("Create");
    harness.get_by_label("Join");
}

#[test]
fn create_vault_should_make_an_empty_folder_and_open_it() {
    let scratch = tempfile::tempdir().unwrap();
    let (mut harness, dir) = harness(None);
    harness.run();
    type_into(
        &mut harness,
        "Parent folder",
        scratch.path().to_str().unwrap(),
    );
    type_into(&mut harness, "Vault name", "My notes");
    harness.get_by_label("Create").click();
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    let made = scratch.path().join("My notes");
    assert!(made.is_dir());
    assert_eq!(fs::read_dir(&made).unwrap().count(), 0);
    let saved = Settings::load(&dir.path().join("app.json")).0;
    assert_eq!(saved.last_vault, Some(made));
}

#[test]
fn create_vault_should_refuse_a_name_with_characters_it_would_strip() {
    let scratch = tempfile::tempdir().unwrap();
    let (mut harness, _dir) = harness(None);
    harness.run();
    type_into(
        &mut harness,
        "Parent folder",
        scratch.path().to_str().unwrap(),
    );
    type_into(&mut harness, "Vault name", "My:Vault");
    harness.get_by_label("Create").click();
    harness.run();
    assert_eq!(harness.state().screen_name(), "welcome");
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);
    harness.get_by_label_contains("cannot contain");
}

#[test]
fn create_vault_should_refuse_a_non_empty_folder_and_leave_it_untouched() {
    let scratch = tempfile::tempdir().unwrap();
    let existing = scratch.path().join("Taken");
    fs::create_dir(&existing).unwrap();
    fs::write(existing.join("keep.md"), "mine").unwrap();
    let (mut harness, _dir) = harness(None);
    harness.run();
    type_into(
        &mut harness,
        "Parent folder",
        scratch.path().to_str().unwrap(),
    );
    type_into(&mut harness, "Vault name", "Taken");
    harness.get_by_label("Create").click();
    harness.run();
    assert_eq!(harness.state().screen_name(), "welcome");
    harness.get_by_label_contains("is not empty");
    assert_eq!(
        fs::read_to_string(existing.join("keep.md")).unwrap(),
        "mine"
    );
    assert_eq!(fs::read_dir(&existing).unwrap().count(), 1);
}

#[test]
fn welcome_should_show_the_full_path_of_each_recent_vault() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness_from(recent_options(&dir, vec![vault.clone()]));
    harness.run();
    harness.get_by_label(&vault.display().to_string());
    assert!(harness.query_by_label("Not found").is_none());
}

const REMOVE_GONE: &str = "Remove gone-vault from recent";

#[test]
fn welcome_should_name_the_vault_on_its_remove_button() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let gone = scratch.path().join("gone-vault");
    let mut harness = harness_from(recent_options(&dir, vec![gone]));
    harness.run();
    harness.get_by_label(REMOVE_GONE);
}

#[test]
fn welcome_should_remove_a_recent_vault_without_touching_the_disk() {
    let scratch = tempfile::tempdir().unwrap();
    let vault = make_vault(scratch.path());
    let dir = tempfile::tempdir().unwrap();
    let mut harness = harness_from(recent_options(&dir, vec![vault.clone()]));
    harness.run();
    harness.get_by_label("Remove my-vault from recent").click();
    harness.run();
    assert!(
        Settings::load(&dir.path().join("app.json"))
            .0
            .recent_vaults
            .is_empty()
    );
    assert!(vault.join("Alpha.md").is_file());
}

/// A welcome harness at text size `zoom` whose window is `size` points; the zoom is saved in the
/// settings because the app applies its saved zoom on the first frame.
fn welcome_at(zoom: f32, size: egui::Vec2) -> (Harness<'static, NeurospaceApp>, TempDir) {
    let dir = tempfile::tempdir().unwrap();
    // Never created: the recent vault is "not found", and no temporary folder is left behind.
    let recent = vec![dir.path().join("gone-vault")];
    let settings = Settings {
        zoom,
        recent_vaults: recent,
        ..Settings::default()
    };
    let settings_path = dir.path().join("app.json");
    settings.save(&settings_path).unwrap();
    let options = AppOptions {
        settings_path,
        state_base: dir.path().join("state"),
        vault: None,
    };
    let mut harness = harness_from(options);
    harness.set_size(size);
    harness.run();
    assert!((harness.ctx.zoom_factor() - zoom).abs() < 1e-4);
    (harness, dir)
}

#[test]
fn welcome_should_fit_without_overlap_at_both_extreme_zooms() {
    for (zoom, size) in [(0.75, vec2(960.0, 640.0)), (2.0, vec2(360.0, 240.0))] {
        let (harness, _dir) = welcome_at(zoom, size);
        let width = harness.ctx.content_rect().width();
        let mut rects = Vec::new();
        for role in [Role::Button, Role::TextInput] {
            rects.extend(harness.query_all_by_role(role).map(|node| {
                let name = node.accesskit_node().label().unwrap_or_default();
                (name, node.rect())
            }));
        }
        assert!(rects.len() >= 8, "{rects:?}");
        for (name, rect) in &rects {
            let inside = rect.left() >= -0.5 && rect.right() <= width + 0.5;
            assert!(inside, "{name} outside {width} at {zoom}: {rects:?}");
        }
        for (i, (a, ra)) in rects.iter().enumerate() {
            for (b, rb) in &rects[i + 1..] {
                let overlap = ra.shrink(0.5).intersects(rb.shrink(0.5));
                assert!(!overlap, "{a} overlaps {b} at {zoom}: {rects:?}");
            }
        }
    }
}

#[test]
fn welcome_should_lay_three_cards_in_a_row_when_wide_and_in_a_column_when_narrow() {
    let heads = ["Open folder", "Create vault", "Join a shared vault"];
    let (wide, _a) = welcome_at(1.0, vec2(1200.0, 800.0));
    let r: Vec<_> = heads.iter().map(|h| wide.get_by_label(h).rect()).collect();
    assert!(
        r[0].left() < r[1].left() && r[1].left() < r[2].left(),
        "{r:?}"
    );
    assert!((r[0].top() - r[2].top()).abs() < 1.0, "{r:?}");
    let (narrow, _b) = welcome_at(1.0, vec2(800.0, 800.0));
    let r: Vec<_> = heads
        .iter()
        .map(|h| narrow.get_by_label(h).rect())
        .collect();
    assert!(r[0].top() < r[1].top() && r[1].top() < r[2].top(), "{r:?}");
    assert!((r[0].left() - r[2].left()).abs() < 1.0, "{r:?}");
}

#[test]
fn welcome_should_show_notices_and_let_them_be_dismissed() {
    let (mut harness, _dir) = harness(None);
    harness.run();
    harness
        .state_mut()
        .post_notice(ns_app::state::Notice::error("Disk full"));
    harness.run();
    harness.get_by_label_contains("Disk full");
    harness.get_by_label("Dismiss").click();
    harness.run();
    assert!(harness.query_by_label_contains("Disk full").is_none());
}

#[test]
fn a_long_notice_should_keep_its_dismiss_button_inside_a_small_window() {
    let (mut harness, _dir, _scratch) = small_zoomed_harness();
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    let long = "x".repeat(300);
    harness
        .state_mut()
        .post_notice(ns_app::state::Notice::error(long));
    harness.run();
    let width = harness.ctx.content_rect().width();
    let dismiss = harness.get_by_label("Dismiss").rect();
    assert!(
        dismiss.right() <= width + 0.5 && dismiss.left() >= 0.0,
        "{dismiss:?}"
    );
    let icon = harness
        .get_by_label(&theme::glyphs::CIRCLE_ALERT.to_string())
        .rect();
    let text = harness.get_by_label_contains("Error: xxx").rect();
    assert!(
        icon.left() >= 0.0 && icon.right() <= text.left() + 1.0,
        "{icon:?} {text:?}"
    );
    assert!(text.right() <= dismiss.left() + 1.0, "{text:?} {dismiss:?}");
}

#[test]
fn welcome_should_centre_the_card_block_and_make_recent_as_wide_as_the_row() {
    let (harness, _dir) = welcome_at(1.0, vec2(1500.0, 900.0));
    let first = harness.get_by_label("Open folder").rect();
    let heading = harness.get_by_label("Recent").rect();
    let remove = harness.get_by_label(REMOVE_GONE).rect();
    // Card padding (24) and outline (1) sit between a card's edge and its content.
    let left = first.left() - 25.0;
    let right = 1500.0 - (remove.right() + 25.0);
    assert!((left - right).abs() < 12.0, "left {left}, right {right}");
    let block = 1200.0 - 2.0 * 16.0;
    let inner = remove.right() - heading.left();
    assert!((inner - (block - 50.0)).abs() < 6.0, "{inner}");
}

/// A destructive dialog button, focused, still shows the 2 pt focus ring.
#[test]
fn a_focused_destructive_dialog_button_should_keep_its_focus_ring() {
    use ns_app::ui::dialogs::{ButtonKind, dialog_button};
    let p = theme::palette(Theme::Light, Material::Mica);
    let mut harness = Harness::builder()
        .with_size([300.0, 120.0])
        .with_context_setup(ns_app::app::prepare_context)
        .build_ui(move |ui| {
            theme::apply(ui.ctx(), Theme::Light, &p);
            dialog_button(ui, &p, ButtonKind::Destructive, "Delete");
        });
    harness.run();
    let button = harness.get_by_label("Delete");
    button.focus();
    harness.run();
    let rect = harness.get_by_label("Delete").rect();
    assert!(focus_ring_around(&harness, rect), "no focus ring");
}

#[test]
fn create_vault_in_the_switcher_should_lead_to_the_welcome_screen() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    harness.get_by_label("Switch vault: my-vault").click();
    harness.run();
    harness.get_by_label("Create vault…").click();
    harness.run();
    assert_eq!(harness.state().screen_name(), "welcome");
}

#[test]
fn create_vault_should_refuse_a_name_that_is_only_reserved_or_punctuation() {
    let scratch = tempfile::tempdir().unwrap();
    let (mut harness, _dir) = harness(None);
    harness.run();
    type_into(
        &mut harness,
        "Parent folder",
        scratch.path().to_str().unwrap(),
    );
    type_into(&mut harness, "Vault name", "CON");
    harness.get_by_label("Create").click();
    harness.run();
    assert_eq!(harness.state().screen_name(), "welcome");
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);
    harness.get_by_label_contains("cannot be used");
}

#[test]
fn info_notice_should_dismiss_after_six_seconds_on_the_injected_clock() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    harness
        .state_mut()
        .post_notice(ns_app::state::Notice::info("All saved"));
    harness.run();
    harness.get_by_label("All saved");
    harness
        .state_mut()
        .advance_clock(std::time::Duration::from_secs(5));
    harness.run();
    harness.get_by_label("All saved");
    harness
        .state_mut()
        .advance_clock(std::time::Duration::from_secs(2));
    harness.run();
    assert!(harness.query_by_label("All saved").is_none());
}

#[test]
fn error_notice_should_persist_until_dismissed_and_info_has_a_dismiss_button() {
    let (mut harness, _dir, _scratch) = open_vault_harness();
    harness
        .state_mut()
        .post_notice(ns_app::state::Notice::error("Disk full"));
    harness.run();
    harness
        .state_mut()
        .advance_clock(std::time::Duration::from_secs(3600));
    harness.run();
    harness.get_by_label_contains("Disk full");
    harness.get_by_label("Dismiss").click();
    harness.run();
    assert!(harness.query_by_label_contains("Disk full").is_none());
    harness
        .state_mut()
        .post_notice(ns_app::state::Notice::info("Copied"));
    harness.run();
    harness.get_by_label("Dismiss").click();
    harness.run();
    assert!(harness.query_by_label("Copied").is_none());
}
