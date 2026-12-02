use std::collections::HashMap;

use crate::{DependencyCount, NodeId};

/// Above this many siblings, ordering costs more than it helps; they keep their order.
const MOST_ORDERED: usize = 2000;
/// How fast a placed node's pull on the next ones fades.
const FADING: f32 = 0.5;

/// `nodes` in an order where nodes depending on each other follow closely, so
/// their lines stay short: the busiest node first, then always the node most
/// tied to the nodes placed last.
pub(crate) fn connected_order(nodes: &[NodeId], dependencies: &[DependencyCount]) -> Vec<NodeId> {
    if nodes.len() > MOST_ORDERED {
        return nodes.to_vec();
    }
    let neighbors = neighbors(nodes, dependencies);
    let busyness: Vec<f32> = neighbors
        .iter()
        .map(|ties| ties.iter().map(|(_, weight)| weight).sum())
        .collect();
    let mut pull = vec![0.0; nodes.len()];
    let mut placed = vec![false; nodes.len()];
    let mut order = Vec::with_capacity(nodes.len());
    while order.len() < nodes.len() {
        let next = most_pulled(&pull, &busyness, &placed);
        placed[next] = true;
        order.push(nodes[next]);
        pull.iter_mut().for_each(|pull| *pull *= FADING);
        for (neighbor, weight) in &neighbors[next] {
            pull[*neighbor] += weight;
        }
    }
    order
}

/// Per position in `nodes`, the positions tied to it and how strongly, both ways.
fn neighbors(nodes: &[NodeId], dependencies: &[DependencyCount]) -> Vec<Vec<(usize, f32)>> {
    let position: HashMap<NodeId, usize> = nodes
        .iter()
        .enumerate()
        .map(|(position, node)| (*node, position))
        .collect();
    let mut neighbors = vec![Vec::new(); nodes.len()];
    for dependency in dependencies {
        let (from, to) = (position.get(&dependency.from), position.get(&dependency.to));
        if let (Some(from), Some(to)) = (from, to) {
            let weight = dependency.count as f32;
            neighbors[*from].push((*to, weight));
            neighbors[*to].push((*from, weight));
        }
    }
    neighbors
}

/// Ties go to the busier node, then to the earlier one.
fn most_pulled(pull: &[f32], busyness: &[f32], placed: &[bool]) -> usize {
    let mut best: Option<usize> = None;
    for index in (0..pull.len()).filter(|index| !placed[*index]) {
        let better =
            best.is_none_or(|best| (pull[index], busyness[index]) > (pull[best], busyness[best]));
        if better {
            best = Some(index);
        }
    }
    best.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(ids: &[usize]) -> Vec<NodeId> {
        ids.iter().copied().map(NodeId).collect()
    }

    fn count(from: usize, to: usize, count: usize) -> DependencyCount {
        DependencyCount {
            from: NodeId(from),
            to: NodeId(to),
            count,
        }
    }

    #[test]
    fn nodes_that_depend_on_each_other_follow_each_other() {
        // 10 and 12 are tied strongly, 11 and 13 weakly
        let order = connected_order(
            &ids(&[10, 11, 12, 13]),
            &[count(10, 12, 5), count(13, 11, 2)],
        );

        assert_eq!(order, ids(&[10, 12, 11, 13]));
    }

    #[test]
    fn nodes_without_dependencies_keep_their_order() {
        assert_eq!(connected_order(&ids(&[3, 1, 2]), &[]), ids(&[3, 1, 2]));
    }
}
