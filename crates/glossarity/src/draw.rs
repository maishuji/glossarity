//! Draws the popup's text into an image. It knows nothing about X11.

use cosmic_text::{
    Attrs, Buffer, Color, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Metrics, Shaping,
    SwashCache, fontdb,
};

const BACKGROUND: [u8; 3] = [0x26, 0x28, 0x2c];
const BORDER: [u8; 3] = [0x5c, 0x61, 0x69];
const LABEL: [u8; 3] = [0xb0, 0xb6, 0xbf];
const TRANSLATION: [u8; 3] = [0xf5, 0xf6, 0xf7];

/// Sizes relative to the text size.
const LABEL_SIZE: f32 = 0.85;
const LINE_HEIGHT: f32 = 1.4;
const PADDING: f32 = 0.6;
/// Longest line, so that long texts stay readable.
const MAX_WIDTH: f32 = 32.0;
/// Longer texts end with an ellipsis.
const MAX_LINES: usize = 3;

/// Pixels in rows from the top, four bytes each: blue, green, red, unused.
pub struct Image {
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<u8>,
}

impl Image {
    fn new(width: u16, height: u16) -> Self {
        let pixels = usize::from(width) * usize::from(height);
        let mut image = Self {
            width,
            height,
            pixels: vec![0; pixels * 4],
        };
        for y in 0..i32::from(height) {
            for x in 0..i32::from(width) {
                let edge = x == 0 || y == 0 || x + 1 == width.into() || y + 1 == height.into();
                image.blend(x, y, if edge { BORDER } else { BACKGROUND }, 255);
            }
        }
        image
    }

    /// Mixes a color into one pixel. Positions outside the image are ignored.
    fn blend(&mut self, x: i32, y: i32, [red, green, blue]: [u8; 3], opacity: u8) {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return;
        };
        if x >= self.width.into() || y >= self.height.into() {
            return;
        }
        let start = (y * usize::from(self.width) + x) * 4;
        let opacity = u32::from(opacity);
        for (old, new) in self.pixels[start..].iter_mut().zip([blue, green, red]) {
            let mixed = u32::from(new) * opacity + u32::from(*old) * (255 - opacity);
            *old = (mixed / 255) as u8;
        }
    }
}

pub struct Renderer {
    fonts: FontSystem,
    glyphs: SwashCache,
}

impl Renderer {
    /// Loads the system's fonts, which takes a moment: call it once.
    /// `language`, such as `ko` or `zh_TW`, selects the shape of characters that
    /// Chinese, Japanese and Korean share.
    pub fn new(language: &str) -> Self {
        let mut database = fontdb::Database::new();
        database.load_system_fonts();
        database.set_sans_serif_family("Noto Sans");
        let locale = language.replace('_', "-");
        Self {
            fonts: FontSystem::new_with_locale_and_db(locale, database),
            glyphs: SwashCache::new(),
        }
    }

    /// Draws the label, if there is one, with the other lines below. `text_size` and
    /// `max_width` are in pixels.
    pub fn draw(
        &mut self,
        label: Option<&str>,
        lines: &[&str],
        text_size: f32,
        max_width: u16,
    ) -> Image {
        let padding = (text_size * PADDING).round();
        let available = f32::from(max_width) - 2.0 * padding;
        let text_width = (text_size * MAX_WIDTH).min(available).max(1.0);
        let label = label.map(|label| (label, text_size * LABEL_SIZE, LABEL));
        let lines = lines.iter().map(|&line| (line, text_size, TRANSLATION));

        let (mut width, mut bottom) = (0.0_f32, padding);
        let mut texts = Vec::new();
        for (text, size, color) in label.into_iter().chain(lines) {
            let buffer = self.lay_out(text, size, text_width);
            let top = bottom;
            for run in buffer.layout_runs() {
                width = width.max(run.line_w);
                bottom = bottom.max(top + run.line_top + run.line_height);
            }
            texts.push((buffer, top.round() as i32, color));
        }

        // A conversion from a float saturates, so extreme sizes cannot overflow.
        let mut image = Image::new(
            (width + 2.0 * padding).ceil() as u16,
            (bottom + padding).ceil() as u16,
        );
        for (mut buffer, top, [red, green, blue]) in texts {
            let color = Color::rgb(red, green, blue);
            let left = padding as i32;
            buffer.draw(
                &mut self.fonts,
                &mut self.glyphs,
                color,
                |x, y, w, h, color| {
                    for y in y..y + h as i32 {
                        for x in x..x + w as i32 {
                            let rgb = [color.r(), color.g(), color.b()];
                            image.blend(left + x, top + y, rgb, color.a());
                        }
                    }
                },
            );
        }
        image
    }

