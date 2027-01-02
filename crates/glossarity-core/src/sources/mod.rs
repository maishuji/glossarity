//! Where meanings come from.

mod catalogs;
mod desktop_entries;

use std::env;
use std::path::PathBuf;

pub use catalogs::Catalogs;
pub use desktop_entries::DesktopEntries;

use crate::Application;

/// Value of `Meaning::fixed_letters` for a label without values.
pub const WHOLE_LABEL: usize = usize::MAX;

/// One occurrence of a label, with its original text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meaning {
    pub text: String,
    /// True when it belongs to the application that shows the label.
    pub own: bool,
    /// Kind of source, so that less certain ones can be told apart.
    pub source: &'static str,
    /// Number of letters that had to match, for a label with values such as
    /// `Open with %s`. [`WHOLE_LABEL`] for the others.
    pub fixed_letters: usize,
}

/// Something that can find meanings for a label.
pub trait Source {
    /// `application` is the program that shows the label. The same
    /// text may be returned several times: frequent meanings rank higher.
    fn look_up(&self, label: &str, application: &Application) -> Vec<Meaning>;
}

/// Directories holding shared data, the user's own first (XDG Base Directory).
pub fn data_directories() -> Vec<PathBuf> {
    let variable = |name| env::var(name).ok().filter(|value| !value.is_empty());
    let user = variable("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| variable("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    let system = variable("XDG_DATA_DIRS").unwrap_or("/usr/local/share:/usr/share".to_owned());
    user.into_iter().chain(env::split_paths(&system)).collect()
}
