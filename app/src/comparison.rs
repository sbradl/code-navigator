use use_cases::{Commit, Diff, ReferenceCommit};

use crate::change_feed::{ChangeFeed, DiffResult};

/// The diff against the reference commit the developer chose, and the commits to choose from.
pub struct Comparison {
    changes: ChangeFeed,
    diff: Option<Diff>,
    error: Option<String>,
    /// The reference commit of the diff shown.
    reference: ReferenceCommit,
    /// The reference commit chosen, until its diff arrives.
    comparing: Option<ReferenceCommit>,
    commits: Vec<Commit>,
}

/// What diffs arriving at once mean for the rest of the window.
pub struct Arrived {
    /// The nodes may have changed too, so the code needs scanning again.
    pub code_changed: bool,
}

impl Comparison {
    pub fn new(changes: ChangeFeed) -> Self {
        Self {
            changes,
            diff: None,
            error: None,
            reference: ReferenceCommit::default(),
            comparing: None,
            commits: Vec::new(),
        }
    }

    /// The diffs that arrived since the last frame, if any.
    pub fn receive(&mut self) -> Option<Arrived> {
        let mut arrived = false;
        let mut code_changed = false;
        while let Ok(result) = self.changes.diffs.try_recv() {
            code_changed |= self.take(result);
            arrived = true;
        }
        arrived.then_some(Arrived { code_changed })
    }

    /// Whether code changed: a different diff against the same reference commit replaced an earlier one.
    fn take(&mut self, result: DiffResult) -> bool {
        let same_reference = self.switch_reference(result.reference);
        self.commits = result.commits;
        let replaced = self.keep_diff(result.diff);
        replaced && same_reference
    }

    /// Whether the reference commit stayed the same; a chosen one is no longer being compared.
    fn switch_reference(&mut self, reference: ReferenceCommit) -> bool {
        let same_reference = reference == self.reference;
        if self.comparing.as_ref() == Some(&reference) {
            self.comparing = None;
        }
        self.reference = reference;
        same_reference
    }

    /// Whether the diff replaced a different earlier one; an error keeps the earlier diff.
    fn keep_diff(&mut self, diff: Result<Diff, String>) -> bool {
        match diff {
            Ok(diff) => {
                self.error = None;
                let earlier = self.diff.replace(diff);
                earlier.is_some() && earlier != self.diff
            }
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }

    pub fn compare_with(&mut self, reference: ReferenceCommit) {
        self.comparing = Some(reference.clone());
        // a send error only means the change feed is gone
        let _ = self.changes.reference.send(reference);
    }

    pub fn diff(&self) -> Option<&Diff> {
        self.diff.as_ref()
    }

    /// Why git could not compare.
    pub fn error(&self) -> Option<&String> {
        self.error.as_ref()
    }

    pub fn commits(&self) -> &[Commit] {
        &self.commits
    }

    pub fn changes(&self) -> String {
        match &self.diff {
            Some(diff) => format!("{} changed files", diff.files.len()),
            None => "Looking for changes...".to_string(),
        }
    }

    /// Comparing with a reference commit whose diff has not arrived yet.
    pub fn busy(&self) -> Option<String> {
        let reference = self.comparing.as_ref()?;
        Some(format!("Comparing with {}...", reference_name(reference)))
    }
}

fn reference_name(reference: &ReferenceCommit) -> String {
    match reference {
        ReferenceCommit::LastCommit => "the last commit".to_string(),
        ReferenceCommit::LastPush => "the last push".to_string(),
        ReferenceCommit::Specific(commit) => commit.get(..7).unwrap_or(commit).to_string(),
    }
}
