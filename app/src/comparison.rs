use use_cases::{Commit, Diff, ListRecentCommitsUseCase, ReferenceCommit};

use crate::change_feed::ChangeFeed;

/// The diff against the reference commit the developer chose, and the commits to choose from.
pub struct Comparison {
    changes: ChangeFeed,
    diff: Option<Diff>,
    error: Option<String>,
    /// The reference commit of the diff shown.
    reference: ReferenceCommit,
    /// The reference commit chosen, until its diff arrives.
    comparing: Option<ReferenceCommit>,
    list_commits: ListRecentCommitsUseCase,
    commits: Vec<Commit>,
}

impl Comparison {
    pub fn new(changes: ChangeFeed, list_commits: ListRecentCommitsUseCase) -> Self {
        Self {
            changes,
            diff: None,
            error: None,
            reference: ReferenceCommit::default(),
            comparing: None,
            list_commits,
            commits: Vec::new(),
        }
    }

    /// Whether a diff arrived; `code_changed` runs for each new diff against the same reference commit.
    pub fn receive(&mut self, mut code_changed: impl FnMut()) -> bool {
        let mut arrived = false;
        while let Ok((reference, result)) = self.changes.diffs.try_recv() {
            if self.take(reference, result) {
                code_changed();
            }
            arrived = true;
        }
        arrived
    }

    /// A new diff against the same reference commit means code changed: the nodes may have changed too.
    fn take(&mut self, reference: ReferenceCommit, result: Result<Diff, String>) -> bool {
        let same_reference = reference == self.reference;
        self.reference = reference;
        if self.comparing.as_ref() == Some(&self.reference) {
            self.comparing = None;
        }
        // a commit changes the diff too, so the list stays current
        self.commits = self.list_commits.handle();
        match result {
            Ok(diff) => {
                self.error = None;
                self.diff.replace(diff).is_some() && same_reference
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
