//! Texts in the resources of one `.mui` file: string tables and menus.

use std::collections::HashMap;
use std::path::Path;

use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, Result};

/// Resource types `RT_STRING` and `RT_MENU` in the Windows headers.
const STRING_TABLE: PCWSTR = PCWSTR(6 as *const u16);
const MENU: PCWSTR = PCWSTR(4 as *const u16);

/// Name of a resource: a number, or more rarely a text.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Name {
    Number(u16),
    Text(Vec<u16>),
}

/// Place of a text in a file. It is the same in every language.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    String(u32),
    Command(Name, u32),
    /// Submenus have no number: positions from the top of the menu.
    Submenu(Name, Vec<u32>),
}

/// Reads the string tables, and the menus if asked, of one file.
pub fn read(file: &Path, menus: bool) -> Result<HashMap<Key, String>> {
    let flags = LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE;
    let mut texts = HashMap::new();
    unsafe {
        let module = LoadLibraryExW(&HSTRING::from(file), None, flags)?;
        for name in names(module, STRING_TABLE) {
            if let Name::Number(block) = name
                && let Some(data) = resource(module, block)
            {
                add_strings(block, &data, &mut texts);
            }
        }
        if menus {
            for name in names(module, MENU) {
                add_menu(module, name, &mut texts);
            }
        }
        FreeLibrary(module)?;
    }
    Ok(texts)
}

/// Lists the resources of one type. A file without any gives an empty list.
unsafe fn names(module: HMODULE, kind: PCWSTR) -> Vec<Name> {
    unsafe extern "system" fn add(_: HMODULE, _: PCWSTR, name: PCWSTR, list: isize) -> BOOL {
        let list = unsafe { &mut *(list as *mut Vec<Name>) };
        // Small values are numbers instead of addresses (`IS_INTRESOURCE`).
        list.push(match u16::try_from(name.0 as usize) {
            Ok(number) => Name::Number(number),
            Err(_) => Name::Text(unsafe { name.as_wide() }.to_vec()),
        });
        true.into()
    }
    let mut list: Vec<Name> = Vec::new();
    let _ = unsafe { EnumResourceNamesW(Some(module), kind, Some(add), &raw mut list as isize) };
    list
}

/// Copies one string block out of the module.
unsafe fn resource(module: HMODULE, block: u16) -> Option<Vec<u8>> {
    unsafe {
        let name = PCWSTR(block as usize as *const u16);
        let found = FindResourceW(Some(module), name, STRING_TABLE);
        if found.is_invalid() {
            return None;
        }
        let size = SizeofResource(Some(module), found) as usize;
        let data = LockResource(LoadResource(Some(module), found).ok()?);
        (!data.is_null()).then(|| std::slice::from_raw_parts(data.cast::<u8>(), size).to_vec())
    }
}

/// Block N holds the strings (N - 1) * 16 to (N - 1) * 16 + 15.
fn add_strings(block: u16, data: &[u8], texts: &mut HashMap<Key, String>) {
    let mut units = data.as_chunks().0.iter().map(|&b| u16::from_le_bytes(b));
    for index in 0..16 {
        // Each string is its length, then its UTF-16 text. Unused ones have length 0.
        let Some(length) = units.next() else { break };
        let text: Vec<u16> = units.by_ref().take(length.into()).collect();
        if length > 0 {
            let number = u32::from(block).saturating_sub(1) * 16 + index;
            texts.insert(Key::String(number), String::from_utf16_lossy(&text));
        }
    }
}

unsafe fn add_menu(module: HMODULE, name: Name, texts: &mut HashMap<Key, String>) {
    let text;
    let pointer = match &name {
        Name::Number(number) => PCWSTR(*number as usize as *const u16),
        Name::Text(units) => {
            text = HSTRING::from_wide(units);
            PCWSTR(text.as_ptr())
        }
    };
    unsafe {
        if let Ok(menu) = LoadMenuW(Some(module.into()), pointer) {
            add_entries(menu, &name, &mut Vec::new(), texts);
            let _ = DestroyMenu(menu);
        }
    }
}

unsafe fn add_entries(
    menu: HMENU,
    name: &Name,
    path: &mut Vec<u32>,
    texts: &mut HashMap<Key, String>,
) {
    for position in 0..unsafe { GetMenuItemCount(Some(menu)) }.max(0) as u32 {
        let mut buffer = [0_u16; 512];
        let mut item = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_STRING | MIIM_ID | MIIM_SUBMENU,
            dwTypeData: PWSTR(buffer.as_mut_ptr()),
            cch: buffer.len() as u32,
            ..Default::default()
        };
        if unsafe { GetMenuItemInfoW(menu, position, true, &mut item) }.is_err() {
            continue;
        }
        let text = String::from_utf16_lossy(&buffer[..(item.cch as usize).min(buffer.len())]);
        path.push(position);
        let submenu = !item.hSubMenu.is_invalid();
        if !text.is_empty() {
            let key = if submenu {
                Key::Submenu(name.clone(), path.clone())
            } else {
                Key::Command(name.clone(), item.wID)
            };
            texts.insert(key, text);
        }
        if submenu {
            unsafe { add_entries(item.hSubMenu, name, path, texts) };
        }
        path.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::{Key, add_strings};
    use std::collections::HashMap;

    #[test]
    fn strings_are_numbered_by_block_and_position() {
        // Unused, "Hi", then the end of a damaged block.
        let units = [0_u16, 2, 72, 105];
        let data: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
        let mut texts = HashMap::new();
        add_strings(3, &data, &mut texts);
        assert_eq!(texts, HashMap::from([(Key::String(33), "Hi".to_owned())]));
    }
}
