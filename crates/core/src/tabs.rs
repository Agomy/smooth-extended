//! Which tab of a window is which. Its tabs are known by a number, and what stands on them only by name.

/// Put the tabs in the order in which their names stand in the window. Those with the same name keep their order among each other, and
/// those nobody found a name for come last.
pub fn sort<T>(tabs: Vec<T>, name: impl Fn(&T) -> &str, shown: &[String]) -> Vec<T> {
    let mut rest: Vec<Option<T>> = tabs.into_iter().map(Some).collect();
    let mut out = vec![];
    for s in shown {
        let fits = |t: &&mut Option<T>| t.as_ref().is_some_and(|t| name(t) == s);
        out.extend(rest.iter_mut().find(fits).and_then(Option::take));
    }
    out.extend(rest.into_iter().flatten());
    out
}
/// Put the tabs as they were the last time, and those that are new behind them.
pub fn keep<T>(mut tabs: Vec<T>, id: impl Fn(&T) -> isize, before: &[isize]) -> Vec<T> {
    tabs.sort_by_key(|t| before.iter().position(|b| *b == id(t)).unwrap_or(usize::MAX));
    tabs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_stand_as_in_their_window() {
        let shown = ["Music", "Pictures", "Music"].map(String::from);
        let tabs = vec![(1, "Pictures"), (2, "Music"), (3, "New"), (4, "Music")];
        let order: Vec<_> = sort(tabs, |t| t.1, &shown).iter().map(|t| t.0).collect();
        assert_eq!(order, [2, 1, 4, 3]);
        assert_eq!(sort(vec![(1, "a"), (2, "b")], |t| t.1, &[]), [(1, "a"), (2, "b")], "nobody could read them");
    }
    #[test]
    fn a_click_on_another_tab_does_not_move_them() {
        // The one in front comes first when they are listed.
        assert_eq!(keep(vec![3, 1, 2], |t| *t, &[1, 2, 3]), [1, 2, 3]);
        assert_eq!(keep(vec![4, 3, 1], |t| *t, &[1, 2, 3]), [1, 3, 4]);
    }
}
