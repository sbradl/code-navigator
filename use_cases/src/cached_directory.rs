use std::cell::OnceCell;
use std::io;
use std::rc::Rc;
use std::sync::Arc;

use crate::{Directory, File};

/// A listing, or why it failed; `io::Error` cannot be copied, its kind and message can.
type Listing<T> = Result<Vec<T>, (io::ErrorKind, String)>;

/// Lists every folder once, however many languages walk the repository.
pub(crate) struct CachedDirectory {
    name: String,
    /// `None` for the repository's own folder, which is listed up front.
    source: Option<Rc<dyn Directory>>,
    directories: OnceCell<Listing<Rc<dyn Directory>>>,
    files: OnceCell<Listing<Arc<dyn File>>>,
}

impl CachedDirectory {
    pub fn root(directory: &dyn Directory) -> Self {
        Self {
            name: directory.name(),
            source: None,
            directories: OnceCell::from(cached(directory.directories().map(wrapped))),
            files: OnceCell::from(cached(directory.files())),
        }
    }

    fn of(directory: Rc<dyn Directory>) -> Self {
        Self {
            name: directory.name(),
            source: Some(directory),
            directories: OnceCell::new(),
            files: OnceCell::new(),
        }
    }
}

impl Directory for CachedDirectory {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn directories(&self) -> io::Result<Vec<Rc<dyn Directory>>> {
        let listing = self.directories.get_or_init(|| match &self.source {
            Some(source) => cached(source.directories().map(wrapped)),
            None => Ok(Vec::new()),
        });
        uncached(listing)
    }

    fn files(&self) -> io::Result<Vec<Arc<dyn File>>> {
        let listing = self.files.get_or_init(|| match &self.source {
            Some(source) => cached(source.files()),
            None => Ok(Vec::new()),
        });
        uncached(listing)
    }
}

fn wrapped(directories: Vec<Rc<dyn Directory>>) -> Vec<Rc<dyn Directory>> {
    directories
        .into_iter()
        .map(|directory| Rc::new(CachedDirectory::of(directory)) as Rc<dyn Directory>)
        .collect()
}

fn cached<T>(listing: io::Result<Vec<T>>) -> Listing<T> {
    listing.map_err(|error| (error.kind(), error.to_string()))
}

fn uncached<T: Clone>(listing: &Listing<T>) -> io::Result<Vec<T>> {
    match listing {
        Ok(entries) => Ok(entries.clone()),
        Err((kind, message)) => Err(io::Error::new(*kind, message.clone())),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// Counts how often it is listed.
    struct CountingDirectory(Rc<Cell<u32>>);

    impl Directory for CountingDirectory {
        fn name(&self) -> String {
            "repo".to_string()
        }

        fn directories(&self) -> io::Result<Vec<Rc<dyn Directory>>> {
            self.0.set(self.0.get() + 1);
            Ok(vec![Rc::new(CountingDirectory(self.0.clone()))])
        }

        fn files(&self) -> io::Result<Vec<Arc<dyn File>>> {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "permission denied",
            ))
        }
    }

    #[test]
    fn a_folder_is_listed_once_however_often_it_is_walked() {
        let listings = Rc::new(Cell::new(0));
        let root = CachedDirectory::root(&CountingDirectory(listings.clone()));

        for _ in 0..3 {
            let child = root.directories().unwrap().remove(0);
            child.directories().unwrap();
        }

        assert_eq!(listings.get(), 2);
    }

    #[test]
    fn a_failed_listing_fails_every_time_with_its_reason() {
        let root = CachedDirectory::root(&CountingDirectory(Rc::new(Cell::new(0))));

        for _ in 0..2 {
            let kind = root.files().err().map(|error| error.kind());
            assert_eq!(kind, Some(io::ErrorKind::PermissionDenied));
        }
    }
}
