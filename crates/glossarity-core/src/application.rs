//! The program that shows a label.

use std::fs;
use std::path::Path;

/// Linux cuts the short name of a process at this length.
const SHORT_NAME_LENGTH: usize = 15;

/// A running program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Application {
    pid: u32,
    name: String,
}

impl Application {
    pub fn new(pid: u32, name: &str) -> Self {
        let name = name.to_owned();
        Self { pid, name }
    }

    /// Finds the name of a process. It is empty if the process is gone.
    pub fn from_pid(pid: u32) -> Self {
        let short = fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
        let executable = fs::read_link(format!("/proc/{pid}/exe")).unwrap_or_default();
        Self::new(pid, &complete(short.trim_end(), &executable))
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// KDE applications name their catalog after it.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Completes a short name that may have been cut. Other names are kept: the
/// executable of a script is its interpreter.
fn complete(short: &str, executable: &Path) -> String {
    let file = executable.file_name().unwrap_or_default().to_string_lossy();
    if short.len() == SHORT_NAME_LENGTH && file.starts_with(short) {
        file.into_owned()
    } else {
        short.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::{Application, complete};
    use std::path::Path;

    #[test]
    fn cut_names_are_completed() {
        let path = Path::new("/usr/bin/partitionmanager");
        assert_eq!(complete("partitionmanage", path), "partitionmanager");
        assert_eq!(
            complete("dolphin", Path::new("/usr/bin/dolphin")),
            "dolphin"
        );
        assert_eq!(complete("anki", Path::new("/usr/bin/python3")), "anki");
        assert_eq!(
            complete("fifteen-letters", Path::new("/usr/bin/python3")),
            "fifteen-letters"
        );
    }

    #[test]
    fn a_missing_process_has_no_name() {
        assert_eq!(Application::from_pid(u32::MAX).name(), "");
    }
}
