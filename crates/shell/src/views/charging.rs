//! The ring of a device that is being charged: it glows, and light runs along it as far as it is full.
use super::light;
use crate::ui::Ui;
use smooth_compose::charge::Run;
use smooth_core::color::Color;
use smooth_core::gear::Charge;

/// How far it glows, as parts of its width, and how bright there.
const GLOW: [(f32, f32); 3] = [(3.4, 0.07), (2.5, 0.11), (1.7, 0.18)];

/// Whether anything runs: not in a full one, and not for those who want less of that.
fn runs(b: &Charge, moves: bool, sparing: bool) -> bool {
    b.percent != Some(100) && moves && !sparing
}
/// Draws it, unless nothing may glow: then something else has to say so.
pub fn ring(ui: &mut Ui, (x, y): (f32, f32), radius: f32, width: f32, b: &Charge) -> bool {
    if light::plain(ui.st) {
        return false;
    }
    let (col, share) = (ui.c.good, b.percent.map(|p| p as f32 / 100.0));
    let full = share.unwrap_or(1.0);
    ui.p.ring(x, y, radius, width, 0.0, col, ui.c.track);
    for (k, a) in GLOW {
        ui.p.arc(x, y, radius, width * k, 0.0, full, col.alpha(a));
    }
    ui.p.arc(x, y, radius, width, 0.0, full, col);
    if runs(b, ui.st.moves(), ui.st.cfg.look.sparing) {
        ui.out.runs.push(Run { at: (x, y), radius, width, share, col: col.mix(Color::WHITE, 0.65), halo: col });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_runs_in_a_full_one_or_for_those_who_want_less() {
        let b = |percent| Charge { percent, charging: true, guessed: false };
        assert!(runs(&b(Some(40)), true, false) && runs(&b(None), true, false));
        assert!(!runs(&b(Some(100)), true, false));
        assert!(!runs(&b(Some(40)), false, false) && !runs(&b(Some(40)), true, true));
    }
}
