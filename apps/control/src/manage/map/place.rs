//! Where each wish stands in the picture: 1000 wide and high, with the main app at 0, 0.

use super::meaning::{Parent, Wish};
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

/// The radius of the main app.
pub(super) const SUN: f64 = 78.0;
/// Wishes that nothing is built on stand here, so 200 of them fit without touching.
pub(super) const OUTER: f64 = 400.0;
/// With many wishes, those that others are built on stand no closer to the middle than this. There they would
/// be too small.
const INNER: f64 = 225.0;
const MANY: f64 = 40.0;
const LARGEST: f64 = 33.0;
/// A smaller one can't be seen.
const SMALLEST: f64 = 2.0;
/// The radius of a circle, as a part of the way to the next one. Two halves would touch.
const PART: f64 = 0.44;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Place {
    pub angle: f64,
    /// From the middle.
    pub far: f64,
    pub size: f64,
    /// Nothing is built on it.
    pub is_outer: bool,
    pub depth: u32,
}

impl Place {
    pub fn x(self) -> f64 {
        self.angle.cos() * self.far
    }

    pub fn y(self) -> f64 {
        self.angle.sin() * self.far
    }
}

struct Node {
    parent: Option<u32>,
    depth: u32,
    children: Vec<u32>,
    /// In steps around the circle.
    at: f64,
}

/// By the number of the wish.
pub(super) fn places(wishes: &[Wish<'_>]) -> BTreeMap<u32, Place> {
    let mut nodes = nodes(wishes);
    let order = parents_first(&mut nodes);
    // Each wish that nothing is built on takes one step around the circle.
    let mut steps = 0.0;
    for number in &order {
        if let Some(node) = nodes
            .get_mut(number)
            .filter(|node| node.children.is_empty())
        {
            node.at = steps;
            steps += 1.0;
        }
    }
    // The others stand in the middle of their children, which are done before them.
    for number in order.iter().rev() {
        let at = |child: Option<&u32>| nodes.get(child?).map(|child| child.at);
        let Some(node) = nodes.get(number) else {
            continue;
        };
        if let (Some(first), Some(last)) = (at(node.children.first()), at(node.children.last()))
            && let Some(node) = nodes.get_mut(number)
        {
            node.at = f64::midpoint(first, last);
        }
    }

    let inner = nodes.values().filter(|node| !node.children.is_empty());
    let rings = f64::from(inner.map(|node| node.depth).max().unwrap_or(1));
    let step = TAU / steps.max(1.0);
    // One or two stand at the sides, where a wide page has room for their words.
    let start = if steps < 3.0 {
        -0.5
    } else {
        step / 2.0 - PI / 2.0
    };
    // Those that others are built on stand between the middle and the ring outside, the deeper the further out.
    let even = SUN + (OUTER - SUN) / (rings + 1.0);
    let first = if steps > MANY { even.max(INNER) } else { even };
    let ring = (OUTER - first) / rings;
    let place = |node: &Node| {
        let is_outer = node.children.is_empty();
        let far = if is_outer {
            OUTER
        } else {
            first + f64::from(node.depth - 1) * ring
        };
        let to_the_next = if is_outer {
            step * far
        } else {
            (step * far).min(ring)
        };
        Place {
            angle: start + node.at * step,
            far,
            size: (to_the_next * PART).clamp(SMALLEST, LARGEST),
            is_outer,
            depth: node.depth,
        }
    };
    nodes
        .iter()
        .map(|(number, node)| (*number, place(node)))
        .collect()
}

fn nodes(wishes: &[Wish<'_>]) -> BTreeMap<u32, Node> {
    let node = |wish: &Wish<'_>| Node {
        parent: match wish.parent {
            Parent::Wish(parent) => Some(parent),
            Parent::Main | Parent::Lost => None,
        },
        depth: 1,
        children: vec![],
        at: 0.0,
    };
    let mut nodes: BTreeMap<_, _> = wishes
        .iter()
        .map(|wish| (wish.number, node(wish)))
        .collect();
    for wish in wishes {
        if let Parent::Wish(parent) = wish.parent
            && let Some(parent) = nodes.get_mut(&parent)
        {
            parent.children.push(wish.number);
        }
    }
    nodes
}

/// All wishes, each before those that are built on it, and one branch after the other. It also counts how
/// deep each one is.
fn parents_first(nodes: &mut BTreeMap<u32, Node>) -> Vec<u32> {
    let top = nodes.iter().filter(|(_, node)| node.parent.is_none());
    let mut left: Vec<_> = top.map(|(number, _)| (*number, 1)).rev().collect();
    let mut order = Vec::with_capacity(nodes.len());
    while let Some((number, depth)) = left.pop() {
        if let Some(node) = nodes.get_mut(&number) {
            node.depth = depth;
            left.extend(node.children.iter().rev().map(|child| (*child, depth + 1)));
            order.push(number);
        }
    }
    order
}
