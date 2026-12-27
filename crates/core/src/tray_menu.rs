//! Focus transitions while an app shows a menu for its tray icon.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuFocus {
    #[default]
    Waiting,
    App,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foreground {
    Panel,
    Owner,
    Elsewhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    KeepWaiting,
    TrackOwner,
    WaitForExit,
    Clear,
    Close,
    Restore,
}

impl MenuFocus {
    pub fn change(self, foreground: Foreground, settled: bool, owner_alive: bool) -> Action {
        match (self, foreground, settled) {
            (_, Foreground::Owner, _) => Action::TrackOwner,
            (Self::App, Foreground::Panel, _) | (_, Foreground::Panel, true) => Action::Clear,
            (Self::Waiting, _, false) => Action::KeepWaiting,
            (Self::App, Foreground::Elsewhere, false) => Action::WaitForExit,
            (Self::App, Foreground::Elsewhere, true) if !owner_alive => Action::Restore,
            (_, Foreground::Elsewhere, true) => Action::Close,
        }
    }
}

/// What the panel does about a window that the program of an icon has opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Yield {
    Stay,
    /// Stay open, but below it.
    Below,
    Close,
}
/// `covered`: it can be seen, but is not always on top as the panel is. `ordinary`: a window as on the taskbar, not a menu.
/// `before`: it was open already when the icon was clicked, so it is not what the click was for.
pub fn make_way(covered: bool, ordinary: bool, before: bool) -> Yield {
    match (covered, ordinary, before) {
        (false, ..) | (_, true, true) => Yield::Stay,
        (_, true, false) => Yield::Close,
        (_, false, _) => Yield::Below,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_icon_opens_is_not_hidden_by_the_panel() {
        assert_eq!(make_way(false, false, false), Yield::Stay, "most menus are on top anyway, or not there yet");
        assert_eq!(make_way(true, false, false), Yield::Below, "the menu of Steam");
        assert_eq!(make_way(true, true, false), Yield::Close, "a window needs no panel next to it");
        assert_eq!(make_way(true, true, true), Yield::Stay, "the program only came forward to show its menu");
    }

    #[test]
    fn panel_activation_during_a_second_click_does_not_cancel_the_handoff() {
        assert_eq!(MenuFocus::Waiting.change(Foreground::Panel, false, true), Action::KeepWaiting);
        assert_eq!(MenuFocus::Waiting.change(Foreground::Owner, false, true), Action::TrackOwner);
        assert_eq!(MenuFocus::App.change(Foreground::Panel, false, true), Action::Clear);
    }

    #[test]
    fn exit_returns_to_the_tray_but_switching_away_dismisses_it() {
        assert_eq!(MenuFocus::App.change(Foreground::Elsewhere, false, true), Action::WaitForExit);
        assert_eq!(MenuFocus::App.change(Foreground::Elsewhere, true, false), Action::Restore);
        assert_eq!(MenuFocus::App.change(Foreground::Elsewhere, true, true), Action::Close);
        assert_eq!(MenuFocus::Waiting.change(Foreground::Elsewhere, true, false), Action::Close);
    }
}
