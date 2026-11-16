pub struct RepositoryDto {
    pub text: String,
}

pub trait RepositoryPresenter {
    fn present(&self, repository: RepositoryDto);
    fn selection_canceled(&self);
}
