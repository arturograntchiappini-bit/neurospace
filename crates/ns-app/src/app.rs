//! The application: screens, settings and the glass material.

use std::mem;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{
    CentralPanel, Context, Key, KeyboardShortcut, Modifiers, Rect, Theme, ThemePreference, Ui,
    ViewportCommand, Visuals,
};
use ns_core::Result as CoreResult;
use raw_window_handle::HasWindowHandle;

use crate::log;
use crate::platform;
use crate::state::join_flow;
use crate::state::panels::ViewMode;
use crate::state::sync_panel::SyncControl;
use crate::state::welcome::WelcomeForm;
use crate::state::{
    AUTOSAVE_DELAY, FilesPanel, InspectorCache, Job, NoteAction, NoteDialog, Notice, NoticeBoard,
    Poll, QuickOpen, RELOAD_DEBOUNCE, Reloader, Saved, Settings, ThemeChoice, Workspace,
};
use crate::sync_control::EngineControl;
use crate::sync_host::{ControlFactory, SyncHost};
use crate::ui::editor::{self, EditorState};
use crate::ui::graph_view::{GraphView, StepBudgets};
use crate::ui::logo::Logo;
use crate::ui::menu::{self, MenuOutcome};
use crate::ui::shell::{self, Sidebars, Strip, TopBar, TopBarOutcome};
use crate::ui::theme::{self, Material, Palette};
use crate::ui::top_bar::VaultChoice;
use crate::ui::welcome::{self, WelcomeAction, WelcomeInputs};
use crate::ui::{dialogs, inspector, quick_open, sidebar};

/// One-time setup of a context: fonts, the styles of both themes and the zoom-key rule.
///
/// The application calls it in `new`; a test harness whose context is not the one given to
/// `new` calls it through its context setup.
pub fn prepare_context(ctx: &Context) {
    theme::install_fonts(ctx);
    ctx.options_mut(|options| options.zoom_with_keyboard = false);
    for theme in [Theme::Light, Theme::Dark] {
        // The glass alpha is not part of a style, so every material gives the same result.
        theme::apply(ctx, theme, &theme::palette(theme, Material::Opaque));
    }
}

/// How the application starts.
#[derive(Clone, Debug)]
pub struct AppOptions {
    /// Where `app.json` lives.
    pub settings_path: PathBuf,
    /// Base directory of sync state: the sync engine keeps each vault's state under it.
    pub state_base: PathBuf,
    /// The vault named on the command line, if any.
    pub vault: Option<PathBuf>,
}

/// What the opening job returns: the workspace and the watcher that follows its folder.
type Opened = CoreResult<(Workspace, CoreResult<Reloader>)>;

enum Screen {
    Welcome,
    Opening {
        path: PathBuf,
        job: Job<Opened>,
        /// The ticket to join with once the new vault is open.
        join: Option<String>,
    },
    Vault(Box<Workspace>),
}

/// What the open vault's panels remember between frames.
#[derive(Default)]
struct VaultView {
    sidebars: Sidebars,
    files: FilesPanel,
    inspector: InspectorCache,
    dialog: Option<NoteDialog>,
    editor: EditorState,
    quick_open: Option<QuickOpen>,
    graph: bool,
    graph_view: GraphView,
    reloader: Option<Reloader>,
    window_focused: bool,
}

/// The whole application state behind the window.
pub struct NeurospaceApp {
    ctx: Context,
    settings: Settings,
    settings_path: PathBuf,
    state_base: PathBuf,
    screen: Screen,
    welcome: WelcomeForm,
    /// `app.json` could not be read at start: it is left alone until a vault is opened or a
    /// setting changes, and either one rewrites it.
    settings_unusable: bool,
    logo: Logo,
    notices: NoticeBoard,
    view: VaultView,
    mica_available: bool,
    mica_key: Option<(bool, bool)>,
    close_warning: Option<String>,
    sync: SyncHost,
    /// Added to the real time notices and the reloader see; only tests move it.
    clock_skew: Duration,
}

