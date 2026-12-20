//! Windows accessibility adapter placeholder.

use winit::window::Window;

use super::{Activation, Deactivation};

pub struct Adapter;

impl Adapter {
    pub fn new(_activation: Activation, _deactivation: Deactivation, _window: &dyn Window) -> Option<Self> {
        None
    }
    pub fn set_focused(&mut self, _focused: bool) {}
    pub fn update_if_active(&mut self, _tree: impl FnOnce() -> accesskit::TreeUpdate) {}
}
