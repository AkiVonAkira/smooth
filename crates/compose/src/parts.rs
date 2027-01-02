//! Small things that move on top of painted content. The compositor runs all of them; once
//! started they cost the program nothing. Sizes are physical pixels.
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, go, put, single, span, ui_color};
use crate::painter::TextStyle;
use crate::springs::swing;
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

/// Move a visual to a place, on a spring or at once.
pub fn glide(v: &impl Interface, x: f32, y: f32, on: Option<Spring>) -> Result<()> {
    let v: Visual = v.cast()?;
    match on {
        Some(s) => {
            go(&v, h!("Offset.X"), None, x, Some(s), Duration::ZERO)?;
            go(&v, h!("Offset.Y"), None, y, Some(s), Duration::ZERO)
        }
        None => {
            v.SetOffset(v3(x, y))?;
            put(&v, h!("Offset.X"), x)?;
            put(&v, h!("Offset.Y"), y)
        }
    }
}

/// Let a visual go on up or down as fast as it was pushed, in pixels per second.
pub fn push(v: &impl Interface, y: f32, speed: f32, s: Spring) -> Result<()> {
    let v: CompositionObject = v.cast()?;
    let a = v.Compositor()?.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetInitialVelocity(speed)?;
    a.SetFinalValue(&single(y)?)?;
    swing(&v, h!("Offset.Y"), &a, s, y, Duration::ZERO)
}

/// A rounded outline or highlight that glides from place to place.
pub struct Frame {
    pub visual: ShapeVisual,
    geo: CompositionRoundedRectangleGeometry,
    shape: CompositionSpriteShape,
    line: f32,
    /// Where it stands, and until when it can be seen if it is on its way out.
    at: Cell<Option<(Rect, Option<Instant>)>>,
}

impl Frame {
    /// `line`: thickness of the outline; 0 for a filled highlight.
    pub fn new(gfx: &Gfx, area: (f32, f32), line: f32, col: Color) -> Result<Frame> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(area.0, area.1))?;
        visual.SetOpacity(0.0)?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        if line > 0.0 {
            shape.SetStrokeThickness(line)?;
        }
        visual.Shapes()?.Append(&shape)?;
        let f = Frame { visual, geo, shape, line, at: Cell::new(None) };
        f.color(gfx, col)?;
        Ok(f)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        if self.line > 0.0 {
            self.shape.SetStrokeBrush(&b)
        } else {
            self.shape.SetFillBrush(&b)
        }
    }
    pub fn at(&self) -> Option<Rect> {
        self.at.get().filter(|a| a.1.is_none()).map(|a| a.0)
    }
    /// The same, or where it is just fading.
    pub fn seen(&self) -> Option<Rect> {
        self.at.get().filter(|a| a.1.is_none_or(|end| Instant::now() < end)).map(|a| a.0)
    }
    /// Glides when it can be seen, otherwise appears in place.
    pub fn go(&self, r: Rect, radius: f32, on: Option<Spring>, time: Duration) -> Result<()> {
        let (was, shown) = (self.seen(), self.at().is_some());
        self.at.set(Some((r, None)));
        if !shown {
            fade(&self.visual, None, 1.0, time, Duration::ZERO)?;
        }
        let i = self.line / 2.0;
        let a = r.inset(i, i);
        let q = (radius - i).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        self.geo.SetCornerRadius(v2(q, q))?;
        if was == Some(r) {
            return Ok(());
        }
        match on.filter(|_| was.is_some()) {
            Some(k) => self.shape_to(a, k)?,
            None => {
                self.geo.SetOffset(v2(a.x, a.y))?;
                self.geo.SetSize(v2(a.w, a.h))?;
                Self::parts(a).into_iter().try_for_each(|(n, v)| put(&self.geo, n, v))?;
            }
        }
        Ok(())
    }
    /// Put it where it was sent, for the reason `Glass::settle` gives.
    pub fn settle(&self) -> Result<()> {
        let (Some(r), i) = (self.at(), self.line / 2.0) else { return Ok(()) };
        Self::parts(r.inset(i, i)).into_iter().try_for_each(|(n, v)| put(&self.geo, n, v))
    }
    fn shape_to(&self, a: Rect, on: Spring) -> Result<()> {
        Self::parts(a).into_iter().try_for_each(|(n, v)| go(&self.geo, n, None, v, Some(on), Duration::ZERO))
    }
    fn parts(a: Rect) -> [(&'static HSTRING, f32); 4] {
        [(h!("Offset.X"), a.x), (h!("Offset.Y"), a.y), (h!("Size.X"), a.w), (h!("Size.Y"), a.h)]
    }
    /// Draw in by `by` under a finger, and out again with 0. `radius`: what is left of it then.
    pub fn squeeze(&self, by: f32, radius: f32, on: Option<Spring>) -> Result<()> {
        let i = self.line / 2.0 + by;
        match (self.at(), on) {
            (Some(r), Some(s)) => {
                let a = r.inset(i, i);
                let q = (radius - self.line / 2.0).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
                self.geo.SetCornerRadius(v2(q, q))?;
                self.shape_to(a, s)
            }
            _ => Ok(()),
        }
    }
    pub fn hide(&self, time: Duration) -> Result<()> {
        self.hide_after(time, Duration::ZERO)
    }
    /// Wait a little before it fades: on the way over the gap to the next place it should not blink.
    pub fn hide_after(&self, time: Duration, wait: Duration) -> Result<()> {
        let Some((r, end)) = self.at.get() else { return Ok(()) };
        let gone = Instant::now() + wait + time;
        if end.is_some_and(|t| t <= gone) {
            return Ok(());
        }
        self.at.set(Some((r, Some(gone))));
        fade(&self.visual, None, 0.0, time, wait)
    }
}

