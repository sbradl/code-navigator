use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use use_cases::{Directory, File};

pub struct FileSystemDirectory {
    path: PathBuf,
}

impl FileSystemDirectory {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    fn entries_of_kind(&self, is_kind: fn(&fs::FileType) -> bool) -> io::Result<Vec<PathBuf>> {
        let mut paths = Vec::new();
        for entry in fs::read_dir(&self.path)? {
            let entry = entry?;
            if is_kind(&entry.file_type()?) {
                paths.push(entry.path());
            }
        }
        Ok(paths)
    }
}

impl Directory for FileSystemDirectory {
    fn name(&self) -> String {
        name_of(&self.path)
    }

    fn directories(&self) -> io::Result<Vec<Rc<dyn Directory>>> {
        let paths = self.entries_of_kind(fs::FileType::is_dir)?;
        Ok(paths
            .into_iter()
            .map(|path| Rc::new(FileSystemDirectory::new(path)) as Rc<dyn Directory>)
            .collect())
    }

    fn files(&self) -> io::Result<Vec<Arc<dyn File>>> {
        let paths = self.entries_of_kind(fs::FileType::is_file)?;
        Ok(paths
            .into_iter()
            .map(|path| Arc::new(FileSystemFile::new(path)) as Arc<dyn File>)
            .collect())
    }
}

pub struct FileSystemFile {
    path: PathBuf,
}

impl FileSystemFile {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

impl File for FileSystemFile {
    fn name(&self) -> String {
        name_of(&self.path)
    }

    fn content(&self) -> io::Result<String> {
        fs::read_to_string(&self.path)
    }
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    struct TemporaryFolder {
        path: PathBuf,
    }

    impl TemporaryFolder {
        fn new(test_name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("code-navigator-{}-{test_name}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }

        fn create_directory(&self, relative_path: &str) -> &Self {
            fs::create_dir_all(self.path.join(relative_path)).unwrap();
            self
        }

        fn create_file(&self, relative_path: &str) -> &Self {
            self.create_file_with(relative_path, "")
        }

        fn create_file_with(&self, relative_path: &str, content: &str) -> &Self {
            fs::write(self.path.join(relative_path), content).unwrap();
            self
        }

        fn path(&self, relative_path: &str) -> PathBuf {
            self.path.join(relative_path)
        }
    }

    impl Drop for TemporaryFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn sorted(names: impl Iterator<Item = String>) -> Vec<String> {
        let mut names: Vec<String> = names.collect();
        names.sort();
        names
    }

    fn directory_names(directory: &dyn Directory) -> Vec<String> {
        sorted(
            directory
                .directories()
                .unwrap()
                .iter()
                .map(|child| child.name()),
        )
    }

    fn file_names(directory: &dyn Directory) -> Vec<String> {
        sorted(directory.files().unwrap().iter().map(|file| file.name()))
    }

    #[test]
    fn a_directory_shows_its_name_its_child_directories_and_its_files() {
        let folder = TemporaryFolder::new("file_system_directory");
        folder
            .create_directory("shop/api")
            .create_directory("shop/web")
            .create_file("shop/Cargo.toml")
            .create_file("shop/README.md");

        let shop = FileSystemDirectory::new(folder.path("shop"));

        assert_eq!(shop.name(), "shop");
        assert_eq!(directory_names(&shop), ["api", "web"]);
        assert_eq!(file_names(&shop), ["Cargo.toml", "README.md"]);
    }

    #[test]
    fn a_file_shows_its_name_and_its_content() {
        let folder = TemporaryFolder::new("file_system_file");
        folder.create_file_with("Cargo.toml", "[package]\nname = \"shop\"\n");

        let cargo_toml = FileSystemFile::new(folder.path("Cargo.toml"));

        assert_eq!(cargo_toml.name(), "Cargo.toml");
        assert_eq!(
            cargo_toml.content().unwrap(),
            "[package]\nname = \"shop\"\n"
        );
    }
}
