//! M0 step 2: show a fixed text near the pointer on each double tap.
//! The window bypasses the window manager, never takes focus and lets the
//! mouse through, so an open menu should not notice it.

use std::error::Error;
use std::thread::sleep;
use std::time::{Duration, Instant};

use glossarity_m0::trigger::Trigger;
use x11rb::COPY_DEPTH_FROM_PARENT;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::*;

const TEXT: &[u8] = b"Glossarity: popup test";
const PADDING: u16 = 10;
const OFFSET: i16 = 18;
const VISIBLE_FOR: Duration = Duration::from_secs(3);

fn main() -> Result<(), Box<dyn Error>> {
    let (conn, screen) = x11rb::connect(None)?;
    let screen = &conn.setup().roots[screen];
    let mut trigger = Trigger::new(&conn, screen.root)?;

    let font = conn.generate_id()?;
    // The X server's built-in font is enough here; the real popup needs CJK text.
    conn.open_font(font, b"fixed")?.check()?;
    let chars: Vec<Char2b> = TEXT
        .iter()
        .map(|&byte2| Char2b { byte1: 0, byte2 })
        .collect();
    let extents = conn.query_text_extents(font, &chars)?.reply()?;
    let width = extents.overall_width as u16 + 2 * PADDING;
    let height = (extents.font_ascent + extents.font_descent) as u16 + 2 * PADDING;
    let baseline = PADDING as i16 + extents.font_ascent;

    let window = conn.generate_id()?;
    let attributes = CreateWindowAux::new()
        .override_redirect(1)
        .background_pixel(screen.black_pixel)
        .event_mask(EventMask::EXPOSURE);
    conn.create_window(
        COPY_DEPTH_FROM_PARENT,
        window,
        screen.root,
        0,
        0,
        width,
        height,
        0,
        WindowClass::INPUT_OUTPUT,
        screen.root_visual,
        &attributes,
    )?
    .check()?;
    // An empty input region sends every click to whatever is underneath.
    conn.shape_rectangles(
        SO::SET,
        SK::INPUT,
        ClipOrdering::UNSORTED,
        window,
        0,
        0,
        &[],
    )?
    .check()?;
    let gc = conn.generate_id()?;
    let colors = CreateGCAux::new()
        .font(font)
        .foreground(screen.white_pixel)
        .background(screen.black_pixel);
    conn.create_gc(gc, window, &colors)?.check()?;

    println!("Double-tap Left Ctrl to show the popup. Stop with Ctrl+C in this terminal.");
    let mut hide_at: Option<Instant> = None;
    loop {
        while let Some(event) = conn.poll_for_event()? {
            if trigger.handle(&event) {
                let pointer = conn.query_pointer(screen.root)?.reply()?;
                let place = |at: i16, size: u16, limit: u16| {
                    let after = i32::from(at) + i32::from(OFFSET);
                    let fits = after + i32::from(size) <= i32::from(limit);
                    let before = i32::from(at) - i32::from(OFFSET) - i32::from(size);
                    if fits { after } else { before.max(0) }
                };
                let position = ConfigureWindowAux::new()
                    .x(place(pointer.root_x, width, screen.width_in_pixels))
                    .y(place(pointer.root_y, height, screen.height_in_pixels))
                    .stack_mode(StackMode::ABOVE);
                conn.configure_window(window, &position)?;
                conn.map_window(window)?;
                hide_at = Some(Instant::now() + VISIBLE_FOR);
                println!("popup shown");
            } else if matches!(event, Event::Expose(_)) {
                conn.image_text8(window, gc, PADDING as i16, baseline, TEXT)?;
            }
        }
        if hide_at.is_some_and(|at| Instant::now() >= at) {
            conn.unmap_window(window)?;
            hide_at = None;
        }
        conn.flush()?;
        sleep(Duration::from_millis(5));
    }
}
