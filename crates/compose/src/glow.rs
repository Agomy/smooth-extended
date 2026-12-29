//! Light along the edge of a piece of glass: it fills up like a line, or lies around one end.
//!
//! Its form is painted once and stretched like the shadow; how far it goes and its colour are a gradient behind that.
use crate::gfx::Gfx;
use crate::glass::Open;
use crate::glass::{drive, fade, ui_color};
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::Color;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

/// How far it shines out of the glass, and how round the glass is that it is painted for, if that has round corners.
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
/// Which way it goes: along a bar that lies, against it, or along one that stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Right,
    Left,
    Down,
}
/// What the light says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    /// So much of the length, from the beginning.
    Fill(f32, Color, Way),
    /// It lies around the far end and fades out over this length. The colours are the one further in and the one at the end.
    Tail(f32, [Color; 2], Way),
}
impl Light {
    pub fn is_tail(&self) -> bool {
        matches!(self, Light::Tail(..))
    }
    pub fn way(&self) -> Way {
        match self {
            Light::Fill(.., w) | Light::Tail(.., w) => *w,
        }
    }
    fn amount(&self) -> f32 {
        match self {
            Light::Fill(v, ..) | Light::Tail(v, ..) => *v,
        }
    }
    fn colors(&self) -> [Color; 3] {
        match *self {
            Light::Fill(_, c, _) => colors(c),
            Light::Tail(_, [a, b], _) => [a.alpha(0.0), a, b],
        }
    }
    /// Where these colours are, for a glass so long: shares of the way from `REACH` before it to `REACH` after it.
    fn stops(&self, w: f32) -> [f32; 3] {
        let all = w + 2.0 * REACH;
        match *self {
            Light::Fill(share, ..) => {
                let (from, to) = head(share, w);
                [0.0, (from + REACH) / all, (to + REACH) / all]
            }
            Light::Tail(len, ..) => [1.0 - (REACH + len) / all, 1.0 - (REACH + len * TURN) / all, 1.0],
        }
        .map(|v| v.clamp(0.0, 1.0))
    }
    /// Both together, for a gradient.
    pub fn gradient(&self, w: f32) -> [(f32, Color); 3] {
        let (at, c) = (self.stops(w), self.colors());
        [0, 1, 2].map(|i| (at[i], c[i]))
    }
}
/// The part of a tail that has its full colour.
const TURN: f32 = 0.5;

/// Where the light begins to end and where it has ended, for a glass of length `w`, from its beginning.
pub fn head(share: f32, w: f32) -> (f32, f32) {
    let at = w * share;
    (at - REACH * (1.0 - share), at + REACH * share)
}
/// The colours at the beginning, where it begins to end, and after that.
pub fn colors(c: Color) -> [Color; 3] {
    [c.alpha(c.a * 0.75), c, c.alpha(0.0)]
}

/// The form of the light in white, for any size of glass. `round`: 1 for round corners, 0 for square ones. `open`: where the
/// glass goes on as another piece there is no edge to light, and no corner.
pub(crate) fn form(gfx: &Rc<Gfx>, scale: f32, round: f32, open: Open) -> Result<CompositionNineGridBrush> {
    let inset = ((REACH + CORNER * round.max(DEPTH / CORNER)) * scale).round();
    let (n, edge) = (inset as u32 * 2 + 2, REACH * scale);
    let half = n as f32 / 2.0;
    let corner = CORNER * round * scale;
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let from = |at: u32, before: bool, after: bool| {
                let at = at as f32 + 0.5 - half;
                let far = if at < 0.0 { before } else { after };
                if far {
                    f32::MIN
                } else {
                    at.abs() - half + edge + corner
                }
            };
            let (qx, qy) = (from(x, open.left, open.right), from(y, open.top, open.bottom));
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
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
    amount: RefCell<Animated>,
    colors: Cell<[Color; 3]>,
    on: Cell<bool>,
    /// What it was made for: whether it is a tail, which way it goes, and where it lies.
    pub(crate) kind: (bool, Way, Open),
    scale: f32,
}

