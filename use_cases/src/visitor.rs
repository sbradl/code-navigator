use std::io;

use crate::{Directory, File};

pub trait Visitor {
    fn visit_directory(&mut self, directory: &dyn Directory) -> io::Result<()>;
    fn visit_file(&mut self, file: &dyn File) -> io::Result<()>;
}
