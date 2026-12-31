//! Bars, sliders and rings that glow. All of them are drawn here, so that they look the same everywhere.
use crate::state::State;
use crate::ui::Ui;
use smooth_core::color::Color;
use smooth_core::config::Glass;
use smooth_core::{rect, Rect};

/// How far the light reaches around a bar, and how strong it is there.
const REACH: [(f32, f32); 3] = [(5.0, 0.07), (3.0, 0.11), (1.5, 0.16)];

/// No light and no colour that runs: where nothing shines through the glass, and while power is short.
pub fn plain(st: &State) -> bool {
    st.contrast.is_some() || !st.look.transparency || st.cfg.look.glass == Glass::Solid || st.saving()
}
/// The bright end of a bar.
fn tip(ui: &Ui, col: Color) -> Color {
    if ui.c.dark {
        col.mix(Color::WHITE, 0.45)
    } else {
        col
    }
}
/// The filled part of a bar, which changes from one colour to the next.
pub fn run(ui: &Ui, f: Rect, stops: &[(f32, Color)]) {
    let q = f.h / 2.0;
    if !plain(ui.st) {
        for (d, a) in REACH {
            let far: Vec<_> = stops.iter().map(|s| (s.0, s.1.alpha(a))).collect();
            ui.p.fill_gradient(f.inset(-d, -d), q + d, &far, true);
        }
    }
    ui.p.fill_gradient(f, q, stops, true);
}
/// The filled part of a bar, brightest at its end.
fn filled(ui: &Ui, f: Rect, col: Color, turned: bool) {
    let q = f.h / 2.0;
    if plain(ui.st) {
        return ui.p.fill(f, q, col);
    }
    for (d, a) in REACH {
        ui.p.fill(f.inset(-d, -d), q + d, col.alpha(col.a * a));
    }
    let mut stops = [(0.0, col.alpha(col.a * 0.6)), (0.75, col), (1.0, tip(ui, col))];
    if turned {
        stops = [(0.0, stops[2].1), (0.25, col), (1.0, stops[0].1)];
    }
    ui.p.fill_gradient(f, q, &stops, true);
}
/// A bar, filled as far as `share` of it.
pub fn beam(ui: &Ui, r: Rect, share: f32, col: Color) {
    beam_on(ui, r, share, col, ui.c.track);
}
/// The same with another colour for what is empty.
pub fn beam_on(ui: &Ui, r: Rect, share: f32, col: Color, track: Color) {
    ui.p.fill(r, r.h / 2.0, track);
    if share > 0.0 {
        filled(ui, rect(r.x, r.y, (r.w * share.min(1.0)).max(r.h), r.h), col, false);
    }
}
/// One that runs from left to right in every language, as a song does.
pub fn beam_fixed(ui: &Ui, r: Rect, share: f32, col: Color) {
    ui.p.fill(r, r.h / 2.0, ui.c.track);
    filled(ui, ui.fixed(rect(r.x, r.y, (r.w * share.clamp(0.0, 1.0)).max(r.h), r.h), r), col, ui.p.mirrored());
}
/// What one takes hold of on a bar.
pub fn knob(ui: &Ui, x: f32, y: f32, radius: f32, col: Color) {
    if !plain(ui.st) {
        for (d, a) in [(4.0, 0.10), (2.0, 0.16)] {
            ui.p.circle(x, y, radius + d, col.alpha(a));
        }
    }
    ui.p.circle(x, y, radius, col);
}
/// The colour of such glass, and of the light in it. Under dark words it may only get brighter, under bright ones only darker.
fn tones(col: Color, words: Color) -> (Color, Color) {
    if words.luminance() > 0.5 {
        (col.mix(Color::BLACK, 0.24), col)
    } else {
        (col, col.mix(Color::WHITE, 0.42))
    }
}
/// The filled part of something as thick as a button: coloured glass, lit from below, with light on its edge. What is written on it
/// is never harder to read than on the plain colour.
pub fn slab(ui: &Ui, f: Rect, q: f32) {
    let col = ui.c.accent;
    if plain(ui.st) {
        return ui.p.fill(f, q, col);
    }
    for (d, a) in [(4.0, 0.05), (2.0, 0.10)] {
        ui.p.fill(f.inset(-d, -d), q + d, col.alpha(a));
    }
    let (base, light) = tones(col, ui.c.on_accent);
    ui.p.fill(f, q, base);
    ui.p.fill_light(f, q, (f.cx(), f.bottom() + f.h * 0.15), (f.w * 0.75, f.h * 1.05), light, light.alpha(0.0));
    ui.p.stroke(f, q, 1.0, col.mix(Color::WHITE, 0.55).alpha(0.6));
}
/// A ring with a little light around the part that is filled.
pub fn ring(ui: &Ui, (x, y): (f32, f32), radius: f32, width: f32, v: f32, col: Color, track: Color) {
    if v > 0.0 && !plain(ui.st) {
        for (k, a) in [(2.4, 0.08), (1.7, 0.13)] {
            ui.p.ring(x, y, radius, width * k, v, col.alpha(col.a * a), col.alpha(0.0));
        }
    }
    ui.p.ring(x, y, radius, width, v, col, track);
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::color::Palette;

    #[test]
    fn words_on_lit_glass_are_as_readable_as_before() {
        for h in 0..36 {
            for dark in [false, true] {
                let p = Palette::new(dark, Color::from_hsl(h as f32 / 36.0, 0.8, 0.5), 0.5);
                let (base, light) = tones(p.accent, p.on_accent);
                for c in [base, light] {
                    assert!(p.on_accent.contrast(c) >= p.on_accent.contrast(p.accent) - 1e-3, "hue {h} dark {dark}");
                }
            }
        }
    }
}