/// The engine control of a vault: built on the opening thread, never on the UI thread.
fn engine_factory(state_base: PathBuf) -> ControlFactory {
    Arc::new(move |root| {
        let control = EngineControl::new(root, &state_base).map_err(|error| error.to_string())?;
        Ok(Box::new(control) as Box<dyn SyncControl>)
    })
}

impl NeurospaceApp {
    /// Loads the settings and starts opening `options.vault` or else the last vault.
    pub fn new(ctx: &Context, options: AppOptions) -> NeurospaceApp {
        let factory = engine_factory(options.state_base.clone());
        Self::with_factory(ctx, options, factory)
    }

    /// Like `new`, but the first vault opened gets `control` instead of the real sync engine.
    /// For tests, which never start the engine or touch the network.
    pub fn with_sync_control(
        ctx: &Context,
        options: AppOptions,
        control: Box<dyn SyncControl>,
    ) -> NeurospaceApp {
        let slot = Mutex::new(Some(control));
        let factory: ControlFactory = Arc::new(move |_| {
            let taken = slot.lock().ok().and_then(|mut slot| slot.take());
            taken.ok_or_else(|| "this test gave sync control to one vault only".to_owned())
        });
        Self::with_factory(ctx, options, factory)
    }

    fn with_factory(ctx: &Context, options: AppOptions, factory: ControlFactory) -> NeurospaceApp {
        prepare_context(ctx);
        let (settings, notice) = load_settings(&options.settings_path);
        let start = options.vault.or_else(|| settings.last_vault.clone());
        let mut app = NeurospaceApp {
            ctx: ctx.clone(),
            settings,
            settings_path: options.settings_path,
            state_base: options.state_base,
            screen: Screen::Welcome,
            welcome: WelcomeForm::default(),
            settings_unusable: notice.is_some(),
            logo: Logo::default(),
            notices: NoticeBoard::default(),
            view: VaultView::default(),
            mica_available: false,
            mica_key: None,
            close_warning: None,
            sync: SyncHost::new(factory),
            clock_skew: Duration::ZERO,
        };
        app.welcome.notice = notice;
        app.sync_context(ctx);
        if let Some(path) = start {
            app.open_vault(path);
        }
        app
    }

    /// The time the app works by: the real clock plus the skew a test set.
    fn now(&self) -> Instant {
        Instant::now() + self.clock_skew
    }

    /// Moves the app's clock forward, so a test can pass the six seconds of an informational
    /// notice without sleeping.
    pub fn advance_clock(&mut self, by: Duration) {
        self.clock_skew += by;
    }

    /// Shows `notice` as if the app had posted it. Used by tests.
    pub fn post_notice(&mut self, notice: Notice) {
        self.notices.post(notice, self.now());
    }

    /// The material behind the glass panels (spec 9.6).
    pub fn material(&self) -> Material {
        if self.settings.reduce_transparency {
            Material::Opaque
        } else if self.mica_available {
            Material::Mica
        } else {
            Material::Simulated
        }
    }

    /// Records whether the system accepted the Mica backdrop.
    pub fn set_material_available(&mut self, available: bool) {
        self.mica_available = available;
        self.ctx.request_repaint();
    }

    /// Whether «Reduce transparency» is on.
    pub fn reduce_transparency(&self) -> bool {
        self.settings.reduce_transparency
    }

    /// Brings the window material in step with the theme and the transparency setting.
    ///
    /// Does nothing unless one of them changed since the last call.
    pub fn sync_material(&mut self, window: &impl HasWindowHandle, theme: Theme) {
        let dark = theme == Theme::Dark;
        if !self.material_update_due(dark) {
            return;
        }
        if self.reduce_transparency() {
            platform::clear_mica(window);
        } else {
            self.set_material_available(platform::apply_mica(window, dark));
        }
    }

