//! The diff text as rows to show: a heading per file, a marker where each hunk
//! starts, and the code lines with their numbers; git's metadata left out.

#[derive(Debug, PartialEq)]
pub enum DiffRow {
    /// Before every file but the first.
    Space,
    File {
        path: String,
        added: usize,
        removed: usize,
    },
    /// Where a hunk starts in the current state of the file.
    HunkStart(usize),
    Line {
        kind: LineKind,
        /// In the reference commit; `None` for an added line.
        old: Option<usize>,
        /// In the current state; `None` for a removed line.
        new: Option<usize>,
        code: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineKind {
    Added,
    Removed,
    Unchanged,
}

/// Line numbers to come in the old and the new state, once a hunk started.
#[derive(Default)]
struct Reading {
    file: Option<usize>,
    numbers: Option<(usize, usize)>,
}

pub fn rows_of(text: &str) -> Vec<DiffRow> {
    let mut rows = Vec::new();
    let mut reading = Reading::default();
    for line in text.lines() {
        if let Some(path) = line.strip_prefix("diff --git ") {
            start_file(&mut rows, &mut reading, path);
        } else if let Some(numbers) = hunk_numbers(line) {
            reading.numbers = Some(numbers);
            rows.push(DiffRow::HunkStart(numbers.1));
        } else if let Some(numbers) = reading.numbers.as_mut() {
            if let Some(row) = code_line(line, numbers) {
                count(&mut rows, reading.file, &row);
                rows.push(row);
            }
        }
    }
    rows
}

fn start_file(rows: &mut Vec<DiffRow>, reading: &mut Reading, paths: &str) {
    if !rows.is_empty() {
        rows.push(DiffRow::Space);
    }
    let path = paths.rsplit_once(" b/").map_or(paths, |(_, path)| path);
    *reading = Reading {
        file: Some(rows.len()),
        numbers: None,
    };
    rows.push(DiffRow::File {
        path: path.trim_matches('"').to_string(),
        added: 0,
        removed: 0,
    });
}

/// `@@ -12,3 +14,5 @@`: the old part starts at line 12, the new one at 14.
fn hunk_numbers(line: &str) -> Option<(usize, usize)> {
    let mut parts = line.strip_prefix("@@ -")?.split(' ');
    let old = parts.next()?.split(',').next()?.parse().ok()?;
    let new = parts
        .next()?
        .strip_prefix('+')?
        .split(',')
        .next()?
        .parse()
        .ok()?;
    Some((old, new))
}

/// `None` for git's remarks, like `\ No newline at end of file`.
fn code_line(line: &str, (old, new): &mut (usize, usize)) -> Option<DiffRow> {
    let mut chars = line.chars();
    let (kind, numbers) = match chars.next() {
        Some('+') => (LineKind::Added, (None, Some(*new))),
        Some('-') => (LineKind::Removed, (Some(*old), None)),
        Some(' ') | None => (LineKind::Unchanged, (Some(*old), Some(*new))),
        _ => return None,
    };
    *old += numbers.0.is_some() as usize;
    *new += numbers.1.is_some() as usize;
    Some(DiffRow::Line {
        kind,
        old: numbers.0,
        new: numbers.1,
        code: chars.as_str().to_string(),
    })
}

/// Adds the line to the counts of its file's heading.
fn count(rows: &mut [DiffRow], file: Option<usize>, line: &DiffRow) {
    let (Some(file), DiffRow::Line { kind, .. }) = (file, line) else {
        return;
    };
    if let DiffRow::File { added, removed, .. } = &mut rows[file] {
        match kind {
            LineKind::Added => *added += 1,
            LineKind::Removed => *removed += 1,
            LineKind::Unchanged => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO_FILES: &str = "diff --git a/shop/Cart.cs b/shop/Cart.cs
index 1111111..2222222 100644
--- a/shop/Cart.cs
+++ b/shop/Cart.cs
@@ -2,3 +2,3 @@ class Cart
 keep
-old
+new
\\ No newline at end of file
diff --git a/tools/Build.cs b/tools/Build.cs
new file mode 100644
--- /dev/null
+++ b/tools/Build.cs
@@ -0,0 +1 @@
+--- not a header
";

    fn line(kind: LineKind, old: Option<usize>, new: Option<usize>, code: &str) -> DiffRow {
        DiffRow::Line {
            kind,
            old,
            new,
            code: code.to_string(),
        }
    }

    #[test]
    fn files_get_a_heading_with_counts_and_lines_their_numbers_without_git_metadata() {
        assert_eq!(
            rows_of(TWO_FILES),
            vec![
                DiffRow::File {
                    path: "shop/Cart.cs".to_string(),
                    added: 1,
                    removed: 1
                },
                DiffRow::HunkStart(2),
                line(LineKind::Unchanged, Some(2), Some(2), "keep"),
                line(LineKind::Removed, Some(3), None, "old"),
                line(LineKind::Added, None, Some(3), "new"),
                DiffRow::Space,
                DiffRow::File {
                    path: "tools/Build.cs".to_string(),
                    added: 1,
                    removed: 0
                },
                DiffRow::HunkStart(1),
                line(LineKind::Added, None, Some(1), "--- not a header"),
            ]
        );
    }
}
