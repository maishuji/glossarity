//! Finds the name of a running program.

use std::fs;
use std::path::Path;

/// Linux cuts the short name of a process at this length.
const SHORT_NAME_LENGTH: usize = 15;

/// Returns the program's name, or an empty text if the process is gone.
/// KDE applications name their catalog after it.
pub fn name(pid: u32) -> String {
    let short = fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
    let executable = fs::read_link(format!("/proc/{pid}/exe")).unwrap_or_default();
    complete(short.trim_end(), &executable)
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
    use super::{complete, name};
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
        assert_eq!(name(u32::MAX), "");
    }
}
