//! What a screen reader gets. Built from the same list of items that is drawn, and only once
//! something asks for it.

use super::post;
use super::scene::{Draw, Id, Item};
use super::ui::App;
use accesskit::{
    Action, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, Rect, Role, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use windows::Win32::UI::WindowsAndMessaging::WM_APP;

/// To the window: press the control with number wParam, or focus it when lParam is 1.
pub const MSG_ACTION: u32 = WM_APP + 4;

const ROOT: NodeId = NodeId(1);
/// Texts have no id of their own. They are numbered from here, in order.
const TEXTS: u64 = 1 << 20;

pub struct Actions(pub isize);

impl ActionHandler for Actions {
    fn do_action(&mut self, r: ActionRequest) {
        match r.action {
            Action::Click => post(self.0, MSG_ACTION, r.target_node.0 as usize, 0),
            Action::Focus => post(self.0, MSG_ACTION, r.target_node.0 as usize, 1),
            _ => false,
        };
    }
}

/// Hands over a tree that was built before the question came in.
pub struct Ready(pub Option<TreeUpdate>);

impl ActivationHandler for Ready {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.take()
    }
}

fn node(i: &Item, app: &App) -> Option<(Option<Id>, Node)> {
    let (role, text) = match &i.draw {
        Draw::Text { text, .. } | Draw::Paragraph { text, .. } => (Role::Label, text.clone()),
        Draw::Button { text, .. } => (Role::Button, text.clone()),
        Draw::Quiet { text, .. } => (Role::Button, (*text).into()),
        Draw::Link(t) => (Role::Button, (*t).into()),
        Draw::Segment { text, .. } => (Role::RadioButton, (*text).into()),
        Draw::Tab { text, .. } => (Role::Tab, (*text).into()),
        Draw::Radio { title, .. } => (Role::RadioButton, (*title).into()),
        Draw::Switch { .. } => (Role::Switch, String::new()),
        Draw::Select(t) => (Role::ComboBox, t.clone()),
        Draw::Caption(_) | Draw::Key { .. } | Draw::Chip { .. } => (Role::Button, String::new()),
        Draw::Group { title, .. } => (Role::Button, (*title).into()),
        Draw::Row { .. } => (Role::ListItem, String::new()),
        Draw::TableRow { cells, .. } => (Role::Label, cells.join(", ")),
        _ => return None,
    };
    let label = if i.label.is_empty() { text } else { i.label.clone() };
    if label.is_empty() {
        return None;
    }
    let mut n = Node::new(role);
    if role == Role::Label {
        n.set_value(label)
    } else {
        n.set_label(label)
    }
    let s = f64::from(app.pixel);
    let r = i.visible();
    n.set_bounds(Rect {
        x0: f64::from(r.x) * s,
        y0: f64::from(r.y) * s,
        x1: f64::from(r.right()) * s,
        y1: f64::from(r.bottom()) * s,
    });
    match &i.draw {
        Draw::Switch { on } => n.set_toggled(Toggled::from(*on)),
        Draw::Segment { on, .. } | Draw::Radio { on, .. } => n.set_toggled(Toggled::from(*on)),
        Draw::Tab { on, .. } => n.set_selected(*on),
        Draw::Row { selected, .. } => n.set_selected(*selected),
        Draw::Key { look, .. } => n.set_toggled(Toggled::from(look.held)),
        Draw::Group { open, .. } => n.set_expanded(*open),
        _ => {}
    }
    if i.id.is_some() {
        if i.enabled {
            n.add_action(Action::Click);
            n.add_action(Action::Focus);
        } else {
            n.set_disabled();
        }
    }
    Some((i.id, n))
}

pub fn tree(app: &App) -> TreeUpdate {
    let mut nodes = Vec::new();
    let mut children = Vec::new();
    let mut focus = ROOT;
    let mut texts = TEXTS;
    // Items scrolled out of sight still count for controls. For plain text they would be noise.
    for i in app.scene.items().filter(|i| i.id.is_some() || !i.visible().is_empty()) {
        let Some((id, n)) = node(i, app) else { continue };
        let number = match id {
            Some(id) => id.number(),
            None => {
                texts += 1;
                texts
            }
        };
        let number = NodeId(number);
        if children.contains(&number) {
            continue; // a key held from outside and from the strip can appear twice
        }
        if id.is_some() && id == app.focus {
            focus = number;
        }
        children.push(number);
        nodes.push((number, n));
    }
    let mut root = Node::new(Role::Window);
    root.set_label("Magic Keyboard A1843");
    root.set_children(children);
    nodes.push((ROOT, root));
    TreeUpdate { nodes, tree: Some(TreeInfo::new(ROOT)), tree_id: TreeId::ROOT, focus }
}
