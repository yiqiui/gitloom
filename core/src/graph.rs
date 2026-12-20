//! Lays out the commit graph: every commit gets a lane, like IDEA's log.

use std::collections::HashMap;

use crate::model::Commit;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GraphRow {
    /// Lane of the commit itself.
    pub pos: usize,
    /// Lanes entering the row from above, by commit index.
    pub lanes_in: Vec<Option<usize>>,
    /// Lanes leaving the row downwards, holding the parents.
    pub lanes_out: Vec<Option<usize>>,
    /// Lanes the parents were placed in.
    pub parent_lanes: Vec<usize>,
}

/// Colors used for graph lanes, taken from IDEA's log palette.
pub const LANE_COLORS: [&str; 10] = [
    "#E4B84D", "#5FA8E8", "#6CBF73", "#C77Dbb", "#E0823D", "#4FBFB2", "#B487C8", "#A3B18A",
    "#D96C6C", "#8AA2C8",
];

/// `index` maps commit hashes to their position in `commits`. Parents outside the list get an
/// anonymous id so their lane still continues below the last loaded commit.
pub fn build_graph(commits: &[Commit], index: &HashMap<&str, usize>) -> Vec<GraphRow> {
    let mut lanes: Vec<Option<usize>> = Vec::new();
    let mut next_id = commits.len();
    let mut unknown: HashMap<&str, usize> = HashMap::new();
    let mut rows = Vec::with_capacity(commits.len());
    for (i, c) in commits.iter().enumerate() {
        let mut pos = lanes.iter().position(|l| *l == Some(i));
        if pos.is_none() {
            lanes.push(Some(i));
            pos = Some(lanes.len() - 1);
        }
        let pos = pos.unwrap_or(0);
        let lanes_in = lanes.clone();
        for l in lanes.iter_mut() {
            if *l == Some(i) {
                *l = None;
            }
        }
        // The commit's own lane is preferred for its first parent.
        let mut free: Vec<usize> = (0..lanes.len()).filter(|k| lanes[*k].is_none()).collect();
        if let Some(p) = free.iter().position(|k| *k == pos) {
            free.swap(0, p);
        }
        let mut parent_lanes = Vec::new();
        for p in &c.parents {
            let pid = match index.get(p.as_str()) {
                Some(&x) => x,
                None => *unknown.entry(p.as_str()).or_insert_with(|| {
                    next_id += 1;
                    next_id - 1
                }),
            };
            if let Some(k) = lanes.iter().position(|l| *l == Some(pid)) {
                parent_lanes.push(k);
                continue;
            }
            let k = match free.pop() {
                Some(k) => k,
                None => {
                    lanes.push(Some(pid));
                    lanes.len() - 1
                }
            };
            lanes[k] = Some(pid);
            parent_lanes.push(k);
        }
        while lanes.last() == Some(&None) {
            lanes.pop();
        }
        rows.push(GraphRow {
            pos,
            lanes_in,
            lanes_out: lanes.clone(),
            parent_lanes,
        });
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Children come first, parents after.
    fn commits<'a>(specs: &[(&'a str, &'a [&'a str])]) -> (Vec<Commit>, HashMap<&'a str, usize>) {
        let commits: Vec<Commit> = specs
            .iter()
            .map(|(h, ps)| Commit {
                hash: h.to_string(),
                parents: ps.iter().map(|p| p.to_string()).collect(),
                ..Commit::default()
            })
            .collect();
        let index = specs
            .iter()
            .enumerate()
            .map(|(i, (h, _))| (*h, i))
            .collect();
        (commits, index)
    }

    #[test]
    fn linear_history_uses_one_lane() {
        let (cs, ix) = commits(&[("c", &["b"]), ("b", &["a"]), ("a", &[])]);
        let rows = build_graph(&cs, &ix);
        assert!(rows.iter().all(|r| r.pos == 0 && r.lanes_in.len() == 1));
        // The root commit ends the only lane.
        assert!(rows[2].lanes_out.is_empty());
    }

    #[test]
    fn merge_gets_extra_lane_for_second_parent() {
        let (cs, ix) = commits(&[("m", &["d", "b"]), ("d", &["b"]), ("b", &["a"]), ("a", &[])]);
        let rows = build_graph(&cs, &ix);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].parent_lanes.len(), 2);
        assert!(rows[0].lanes_out.len() >= 2);
        // Every parent lane is within the outgoing lanes.
        for r in &rows {
            for k in &r.parent_lanes {
                assert!(r.lanes_out.get(*k).is_some_and(Option::is_some));
            }
            assert!(r.pos < r.lanes_in.len());
        }
        assert!(rows[3].lanes_out.is_empty());
    }
}
