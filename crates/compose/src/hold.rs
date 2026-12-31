//! A place that fills up while it is held. It lies below what is painted, so the words stay readable.
use crate::glass::{fade, span};
use crate::{Gfx, Layer, Painter};
use smooth_shapes::Rect;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub struct Filling {
    pub visual: ContainerVisual,
    layer: Layer,
    /// Where the picture is while nothing is held, and once it has been held long enough.
    way: (f32, f32),
}
impl Filling {
    /// `r`: in pixels. `edge`: how much longer than the place the picture is, for its front, in units. `paint` draws it from left
    /// to right; it is turned around where one reads from the right.
    pub fn new(gfx: &Rc<Gfx>, r: Rect, radius: f32, scale: f32, edge: f32, rtl: bool, paint: impl FnOnce(&mut Painter)) -> Result<Filling> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        visual.SetOffset(Vector3 { X: r.x, Y: r.y, Z: 0.0 })?;
        visual.SetSize(Vector2 { X: r.w, Y: r.h })?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.SetSize(Vector2 { X: r.w, Y: r.h })?;
        let q = radius.min(r.w / 2.0).min(r.h / 2.0);
        geo.SetCornerRadius(Vector2 { X: q, Y: q })?;
        visual.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let layer = gfx.layer()?;
        layer.paint(r.w / scale + edge, r.h / scale, scale, |p| {
            p.mirror(rtl);
            paint(p)
        })?;
        let long = r.w + edge * scale;
        let way = if rtl { (r.w, r.w - long) } else { (-long, 0.0) };
        layer.visual.SetOffset(Vector3 { X: way.0, Y: 0.0, Z: 0.0 })?;
        visual.Children()?.InsertAtTop(&layer.visual)?;
        Ok(Filling { visual, layer, way })
    }
    /// Fill up in `time`, or go back. `still`: nothing is to move, so it comes in from nothing instead.
    pub fn run(&self, on: bool, time: Duration, still: bool) -> Result<()> {
        let v = &self.layer.visual;
        if still {
            v.SetOffset(Vector3 { X: self.way.1, Y: 0.0, Z: 0.0 })?;
            return fade(v, on.then_some(0.0), on as u8 as f32, time, Duration::ZERO);
        }
        let c = v.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrameWithEasingFunction(1.0, if on { self.way.1 } else { self.way.0 }, &c.CreateLinearEasingFunction()?)?;
        a.SetDuration(span(time))?;
        v.StartAnimation(h!("Offset.X"), &a)
    }
}