    /// True once per change of the theme or the transparency setting; remembers them.
    pub fn material_update_due(&mut self, dark: bool) -> bool {
        let key = Some((dark, self.settings.reduce_transparency));
        let due = self.mica_key != key;
        self.mica_key = key;
        due
    }

    /// Which screen is showing: `"welcome"`, `"opening"` or `"vault"`. Used by tests.
    pub fn screen_name(&self) -> &'static str {
        match self.screen {
            Screen::Welcome => "welcome",
            Screen::Opening { .. } => "opening",
            Screen::Vault(_) => "vault",
        }
    }

    /// The open vault, if any. Used by tests.
    pub fn workspace(&self) -> Option<&Workspace> {
        match &self.screen {
            Screen::Vault(workspace) => Some(workspace),
            _ => None,
        }
    }

    /// Whether the open note is shown rendered instead of in the editor. Used by tests.
    pub fn is_previewing(&self) -> bool {
        self.view.editor.preview
    }

    /// Whether the graph view replaces the note in the centre pane.
    pub fn graph_shown(&self) -> bool {
        self.view.graph
    }

    /// Whether the graph layout has come to rest. Used by tests.
    pub fn graph_settled(&self) -> bool {
        self.view.graph_view.is_settled()
    }

    /// Replaces the per-frame time limits of the graph layout. Used by tests.
    pub fn set_graph_step_budgets(&mut self, budgets: StepBudgets) {
        self.view.graph_view.set_step_budgets(budgets);
    }

    /// Replaces the longest time the graph layout keeps animating after a wake. Used by tests.
    pub fn set_graph_wake_cap(&mut self, cap: Duration) {
        self.view.graph_view.set_wake_cap(cap);
    }

    /// The area the graph was drawn in last frame. Used by tests.
    pub fn graph_pane_rect(&self) -> Option<Rect> {
        self.view.graph_view.pane_rect()
    }

    /// Where the graph drew node `id` last frame. Used by tests.
    pub fn graph_node_rect(&self, id: &str) -> Option<Rect> {
        self.view.graph_view.node_rect(id)
    }

    /// Fills the join card, as typing would. Used by tests.
    pub fn set_join_fields(&mut self, input: &str, parent: &Path) {
        self.welcome.join.input = input.to_owned();
        self.welcome.join.parent = parent.display().to_string();
    }

    /// The error the join card shows, if any. Used by tests.
    pub fn join_error(&self) -> Option<&str> {
        self.welcome.join.error.as_deref()
    }

    /// The error the welcome screen shows, if any. Used by tests.
    pub fn welcome_error(&self) -> Option<&str> {
        self.welcome.error.as_deref()
    }

    /// Draws one frame: everything that needs no `eframe::Frame`.
    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.sync_context(&ctx);
        let palette = theme::palette(ctx.theme(), self.material());
        if self.material() != Material::Mica {
            theme::paint_backdrop(&ctx, &palette);
        }
        if menu::handle_zoom_keys(&ctx, &mut self.settings) {
            self.save_settings();
        }
        if ctx.input(|input| input.viewport().close_requested()) {
            self.handle_close_request(&ctx);
        }
        self.poll_opening();
        self.sync.poll(&ctx);
        if matches!(self.screen, Screen::Vault(_)) {
            self.handle_note_keys(&ctx);
        }
        match &self.screen {
            Screen::Welcome => self.show_welcome(ui, &palette),
            Screen::Opening { .. } => show_opening(ui),
            Screen::Vault(_) => self.show_vault(ui, &palette),
        }
    }

    /// Pushes the theme choice and the text size to `ctx`.
    fn sync_context(&self, ctx: &Context) {
        ctx.set_theme(theme_preference(self.settings.theme));
        if ctx.zoom_factor() != self.settings.zoom {
            ctx.set_zoom_factor(self.settings.zoom);
        }
    }

    /// Writes `app.json` after a change the user made.
    fn save_settings(&mut self) {
        self.settings_unusable = false;
        if let Err(error) = self.settings.save(&self.settings_path) {
            log::record(&format!("could not save settings: {error}"));
            let notice = Notice::error(format!("Could not save settings: {error}"));
            self.notices.post(notice, self.now());
        }
    }

    fn open_vault(&mut self, path: PathBuf) {
        self.open_vault_and_join(path, None);
    }

    /// Opens `path`; with a ticket, the sync engine joins its group once the vault is open.
    /// `pub` for tests.
    pub fn open_vault_and_join(&mut self, path: PathBuf, ticket: Option<String>) {
        let path = std::path::absolute(&path).unwrap_or(path);
        self.welcome.cancel_picker();
        self.welcome.create.cancel_picker();
        self.welcome.join.cancel();
        let (root, ctx) = (path.clone(), self.ctx.clone());
        let wake = ctx.clone();
        let job = Job::spawn(
            move || {
                // Watching starts before the index is built: a change made during the build
                // then triggers the normal debounced rebuild.
                let reloader = Reloader::start(&root, move || wake.request_repaint());
                Ok((Workspace::open(&root)?, reloader))
            },
            move || ctx.request_repaint(),
        );
        self.sync.switch_to(&path, &self.ctx);
        self.screen = Screen::Opening {
            path,
            job,
            join: ticket,
        };
    }

    fn poll_opening(&mut self) {
        let Screen::Opening { path, job, join } = &mut self.screen else {
            return;
        };
        let path = path.clone();
        match job.poll() {
            Poll::Running => {}
            Poll::Ready(Ok((workspace, reloader))) => {
                let join = join.take();
                self.finish_opening(path, workspace, reloader);
                if let Some(ticket) = join {
                    self.sync.join(ticket);
                }
            }
            Poll::Ready(Err(error)) => {
                let joined = join.is_some();
                self.fail_opening(path, &error.to_string(), joined);
            }
            Poll::Lost => {
                let joined = join.is_some();
                self.fail_opening(path, "the opening stopped unexpectedly", joined);
            }
        }
    }

    fn finish_opening(
        &mut self,
        path: PathBuf,
        workspace: Workspace,
        reloader: CoreResult<Reloader>,
    ) {
        self.welcome = WelcomeForm::default();
        self.view = VaultView {
            sidebars: self.view.sidebars,
            reloader: self.keep_reloader(reloader),
            ..VaultView::default()
        };
        log::record(&format!("vault opened: {}", path.display()));
        self.settings.last_vault = Some(path.clone());
        self.settings.remember_vault(path);
        self.save_settings();
        self.screen = Screen::Vault(Box::new(workspace));
    }

    /// Keeps the folder watcher; without one the vault stays usable.
    fn keep_reloader(&mut self, reloader: CoreResult<Reloader>) -> Option<Reloader> {
        match reloader {
            Ok(reloader) => Some(reloader),
            Err(error) => {
                let notice = Notice::error(format!(
                    "Could not watch the vault folder: {error}. \
                     External changes will not appear until you reopen the vault"
                ));
                self.notices.post(notice, self.now());
                None
            }
        }
    }

    /// A vault made for a join leaves no empty folder behind and reports the failure on the join
    /// card. There is no Retry: a code is already spent by then, and `JoinForm::poll_job` has
    /// already cleared the pasted ticket from the join field. `pub` for tests.
    pub fn fail_opening(&mut self, path: PathBuf, reason: &str, joined: bool) {
        log::record(&format!(
            "could not open the vault {}: {reason}",
            path.display()
        ));
        self.welcome.forget_missing();
        if joined {
            join_flow::remove_empty_folder(&path);
            let message = format!("Could not open the new vault: {reason}");
            self.welcome.join.error = Some(message);
        } else {
            self.welcome.failed = Some(path);
            self.welcome.error = Some(format!("Could not open the vault: {reason}"));
        }
        self.sync.stop_for_leaving();
        self.screen = Screen::Welcome;
    }

    fn start_join(&mut self) {
        let wake = self.ctx.clone();
        let base = self.state_base.clone();
        let wake = move || wake.request_repaint();
        self.welcome.join.start(base, wake);
    }

    fn show_welcome(&mut self, ui: &mut Ui, palette: &Palette) {
        if let Some(prepared) = self.welcome.join.poll() {
            self.open_vault_and_join(prepared.vault, Some(prepared.ticket));
            show_opening(ui);
            return;
        }
        let now = self.now();
        shell::notice_strip(ui, palette, &mut self.notices, now);
        let recent = &self.settings.recent_vaults;
        match welcome::show(
            ui,
            palette,
            &mut self.welcome,
            WelcomeInputs {
                logo: &self.logo,
                recent,
            },
        ) {
            Some(WelcomeAction::Open(path)) => self.open_vault(path),
            Some(WelcomeAction::Join) => self.start_join(),
            Some(WelcomeAction::Forget(path)) => {
                self.settings.forget_vault(&path);
                self.save_settings();
            }
            None => {}
        }
    }

    fn show_vault(&mut self, ui: &mut Ui, palette: &Palette) {
        self.tick_vault(ui.ctx());
        let (name, now) = (self.vault_name(), self.now());
        let Screen::Vault(workspace) = &mut self.screen else {
            return;
        };
        let bar = TopBar {
            vault: (&name, workspace.vault().root()),
            sidebars: &mut self.view.sidebars,
            settings: &mut self.settings,
            mode: ViewMode::current(self.view.editor.preview, self.view.graph),
            sync: &self.sync.panel.pill(),
        };
        let bar_outcome = shell::top_bar(ui, palette, bar);
        shell::status_strip(ui, palette, &mut self.notices, Strip { workspace, now });
        let side = show_panels(ui, palette, workspace, &mut self.view);
        let centre = shell::document_area(ui, palette, |ui| {
            show_centre(ui, palette, workspace, &mut self.view)
        });
        let created = dialogs::show(ui.ctx(), palette, &mut self.view.dialog, workspace);
        self.view.graph &= !created;
        let found = quick_open::show(ui.ctx(), palette, &mut self.view.quick_open, workspace);
        let from_graph = self.view.graph && side.is_none() && centre.is_some();
        self.show_sync_window(ui.ctx(), palette);
        self.run_action(side.or(centre).or(found), from_graph);
        self.schedule_autosave(ui.ctx());
        self.apply_bar(bar_outcome);
        self.post_workspace_notices();
    }

    /// Shows what the workspace did on its own (text moved to a conflict note); returns the texts.
    fn post_workspace_notices(&mut self) -> Vec<String> {
        let now = self.now();
        let Screen::Vault(workspace) = &mut self.screen else {
            return Vec::new();
        };
        let mut texts = Vec::new();
        for notice in workspace.take_notices() {
            texts.push(notice.text.clone());
            self.notices.post(notice, now);
        }
        texts
    }

    /// Opens the sync window when `opened` and draws it while it is open.
    fn show_sync_window(&mut self, ctx: &Context, palette: &Palette) {
        let motion = self.settings.reduce_motion;
        self.sync.show_window(ctx, palette, motion);
    }

    /// Runs what the user asked for and reports a failure. Opening a note ends the graph view;
    /// a click on a graph node also puts the note in edit mode.
    fn run_action(&mut self, action: Option<NoteAction>, from_graph: bool) {
        let (Some(action), Screen::Vault(workspace)) = (action, &mut self.screen) else {
            return;
        };
        let leaves_graph = self.view.graph && action.navigates();
        let notice = action.run(workspace, &mut self.view.dialog);
        if leaves_graph && notice.is_none() {
            self.view.graph = false;
            self.view.editor.preview &= !from_graph;
        }
        if let Some(notice) = notice {
            self.notices.post(notice, self.now());
        }
    }

    /// Saves when the autosave delay has passed or the window lost focus; follows the folder;
    /// hands the motion setting to the graph.
    fn tick_vault(&mut self, ctx: &Context) {
        let now = self.now();
        let reduce_motion = self.settings.reduce_motion;
        self.view.graph_view.set_reduce_motion(reduce_motion);
        let focused = ctx.input(|input| input.focused);
        let lost_focus = mem::replace(&mut self.view.window_focused, focused) && !focused;
        let due = self.workspace().is_some_and(|w| w.autosave_due(now));
        if lost_focus || due {
            self.save_open_note();
        }
        self.tick_reloader(ctx, now);
    }

    /// Applies a finished rebuild and wakes the UI when the debounce of a pending change ends.
    fn tick_reloader(&mut self, ctx: &Context, now: Instant) {
        let (Screen::Vault(workspace), Some(reloader)) =
            (&mut self.screen, self.view.reloader.as_mut())
        else {
            return;
        };
        for notice in reloader.tick(workspace, now) {
            self.notices.post(notice, now);
        }
        if let Some(wait) = reloader.next_tick_in(now) {
            ctx.request_repaint_after(wait);
        }
    }

    /// Asks for a frame when the delay of a pending autosave has passed.
    fn schedule_autosave(&self, ctx: &Context) {
        let open = self.workspace().and_then(Workspace::open_note);
        if open.is_some_and(|open| open.is_dirty() && !open.autosave_paused) {
            ctx.request_repaint_after(AUTOSAVE_DELAY);
        }
    }

    /// Saves the open note. Nothing is written when the file changed under it: the reloader is
    /// told to look at the folder and the user is told why. True when nothing unsaved remains.
    fn save_open_note(&mut self) -> bool {
        let now = self.now();
        let Screen::Vault(workspace) = &mut self.screen else {
            return true;
        };
        let path = workspace.open_note().map(|open| open.path.to_string());
        let path = path.unwrap_or_default();
        match workspace.save() {
            Ok(Saved::Nothing | Saved::Written) => true,
            Ok(Saved::ChangedOnDisk) => {
                let reloading = self.view.reloader.is_some();
                if let Some(reloader) = self.view.reloader.as_mut() {
                    reloader.mark_changed(now);
                    self.ctx.request_repaint_after(RELOAD_DEBOUNCE);
                }
                self.notices
                    .post(Notice::changed_on_disk(&path, reloading), now);
                false
            }
            Err(error) => {
                let text = format!("Could not save {path}: {error}");
                self.notices.post(Notice::error(text), now);
                false
            }
        }
    }

    /// The window is closing: save, or keep what cannot be saved in a conflict note. If neither
    /// works the close is cancelled and says so; asking again while that notice shows quits, after
    /// writing the text to a recovery file as a last resort.
    fn handle_close_request(&mut self, ctx: &Context) {
        let now = self.now();
        let warned = self.close_warning.take();
        let shown = self.notices.current(now).map(|notice| &notice.text);
        if warned.as_ref().is_some_and(|text| Some(text) == shown) {
            if self.save_for_close().is_err() {
                self.write_recovered_text();
            }
            return;
        }
        if let Err(text) = self.save_for_close() {
            let text =
                format!("{text}. Close again to quit; your text is then saved to a recovery file");
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.notices.post(Notice::error(text.clone()), now);
            self.close_warning = Some(text);
        }
    }

    /// The steps that quitting and opening another vault share: the open note is saved (or kept
    /// in a conflict note), then the settings. Err says why the note could not be kept.
    fn flush(&mut self) -> Result<(), String> {
        let note = self.save_for_close();
        // An unreadable app.json is not replaced by defaults the user never chose.
        if !self.settings_unusable {
            self.save_settings();
        }
        note
    }

    fn save_for_close(&mut self) -> Result<(), String> {
        let Screen::Vault(workspace) = &mut self.screen else {
            return Ok(());
        };
        let path = workspace.open_note().map(|open| open.path.to_string());
        let saved = workspace.save_or_keep().map_err(|error| {
            let path = path.unwrap_or_default();
            format!("Could not save {path}: {error}")
        });
        // Leaving and closing may leave nothing on screen to show where the text went.
        for text in self.post_workspace_notices() {
            log::record(&text);
        }
        saved
    }

    /// Last resort of a close that could neither save nor keep the text: a file in the state
    /// folder. Nothing is drawn any more, so the outcome goes to stderr.
    fn write_recovered_text(&self) {
        let Screen::Vault(workspace) = &self.screen else {
            return;
        };
        match workspace.write_recovered(&self.state_base) {
            None => {}
            Some(Ok(path)) => log::record(&format!(
                "your unsaved text was written to {}",
                path.display()
            )),
            Some(Err(error)) => {
                log::record(&format!("your unsaved text could not be kept: {error}"));
            }
        }
    }

    fn apply_bar(&mut self, outcome: TopBarOutcome) {
        if outcome.new_note {
            self.open_new_note_dialog();
        }
        if outcome.quick_open {
            self.open_quick_open();
        }
        self.show_view(outcome.set_view);
        self.sync.window_open |= outcome.open_sync;
        self.apply_menu(outcome.menu);
        self.apply_vault_choice(outcome.vault);
    }

    /// Shows `mode` if one was chosen; Preview and Edit also leave the graph.
    fn show_view(&mut self, mode: Option<ViewMode>) {
        let Some(mode) = mode else {
            return;
        };
        self.view.graph = mode == ViewMode::Graph;
        if mode != ViewMode::Graph {
            self.view.editor.preview = mode == ViewMode::Preview;
        }
    }

    fn apply_vault_choice(&mut self, choice: Option<VaultChoice>) {
        match choice {
            Some(VaultChoice::Recent(path)) => {
                if self.flush_for_leaving() {
                    self.open_vault(path);
                }
            }
            Some(VaultChoice::Another) => self.leave_vault(),
            None => {}
        }
    }

    fn open_new_note_dialog(&mut self) {
        if self.view.dialog.is_none() && self.view.quick_open.is_none() {
            self.view.dialog = Some(NoteDialog::new_note(None));
        }
    }

    fn open_quick_open(&mut self) {
        if self.view.dialog.is_none() && self.view.quick_open.is_none() {
            self.view.quick_open = Some(QuickOpen::default());
        }
    }

    /// The shortcuts of spec 9.3, taken before the editor can see them. A popup in front keeps
    /// them to itself.
    fn handle_note_keys(&mut self, ctx: &Context) {
        let popup = self.view.dialog.is_some() || self.view.quick_open.is_some();
        if popup || self.sync.window_open {
            return;
        }
        if pressed(ctx, Key::N) {
            self.open_new_note_dialog();
        }
        if pressed(ctx, Key::O) {
            self.open_quick_open();
        }
        self.view.editor.preview ^= pressed(ctx, Key::E);
        self.view.graph ^= pressed(ctx, Key::G);
        self.view.sidebars.right ^=
            pressed_with(ctx, Modifiers::COMMAND | Modifiers::SHIFT, Key::L);
        if pressed(ctx, Key::F) {
            self.view.sidebars.left = true;
            ctx.memory_mut(|memory| memory.request_focus(sidebar::search_field_id()));
        }
    }

    fn vault_name(&self) -> String {
        let root = self.workspace().map_or(Path::new(""), |w| w.vault().root());
        let name = root.file_name().unwrap_or(root.as_os_str());
        name.to_string_lossy().into_owned()
    }

    fn apply_menu(&mut self, outcome: MenuOutcome) {
        if outcome.settings_changed {
            self.save_settings();
        }
    }

    /// Saves the open note and the settings before leaving the vault; false (with a notice) when
    /// the text could not be kept.
    fn flush_for_leaving(&mut self) -> bool {
        let Err(text) = self.flush() else {
            return true;
        };
        self.notices.post(Notice::error(text), self.now());
        false
    }

    /// Closes the vault (after the shared shutdown steps) and returns to the welcome screen.
    /// The engine is asked to stop without waiting: the UI thread never blocks on it.
    fn leave_vault(&mut self) {
        if !self.flush_for_leaving() {
            return;
        }
        self.screen = Screen::Welcome;
        self.view.reloader = None;
        self.sync.stop_for_leaving();
    }
}

