//! The program that shows a label.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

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

    /// Finds a library or data file that the program is using, by the start of
    /// its file name. This gives the right version wherever it is installed.
    pub fn mapped_file(&self, start: &str) -> io::Result<PathBuf> {
        let maps = fs::read_to_string(format!("/proc/{}/maps", self.pid))?;
        let path = find_file(&maps, start).ok_or(io::ErrorKind::NotFound)?;
        // Programs in a container, such as Flatpak, see other directories.
        Ok(PathBuf::from(format!("/proc/{}/root{path}", self.pid)))
    }
}

/// Finds a file in the content of `/proc/PID/maps`, where the path comes last.
fn find_file<'a>(maps: &'a str, start: &str) -> Option<&'a str> {
    let paths = maps
        .lines()
        .filter_map(|line| Some(&line[line.find('/')?..]));
    let mut names = paths.filter_map(|path| Some((path, path.rsplit('/').next()?)));
    names
        .find(|(_, name)| name.starts_with(start))
        .map(|(path, _)| path)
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
    use super::{Application, complete, find_file};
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
    fn mapped_files_are_found_by_name() {
        let maps = "\
7f62d9000000-7f62d9001000 rw-p 00000000 00:00 0
7f62da600000-7f62db187000 r--p 00000000 103:06 3064306   /opt/my apps/anki/_rsbridge.so
7ffc1f9e8000-7ffc1fa09000 rw-p 00000000 00:00 0          [stack]
";
        let path = Some("/opt/my apps/anki/_rsbridge.so");
        assert_eq!(find_file(maps, "_rsbridge"), path);
        assert_eq!(find_file(maps, "anki"), None);
    }

    #[test]
    fn a_missing_process_has_no_name() {
        assert_eq!(Application::from_pid(u32::MAX).name(), "");
    }
}
