use crate::{Graph, GraphViewModel};

pub trait GraphLayout {
    fn layout(&self, graph: &Graph) -> GraphViewModel;
}
