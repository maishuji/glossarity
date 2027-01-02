//! A window that takes neither focus nor clicks.

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result, w};

/// `SS_CENTER | SS_NOPREFIX`: `&` is an ordinary character here.
const CENTERED_TEXT: WINDOW_STYLE = WINDOW_STYLE(0x81);

pub struct Popup {
    window: HWND,
    font: HFONT,
}

impl Popup {
    pub fn new() -> Result<Self> {
        let style =
            WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT;
        unsafe {
            // "STATIC" draws its own title: enough for a test.
            let window = CreateWindowExW(
                style,
                w!("STATIC"),
                None,
                WS_POPUP | WS_BORDER | CENTERED_TEXT,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )?;
            SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA)?;
            let font = HFONT::default();
            Ok(Self { window, font })
        }
    }

    pub fn window(&self) -> HWND {
        self.window
    }

    /// Shows a text near a point, inside the screen that contains it.
    pub fn show(&mut self, text: &str, at: POINT) -> Result<()> {
        unsafe {
            let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info).ok()?;
            let (mut dpi, mut unused) = (96, 0);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut unused)?;
            let scaled = |pixels: i32| pixels * dpi as i32 / 96;

            let font = CreateFontW(
                -scaled(16),
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            );
            let (wparam, lparam) = (WPARAM(font.0 as usize), LPARAM(0));
            SendMessageW(self.window, WM_SETFONT, Some(wparam), Some(lparam));
            let _ = DeleteObject(self.font.into());
            self.font = font;

            let mut area = RECT::default();
            let mut units: Vec<u16> = text.encode_utf16().collect();
            let screen = GetDC(Some(self.window));
            let before = SelectObject(screen, font.into());
            DrawTextW(screen, &mut units, &mut area, DT_CALCRECT | DT_NOPREFIX);
            SelectObject(screen, before);
            ReleaseDC(Some(self.window), screen);

            SetWindowTextW(self.window, &HSTRING::from(text))?;
            let size = SIZE {
                cx: area.right + scaled(24),
                cy: area.bottom + scaled(4),
            };
            let corner = place(at, size, info.rcWork, scaled(16));
            let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
            let top = Some(HWND_TOPMOST);
            SetWindowPos(
                self.window,
                top,
                corner.x,
                corner.y,
                size.cx,
                size.cy,
                flags,
            )
        }
    }

    pub fn hide(&self) {
        let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
    }
}

/// Below and right of the pointer, or on the other side near an edge.
fn place(at: POINT, size: SIZE, screen: RECT, gap: i32) -> POINT {
    let side = |at: i32, size: i32, start: i32, end: i32| {
        let after = at + gap;
        let position = if after + size <= end {
            after
        } else {
            at - gap - size
        };
        position.max(start)
    };
    POINT {
        x: side(at.x, size.cx, screen.left, screen.right),
        y: side(at.y, size.cy, screen.top, screen.bottom),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popup_stays_inside_the_screen() {
        // A second screen, left of the main one.
        let screen = RECT {
            left: -1000,
            top: 0,
            right: 0,
            bottom: 800,
        };
        let size = SIZE { cx: 200, cy: 50 };
        let corner = |x, y| {
            let corner = place(POINT { x, y }, size, screen, 16);
            (corner.x, corner.y)
        };
        assert_eq!(corner(-900, 100), (-884, 116));
        assert_eq!(corner(-10, 790), (-226, 724));
    }
}
