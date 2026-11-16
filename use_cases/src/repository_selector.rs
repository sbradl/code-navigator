pub trait RepositorySelector {
    fn select(&self) -> Option<String>;
}
