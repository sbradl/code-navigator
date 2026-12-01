use std::rc::Rc;

use crate::{Diff, DiffSource, ReferenceCommit};

pub struct FindChangesUseCase {
    source: Rc<dyn DiffSource>,
}

impl FindChangesUseCase {
    pub fn new(source: Rc<dyn DiffSource>) -> Self {
        Self { source }
    }

    /// The error says why git could not compare, like an unknown commit.
    pub fn handle(&self, reference: &ReferenceCommit) -> Result<Diff, String> {
        self.source
            .diff_against(reference)
            .map(|unified| Diff::parse(&unified))
    }
}
