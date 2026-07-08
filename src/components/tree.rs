//! A tree view: a foldable hierarchy of [`TreeNode`]s with a selection.
//!
//! State model (matching the other widgets): the SELECTION lives in the caller's
//! `Signal<String>` (a controlled component); each branch's expanded/collapsed
//! state is component-local persistent state (a hook per node). Rows are
//! focusable and arrow-key navigable: Up/Down move to the previous/next row,
//! Right expands a branch (or steps into its first child), Left collapses it (or
//! steps out to the parent), and Enter/Space (or a click) toggles a branch.

use std::sync::Arc;

use super::direction::Direction;
use super::ellipsis::Ellipsis;
use super::focusable::Focusable;
use super::event::Event;
use super::event_args::EventArgs;
use super::signal::{Signal, signal};
use super::tree_node::TreeNode;
use super::ui::{Kind, Ui, stack_panel};
use crate::console::Key;

/// Glyphs: expanded branch, collapsed branch, and the selection marker gutter.
const EXPANDED: char = '▾';
const COLLAPSED: char = '▸';
const SELECTED: char = '›';

/// One currently-visible tree row, with the state needed to render and navigate.
struct Entry {
    id: String,
    label: String,
    depth: usize,
    is_branch: bool,
    expanded: Signal<bool>,
}

/// A tree view of `nodes`, with the selected node's id bound to `selected`.
///
/// The tree shape (the set of nodes) is expected to be stable across renders, as
/// each node owns a persistent expand-state hook allocated in tree order.
#[must_use]
pub fn tree(nodes: impl Into<Vec<TreeNode>>, selected: &Signal<String>) -> Ui {
    let nodes = nodes.into();
    let mut entries: Vec<Entry> = Vec::new();
    for node in &nodes {
        collect(node, 0, true, &mut entries);
    }
    // Shared (id, depth) list so each row can find its neighbours/parent/child.
    let order: Arc<Vec<(String, usize)>> =
        Arc::new(entries.iter().map(|e| (e.id.clone(), e.depth)).collect());
    let rows: Vec<Ui> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| row(entry, index, &order, *selected))
        .collect();
    stack_panel(Direction::Vertical, rows)
}

/// Walk a node subtree in pre-order, allocating each node's persistent expand
/// hook (for EVERY node, so hook slots stay stable) while only collecting entries
/// for currently-visible nodes. `visible` is false inside a collapsed ancestor.
fn collect(node: &TreeNode, depth: usize, visible: bool, entries: &mut Vec<Entry>) {
    // Allocated unconditionally to keep positional hook slots stable even when an
    // ancestor is collapsed and this node is not shown.
    let expanded = signal(node.expanded);
    if visible {
        entries.push(Entry {
            id: node.id.clone(),
            label: node.label.clone(),
            depth,
            is_branch: !node.children.is_empty(),
            expanded,
        });
    }
    let child_visible = visible && expanded.get();
    for child in &node.children {
        collect(child, depth.saturating_add(1), child_visible, entries);
    }
}

/// Build one visible tree row: a selection gutter, indentation, a fold glyph (for
/// branches), and the label. Wires click (toggle + select) and arrow navigation.
fn row(entry: &Entry, index: usize, order: &Arc<Vec<(String, usize)>>, selected: Signal<String>) -> Ui {
    let fold = if entry.is_branch {
        if entry.expanded.get() { EXPANDED } else { COLLAPSED }
    } else {
        ' '
    };
    let marker = if selected.get() == entry.id { SELECTED } else { ' ' };
    let indent = "  ".repeat(entry.depth);
    let content = format!("{marker}{indent}{fold} {label}", label = entry.label);

    let is_branch = entry.is_branch;
    let click_toggle = entry.expanded;
    let click_select = selected;
    let click_id = entry.id.clone();

    let key_expanded = entry.expanded;
    let key_select = selected;
    let key_order = Arc::clone(order);
    let key_depth = entry.depth;

    Ui::new(Kind::Text(content))
        .id(entry.id.clone())
        // A tree row stays on one line: it truncates with `…` instead of wrapping
        // when the label is wider than the tree.
        .ellipsis(Ellipsis::Dynamic)
        .focusable(Focusable::Tab)
        .on_default(Event::Click, move |_| {
            if is_branch {
                click_toggle.update(|value| *value = !*value);
            }
            click_select.set(click_id.clone());
        })
        .on_default(Event::Key, move |args| {
            let EventArgs::Key(event) = args else {
                return;
            };
            navigate(event.press.key, index, key_depth, is_branch, key_expanded, &key_order, key_select);
        })
}

/// Handle an arrow key on the row at `index`: move focus/selection, or fold.
fn navigate(
    key: Key,
    index: usize,
    depth: usize,
    is_branch: bool,
    expanded: Signal<bool>,
    order: &[(String, usize)],
    selected: Signal<String>,
) {
    match key {
        Key::Up => focus_index(order, index.checked_sub(1), selected),
        Key::Down => focus_index(order, index.checked_add(1), selected),
        Key::Right => {
            if is_branch && !expanded.get() {
                expanded.set(true);
            } else {
                focus_index(order, index.checked_add(1), selected);
            }
        }
        Key::Left => {
            if is_branch && expanded.get() {
                expanded.set(false);
            } else {
                focus_index(order, parent_of(order, index, depth), selected);
            }
        }
        _ => {}
    }
}

/// Focus (and select) the row at `target` if it exists.
fn focus_index(order: &[(String, usize)], target: Option<usize>, selected: Signal<String>) {
    if let Some(target) = target
        && let Some((id, _)) = order.get(target)
    {
        selected.set(id.clone());
        super::engine::focus(id);
    }
}

/// Index of the nearest previous row shallower than `depth` (the parent).
fn parent_of(order: &[(String, usize)], index: usize, depth: usize) -> Option<usize> {
    (0..index).rev().find(|&i| order.get(i).is_some_and(|&(_, d)| d < depth))
}