/// Bars that dance to the music.
pub struct Wave {
    pub visual: ShapeVisual,
    props: CompositionPropertySet,
    shapes: Vec<CompositionSpriteShape>,
}
const BAR: [&HSTRING; 5] = [h!("a"), h!("b"), h!("c"), h!("d"), h!("e")];

impl Wave {
    pub fn new(gfx: &Gfx, r: Rect, col: Color) -> Result<Wave> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        let props = c.CreatePropertySet()?;
        let step = r.w / BAR.len() as f32;
        let w = (step * 0.62).round().max(2.0);
        let mut shapes = vec![];
        for (i, n) in BAR.iter().enumerate() {
            props.InsertScalar(n, 0.0)?;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(v2(w / 2.0, w / 2.0))?;
            let x = (i as f32 * step + (step - w) / 2.0).round();
            let tall = format!("({w} + ({} - {w}) * p.{n})", r.h);
            for (name, e) in [(h!("Size"), format!("Vector2({w}, {tall})")), (h!("Offset"), format!("Vector2({x}, ({} - {tall}) / 2)", r.h))] {
                let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
                e.SetReferenceParameter(h!("p"), &props)?;
                geo.StartAnimation(name, &e)?;
            }
            let s = c.CreateSpriteShapeWithGeometry(&geo)?;
            visual.Shapes()?.Append(&s)?;
            shapes.push(s);
        }
        let w = Wave { visual, props, shapes };
        w.color(gfx, col)?;
        Ok(w)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        self.shapes.iter().try_for_each(|s| s.SetFillBrush(&b))
    }
    /// Loudness of each bar, 0–1; it is reached in `time`.
    pub fn set(&self, levels: &[f32; 5], time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        for (n, v) in BAR.iter().zip(levels) {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, v.clamp(0.0, 1.0), &c.CreateLinearEasingFunction()?)?;
            a.SetDuration(span(time))?;
            self.props.StartAnimation(n, &a)?;
        }
        Ok(())
    }
}

