//! The entry of the Start menu, for the current user.

use std::io::ErrorKind;
use std::path::PathBuf;

use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::core::{HSTRING, Interface, Result, w};

/// Adds the entry, or replaces it. It opens `glossarity-app`, next to this program.
pub fn add(from: &str, to: &str) -> Result<PathBuf> {
    let program = std::env::current_exe()?.with_file_name("glossarity-app.exe");
    let entry = path()?;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(program.as_path()))?;
        link.SetArguments(&HSTRING::from(format!("--from {from} --to {to}")))?;
        link.SetDescription(w!("Translate the label under the pointer"))?;
        let file: IPersistFile = link.cast()?;
        file.Save(&HSTRING::from(entry.as_path()), true)?;
    }
    Ok(entry)
}

/// Removes the entry, if there is one.
pub fn remove() -> Result<()> {
    match std::fs::remove_file(path()?) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

fn path() -> Result<PathBuf> {
    unsafe {
        let folder = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None)?;
        let path = PathBuf::from(String::from_utf16_lossy(folder.as_wide()));
        CoTaskMemFree(Some(folder.0.cast()));
        Ok(path.join("Glossarity.lnk"))
    }
}
