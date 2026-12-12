//! What changed in the design's timeline between two looks at it, one entry per feature, for
//! a host page that records how a design was built (`solidcraft.onTimeline`, docs/browser-api.md).
//! Pure: the browser API compares the document it saw last with the one open now.

use serde::Serialize;

/// What a feature is, as an entry names it.
pub struct Key<'a> {
    pub id: u64,
    pub name: &'a str,
    pub kind: &'a str,
    pub suppressed: bool,
}

/// One feature's change.
#[derive(Debug, PartialEq, Serialize)]
pub struct Change {
    /// `added`, `removed`, `edited`, `renamed`, `moved`, `suppressed` or `unsuppressed`.
    pub op: &'static str,
    pub id: u64,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    /// The name before, for `renamed`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Its place in the timeline now (0 first); before, for `removed`.
    pub index: usize,
}

/// The changes from `old` to `new`, in timeline order: removals first, then each feature of the
/// new timeline that was added, moved or changed. `same` tells whether a feature kept everything
/// but its name and suppression.
pub fn diff<F>(old: &[F], new: &[F], key: impl Fn(&F) -> Key<'_>, same: impl Fn(&F, &F) -> bool) -> Vec<Change> {
    let change = |op, k: &Key<'_>, index, from: Option<&str>| Change {
        op,
        id: k.id,
        kind: k.kind.to_owned(),
        name: k.name.to_owned(),
        from: from.map(str::to_owned),
        index,
    };
    let position = |list: &[F], id: u64| list.iter().position(|f| key(f).id == id);
    let mut out = Vec::new();
    for (i, f) in old.iter().enumerate() {
        let k = key(f);
        if position(new, k.id).is_none() {
            out.push(change("removed", &k, i, None));
        }
    }
    // The order of the features both keep, to tell a move from a neighbour's add or removal.
    let kept_old: Vec<u64> = old.iter().map(|f| key(f).id).filter(|id| position(new, *id).is_some()).collect();
    let kept_new: Vec<u64> = new.iter().map(|f| key(f).id).filter(|id| position(old, *id).is_some()).collect();
    for (i, f) in new.iter().enumerate() {
        let k = key(f);
        let Some(j) = position(old, k.id) else {
            out.push(change("added", &k, i, None));
            continue;
        };
        let was = &old[j];
        let w = key(was);
        if kept_old.iter().position(|id| *id == k.id) != kept_new.iter().position(|id| *id == k.id) {
            out.push(change("moved", &k, i, None));
        }
        if w.suppressed != k.suppressed {
            out.push(change(if k.suppressed { "suppressed" } else { "unsuppressed" }, &k, i, None));
        }
        if w.name != k.name {
            out.push(change("renamed", &k, i, Some(w.name)));
        }
        if !same(was, f) {
            out.push(change("edited", &k, i, None));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, PartialEq)]
    struct F {
        id: u64,
        name: &'static str,
        kind: &'static str,
        suppressed: bool,
        depth: u32,
    }
    fn f(id: u64, name: &'static str, depth: u32) -> F {
        F { id, name, kind: "Extrude", suppressed: false, depth }
    }
    fn run(old: &[F], new: &[F]) -> Vec<(&'static str, u64)> {
        diff(old, new, |f| Key { id: f.id, name: f.name, kind: f.kind, suppressed: f.suppressed }, |a, b| a.depth == b.depth)
            .into_iter()
            .map(|c| (c.op, c.id))
            .collect()
    }

    #[test]
    fn names_each_change_once() {
        let old = [f(1, "Sketch 1", 0), f(2, "Extrude 1", 10), f(3, "Fillet 1", 1)];
        assert!(run(&old, &old).is_empty());
        // Added at the end, a neighbour removed: neither is a move.
        assert_eq!(run(&old, &[f(1, "Sketch 1", 0), f(3, "Fillet 1", 1), f(4, "Hole 1", 6)]), [("removed", 2), ("added", 4)]);
        // A depth changed, a name changed, one suppressed.
        let mut s = f(3, "Fillet 1", 1);
        s.suppressed = true;
        assert_eq!(
            run(&old, &[f(1, "Sketch 1", 0), f(2, "Boss", 12), s]),
            [("renamed", 2), ("edited", 2), ("suppressed", 3)]
        );
        // Two swapped: both moved, nothing else.
        assert_eq!(run(&old, &[f(1, "Sketch 1", 0), f(3, "Fillet 1", 1), f(2, "Extrude 1", 10)]), [("moved", 3), ("moved", 2)]);
    }
}
