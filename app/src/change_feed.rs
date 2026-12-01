use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use use_cases::{Diff, DiffSource, FindChangesUseCase, ReferenceCommit};

const POLL_INTERVAL: Duration = Duration::from_secs(2);

/// The diff against a reference commit, or why git could not compare.
pub type Comparison = (ReferenceCommit, Result<Diff, String>);

/// The diff against the reference commit, delivered whenever it changes and
/// right after the reference commit changed.
pub struct ChangeFeed {
    pub diffs: Receiver<Comparison>,
    pub reference: Sender<ReferenceCommit>,
}

/// Asks for the diff every two seconds; this catches edits, agents' changes and git actions alike
/// without watching thousands of folders. Ends when the feed is dropped.
pub fn watch_changes(source: impl DiffSource + Send + 'static) -> ChangeFeed {
    let (diff_sender, diffs) = mpsc::channel();
    let (reference, reference_receiver) = mpsc::channel();
    thread::spawn(move || {
        poll(
            FindChangesUseCase::new(Rc::new(source)),
            diff_sender,
            reference_receiver,
        )
    });
    ChangeFeed { diffs, reference }
}

fn poll(
    use_case: FindChangesUseCase,
    diffs: Sender<Comparison>,
    references: Receiver<ReferenceCommit>,
) {
    let mut reference = ReferenceCommit::default();
    let mut last = None;
    loop {
        let result = use_case.handle(&reference);
        if last.as_ref() != Some(&result) {
            if diffs.send((reference.clone(), result.clone())).is_err() {
                return;
            }
            last = Some(result);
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
