//! Windows clipboard access through the native clipboard API exposed by arboard.

use std::cell::RefCell;

use winit::window::Window;

pub struct Clipboard {
    clipboard: Option<RefCell<arboard::Clipboard>>,
    selection: RefCell<String>,
}

impl Clipboard {
    pub fn needs_event_loop(&self, _primary: bool) -> bool {
        false
    }

    pub fn new(_window: &dyn Window) -> Self {
        let clipboard = arboard::Clipboard::new()
            .map_err(|error| log::warn!("Windows clipboard unavailable: {error}"))
            .ok()
            .map(RefCell::new);
        Self { clipboard, selection: RefCell::default() }
    }

    pub fn load(&self, primary: bool) -> Option<String> {
        if primary {
            return Some(self.selection.borrow().clone());
        }
        self.clipboard.as_ref()?.borrow_mut().get_text().ok()
    }

    pub fn load_image_png(&self) -> Option<Vec<u8>> {
        let image = self.clipboard.as_ref()?.borrow_mut().get_image().ok()?;
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, image.width as u32, image.height as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().ok()?;
            writer.write_image_data(&image.bytes).ok()?;
        }
        Some(bytes)
    }

    pub fn store(&self, primary: bool, text: String) {
        if primary {
            *self.selection.borrow_mut() = text;
        } else if let Some(clipboard) = &self.clipboard
            && let Err(error) = clipboard.borrow_mut().set_text(text)
        {
            log::debug!("clipboard write failed: {error}");
        }
    }
}