fn pressed(ctx: &Context, key: Key) -> bool {
    pressed_with(ctx, Modifiers::COMMAND, key)
}

fn pressed_with(ctx: &Context, modifiers: Modifiers, key: Key) -> bool {
    let shortcut = KeyboardShortcut::new(modifiers, key);
    ctx.input_mut(|input| input.consume_shortcut(&shortcut))
}

/// Draws both side panels; returns what the user asked for in either.
fn show_panels(
    ui: &mut Ui,
    palette: &Palette,
    workspace: &Workspace,
    view: &mut VaultView,
) -> Option<NoteAction> {
    let VaultView {
        sidebars,
        files,
        inspector: links,
        ..
    } = view;
    let left = shell::left_panel(ui, palette, &mut sidebars.left, |ui| {
        sidebar::show(ui, palette, workspace, files)
    });
    let right = shell::right_panel(ui, palette, &mut sidebars.right, |ui| {
        inspector::show(ui, palette, workspace, links)
    });
    left.flatten().or(right.flatten())
}

/// Draws the graph or the note in the document area; returns the note the user asked for.
fn show_centre(
    ui: &mut Ui,
    palette: &Palette,
    workspace: &mut Workspace,
    view: &mut VaultView,
) -> Option<NoteAction> {
    if !view.graph {
        return editor::show(ui, palette, workspace, &mut view.editor);
    }
    let outcome = view.graph_view.show(ui, palette, workspace);
    if outcome.list_view {
        view.quick_open.get_or_insert_with(QuickOpen::default);
    }
    outcome.action
}

