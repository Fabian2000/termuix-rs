//! A node in a [`tree`](super::tree::tree) view.

/// One node of a tree: a stable `id`, a display `label`, optional `children`, and
/// whether it starts `expanded`. Build with [`tree_node`] and the chained
/// setters.
#[derive(Clone)]
pub struct TreeNode {
    /// Stable identifier (also the value written to the tree's selection signal).
    /// Defaults to the label; set a distinct one with [`TreeNode::id`] when labels
    /// repeat.
    pub(crate) id: String,
    /// The text shown for this node.
    pub(crate) label: String,
    /// Child nodes (a node with children is a foldable branch).
    pub(crate) children: Vec<TreeNode>,
    /// Whether the branch starts expanded (ignored for leaves).
    pub(crate) expanded: bool,
}

/// A tree node labelled `label` (its id defaults to the label).
#[must_use]
pub fn tree_node(label: impl Into<String>) -> TreeNode {
    let label = label.into();
    TreeNode { id: label.clone(), label, children: Vec::new(), expanded: false }
}

impl TreeNode {
    /// Give this node a distinct id (used for the selection signal and as the
    /// row's element id); the default is the label.
    #[must_use]
    pub fn id(mut self, id: impl Into<String>) -> TreeNode {
        self.id = id.into();
        self
    }

    /// Append a single child, turning this node into a foldable branch.
    #[must_use]
    pub fn child(mut self, child: TreeNode) -> TreeNode {
        self.children.push(child);
        self
    }

    /// Append several children at once.
    #[must_use]
    pub fn children(mut self, children: impl IntoIterator<Item = TreeNode>) -> TreeNode {
        self.children.extend(children);
        self
    }

    /// Start this branch expanded (default is collapsed).
    #[must_use]
    pub fn expanded(mut self) -> TreeNode {
        self.expanded = true;
        self
    }
}
