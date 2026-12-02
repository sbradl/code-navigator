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
    let mut reference = ReferenceCommit::default();
    let mut last = None;
    loop {
        let current = (find_changes.handle(&reference), list_commits.handle());
        if last.as_ref() != Some(&current) {
            let (diff, commits) = current.clone();
            let result = DiffResult {
                reference: reference.clone(),
                diff,
                commits,
            };
            if diffs.send(result).is_err() {
                return;
            }
            last = Some(current);
        }
        match references.recv_timeout(POLL_INTERVAL) {
            Ok(new_reference) => {
                reference = new_reference;
                // answered even when the diff stays the same, so the window knows the comparison is done
                last = None;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