/// A line of text too long for its place, passing by with soft edges.
pub struct Marquee {
    pub visual: SpriteVisual,
    _text: Layer,
    _mask: Layer,
}
impl Marquee {
    /// `rtl`: the text is read from right to left, so it begins there and passes the other way.
    pub fn new(gfx: &Rc<Gfx>, r: Rect, scale: f32, text: &str, style: TextStyle, rtl: bool) -> Result<Marquee> {
        let c = &gfx.compositor;
        // The edge where it begins lies before the text, so its first letter is whole at rest.
        const SOFT: f32 = 8.0;
        let r = rect(if rtl { r.x } else { r.x - SOFT * scale }, r.y, r.w + SOFT * scale, r.h);
        let one = gfx.shared.measure(text, style.size, style.weight, None).0.ceil() + 36.0;
        let (w, h) = (r.w / scale, r.h / scale);
        let line = gfx.layer()?;
        line.paint(one + w, h, scale, |p| {
            p.mirror(rtl);
            p.text(text, rect(SOFT, 0.0, one, h), style);
            p.text(text, rect(SOFT + one, 0.0, one, h), style);
        })?;
        let mask = gfx.layer()?;
        mask.paint(w, h, scale, |p| {
            let white = Color::WHITE;
            p.mirror(rtl);
            p.fill_gradient(p.area(), 0.0, &[(0.0, white.alpha(0.0)), (SOFT / w, white), (0.9, white), (1.0, white.alpha(0.0))], true)
        })?;
        let b = c.CreateMaskBrush()?;
        b.SetSource(line.brush())?;
        b.SetMask(mask.brush())?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        visual.SetBrush(&b)?;
        // Rest, pass by, rest again.
        let a = c.CreateScalarKeyFrameAnimation()?;
        let linear = c.CreateLinearEasingFunction()?;
        let (rest, go) = (3.0, one / 32.0);
        let away = -(one * scale).round();
        let (from, to) = if rtl { (away, 0.0) } else { (0.0, away) };
        a.InsertKeyFrame(0.0, from)?;
        a.InsertKeyFrame(rest / (rest + go), from)?;
        a.InsertKeyFrameWithEasingFunction(1.0, to, &linear)?;
        a.SetDuration(span(Duration::from_secs_f32(rest + go)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        line.brush().StartAnimation(h!("Offset.X"), &a)?;
        Ok(Marquee { visual, _text: line, _mask: mask })
    }
}

/// When the words of a line are sung, and where in the song we are.
#[derive(Clone, Debug, PartialEq)]
pub struct Sung {
    /// At these seconds of the song it is sung up to so many DIPs from the left. Both only go up.
    pub steps: Vec<(f64, f32)>,
    pub lit: Color,
    /// The song was at `position` then, and has been playing since.
    pub at: Instant,
    pub position: f64,
}
impl Sung {
    fn now(&self, now: Instant) -> f64 {
        self.position + now.saturating_duration_since(self.at).as_secs_f64()
    }
    /// How far it is sung.
    pub fn reached(&self, now: Instant) -> f32 {
        let t = self.now(now);
        let i = self.steps.partition_point(|s| s.0 <= t);
        match (i.checked_sub(1).map(|i| self.steps[i]), self.steps.get(i)) {
            (Some(a), Some(b)) => a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0)) as f32,
            (Some(a), None) => a.1,
            (None, _) => 0.0,
        }
    }
}
/// The lit copy of a line, seen as far as it is sung. The compositor moves its soft edge along.
struct Lit {
    _text: Layer,
    edge: CompositionLinearGradientBrush,
    /// Where the song was, by which the edge moves.
    clock: (Instant, f64),
}
impl Lit {
    /// How wide the edge is.
    const SOFT: f32 = 14.0;
    /// Laid over `under`, with which it moves and fades.
    #[allow(clippy::too_many_arguments)]
    fn new(gfx: &Rc<Gfx>, under: &Layer, (w, h): (f32, f32), scale: f32, text: &str, style: TextStyle, rtl: bool, sung: &Sung) -> Result<Lit> {
        let c = &gfx.compositor;
        let line = gfx.layer()?;
        line.paint(w, h, scale, |p| {
            p.mirror(rtl);
            p.text(text, p.area(), TextStyle { color: sung.lit, ..style })
        })?;
        let edge = c.CreateLinearGradientBrush()?;
        edge.SetMappingMode(CompositionMappingMode::Absolute)?;
        edge.SetStartPoint(v2(0.0, 0.0))?;
        edge.SetEndPoint(v2(Self::SOFT * scale, 0.0))?;
        for (at, a) in [(0.0, 1.0), (1.0, 0.0)] {
            edge.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(Color::WHITE.alpha(a)))?)?;
        }
        let b = c.CreateMaskBrush()?;
        b.SetSource(line.brush())?;
        b.SetMask(&edge)?;
        line.visual.SetBrush(&b)?;
        under.visual.Children()?.InsertAtTop(&line.visual)?;
        let lit = Lit { _text: line, edge, clock: (sung.at, sung.position) };
        lit.run(gfx, scale, sung)?;
        Ok(lit)
    }
    fn run(&self, gfx: &Gfx, scale: f32, sung: &Sung) -> Result<()> {
        let now = Instant::now();
        // All of the edge is past the last word at the end, and none of it on the first one before that is sung.
        let (first, last) = (sung.steps.first().map_or(0.0, |s| s.1), sung.steps.last().map_or(0.0, |s| s.1));
        let place = |x: f32| (x - Self::SOFT * (1.0 - (x - first) / (last - first).max(1.0)).clamp(0.0, 1.0)) * scale;
        let (t, x) = (sung.now(now), place(sung.reached(now).max(first)));
        let left = sung.steps.last().map_or(0.0, |s| s.0) - t;
        if left < 0.02 {
            return put(&self.edge, h!("Offset.X"), place(last));
        }
        let c = &gfx.compositor;
        let (a, linear) = (c.CreateScalarKeyFrameAnimation()?, c.CreateLinearEasingFunction()?);
        a.InsertKeyFrame(0.0, x)?;
        for s in sung.steps.iter().filter(|s| s.0 > t) {
            a.InsertKeyFrameWithEasingFunction((((s.0 - t) / left) as f32).min(1.0), place(s.1), &linear)?;
        }
        a.SetDuration(span(Duration::from_secs_f64(left.min(3600.0))))?;
        self.edge.StartAnimation(h!("Offset.X"), &a)
    }
}

