//! Shared helpers of the UI tests: a headless harness over temporary settings and state.

use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{Context, Rect, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ns_app::app::{AppOptions, NeurospaceApp, prepare_context};
use tempfile::TempDir;

const POLL_INTERVAL: Duration = Duration::from_millis(20);
const DEADLINE: Duration = Duration::from_secs(10);

/// A harness over `options`; the caller keeps the temporary directories alive.
pub fn harness_from(options: AppOptions) -> Harness<'static, NeurospaceApp> {
    harness_for(NeurospaceApp::new(&Context::default(), options))
}

/// A harness that shows `app`.
pub fn harness_for(app: NeurospaceApp) -> Harness<'static, NeurospaceApp> {
    // The app prepared its own context when it was made; the harness renders with another one.
    Harness::builder()
        .with_size([1200.0, 800.0])
        .with_context_setup(prepare_context)
        .build_ui_state(|ui, app: &mut NeurospaceApp| app.show(ui), app)
}

/// A harness with temporary settings and state base, optionally starting on `vault`.
pub fn harness(vault: Option<&Path>) -> (Harness<'static, NeurospaceApp>, TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let options = AppOptions {
        settings_path: dir.path().join("app.json"),
        state_base: dir.path().join("state"),
        vault: vault.map(Path::to_path_buf),
    };
    (harness_from(options), dir)
}

/// Steps the harness every 20 ms until `done` holds; fails after 10 s naming `what`.
pub fn run_until(
    harness: &mut Harness<NeurospaceApp>,
    what: &str,
    done: impl Fn(&NeurospaceApp) -> bool,
) {
    let deadline = Instant::now() + DEADLINE;
    loop {
        harness.step();
        if done(harness.state()) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(POLL_INTERVAL);
    }
}

/// Name and rectangle of every top bar button, left to right.
pub fn bar_rects(harness: &Harness<NeurospaceApp>) -> Vec<(String, Rect)> {
    let mut rects: Vec<_> = harness
        .query_all_by_role(Role::Button)
        .filter(|node| node.rect().center().y < 48.0)
        .map(|node| {
            let name = node.accesskit_node().label().unwrap_or_default();
            (name, node.rect())
        })
        .collect();
    rects.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
    rects
}

/// Fails unless every top bar button is inside the window and none overlaps its neighbour.
pub fn assert_top_bar_fits(harness: &Harness<NeurospaceApp>) {
    let width = harness.ctx.content_rect().width();
    let rects = bar_rects(harness);
    assert!(rects.len() >= 8, "{rects:?}");
    for (name, rect) in &rects {
        let inside = rect.left() >= 0.0 && rect.right() <= width;
        assert!(inside, "{name} outside {width}: {rects:?}");
    }
    for pair in rects.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let apart = a.1.right() <= b.1.left() + 0.5;
        assert!(apart, "{} overlaps {}: {rects:?}", a.0, b.0);
    }
}

/// Steps until the node labelled `label` has the same rect in two frames in a row.
///
/// The top bar's right-aligned cluster is laid out one frame late after a label changes, so a
/// pointer action aimed at the rect read right then can miss; frames, not time, settle it.
pub fn settle(harness: &mut Harness<NeurospaceApp>, label: &str) {
    let mut last = harness.get_by_label(label).rect();
    for _ in 0..50 {
        harness.step();
        let now = harness.get_by_label(label).rect();
        if now == last {
            return;
        }
        last = now;
    }
    panic!("{label:?} never settled: {last:?}");
}
