//! Which of a list's items an edit keeps, for state that goes by item.
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

/// For each item of `new`, the one of `old` whose state it takes: an equal one, or else the one between
/// the same neighbours, if that is gone. An item without one is new.
pub(super) fn carry_over<K: Eq + Hash>(old: &[K], new: &[K]) -> Vec<Option<usize>> {
    let mut places: HashMap<&K, VecDeque<usize>> = HashMap::new();
    for (i, item) in old.iter().enumerate() { places.entry(item).or_default().push_back(i) }
    let mut from: Vec<Option<usize>> = new.iter().map(|item| places.get_mut(item)?.pop_front()).collect();
    let mut free = vec![true; old.len()];
    for &i in from.iter().flatten() { free[i] = false }
    for n in 0..from.len() {
        if from[n].is_some() { continue }
        let after = if n == 0 { Some(0) } else { from[n - 1].map(|i| i + 1) };
        let before = if n + 1 == from.len() { old.len().checked_sub(1) } else { from[n + 1].and_then(|i| i.checked_sub(1)) };
        from[n] = after.into_iter().chain(before).find(|&i| free.get(i) == Some(&true));
        if let Some(i) = from[n] { free[i] = false }
    }
    from
}
