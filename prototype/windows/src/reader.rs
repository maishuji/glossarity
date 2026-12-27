//! Reads the label at a point of the screen through UI Automation.

use windows::Win32::Foundation::{CloseHandle, POINT};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::core::{PWSTR, Result};

/// Most children to visit. A folder can show thousands of files.
const MAX_CHILDREN: usize = 200;

#[derive(Clone, Debug)]
pub struct Element {
    pub name: String,
    pub kind: String,
    pub pid: u32,
}

pub struct Reader {
    automation: IUIAutomation,
}

impl Reader {
    /// Must be used on the thread that creates it, which should have no window.
    pub fn new() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let automation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            Ok(Self { automation })
        }
    }

    pub fn at(&self, point: POINT) -> Result<Element> {
        describe(&unsafe { self.automation.ElementFromPoint(point) }?)
    }

    /// Named children containing the point, then the parent. For containers
    /// and elements without a name.
    pub fn around(&self, point: POINT) -> Result<Vec<Element>> {
        let mut found = Vec::new();
        unsafe {
            let element = self.automation.ElementFromPoint(point)?;
            let walker = self.automation.ControlViewWalker()?;
            let mut child = walker.GetFirstChildElement(&element).ok();
            for _ in 0..MAX_CHILDREN {
                let Some(current) = child else { break };
                let area = current.CurrentBoundingRectangle().unwrap_or_default();
                if (area.left..area.right).contains(&point.x)
                    && (area.top..area.bottom).contains(&point.y)
                {
                    found.extend(describe(&current));
                }
                child = walker.GetNextSiblingElement(&current).ok();
            }
            if let Ok(parent) = walker.GetParentElement(&element) {
                found.extend(describe(&parent));
            }
        }
        found.retain(|element| !element.name.trim().is_empty());
        Ok(found)
    }
}

fn describe(element: &IUIAutomationElement) -> Result<Element> {
    unsafe {
        Ok(Element {
            name: String::from_utf16_lossy(&element.CurrentName()?),
            kind: String::from_utf16_lossy(&element.CurrentLocalizedControlType()?),
            pid: element.CurrentProcessId()? as u32,
        })
    }
}

/// File name of a program, such as `explorer.exe`. Empty if it cannot be read.
pub fn program(pid: u32) -> String {
    let mut buffer = [0_u16; 1024];
    let mut length = buffer.len() as u32;
    let path = unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let text = PWSTR(buffer.as_mut_ptr());
        let result = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, text, &mut length);
        let _ = CloseHandle(process);
        if result.is_err() {
            return String::new();
        }
        String::from_utf16_lossy(&buffer[..length as usize])
    };
    path.rsplit('\\').next().unwrap_or_default().to_owned()
}
