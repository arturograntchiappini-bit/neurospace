//! Application behaviour with no dependency on any UI crate.

pub mod graph_layout;
pub mod graph_viewport;
pub mod jobs;
pub mod join_flow;
pub mod markup;
pub mod notice;
pub mod panels;
pub mod quick_open;
pub mod reload;
pub mod settings;
pub mod sync_panel;
#[cfg(test)]
mod test_support;
pub mod tree;
pub mod tree_rows;
pub mod welcome;
pub mod workspace;

pub use jobs::{Job, Poll};
pub use notice::{INFO_NOTICE_TTL, Notice, NoticeBoard, NoticeKind};
pub use panels::{
    DialogKind, FilesPanel, InspectorCache, InspectorData, MAX_IGNORED_LISTED, NoteAction,
    NoteDialog, SEARCH_DEBOUNCE, SearchBox, Section, counted, ignore_reason_text, ignored_lines,
};
pub use quick_open::{QUICK_OPEN_SHOWN, QuickOpen};
pub use reload::{RELOAD_DEBOUNCE, Reloader};
pub use settings::{Settings, ThemeChoice};
pub use tree::{Folder, build_tree};
pub use workspace::{AUTOSAVE_DELAY, ApplyOutcome, OpenNote, QUICK_OPEN_LIMIT, Saved, Workspace};