/// One line of text that gives way to the next: the old one rises and fades while the new one comes up into its place.
pub struct Verse {
    pub visual: ContainerVisual,
    line: Option<Layer>,
    lit: Option<Lit>,
    /// The one on its way out, kept until the next takes its turn.
    gone: Option<Layer>,
}
impl Verse {
    pub fn new(gfx: &Gfx, r: Rect) -> Result<Verse> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        visual.SetClip(&c.CreateInsetClip()?)?;
        Ok(Verse { visual, line: None, lit: None, gone: None })
    }
    /// `on` and `time` are the way it moves and fades; without a spring the text is simply replaced. `rtl`: as `Painter::mirror`.
    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, gfx: &Rc<Gfx>, scale: f32, text: &str, style: TextStyle, sung: Option<&Sung>, rtl: bool, on: Option<Spring>, time: Duration) -> Result<()> {
        let size = self.visual.Size()?;
        let kids = self.visual.Children()?;
        let new = gfx.layer()?;
        new.paint(size.X / scale, size.Y / scale, scale, |p| {
            p.mirror(rtl);
            p.text(text, p.area(), style)
        })?;
        // The old one goes out as far as it was lit: its visual keeps what lies on it.
        self.lit = sung.map(|s| Lit::new(gfx, &new, (size.X / scale, size.Y / scale), scale, text, style, rtl, s)).transpose()?;
        if let Some(old) = self.gone.take() {
            kids.Remove(&old.visual)?;
        }
        let far = (size.Y * 0.7).round();
        let moves = on.filter(|_| self.line.is_some());
        if let Some(old) = self.line.take() {
            if moves.is_some() {
                go(&old.visual, h!("Offset.Y"), None, -far, moves, Duration::ZERO)?;
                fade(&old.visual, None, 0.0, time, Duration::ZERO)?;
                self.gone = Some(old);
            } else {
                kids.Remove(&old.visual)?;
            }
        }
        kids.InsertAtTop(&new.visual)?;
        if moves.is_some() {
            go(&new.visual, h!("Offset.Y"), Some(far), 0.0, moves, Duration::ZERO)?;
            fade(&new.visual, Some(0.0), 1.0, time, Duration::ZERO)?;
        }
        self.line = Some(new);
        Ok(())
    }
    /// The same line, but the song may be somewhere else in it.
    pub fn follow(&mut self, gfx: &Gfx, scale: f32, sung: &Sung) -> Result<()> {
        let Some(lit) = &mut self.lit else { return Ok(()) };
        let went = sung.at.saturating_duration_since(lit.clock.0).as_secs_f64() - lit.clock.0.saturating_duration_since(sung.at).as_secs_f64();
        if (sung.position - lit.clock.1 - went).abs() > 0.03 {
            lit.clock = (sung.at, sung.position);
            lit.run(gfx, scale, sung)?;
        }
        Ok(())
    }
}