    fn lay_out(&mut self, text: &str, size: f32, width: f32) -> Buffer {
        // One paragraph, whatever the original contains.
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let metrics = Metrics::new(size, (size * LINE_HEIGHT).round());
        let mut buffer = Buffer::new(&mut self.fonts, metrics);
        buffer.set_size(Some(width), None);
        buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(MAX_LINES)));
        let attributes = Attrs::new().family(Family::SansSerif);
        buffer.set_text(&text, &attributes, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }
}

/// These tests need at least one installed font.
#[cfg(test)]
mod tests {
    use super::{BACKGROUND, Image, Renderer};

    const WIDE: u16 = 3000;

    #[test]
    fn size_follows_the_text_size() {
        let mut renderer = Renderer::new("ko");
        let small = renderer.draw(Some("새 창"), &["New Window"], 16.0, WIDE);
        let large = renderer.draw(Some("새 창"), &["New Window"], 32.0, WIDE);
        let ratio = f32::from(large.width) / f32::from(small.width);
        assert!((1.9..2.1).contains(&ratio), "{ratio}");
        assert_eq!(
            large.pixels.len(),
            usize::from(large.width) * usize::from(large.height) * 4
        );
    }

    #[test]
    fn each_translation_adds_a_line() {
        let mut renderer = Renderer::new("ko");
        let one = renderer.draw(Some("설정"), &["Settings"], 20.0, WIDE);
        let two = renderer.draw(Some("설정"), &["Settings", "Configure"], 20.0, WIDE);
        assert_eq!(two.height - one.height, 28);
    }

    #[test]
    fn a_message_needs_no_label() {
        let mut renderer = Renderer::new("ko");
        let message = renderer.draw(None, &["No label found"], 20.0, WIDE);
        let labelled = renderer.draw(Some("설정"), &["No label found"], 20.0, WIDE);
        assert_eq!(labelled.height - message.height, 24);
    }

    #[test]
    fn long_texts_are_wrapped_then_cut() {
        let mut renderer = Renderer::new("ko");
        let long = "Create data project ".repeat(50);
        let image = renderer.draw(Some("설정"), &[&long], 20.0, 300);
        assert!(image.width <= 300, "{}", image.width);
        let short = renderer.draw(Some("설정"), &["Settings"], 20.0, 300);
        assert_eq!(image.height - short.height, 2 * 28);
    }

    #[test]
    fn line_breaks_in_a_text_do_not_add_lines() {
        let mut renderer = Renderer::new("ko");
        let plain = renderer.draw(Some("a"), &["b c"], 20.0, WIDE);
        let broken = renderer.draw(Some("a"), &["b\n\nc\n"], 20.0, WIDE);
        assert_eq!(plain.height, broken.height);
    }

    #[test]
    fn drawing_outside_the_image_is_ignored() {
        let mut image = Image::new(3, 3);
        let before = image.pixels.clone();
        for (x, y) in [(-1, 1), (1, -1), (3, 1), (1, 3)] {
            image.blend(x, y, [255; 3], 255);
        }
        assert_eq!(image.pixels, before);
        let [red, green, blue] = BACKGROUND;
        assert_eq!(image.pixels[16..19], [blue, green, red]);
    }
}
