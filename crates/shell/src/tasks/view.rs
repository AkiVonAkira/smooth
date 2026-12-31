//! Paints the task manager.
use super::*;
use smooth_compose::Painter;

pub const SIZE: (f32, f32) = (980.0, 680.0);
pub const LEAST: (f32, f32) = (640.0, 420.0);

pub fn draw(_p: &mut Painter, _m: &Model) -> Page {
    Page::default()
}
/// Made-up programs for `--render tasks`, never those of this computer.
pub fn demo(_name: &str) -> Model {
    Model::default()
}
