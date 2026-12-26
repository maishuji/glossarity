//! Texts compiled into a Rust program as `phf` maps:
//! language -> (file name -> content of the file).
//!
//! In memory, a map holds a slice of (key, value) entries, and strings and
//! slices are an address followed by a length. The addresses are only final once
//! the program is loaded, so the file lists them as relocations: those lead to
//! the tables without knowing where the compiler put them.
//!
//! Rust does not guarantee this layout. Every step is checked, so a change
//! makes tables disappear instead of giving wrong texts.

use std::collections::HashMap;

use object::elf::{R_AARCH64_RELATIVE, R_X86_64_RELATIVE};
use object::read::elf::ElfFile64;
use object::{Architecture, Object, ObjectSegment, RelocationFlags};

/// Contents of the files of each language.
pub type Tables<'a> = HashMap<&'a str, Vec<&'a str>>;

const WORD: u64 = 8;
/// Size of an address with a length.
const SLICE: u64 = 2 * WORD;
/// Where the entries can be in a map, whose fields the compiler may reorder.
const MAP_SIZE: u64 = 5 * WORD;
const MAX_FILES: u64 = 1000;

/// Finds the tables in a 64-bit Linux program or library.
pub fn parse(program: &[u8]) -> Result<Tables<'_>, object::Error> {
    let memory = Memory::load(program)?;
    let mut tables = Tables::new();
    for &address in memory.pointers.keys() {
        let Some(language) = memory.text(address).filter(|text| is_language(text)) else {
            continue;
        };
        let map = memory.pointers.get(&(address + SLICE));
        if let Some(files) = map.and_then(|&map| memory.files(map)) {
            tables.entry(language).or_default().extend(files);
        }
    }
    Ok(tables)
}

fn is_language(text: &str) -> bool {
    (2..=12).contains(&text.len()) && text.chars().all(|c| c.is_ascii_alphabetic() || c == '-')
}

/// The program as it would be laid out in memory.
struct Memory<'a> {
    /// Start address and content.
    segments: Vec<(u64, &'a [u8])>,
    /// Address of each pointer, with the address it points to.
    pointers: HashMap<u64, u64>,
}

impl<'a> Memory<'a> {
    fn load(program: &'a [u8]) -> Result<Self, object::Error> {
        let file: ElfFile64<'a> = ElfFile64::parse(program)?;
        let relative = match file.architecture() {
            Architecture::X86_64 => Some(R_X86_64_RELATIVE),
            Architecture::Aarch64 => Some(R_AARCH64_RELATIVE),
            // Other processors have no known marker: nothing will be found.
            _ => None,
        };
        let segments = file
            .segments()
            .map(|segment| Ok((segment.address(), segment.data()?)))
            .collect::<Result<_, object::Error>>()?;
        let pointers = file
            .dynamic_relocations()
            .into_iter()
            .flatten()
            .filter(|(_, relocation)| {
                matches!(relocation.flags(), RelocationFlags::Elf { r_type } if Some(r_type) == relative)
            })
            .map(|(address, relocation)| (address, relocation.addend() as u64))
            .collect();
        Ok(Self { segments, pointers })
    }

    fn bytes(&self, address: u64, length: u64) -> Option<&'a [u8]> {
        self.segments.iter().find_map(|&(start, data)| {
            let from = usize::try_from(address.checked_sub(start)?).ok()?;
            data.get(from..from.checked_add(usize::try_from(length).ok()?)?)
        })
    }

    /// Reads a slice: the address it points to and its length.
    fn slice(&self, address: u64) -> Option<(u64, u64)> {
        let target = *self.pointers.get(&address)?;
        let length = self.bytes(address.checked_add(WORD)?, WORD)?;
        Some((target, u64::from_le_bytes(length.try_into().ok()?)))
    }

    fn text(&self, address: u64) -> Option<&'a str> {
        let (target, length) = self.slice(address)?;
        std::str::from_utf8(self.bytes(target, length)?).ok()
    }

    /// Reads the values of a map if all its keys and values are texts.
    fn files(&self, map: u64) -> Option<Vec<&'a str>> {
        (0..MAP_SIZE).step_by(WORD as usize).find_map(|field| {
            let (entries, count) = self.slice(map.checked_add(field)?)?;
            if !(1..=MAX_FILES).contains(&count) {
                return None;
            }
            let entry = |index| {
                let key = entries.checked_add(index * 2 * SLICE)?;
                self.text(key)?;
                self.text(key.checked_add(SLICE)?)
            };
            (0..count).map(entry).collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    /// Same fields as `phf::Map`.
    #[repr(C)]
    struct Map<V: 'static> {
        key: u64,
        displacements: &'static [(u32, u32)],
        entries: &'static [(&'static str, V)],
    }

    const fn map<V>(entries: &'static [(&'static str, V)]) -> Map<V> {
        Map {
            key: 42,
            displacements: &[(1, 2)],
            entries,
        }
    }

    static KOREAN: Map<&str> = map(&[("actions", "add = 추가"), ("decks", "deck = 덱")]);
    static TAIWAN: Map<&str> = map(&[("actions", "add = 新增")]);
    #[used]
    static TEXTS: Map<&Map<&str>> = map(&[("ko", &KOREAN), ("zh-TW", &TAIWAN)]);

    /// This test program contains the tables above, laid out by the compiler.
    #[test]
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    fn tables_of_a_real_program_are_found() {
        assert_eq!(TEXTS.key + TEXTS.displacements.len() as u64, 43);
        let program = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        let tables = parse(&program).unwrap();
        assert_eq!(tables["ko"], ["add = 추가", "deck = 덱"]);
        assert_eq!(tables["zh-TW"], ["add = 新增"]);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(parse(b"").is_err());
        assert!(parse(b"not a program").is_err());
    }
}
