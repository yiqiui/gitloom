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
    /// Line color identity for each lane in `lanes_out`. A commit continues
    /// the color of the line entering its position.
    pub out_colors: Vec<usize>,
    /// Lanes the parents were placed in.
    pub parent_lanes: Vec<usize>,
    /// Lane that directly owns the line reaching the next row's commit. Used to
    /// keep a branch-coloured line continuous when its lane changes on reuse.
    pub lanes_below: Vec<Option<usize>>,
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
        let mut below: Vec<Option<usize>> = lanes
            .iter()
            .enumerate()
            .map(|(lane, target)| target.is_some().then_some(lane))
            .collect();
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
                below[k] = Some(pos);
                parent_lanes.push(k);
                continue;
            }
            let k = match free.pop() {
                Some(k) => k,
                None => {
                    lanes.push(Some(pid));
                    below.push(Some(pos));
                    lanes.len() - 1
                }
            };
            lanes[k] = Some(pid);
            below[k] = Some(pos);
            parent_lanes.push(k);
        }
        while lanes.last() == Some(&None) {
            lanes.pop();
        }
        while below.last() == Some(&None) {
            below.pop();
        }
        while lanes.len() < below.len() {
            lanes.push(None);
        }
        while below.len() < lanes.len() {
            below.push(None);
        }
        rows.push(GraphRow {
            pos,
            lanes_in,
            lanes_out: lanes.clone(),
            out_colors: below.iter().map(|c| c.unwrap_or(0)).collect(),
            parent_lanes,
            lanes_below: below,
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

    #[test]
    fn cross_lane_parent_connects_to_existing_lane() {
        // A side branch (b, c) brings an older fork point into a lane that is
        // already active lower down, as with a merge of an older feature branch.
        let (cs, ix) = commits(&[
            ("m", &["d", "b"]),
            ("d", &["c"]),
            ("c", &["a"]),
            ("b", &["a"]),
            ("a", &[]),
        ]);
        let rows = build_graph(&cs, &ix);
        assert_eq!(rows.len(), 5);
        // Merge parents keep the two lanes they were placed in.
        assert_eq!(rows[0].parent_lanes, vec![0, 1]);
        // `b` sits on lane 1 and joins `a` on lane 0 without creating a third lane.
        assert_eq!(rows[3].pos, 1);
        assert_eq!(rows[3].parent_lanes, vec![0]);
        assert!(rows.iter().all(|r| r.lanes_in.len() <= 2 && r.lanes_out.len() <= 2));
        assert_eq!(rows[4].pos, 0);
        assert!(rows[4].lanes_out.is_empty());
    }

    #[test]
    fn shared_older_fork_keeps_the_existing_lane() {
        // Both the side branch and the continuing first-parent line land on `b`.
        let (cs, ix) = commits(&[
            ("m", &["d", "c"]),
            ("c", &["b"]),
            ("d", &["b"]),
            ("b", &["a"]),
            ("a", &[]),
        ]);
        let rows = build_graph(&cs, &ix);
        // The merge's first-parent `c` continues lane 0. The side branch `d`
        // is still pointing at `b` on lane 1 and joins that lane in place.
        assert_eq!(rows[1].parent_lanes, vec![1]);
        assert_eq!(rows[2].parent_lanes, vec![1]);
        // `d` joins the already-running `b` lane; that rail is not overwritten.
        assert_eq!(rows[2].lanes_in[1], Some(3));
        assert_eq!(rows[3].lanes_in[1], Some(3));
        assert_eq!(rows[1].lanes_below[1], Some(1));
        assert!(rows.iter().all(|r| r.lanes_below.len() == r.lanes_out.len()));
    }
}
