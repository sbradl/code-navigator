use crate::{Directory, File};

/// Read errors become part of what the visitor finds, so visiting never fails.
pub trait Visitor {
    fn visit_directory(&mut self, directory: &dyn Directory);
    fn visit_file(&mut self, file: &dyn File);
}
