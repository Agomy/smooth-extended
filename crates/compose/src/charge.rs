//! Light that runs along the filled part of a ring and dies down at its end: something is being charged.
//!
//! It is painted once, and the compositor turns it behind a mask in the form of the ring.
use crate::gfx::{Gfx, Layer};
use crate::glass::span;
use crate::painter::Painter;
use smooth_shapes::color::Color;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// How wide the light is around the line, and how bright there.
const HALO: [(f32, f32); 2] = [(2.8, 0.025), (1.8, 0.05)];
/// The tail gets fainter in so many steps.
const STEPS: usize = 14;

/// Where such a light runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub at: (f32, f32),
    pub radius: f32,
    pub width: f32,
    /// How much of the ring is filled, or nothing if nobody knows: then it runs all around.
    pub share: Option<f32>,
    /// Of the light itself, and of what it throws around it.
    pub col: Color,
    pub halo: Color,
}
impl Run {
    /// How long the tail is, in turns.
    fn tail(&self) -> f32 {
        self.share.map_or(0.25, |s| (s * 0.6).clamp(0.06, 0.22))
    }
    /// How long it is on its way, and how long until it starts again.
    fn times(&self) -> (f32, f32) {
        let way = 0.8 + 1.4 * self.share.unwrap_or(1.0);
        (way, if self.share.is_some() { way + 1.1 } else { way })
    }
    /// From the middle to the edge of what it lights.
    fn room(&self) -> f32 {
        self.radius + self.width * HALO[0].0 / 2.0 + 1.0
    }
    /// The light with its bright end at `head`, in turns from the top.
    fn light(&self, p: &Painter, (x, y): (f32, f32), head: f32) {
        for i in 0..STEPS {
            let from = head - self.tail() * (1.0 - i as f32 / STEPS as f32);
            for (k, a) in HALO {
                p.arc(x, y, self.radius, self.width * k, from, head, self.halo.alpha(a));
            }
            p.arc(x, y, self.radius, self.width, from, head, self.col.alpha(0.18));
        }
    }
    /// One moment of it, for a picture.
    pub fn still(&self, p: &Painter) {
        self.light(p, self.at, self.share.unwrap_or(1.0) * 0.8);
    }
}

struct Flow {
    visual: SpriteVisual,
    light: Layer,
    mask: Layer,
}
impl Flow {
    fn new(gfx: &Rc<Gfx>, run: &Run, scale: f32) -> Result<Flow> {
        let c = &gfx.compositor;
        let room = run.room();
        let corner = |v: f32| ((v - room) * scale).floor();
        let (left, top) = (corner(run.at.0), corner(run.at.1));
        // It lies on whole pixels, and the ring where it was painted.
        let mid = (run.at.0 - left / scale, run.at.1 - top / scale);
        let side = ((room * 2.0) * scale).ceil() + 1.0;
        let light = gfx.layer()?;
        light.paint(side / scale, side / scale, scale, |p| run.light(p, mid, 0.0))?;
        let mask = gfx.layer()?;
        mask.paint(side / scale, side / scale, scale, |p| {
            for (k, a) in [(HALO[0].0, 0.5), (1.0, 1.0)] {
                p.arc(mid.0, mid.1, run.radius, run.width * k, 0.0, run.share.unwrap_or(1.0), Color::WHITE.alpha(a));
            }
        })?;
        let both = c.CreateMaskBrush()?;
        both.SetSource(light.brush())?;
        both.SetMask(mask.brush())?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetSize(Vector2 { X: side, Y: side })?;
        visual.SetOffset(Vector3 { X: left, Y: top, Z: 0.0 })?;
        visual.SetBrush(&both)?;
        light.brush().SetCenterPoint(Vector2 { X: mid.0 * scale, Y: mid.1 * scale })?;

        let (way, all) = run.times();
        let even = c.CreateLinearEasingFunction()?;
        let forever = |keys: &[(f32, f32)], ease: &CompositionEasingFunction| -> Result<ScalarKeyFrameAnimation> {
            let a = c.CreateScalarKeyFrameAnimation()?;
            for (at, v) in keys {
                a.InsertKeyFrameWithEasingFunction(*at, *v, ease)?;
            }
            a.SetDuration(span(Duration::from_secs_f32(all)))?;
            a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
            Ok(a)
        };
        let even: CompositionEasingFunction = even.cast()?;
        let turn = match run.share {
            Some(s) => {
                let soft = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.4, Y: 0.0 }, Vector2 { X: 0.4, Y: 1.0 })?;
                // At the end it stays and dies down, or its tail would come out at the beginning of a ring that is nearly full.
                let shine = [(0.0, 0.0), (way / all * 0.3, 1.0), (way / all * 0.9, 1.0), ((way + 0.6) / all, 0.0), (1.0, 0.0)];
                visual.StartAnimation(h!("Opacity"), &forever(&shine, &even)?)?;
                forever(&[(0.0, 0.0), (way / all, s * 360.0), (1.0, s * 360.0)], &soft.cast()?)?
            }
            None => forever(&[(0.0, 0.0), (1.0, 360.0)], &even)?,
        };
        light.brush().StartAnimation(h!("RotationAngleInDegrees"), &turn)?;
        Ok(Flow { visual, light, mask })
    }
}

/// All of them on one page.
#[derive(Default)]
pub struct Flows(Vec<(Run, Flow)>);
impl Flows {
    /// Those that stay the same just go on.
    pub fn set(&mut self, gfx: &Rc<Gfx>, page: &VisualCollection, runs: &[Run], scale: f32) -> Result<()> {
        let mut old = std::mem::take(&mut self.0);
        for r in runs {
            let same = old.iter().position(|(o, f)| o == r && !f.light.stale() && !f.mask.stale());
            let flow = match same {
                Some(i) => old.swap_remove(i).1,
                None => {
                    let f = Flow::new(gfx, r, scale)?;
                    page.InsertAtTop(&f.visual)?;
                    f
                }
            };
            self.0.push((*r, flow));
        }
        old.iter().try_for_each(|(_, f)| page.Remove(&f.visual))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(share: Option<f32>) -> Run {
        Run { at: (20.0, 20.0), radius: 11.0, width: 2.4, share, col: Color::WHITE, halo: Color::WHITE }
    }
    #[test]
    fn the_tail_is_never_longer_than_what_is_filled_unless_that_is_next_to_nothing() {
        for p in 10..=100 {
            let r = run(Some(p as f32 / 100.0));
            assert!(r.tail() <= r.share.unwrap(), "{p}%");
        }
        assert!(run(Some(0.0)).tail() > 0.0);
    }
    #[test]
    fn it_rests_before_it_starts_again_but_not_when_it_goes_around() {
        let (way, all) = run(Some(0.5)).times();
        assert!(all > way + 0.6);
        let (way, all) = run(None).times();
        assert_eq!(way, all);
    }
}