fn show_opening(ui: &mut Ui) {
    CentralPanel::no_frame().show(ui, |ui| {
        ui.centered_and_justified(|ui| ui.label("Opening the vault…"));
    });
}

fn theme_preference(choice: ThemeChoice) -> ThemePreference {
    match choice {
        ThemeChoice::System => ThemePreference::System,
        ThemeChoice::Light => ThemePreference::Light,
        ThemeChoice::Dark => ThemePreference::Dark,
    }
}

/// Loads `app.json`; when it is unusable the reason goes to the log and the user gets a notice.
fn load_settings(path: &Path) -> (Settings, Option<String>) {
    let (settings, unusable) = Settings::load(path);
    let Some(reason) = unusable else {
        return (settings, None);
    };
    log::record(&format!(
        "app.json is not usable, starting afresh: {reason}"
    ));
    let notice = format!(
        "Your saved settings could not be read ({reason}); defaults are in use. \
         The file is rewritten with the defaults as soon as you open a vault or change a setting."
    );
    (settings, Some(notice))
}

impl eframe::App for NeurospaceApp {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.sync_material(&*frame, ui.ctx().theme());
        self.show(ui);
    }

    /// The window is closing: the shared shutdown steps, then the engine is stopped and waited
    /// for. Nothing is drawn any more, so a failure goes to stderr.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Err(text) = self.flush() {
            log::record(&text);
            self.write_recovered_text();
        }
        self.sync.shut_down();
    }

    fn clear_color(&self, visuals: &Visuals) -> [f32; 4] {
        if self.material() == Material::Mica {
            return [0.0; 4];
        }
        let theme = if visuals.dark_mode {
            Theme::Dark
        } else {
            Theme::Light
        };
        let top = theme::palette(theme, self.material()).backdrop_top;
        top.to_color32().to_normalized_gamma_f32()
    }
}
