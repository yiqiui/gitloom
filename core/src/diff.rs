//! Unified diffs parsed into hunks, plus the layout needed for side-by-side rendering.

use crate::model::DiffSpec;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineKind {
    #[default]
    Context,
    Add,
    Delete,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: LineKind,
    pub text: String,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hunk {
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub lines: Vec<DiffLine>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileDiff {
    pub spec: DiffSpec,
    pub status: char,
    pub path: String,
    pub old_path: Option<String>,
    pub hunks: Vec<Hunk>,
    pub binary: bool,
    pub too_large: bool,
}

impl FileDiff {
    pub fn is_empty(&self) -> bool {
        self.hunks.is_empty() && !self.binary
    }
}

/// One half of a side-by-side row. `hl` lists the byte ranges that changed inside the line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SideLine {
    pub kind: LineKind,
    pub text: String,
    pub no: Option<u32>,
    pub hl: Vec<(usize, usize)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SideRow {
    pub left: Option<SideLine>,
    pub right: Option<SideLine>,
}

impl SideRow {
    pub fn changed(&self) -> bool {
        let is_change = |l: &Option<SideLine>| l.as_ref().is_some_and(|l| l.kind != LineKind::Context);
        is_change(&self.left) || is_change(&self.right)
    }
}

fn parse_range(s: &str) -> Option<(u32, u32)> {
    let s = s.strip_prefix('-').or_else(|| s.strip_prefix('+'))?;
    let mut it = s.split(',');
    let start = it.next()?.parse().ok()?;
    let count = it.next().and_then(|c| c.parse().ok()).unwrap_or(1);
    Some((start, count))
}

/// Parses `git diff` output for a single file.
pub fn parse_unified(input: &str, spec: &DiffSpec) -> FileDiff {
    let mut fd = FileDiff {
        spec: spec.clone(),
        path: spec.path().to_string(),
        status: spec.status(),
        ..FileDiff::default()
    };
    // (hunk, next old line number, next new line number)
    let mut hunk: Option<(Hunk, u32, u32)> = None;
    for raw in input.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.starts_with("Binary files") || line.starts_with("GIT binary patch") {
            fd.binary = true;
            continue;
        }
        if let Some(hdr) = line.strip_prefix("@@") {
            let mut it = hdr.split_whitespace();
            if let (Some((os, oc)), Some((ns, nc))) = (it.next().and_then(parse_range), it.next().and_then(parse_range)) {
                if let Some(h) = hunk.take() {
                    fd.hunks.push(h.0);
                }
                hunk = Some((Hunk { old_start: os, old_lines: oc, new_start: ns, new_lines: nc, lines: Vec::new() }, os, ns));
            }
            continue;
        }
        if hunk.is_some() {
            match line.chars().next() {
                Some('+') => {
                    let (h, _, nn) = hunk.as_mut().unwrap();
                    h.lines.push(DiffLine { kind: LineKind::Add, text: line[1..].to_string(), old_no: None, new_no: Some(*nn) });
                    *nn += 1;
                }
                Some('-') => {
                    let (h, on, _) = hunk.as_mut().unwrap();
                    h.lines.push(DiffLine { kind: LineKind::Delete, text: line[1..].to_string(), old_no: Some(*on), new_no: None });
                    *on += 1;
                }
                Some(' ') => {
                    let (h, on, nn) = hunk.as_mut().unwrap();
                    h.lines.push(DiffLine { kind: LineKind::Context, text: line[1..].to_string(), old_no: Some(*on), new_no: Some(*nn) });
                    *on += 1;
                    *nn += 1;
                }
                Some('\\') => {}
                _ => fd.hunks.push(hunk.take().unwrap().0),
            }
            continue;
        }
        if line.starts_with("new file mode") || line.starts_with("--- /dev/null") {
            fd.status = 'A';
        } else if line.starts_with("deleted file mode") || line.starts_with("+++ /dev/null") {
            fd.status = 'D';
        }
        if let Some(p) = line.strip_prefix("rename from ") {
            fd.old_path = Some(p.to_string());
            fd.status = 'R';
        }
        if let Some(p) = line.strip_prefix("rename to ") {
            fd.path = p.to_string();
        }
        if let Some(p) = line.strip_prefix("copy from ") {
            fd.old_path = Some(p.to_string());
            fd.status = 'C';
        }
        if let Some(p) = line.strip_prefix("copy to ") {
            fd.path = p.to_string();
        }
    }
    if let Some(h) = hunk.take() {
        fd.hunks.push(h.0);
    }
    if fd.old_path.as_deref() == Some(fd.path.as_str()) {
        fd.old_path = None;
    }
    fd
}

/// Refuse to materialize a single file diff larger than this.
pub const MAX_DIFF_BYTES: usize = 8 * 1024 * 1024;

/// Builds an "all lines added" diff for a file with no git side, e.g. an unversioned file.
pub fn from_bytes(bytes: &[u8], spec: &DiffSpec) -> FileDiff {
    let mut fd = FileDiff {
        spec: spec.clone(),
        path: spec.path().to_string(),
        status: 'A',
        ..FileDiff::default()
    };
    let probe = &bytes[..bytes.len().min(8000)];
    if probe.contains(&0) {
        fd.binary = true;
        return fd;
    }
    if bytes.len() > MAX_DIFF_BYTES {
        fd.too_large = true;
        return fd;
    }
    fd = from_text(&String::from_utf8_lossy(bytes), spec);
    fd
}

pub fn from_text(text: &str, spec: &DiffSpec) -> FileDiff {
    let mut fd = FileDiff {
        spec: spec.clone(),
        path: spec.path().to_string(),
        status: 'A',
        ..FileDiff::default()
    };
    let mut lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    let hunk = Hunk {
        old_start: 0,
        old_lines: 0,
        new_start: 1,
        new_lines: lines.len() as u32,
        lines: lines
            .iter()
            .enumerate()
            .map(|(i, l)| DiffLine {
                kind: LineKind::Add,
                text: l.to_string(),
                old_no: None,
                new_no: Some(i as u32 + 1),
            })
            .collect(),
    };
    fd.hunks.push(hunk);
    fd
}

/// Pairs deleted and added lines of each change so they can be shown next to each other.
pub fn side_by_side(hunks: &[Hunk]) -> Vec<SideRow> {
    let mut rows = Vec::new();
    for hunk in hunks {
        let lines = &hunk.lines;
        let hl = line_highlights(hunk);
        let mut i = 0;
        while i < lines.len() {
            let line = &lines[i];
            match line.kind {
                LineKind::Context => {
                    let side = Some(SideLine { kind: LineKind::Context, text: line.text.clone(), no: line.old_no, hl: Vec::new() });
                    rows.push(SideRow { left: side.clone(), right: side.clone() });
                    i += 1;
                }
                LineKind::Delete | LineKind::Add => {
                    let dels = &lines[i..];
                    let d = dels.iter().take_while(|l| l.kind == LineKind::Delete).count();
                    let adds = &lines[i + d..];
                    let a = adds.iter().take_while(|l| l.kind == LineKind::Add).count();
                    let (dels, adds) = (&lines[i..i + d], &lines[i + d..i + d + a]);
                    for k in 0..d.max(a) {
                        let (mut left, mut right) = (None, None);
                        match (dels.get(k), adds.get(k)) {
                            (Some(x), Some(y)) => {
                                left = Some(SideLine { kind: LineKind::Delete, text: x.text.clone(), no: x.old_no, hl: hl[i + k].clone() });
                                right = Some(SideLine { kind: LineKind::Add, text: y.text.clone(), no: y.new_no, hl: hl[i + d + k].clone() });
                            }
                            (Some(x), None) => left = Some(SideLine { kind: LineKind::Delete, text: x.text.clone(), no: x.old_no, hl: Vec::new() }),
                            (None, Some(y)) => right = Some(SideLine { kind: LineKind::Add, text: y.text.clone(), no: y.new_no, hl: Vec::new() }),
                            (None, None) => {}
                        }
                        rows.push(SideRow { left, right });
                    }
                    i += d + a;
                }
            }
        }
    }
    rows
}

/// Byte ranges changed inside the paired delete/add lines of a hunk, in the
/// same order and with the same indices as `hunk.lines`. Lines without a
/// counterpart (pure additions, pure deletions, context) stay empty. Unified
/// rendering uses this to paint word-level marks without changing the layout.
pub fn line_highlights(hunk: &Hunk) -> Vec<Vec<(usize, usize)>> {
    let lines = &hunk.lines;
    let mut out = vec![Vec::new(); lines.len()];
    let mut i = 0;
    while i < lines.len() {
        if lines[i].kind == LineKind::Context {
            i += 1;
            continue;
        }
        let d = lines[i..]
            .iter()
            .take_while(|l| l.kind == LineKind::Delete)
            .count();
        let a = lines[i + d..]
            .iter()
            .take_while(|l| l.kind == LineKind::Add)
            .count();
        for k in 0..d.min(a) {
            let (hx, hy) = inline_changes(&lines[i + k].text, &lines[i + d + k].text);
            out[i + k] = hx;
            out[i + d + k] = hy;
        }
        i += d + a;
    }
    out
}

/// Returns the byte ranges that differ between `a` and `b` (character level LCS).
/// Byte ranges of changed runs, `(removed, added)` in `(start, len)` form.
type ByteRanges = (Vec<(usize, usize)>, Vec<(usize, usize)>);

pub fn inline_changes(a: &str, b: &str) -> ByteRanges {
    let (pa, pb) = (a.as_bytes(), b.as_bytes());
    let mut start = 0;
    let min = pa.len().min(pb.len());
    while start < min && pa[start] == pb[start] {
        start += 1;
    }
    while !a.is_char_boundary(start) {
        start -= 1;
    }
    let (mut ea, mut eb) = (pa.len(), pb.len());
    while ea > start && eb > start && pa[ea - 1] == pb[eb - 1] {
        ea -= 1;
        eb -= 1;
    }
    while !a.is_char_boundary(ea) {
        ea += 1;
        eb += 1;
    }
    let whole = (vec![(start, ea)], vec![(start, eb)]);
    let (mid_a, mid_b) = (&a[start..ea], &b[start..eb]);
    if mid_a.is_empty() && mid_b.is_empty() {
        return (Vec::new(), Vec::new());
    }
    if mid_a.is_empty() || mid_b.is_empty() {
        return whole;
    }
    let (ca, cb): (Vec<char>, Vec<char>) = (mid_a.chars().collect(), mid_b.chars().collect());
    let (n, m) = (ca.len(), cb.len());
    if n.saturating_mul(m) > 1_000_000 {
        return whole;
    }
    // dp[i][j] = LCS length of ca[i..] and cb[j..]
    let mut dp = vec![0u32; (n + 1) * (m + 1)];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i * (m + 1) + j] = if ca[i] == cb[j] {
                dp[(i + 1) * (m + 1) + j + 1] + 1
            } else {
                dp[(i + 1) * (m + 1) + j].max(dp[i * (m + 1) + j + 1])
            };
        }
    }
    let (mut changed_a, mut changed_b) = (vec![false; n], vec![false; m]);
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if ca[i] == cb[j] {
            i += 1;
            j += 1;
        } else if dp[(i + 1) * (m + 1) + j] >= dp[i * (m + 1) + j + 1] {
            changed_a[i] = true;
            i += 1;
        } else {
            changed_b[j] = true;
            j += 1;
        }
    }
    while i < n {
        changed_a[i] = true;
        i += 1;
    }
    while j < m {
        changed_b[j] = true;
        j += 1;
    }
    (runs(&ca, &changed_a, start), runs(&cb, &changed_b, start))
}

