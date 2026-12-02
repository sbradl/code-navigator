use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use use_cases::{
    Commit, CommitHistory, Diff, DiffSource, FindChangesUseCase, ListRecentCommitsUseCase,
    ReferenceCommit,
};

const POLL_INTERVAL: Duration = Duration::from_secs(2);

/// The diff against a reference commit, or why git could not compare,
/// and the commits to choose from.
pub struct DiffResult {
    pub reference: ReferenceCommit,
    pub diff: Result<Diff, String>,
    pub commits: Vec<Commit>,
}

/// The diff against the reference commit, delivered whenever it or the commits change and
/// right after the reference commit changed.
pub struct ChangeFeed {
    pub diffs: Receiver<DiffResult>,
    pub reference: Sender<ReferenceCommit>,
}

/// Asks for the diff every two seconds; this catches edits, agents' changes and git actions alike
/// without watching thousands of folders. Ends when the feed is dropped.
pub fn watch_changes(source: impl DiffSource + CommitHistory + Send + 'static) -> ChangeFeed {
    let (diff_sender, diffs) = mpsc::channel();
    let (reference, reference_receiver) = mpsc::channel();
    thread::spawn(move || {
        let source = Rc::new(source);
        poll(
            FindChangesUseCase::new(source.clone()),
            ListRecentCommitsUseCase::new(source),
            diff_sender,
            reference_receiver,
        )
    });
    ChangeFeed { diffs, reference }
}

fn poll(
    find_changes: FindChangesUseCase,
    list_commits: ListRecentCommitsUseCase,
    diffs: Sender<DiffResult>,
    references: Receiver<ReferenceCommit>,
) {
    let mut watch = Watch {
        find_changes,
        list_commits,
        diffs,
        reference: ReferenceCommit::default(),
        last: None,
    };
    while watch.deliver_if_changed() {
        match wait_for_reference(&references) {
            Next::Same => {}
            Next::Reference(reference) => watch.compare_with(reference),
            Next::Gone => return,
        }
    }
}

/// What the window last received, and what to ask for next.
struct Watch {
    find_changes: FindChangesUseCase,
    list_commits: ListRecentCommitsUseCase,
    diffs: Sender<DiffResult>,
    reference: ReferenceCommit,
    last: Option<(Result<Diff, String>, Vec<Commit>)>,
}

impl Watch {
    /// False once the window is gone.
    fn deliver_if_changed(&mut self) -> bool {
        let current = (
            self.find_changes.handle(&self.reference),
            self.list_commits.handle(),
        );
        if self.last.as_ref() == Some(&current) {
            return true;
        }
        let (diff, commits) = current.clone();
        let result = DiffResult {
            reference: self.reference.clone(),
            diff,
            commits,
        };
        self.last = Some(current);
        self.diffs.send(result).is_ok()
    }

    fn compare_with(&mut self, reference: ReferenceCommit) {
        self.reference = reference;
        // answered even when the diff stays the same, so the window knows the comparison is done
        self.last = None;
    }
}

enum Next {
    Same,
    Reference(ReferenceCommit),
    Gone,
}

fn wait_for_reference(references: &Receiver<ReferenceCommit>) -> Next {
    match references.recv_timeout(POLL_INTERVAL) {
        Ok(reference) => Next::Reference(reference),
        Err(RecvTimeoutError::Timeout) => Next::Same,
        Err(RecvTimeoutError::Disconnected) => Next::Gone,
    }
}