impl Glow {
    /// `glass`: the numbers of the shape it follows.
    pub(crate) fn new(gfx: &Gfx, form: &CompositionNineGridBrush, open: Open, glass: &CompositionPropertySet, scale: f32, light: Light) -> Result<Glow> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        props.InsertScalar(h!("amount"), 0.0)?;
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
        if open != Open::default() {
            let [left, top, right, bottom] = [open.left, open.top, open.right, open.bottom].map(|o| if o { r } else { 0.0 });
            visual.SetClip(&c.CreateInsetClipWithInsets(left, top, right, bottom)?)?;
        }
        let line = c.CreateLinearGradientBrush()?;
        let way = light.way();
        let ((x, y), (to_x, to_y)) = match way {
            Way::Right => ((0.0, 0.0), (1.0, 0.0)),
            Way::Left => ((1.0, 0.0), (0.0, 0.0)),
            Way::Down => ((0.0, 0.0), (0.0, 1.0)),
        };
        let long = if way == Way::Down { "g.h" } else { "g.w" };
        line.SetStartPoint(Vector2 { X: x, Y: y })?;
        line.SetEndPoint(Vector2 { X: to_x, Y: to_y })?;
        let cols = light.colors();
        let stop = |i: usize| c.CreateColorGradientStopWithOffsetAndColor(i as f32 / 2.0, ui_color(cols[i]));
        let stops = [stop(0)?, stop(1)?, stop(2)?];
        for s in &stops {
            line.ColorStops()?.Append(s)?;
        }
        // The same as `Light::stops`.
        if light.is_tail() {
            for (s, part) in stops.iter().zip([1.0, TURN]) {
                s.StartAnimation(h!("Offset"), &expr(format!("Clamp(1 - ({r} + t.amount * {part}) / ({long} + {}), 0, 1)", r * 2.0))?)?;
            }
        } else {
            for (s, ends) in stops[1..].iter().zip([format!("- {r} * (1 - t.amount)"), format!("+ {r} * t.amount")]) {
                s.StartAnimation(h!("Offset"), &expr(format!("Clamp(({r} + {long} * t.amount {ends}) / ({long} + {}), 0, 1)", r * 2.0))?)?;
            }
        }
        let brush = c.CreateMaskBrush()?;
        brush.SetSource(&line)?;
        brush.SetMask(form)?;
        visual.SetBrush(&brush)?;
        Ok(Glow { visual, props, stops, amount: RefCell::new(Animated::new(0.0)), colors: Cell::new(cols), on: Cell::new(false), kind: (light.is_tail(), way, open), scale })
    }
    /// Fill it so far. Small steps are just taken, larger ones glide.
    pub fn show(&self, gfx: &Gfx, light: Light, spring: Option<Spring>, time: Duration) -> Result<()> {
        let cols = light.colors();
        if self.colors.replace(cols) != cols {
            for (s, c) in self.stops.iter().zip(cols) {
                s.SetColor(ui_color(c))?;
            }
        }
        let was = self.on.replace(true);
        let mut a = self.amount.borrow_mut();
        let to = if light.is_tail() { light.amount() * self.scale } else { light.amount() };
        let far = (a.target() - to).abs() > 0.015;
        if a.target() != to {
            drive(&gfx.compositor, &self.props, h!("amount"), &mut a, to, spring.filter(|_| was && far), Instant::now())?;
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
        let s = Light::Fill(0.5, Color::WHITE, Way::Right).stops(200.0);
        assert!((s[1] + s[2] - 1.0).abs() < 1e-6 && s[0] == 0.0);
    }
    #[test]
    fn a_tail_lies_at_the_far_end_only() {
        let g = Light::Tail(100.0, [Color::WHITE, Color::BLACK], Way::Right).gradient(274.0);
        let at = |i: usize| g[i].0 * 300.0 - REACH;
        assert!((at(0) - 174.0).abs() < 0.01, "dark up to there");
        assert!(at(0) < at(1) && at(1) < at(2));
        assert_eq!((g[0].1.a, g[1].1, g[2].1), (0.0, Color::WHITE, Color::BLACK));
        // Longer than the glass: it lies all along it.
        assert_eq!(Light::Tail(900.0, [Color::WHITE; 2], Way::Down).gradient(100.0)[0].0, 0.0);
    }
}
