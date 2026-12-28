//! Light along the edge of a piece of glass that fills from left to right.
//!
//! Its form is painted once and stretched like the shadow; how far it goes and its colour are a gradient behind that.
use crate::gfx::Gfx;
use crate::glass::{drive, fade, ui_color};
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::Color;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

/// How far it shines out of the glass, and how round the glass is that it is painted for.
pub const REACH: f32 = 13.0;
const CORNER: f32 = 23.0;
/// It shines this far into the glass.
const DEPTH: f32 = 9.0;

/// How bright it is at a distance from the edge, outwards.
pub fn light(d: f32) -> f32 {
    let core = (1.9 - (d + 0.9).abs() * 1.2).clamp(0.0, 1.0) * 0.95;
    let halo = if d > 0.0 { 0.5 * (1.0 - d / REACH).max(0.0).powf(2.2) } else { 0.5 * (1.0 + d / DEPTH).max(0.0).powf(2.2) };
    core.max(halo)
}
/// Where the light begins to end and where it has ended, for a glass of width `w`, from its left edge.
pub fn head(share: f32, w: f32) -> (f32, f32) {
    let at = w * share;
    (at - REACH * (1.0 - share), at + REACH * share)
}
/// The colours at the left end, where it begins to end, and after that.
pub fn colors(c: Color) -> [Color; 3] {
    [c.alpha(c.a * 0.75), c, c.alpha(0.0)]
}

/// The form of the light in white, for any size of glass. `straight`: only along the upper and the lower edge, as glass between other glass
/// has no ends of its own.
pub fn form(gfx: &Rc<Gfx>, scale: f32, straight: bool) -> Result<CompositionNineGridBrush> {
    let inset = ((REACH + CORNER) * scale).round();
    let (n, edge) = (inset as u32 * 2 + 2, REACH * scale);
    let half = n as f32 / 2.0;
    let corner = half - edge - 1.0;
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (qx, qy) = ((x as f32 + 0.5 - half).abs() - half + edge + corner, (y as f32 + 0.5 - half).abs() - half + edge + corner);
            let d = if straight { qy - corner } else { qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner };
            px.extend_from_slice(&[(light(d / scale) * 255.0).round() as u8; 4]);
        }
    }
    let layer = gfx.layer()?;
    layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
    layer.stretch()?;
    let nine = gfx.compositor.CreateNineGridBrush()?;
    nine.SetInsets(inset)?;
    nine.SetSource(layer.brush())?;
    Ok(nine)
}

pub struct Glow {
    pub visual: SpriteVisual,
    props: CompositionPropertySet,
    stops: [CompositionColorGradientStop; 3],
    share: RefCell<Animated>,
    color: Cell<Color>,
    on: Cell<bool>,
}

impl Glow {
    /// `glass`: the numbers of the shape it follows. `straight` goes with such a form.
    pub(crate) fn new(gfx: &Gfx, form: &CompositionNineGridBrush, straight: bool, glass: &CompositionPropertySet, scale: f32, col: Color) -> Result<Glow> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        props.InsertScalar(h!("share"), 0.0)?;
        let expr = |e: String| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
            x.SetReferenceParameter(h!("g"), glass)?;
            x.SetReferenceParameter(h!("t"), &props)?;
            Ok(x)
        };
        let r = (REACH * scale).round();
        let visual = c.CreateSpriteVisual()?;
        visual.SetOpacity(0.0)?;
        visual.StartAnimation(h!("Offset"), &expr(format!("Vector3(g.px - g.w * g.ax - {r}, g.py - g.h * g.ay - {r}, 0)"))?)?;
        visual.StartAnimation(h!("Size"), &expr(format!("Vector2(g.w + {}, g.h + {})", r * 2.0, r * 2.0))?)?;
        if straight {
            visual.SetClip(&c.CreateInsetClipWithInsets(r, 0.0, r, 0.0)?)?;
        }
        let line = c.CreateLinearGradientBrush()?;
        line.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        line.SetEndPoint(Vector2 { X: 1.0, Y: 0.0 })?;
        let cols = colors(col);
        let stop = |i: usize| c.CreateColorGradientStopWithOffsetAndColor(i as f32 / 2.0, ui_color(cols[i]));
        let stops = [stop(0)?, stop(1)?, stop(2)?];
        for s in &stops {
            line.ColorStops()?.Append(s)?;
        }
        // The same as `head`.
        for (s, ends) in stops[1..].iter().zip([format!("- {r} * (1 - t.share)"), format!("+ {r} * t.share")]) {
            s.StartAnimation(h!("Offset"), &expr(format!("Clamp(({r} + g.w * t.share {ends}) / (g.w + {}), 0, 1)", r * 2.0))?)?;
        }
        let brush = c.CreateMaskBrush()?;
        brush.SetSource(&line)?;
        brush.SetMask(form)?;
        visual.SetBrush(&brush)?;
        Ok(Glow { visual, props, stops, share: RefCell::new(Animated::new(0.0)), color: Cell::new(col), on: Cell::new(false) })
    }
    /// Fill it up to `share`. Small steps are just taken, larger ones glide.
    pub fn show(&self, gfx: &Gfx, share: f32, col: Color, spring: Option<Spring>, time: Duration) -> Result<()> {
        if self.color.replace(col) != col {
            for (s, c) in self.stops.iter().zip(colors(col)) {
                s.SetColor(ui_color(c))?;
            }
        }
        let was = self.on.replace(true);
        let mut a = self.share.borrow_mut();
        let far = (a.target() - share).abs() > 0.015;
        if a.target() != share {
            drive(&gfx.compositor, &self.props, h!("share"), &mut a, share, spring.filter(|_| was && far), Instant::now())?;
        }
        if !was {
            fade(&self.visual, None, 1.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
    pub fn hide(&self, time: Duration) -> Result<()> {
        if self.on.replace(false) {
            fade(&self.visual, None, 0.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_is_brightest_on_the_edge_and_dark_far_from_it() {
        assert!(light(-1.0) > 0.8);
        assert!(light(4.0) < 0.3 && light(-4.0) < 0.3);
        assert_eq!((light(REACH), light(-DEPTH)), (0.0, 0.0));
        let out: Vec<f32> = (0..20).map(|i| light(i as f32)).collect();
        assert!(out.windows(2).all(|w| w[1] <= w[0]));
    }
    #[test]
    fn half_a_song_is_half_of_the_glass() {
        assert_eq!(head(0.0, 200.0), (-REACH, 0.0));
        assert_eq!(head(1.0, 200.0), (200.0, 200.0 + REACH));
        let (a, b) = head(0.5, 200.0);
        assert_eq!((a + b) / 2.0, 100.0);
    }
}
