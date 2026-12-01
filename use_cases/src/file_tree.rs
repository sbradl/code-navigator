use std::io;
use std::rc::Rc;
use std::sync::Arc;

pub trait Directory {
    fn name(&self) -> String;
    fn directories(&self) -> io::Result<Vec<Rc<dyn Directory>>>;
    fn files(&self) -> io::Result<Vec<Arc<dyn File>>>;
}

/// Shared across threads: files are read where they are parsed.
pub trait File: Send + Sync {
    fn name(&self) -> String;
    fn content(&self) -> io::Result<String>;
}