/// Let a strip of scrolled content fade out at the edges of its view instead of being cut off.
/// `scroller` moves the strips, `y` is the strip's place on it, `view` and `total` are heights.
pub fn soft_edges(gfx: &Gfx, strip: &Layer, scroller: &Visual, y: f32, view: f32, total: f32, soft: f32) -> Result<()> {
    let c = &gfx.compositor;
    let g = c.CreateLinearGradientBrush()?;
    g.SetMappingMode(CompositionMappingMode::Absolute)?;
    g.SetStartPoint(v2(0.0, 0.0))?;
    g.SetEndPoint(v2(0.0, view))?;
    let expr = |e: String| -> Result<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        e.SetReferenceParameter(h!("s"), scroller)?;
        Ok(e)
    };
    // Nothing fades at an end that has been reached.
    let top = format!("Clamp(-s.Offset.Y, 0, {soft}) / {view}");
    let bottom = format!("1 - Clamp({total} - {view} + s.Offset.Y, 0, {soft}) / {view}");
    for (a, at) in [(0.0, None), (1.0, Some(top)), (1.0, Some(bottom)), (0.0, None)] {
        let last = g.ColorStops()?.Size()? == 3;
        let s = c.CreateColorGradientStopWithOffsetAndColor(last as u8 as f32, ui_color(Color::WHITE.alpha(a)))?;
        if let Some(e) = at {
            s.StartAnimation(h!("Offset"), &expr(e)?)?;
        }
        g.ColorStops()?.Append(&s)?;
    }
    g.StartAnimation(h!("Offset"), &expr(format!("Vector2(0, -s.Offset.Y - {y})"))?)?;
    let b = c.CreateMaskBrush()?;
    b.SetSource(strip.brush())?;
    b.SetMask(&g)?;
    strip.visual.SetBrush(&b)
}

pub struct Countdown {
    pub visual: ShapeVisual,
    arcs: [CompositionRoundedRectangleGeometry; 2],
}
impl Countdown {
    pub fn new(gfx: &Gfx, (r, radius): (Rect, f32), stroke: f32, col: Color) -> Result<Countdown> {
        let c = &gfx.compositor;
        let side = r.w + stroke * 4.0;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(side, side))?;
        visual.SetOffset(v3(r.x - stroke * 2.0, r.y - stroke * 2.0))?;
        let arc = |width: f32, alpha: f32| -> Result<CompositionRoundedRectangleGeometry> {
            let g = c.CreateRoundedRectangleGeometry()?;
            g.SetSize(v2(r.w, r.h))?;
            g.SetCornerRadius(v2(radius, radius))?;
            let s = c.CreateSpriteShapeWithGeometry(&g)?;
            s.SetStrokeThickness(width)?;
            s.SetStrokeStartCap(CompositionStrokeCap::Round)?;
            s.SetStrokeEndCap(CompositionStrokeCap::Round)?;
            s.SetStrokeBrush(&c.CreateColorBrushWithColor(ui_color(col.alpha(alpha)))?)?;
            s.SetOffset(v2(stroke * 2.0, stroke * 2.0))?;
            visual.Shapes()?.Append(&s)?;
            Ok(g)
        };
        arc(stroke, 0.16)?;
        let arcs = [arc(stroke * 2.4, 0.22)?, arc(stroke, 1.0)?];
        Ok(Countdown { visual, arcs })
    }
    pub fn run(&self, left: Duration, all: Duration, still: bool) -> Result<()> {
        if still {
            return Ok(());
        }
        let c = self.visual.Compositor()?;
        let linear = c.CreateLinearEasingFunction()?;
        for g in &self.arcs {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrame(0.0, (left.as_secs_f32() / all.as_secs_f32()).min(1.0))?;
            a.InsertKeyFrameWithEasingFunction(1.0, 0.0, &linear)?;
            a.SetDuration(span(left.max(Duration::from_millis(1))))?;
            g.StartAnimation(h!("TrimEnd"), &a)?;
        }
        Ok(())
    }
}

