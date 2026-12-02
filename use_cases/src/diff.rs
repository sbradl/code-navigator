use crate::{Graph, NodeId};

/// The changes compared to the reference commit, read from a unified diff.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diff {
    pub files: Vec<FileDiff>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileDiff {
    /// Relative to the repository, `/` separated.
    pub file: String,
    /// The lines from `diff --git` up to the first hunk.
    pub header: String,
    pub hunks: Vec<Hunk>,
    /// A removed or binary file counts as changed throughout.
    pub whole_file: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hunk {
    /// The hunk with its `@@` line.
    pub text: String,
    /// The changed lines of the current state, as first and last line;
    /// a removal marks the lines around it.
    pub changed: Vec<(usize, usize)>,
    next_line: usize,
}

impl Diff {
    pub fn parse(unified: &str) -> Diff {
        let mut diff = Diff::default();
        for line in unified.lines() {
            diff.read(line);
        }
        diff
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The changed line ranges of every file; `None` for a file changed throughout.
    pub fn changes(&self) -> impl Iterator<Item = (&str, Option<(usize, usize)>)> {
        self.files.iter().flat_map(|file| {
            let ranges: Vec<_> = match file.whole_file {
                true => vec![None],
                false => file
                    .hunks
                    .iter()
                    .flat_map(|hunk| hunk.changed.iter().copied().map(Some))
                    .collect(),
            };
            ranges
                .into_iter()
                .map(move |range| (file.file.as_str(), range))
        })
    }

    /// Only the files at `path` or beneath it, when it is a folder.
    pub fn at(&self, path: &str) -> Diff {
        let is_at = |file: &str| {
            file == path
                || file
                    .strip_prefix(path)
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        Diff {
            files: self
                .files
                .iter()
                .filter(|file| is_at(&file.file))
                .cloned()
                .collect(),
        }
    }

    /// Every changed file and every folder holding one, sorted.
    pub fn paths(&self) -> Vec<String> {
        let mut paths = std::collections::BTreeSet::new();
        for file in &self.files {
            let mut path = file.file.as_str();
            paths.insert(path.to_string());
            while let Some((folder, _)) = path.rsplit_once('/') {
                paths.insert(folder.to_string());
                path = folder;
            }
        }
        paths.into_iter().collect()
    }

    /// The diff as text, narrowed to the code of `nodes`; all of it when `nodes` is empty.
    pub fn text_for(&self, graph: &Graph, nodes: &[NodeId]) -> String {
        let is_wanted = |file: &str, range| {
            nodes.is_empty()
                || nodes
                    .iter()
                    .any(|node| graph.holds_beneath(*node, file, range))
        };
        let mut text = String::new();
        for file in &self.files {
            text.push_str(&file.text_where(|range| is_wanted(&file.file, range)));
        }
        text
    }

    fn read(&mut self, line: &str) {
        if line.starts_with("diff --git ") {
            self.files.push(FileDiff::starting(line));
        } else if let Some(file) = self.files.last_mut() {
            file.read(line);
        }
    }
}

impl FileDiff {
    fn starting(line: &str) -> FileDiff {
        let file = line.rsplit_once(" b/").map_or("", |(_, path)| path);
        FileDiff {
            file: unquoted(file),
            header: format!("{line}\n"),
            ..FileDiff::default()
        }
    }

    fn read(&mut self, line: &str) {
        if let Some(hunk) = self.hunks.last_mut().filter(|_| !line.starts_with("@@")) {
            hunk.read(line);
            return;
        }
        if let Some(hunk) = Hunk::starting(line) {
            self.hunks.push(hunk);
            return;
        }
        self.read_header(line);
    }

    fn read_header(&mut self, line: &str) {
        self.header.push_str(line);
        self.header.push('\n');
        if line == "+++ /dev/null" || line.starts_with("Binary files ") {
            self.whole_file = true;
        } else if let Some(path) = line.strip_prefix("+++ b/") {
            self.file = unquoted(path);
        }
    }

    /// The header and the hunks whose changed lines `is_wanted`; nothing when none is.
    fn text_where(&self, is_wanted: impl Fn(Option<(usize, usize)>) -> bool) -> String {
        if self.whole_file {
            return match is_wanted(None) {
                true => self.header.clone() + &self.hunk_text(|_| true),
                false => String::new(),
            };
        }
        let hunks = self.hunk_text(|hunk| hunk.changed.iter().any(|range| is_wanted(Some(*range))));
        match hunks.is_empty() {
            true => String::new(),
            false => self.header.clone() + &hunks,
        }
    }

    fn hunk_text(&self, is_wanted: impl Fn(&Hunk) -> bool) -> String {
        self.hunks
            .iter()
            .filter(|hunk| is_wanted(hunk))
            .map(|hunk| hunk.text.as_str())
            .collect()
    }
}

impl Hunk {
    /// `@@ -12,3 +14,5 @@ fn shop()`: the current state's part starts at line 14.
    fn starting(line: &str) -> Option<Hunk> {
        let current = line
            .strip_prefix("@@ ")?
            .split(' ')
            .nth(1)?
            .strip_prefix('+')?;
        let first_line = current.split(',').next()?.parse().ok()?;
        Some(Hunk {
            text: format!("{line}\n"),
            changed: Vec::new(),
            next_line: first_line,
        })
    }

    fn read(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
        match line.chars().next() {
            Some('+') => {
                self.mark(self.next_line, self.next_line);
                self.next_line += 1;
            }
            Some('-') => self.mark(
                self.next_line.saturating_sub(1).max(1),
                self.next_line.max(1),
            ),
            Some('\\') => {}
            _ => self.next_line += 1,
        }
    }

    /// Adjoining or overlapping marks grow the last range.
    fn mark(&mut self, first: usize, last: usize) {
        match self.changed.last_mut() {
            Some((_, previous_last)) if first <= *previous_last + 1 => {
                *previous_last = (*previous_last).max(last);
            }
            _ => self.changed.push((first, last)),
        }
    }
}

/// shortcut: git's quoting of unusual file names is only stripped, not unescaped; unescape when such files show up
fn unquoted(path: &str) -> String {
    path.trim_matches('"').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIFIED: &str = "diff --git a/src/shop.rs b/src/shop.rs
index 1111111..2222222 100644
--- a/src/shop.rs
+++ b/src/shop.rs
@@ -1,4 +1,5 @@
 fn shop() {
+    open();
     sell();
 }
 
@@ -20,3 +21,2 @@ fn close() {
 fn close() {
-    lock();
 }
diff --git a/old.rs b/old.rs
deleted file mode 100644
--- a/old.rs
+++ /dev/null
@@ -1 +0,0 @@
-fn old() {}
";

    #[test]
    fn parse_finds_the_changed_lines_of_the_current_state() {
        let diff = Diff::parse(UNIFIED);

        assert_eq!(diff.files[0].file, "src/shop.rs");
        assert_eq!(diff.files[0].hunks[0].changed, vec![(2, 2)]);
        assert_eq!(diff.files[0].hunks[1].changed, vec![(21, 22)]);
    }

    #[test]
    fn a_removed_file_is_changed_throughout() {
        let diff = Diff::parse(UNIFIED);

        assert_eq!(diff.files[1].file, "old.rs");
        assert!(diff.files[1].whole_file);
    }

    #[test]
    fn an_added_file_parses_as_changed_on_every_line() {
        let diff = Diff::parse(
            "diff --git a/src/new.rs b/src/new.rs\nnew file\n--- /dev/null\n+++ b/src/new.rs\n@@ -0,0 +1,2 @@\n+fn a() {}\n+fn b() {}\n",
        );

        assert_eq!(diff.files[0].file, "src/new.rs");
        assert_eq!(diff.files[0].hunks[0].changed, vec![(1, 2)]);
    }

    #[test]
    fn text_for_no_nodes_is_the_whole_diff() {
        assert_eq!(
            Diff::parse(UNIFIED).text_for(&Graph::default(), &[]),
            UNIFIED
        );
    }

    #[test]
    fn a_folder_narrows_the_diff_to_the_files_beneath_it_and_paths_list_files_and_folders() {
        let diff = Diff::parse(UNIFIED);

        assert_eq!(diff.at("src").files.len(), 1);
        assert_eq!(diff.at("sr").files.len(), 0);
        assert_eq!(diff.paths(), vec!["old.rs", "src", "src/shop.rs"]);
    }
}
