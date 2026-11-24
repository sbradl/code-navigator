use std::io;

pub trait Directory {
    fn name(&self) -> String;
    fn directories(&self) -> io::Result<Vec<Box<dyn Directory>>>;
    fn files(&self) -> io::Result<Vec<Box<dyn File>>>;
}

pub trait File {
    fn name(&self) -> String;
    fn content(&self) -> io::Result<String>;
}