/// The blinking line in a text field.
pub struct Caret {
    pub visual: SpriteVisual,
}
impl Caret {
    pub fn new(gfx: &Gfx, col: Color) -> Result<Caret> {
        let visual = gfx.compositor.CreateSpriteVisual()?;
        visual.SetBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)?;
        Ok(Caret { visual })
    }
    /// Every move starts the blink over, so it is always visible while typing.
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x.round(), r.y.round()))?;
        self.visual.SetSize(v2(r.w.max(1.0).round(), r.h.round()))?;
        let c = self.visual.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let step = c.CreateStepEasingFunctionWithStepCount(1)?;
        a.InsertKeyFrame(0.0, 1.0)?;
        a.InsertKeyFrameWithEasingFunction(0.5, 0.0, &step)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &step)?;
        a.SetDuration(span(Duration::from_millis(1060)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        self.visual.StartAnimation(h!("Opacity"), &a)
    }
}

/// How far the pointer reaches: icons near it grow. One per bar.
pub struct Lens {
    pub props: CompositionPropertySet,
}
impl Lens {
    pub fn new(gfx: &Gfx) -> Result<Lens> {
        let props = gfx.compositor.CreatePropertySet()?;
        props.InsertScalar(h!("x"), 0.0)?;
        props.InsertScalar(h!("k"), 0.0)?;
        Ok(Lens { props })
    }
    /// Let a visual centred at `x` (in the lens' coordinates) grow up to `max` times. `down`: the icons stand below each
    /// other, and `x` is a height.
    pub fn attach(&self, v: &Visual, reach: f32, max: f32, down: bool) -> Result<()> {
        let c = v.Compositor()?;
        let d = if down { 'Y' } else { 'X' };
        let near = format!("Max(0, 1 - Abs(this.Target.Offset.{d} + this.Target.Size.{d} / 2 - l.x) / r)");
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1)")))?;
        e.SetReferenceParameter(h!("l"), &self.props)?;
        e.SetScalarParameter(h!("r"), reach)?;
        e.SetScalarParameter(h!("m"), max - 1.0)?;
        v.StartAnimation(h!("Scale"), &e)
    }
    pub fn follow(&self, x: f32) -> Result<()> {
        self.props.InsertScalar(h!("x"), x)
    }
    /// 1 while the pointer is over the bar, 0 otherwise.
    pub fn strength(&self, k: f32, time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, k)?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        self.props.StartAnimation(h!("k"), &a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_line_is_sung_word_by_word() {
        let at = Instant::now();
        let s = Sung { steps: vec![(10.0, 5.0), (11.0, 25.0), (12.0, 25.0), (12.5, 45.0)], lit: Color::WHITE, at, position: 9.0 };
        let reached = |ms: u64| s.reached(at + Duration::from_millis(ms));
        assert_eq!([0, 1500, 2500, 3250, 9000].map(reached), [0.0, 15.0, 25.0, 35.0, 45.0]);
    }
}