fn runs(chars: &[char], changed: &[bool], offset: usize) -> Vec<(usize, usize)> {
    let (mut out, mut byte, mut run) = (Vec::new(), offset, None);
    for (k, &c) in chars.iter().enumerate() {
        if changed[k] {
            run = run.or(Some(byte));
        } else if let Some(s) = run.take() {
            out.push((s, byte));
        }
        byte += c.len_utf8();
    }
    if let Some(s) = run {
        out.push((s, byte));
    }
    out
}

/// Applies one hunk to the whole pre-image text and returns the result.
///
/// `lines` selects individual hunk lines (same indexing as `hunk.lines`).
/// `None` applies the complete hunk. `reverse` turns the new side back into
/// the old side, which is what unstaging or discarding a hunk needs. Only the
/// lines covered by the hunk are rewritten; everything else keeps its order.
pub fn apply_hunk(base: &str, hunk: &Hunk, lines: Option<&[bool]>, reverse: bool) -> String {
    let crlf = base.contains("\r\n") || hunk.lines.iter().any(|l| l.text.ends_with('\r'));
    let mut base_lines: Vec<String> = base
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .collect();
    let trailing = base_lines.last().map(|l| l.is_empty()).unwrap_or(true);
    if trailing {
        base_lines.pop();
    }
    let (start, count) = if reverse {
        (
            if hunk.new_lines == 0 { hunk.new_start as usize } else { (hunk.new_start as usize).saturating_sub(1) },
            hunk.new_lines as usize,
        )
    } else {
        (
            if hunk.old_lines == 0 { hunk.old_start as usize } else { (hunk.old_start as usize).saturating_sub(1) },
            hunk.old_lines as usize,
        )
    };
    let start = start.min(base_lines.len());
    let end = (start + count).min(base_lines.len());
    let mut replacement: Vec<String> = Vec::new();
    for (i, line) in hunk.lines.iter().enumerate() {
        let selected = lines.map(|s| s.get(i).copied().unwrap_or(false)).unwrap_or(true);
        let text = line.text.strip_suffix('\r').unwrap_or(&line.text).to_string();
        match (line.kind, reverse, selected) {
            (LineKind::Context, _, _) => replacement.push(text),
            (LineKind::Add, false, true) => replacement.push(text),
            (LineKind::Add, false, false) => {}
            (LineKind::Delete, false, false) => replacement.push(text),
            (LineKind::Delete, false, true) => {}
            (LineKind::Add, true, true) => {}
            (LineKind::Add, true, false) => replacement.push(text),
            (LineKind::Delete, true, true) => replacement.push(text),
            (LineKind::Delete, true, false) => {}
        }
    }
    let mut out: Vec<String> = Vec::new();
    out.extend_from_slice(&base_lines[..start]);
    out.extend(replacement);
    out.extend_from_slice(&base_lines[end..]);
    let sep = if crlf { "\r\n" } else { "\n" };
    let mut result = out.join(sep);
    if trailing && !result.is_empty() {
        result.push_str(sep);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> DiffSpec {
        DiffSpec::Work { path: "a.txt".into(), staged: false }
    }

    #[test]
    fn parses_hunks_and_line_numbers() {
        let raw = "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -1,4 +1,4 @@\n one\n-two\n+TWO\n three\n\\ No newline at end of file\n";
        let fd = parse_unified(raw, &spec());
        assert_eq!(fd.hunks.len(), 1);
        let lines = &fd.hunks[0].lines;
        assert_eq!(lines.len(), 4);
        assert_eq!((lines[1].kind, lines[1].old_no, lines[1].new_no), (LineKind::Delete, Some(2), None));
        assert_eq!((lines[2].kind, lines[2].old_no, lines[2].new_no), (LineKind::Add, None, Some(2)));
    }

    #[test]
    fn detects_new_binary_and_rename() {
        let new = parse_unified("diff --git a/n b/n\nnew file mode 100644\n--- /dev/null\n+++ b/n\n@@ -0,0 +1,1 @@\n+x\n", &spec());
        assert_eq!(new.status, 'A');
        let bin = parse_unified("diff --git a/n b/n\nBinary files a/n and b/n differ\n", &spec());
        assert!(bin.binary);
        let ren = parse_unified("diff --git a/o b/n\nsimilarity index 90%\nrename from o\nrename to n\n", &spec());
        assert_eq!((ren.status, ren.old_path.as_deref(), ren.path.as_str()), ('R', Some("o"), "n"));
    }

    #[test]
    fn whole_file_diff_is_all_added() {
        let fd = from_text("a\r\nb\n", &spec());
        assert_eq!(fd.hunks[0].lines.len(), 2);
        assert!(fd.hunks[0].lines.iter().all(|l| l.kind == LineKind::Add));
        assert!(from_bytes(b"a\0b", &spec()).binary);
    }

    #[test]
    fn side_by_side_pairs_changes() {
        let raw = "@@ -1,5 +1,5 @@\n a\n-b\n-c\n+B\n d\n+e\n";
        let fd = parse_unified(raw, &spec());
        let rows = side_by_side(&fd.hunks);
        assert_eq!(rows.len(), 5);
        assert!(rows[0].left.as_ref().unwrap().no == Some(1) && !rows[0].changed());
        assert_eq!(rows[1].left.as_ref().unwrap().text, "b");
        assert_eq!(rows[1].right.as_ref().unwrap().text, "B");
        assert!(!rows[1].right.as_ref().unwrap().hl.is_empty());
        assert!(rows[2].right.is_none());
        assert!(rows[4].left.is_none());
    }

    #[test]
    fn inline_changes_marks_middle_only() {
        let (a, b) = inline_changes("abc def", "abc xyz");
        assert_eq!(a, vec![(4, 7)]);
        assert_eq!(b, vec![(4, 7)]);
        let (a, b) = inline_changes("same", "same");
        assert!(a.is_empty() && b.is_empty());
        let (a, _) = inline_changes("中文abc", "中文x");
        assert_eq!(a, vec![(6, 9)]);
    }

    #[test]
    fn line_highlights_align_with_unified_lines() {
        let raw = "@@ -1,4 +1,5 @@\n a\n-let x = 1;\n-keep\n+let x = 2;\n+keep\n+tail\n";
        let fd = parse_unified(raw, &spec());
        let hl = line_highlights(&fd.hunks[0]);
        assert_eq!(hl.len(), 6);
        assert!(hl[0].is_empty());
        assert_eq!(hl[1], vec![(8, 9)]);
        assert_eq!(hl[3], vec![(8, 9)]);
        // Unchanged pairs, pure context and an unmatched addition stay plain.
        assert!(hl[2].is_empty());
        assert!(hl[4].is_empty());
        assert!(hl[5].is_empty());
    }

    #[test]
    fn apply_hunk_roundtrips_whole_and_partial_changes() {
        let raw = "@@ -1,3 +1,4 @@\n a\n+b2\n b\n-c\n+C\n";
        let fd = parse_unified(raw, &spec());
        let h = &fd.hunks[0];
        let base = "a\nb\nc\n";
        let applied = apply_hunk(base, h, None, false);
        assert_eq!(applied, "a\nb2\nb\nC\n");
        assert_eq!(apply_hunk(&applied, h, None, true), base);
        // Only the added line is staged; the deletion stays unapplied.
        let sel = [false, true, false, false, false];
        assert_eq!(apply_hunk(base, h, Some(&sel), false), "a\nb2\nb\nc\n");
        // Applying nothing is a no-op.
        let none = [false; 5];
        assert_eq!(apply_hunk(base, h, Some(&none), false), base);
    }

    #[test]
    fn apply_hunk_handles_new_files_and_crlf() {
        let fd = from_text("a\r\nb\r\n", &spec());
        let h = &fd.hunks[0];
        // A brand-new file has no base and takes the hunk's rendered (LF) text.
        assert_eq!(apply_hunk("", h, None, false), "a\nb\n");
        // With an existing CRLF file, the inserted lines keep CRLF endings.
        assert_eq!(apply_hunk("x\r\ny\r\n", h, None, false), "a\r\nb\r\nx\r\ny\r\n");
        assert_eq!(apply_hunk("a\r\nb\r\n", h, None, true), "");
    }
}
