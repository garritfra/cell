use std::collections::HashSet;

use crate::model::CellPos;

type Link = Option<Box<Node>>;
type Key = (CellPos, CellPos, CellPos);

/// An AVL interval index with inclusive, two-dimensional subtree bounds.
/// Each range edge occupies one node, regardless of its width or height.
/// Updates take O(log n). Queries prune disjoint subtree bounds, but can still
/// visit O(n) nodes when many subtree bounds overlap the query position.
#[derive(Debug, Clone, Default)]
pub(super) struct RangeIndex {
    root: Link,
}

impl RangeIndex {
    pub fn insert(&mut self, start: CellPos, end: CellPos, owner: CellPos) {
        self.root = Some(Node::insert(self.root.take(), (start, end, owner)));
    }

    pub fn remove(&mut self, start: CellPos, end: CellPos, owner: CellPos) {
        self.root = Node::remove(self.root.take(), (start, end, owner));
    }

    pub fn query(&self, pos: CellPos, out: &mut HashSet<CellPos>) {
        if let Some(root) = &self.root {
            root.query(pos, out);
        }
    }
}

#[derive(Debug, Clone)]
struct Node {
    key: Key,
    low: CellPos,
    high: CellPos,
    height: usize,
    left: Link,
    right: Link,
}

fn contains(low: CellPos, high: CellPos, pos: CellPos) -> bool {
    low.0 <= pos.0 && pos.0 <= high.0 && low.1 <= pos.1 && pos.1 <= high.1
}

impl Node {
    fn height(link: &Link) -> usize {
        link.as_ref().map_or(0, |node| node.height)
    }

    fn update(&mut self) {
        self.height = 1 + Self::height(&self.left).max(Self::height(&self.right));
        self.low = self.key.0;
        self.high = self.key.1;
        for child in [&self.left, &self.right].into_iter().flatten() {
            self.low.0 = self.low.0.min(child.low.0);
            self.low.1 = self.low.1.min(child.low.1);
            self.high.0 = self.high.0.max(child.high.0);
            self.high.1 = self.high.1.max(child.high.1);
        }
    }

    fn rotate_left(mut self: Box<Self>) -> Box<Self> {
        let mut root = self.right.take().unwrap();
        self.right = root.left.take();
        self.update();
        root.left = Some(self);
        root.update();
        root
    }

    fn rotate_right(mut self: Box<Self>) -> Box<Self> {
        let mut root = self.left.take().unwrap();
        self.left = root.right.take();
        self.update();
        root.right = Some(self);
        root.update();
        root
    }

    fn balance(mut self: Box<Self>) -> Box<Self> {
        self.update();
        let left = Self::height(&self.left);
        let right = Self::height(&self.right);
        if left > right + 1 {
            let child = self.left.as_ref().unwrap();
            if Self::height(&child.right) > Self::height(&child.left) {
                self.left = self.left.take().map(Self::rotate_left);
            }
            return self.rotate_right();
        }
        if right > left + 1 {
            let child = self.right.as_ref().unwrap();
            if Self::height(&child.left) > Self::height(&child.right) {
                self.right = self.right.take().map(Self::rotate_right);
            }
            return self.rotate_left();
        }
        self
    }

    fn insert(link: Link, key: Key) -> Box<Self> {
        let Some(mut node) = link else {
            return Box::new(Self {
                key,
                low: key.0,
                high: key.1,
                height: 1,
                left: None,
                right: None,
            });
        };
        match key.cmp(&node.key) {
            std::cmp::Ordering::Less => node.left = Some(Self::insert(node.left.take(), key)),
            std::cmp::Ordering::Greater => node.right = Some(Self::insert(node.right.take(), key)),
            std::cmp::Ordering::Equal => return node,
        }
        node.balance()
    }

    fn remove(link: Link, key: Key) -> Link {
        let mut node = link?;
        match key.cmp(&node.key) {
            std::cmp::Ordering::Less => node.left = Self::remove(node.left.take(), key),
            std::cmp::Ordering::Greater => node.right = Self::remove(node.right.take(), key),
            std::cmp::Ordering::Equal => {
                if node.left.is_none() {
                    return node.right;
                }
                let Some(mut next) = node.right.as_deref() else {
                    return node.left;
                };
                while let Some(left) = next.left.as_deref() {
                    next = left;
                }
                node.key = next.key;
                node.right = Self::remove(node.right.take(), node.key);
            }
        }
        Some(node.balance())
    }

    fn query(&self, pos: CellPos, out: &mut HashSet<CellPos>) {
        if !contains(self.low, self.high, pos) {
            return;
        }
        if contains(self.key.0, self.key.1, pos) {
            out.insert(self.key.2);
        }
        for child in [&self.left, &self.right].into_iter().flatten() {
            child.query(pos, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(node: &Link) -> usize {
        let Some(node) = node else { return 0 };
        let left = check(&node.left);
        let right = check(&node.right);
        assert!(left.abs_diff(right) <= 1);
        assert_eq!(node.height, 1 + left.max(right));
        let mut updated = node.clone();
        updated.update();
        assert_eq!((node.low, node.high), (updated.low, updated.high));
        node.height
    }

    #[test]
    fn queries_match_scan_after_insertions_and_removals() {
        let mut index = RangeIndex::default();
        let ranges: Vec<_> = (0..200)
            .map(|i| {
                let start = (i * 17 % 31, i * 13 % 29);
                (start, (start.0 + i % 11, start.1 + i % 7), (i, 0))
            })
            .collect();
        for &(start, end, owner) in &ranges {
            index.insert(start, end, owner);
            index.insert(start, end, owner);
            check(&index.root);
        }
        for phase in 0..2 {
            for row in 0..42 {
                for col in 0..37 {
                    let expected = ranges
                        .iter()
                        .enumerate()
                        .filter(|(i, (start, end, _))| {
                            (phase == 0 || i % 2 != 0) && contains(*start, *end, (row, col))
                        })
                        .map(|(_, (_, _, owner))| *owner)
                        .collect();
                    let mut actual = HashSet::new();
                    index.query((row, col), &mut actual);
                    assert_eq!(actual, expected);
                }
            }
            for &(start, end, owner) in ranges.iter().step_by(2) {
                index.remove(start, end, owner);
                check(&index.root);
            }
        }
        for &(start, end, owner) in &ranges {
            index.remove(start, end, owner);
            check(&index.root);
        }
        assert!(index.root.is_none());
    }

    #[test]
    fn sorted_insertion_stays_balanced_and_supports_max_bounds() {
        let mut index = RangeIndex::default();
        for i in 0..1000 {
            index.insert((i, i), (usize::MAX, usize::MAX), (i, 0));
        }
        assert!(check(&index.root) < 20);
        let mut matches = HashSet::new();
        index.query((usize::MAX, usize::MAX), &mut matches);
        assert_eq!(matches.len(), 1000);
    }
}
