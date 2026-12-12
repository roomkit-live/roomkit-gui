use super::{Action, Explorer, actions::split, view::files};
use crate::{state::State, theme::*, view::body};
use rune::{El, Tx, col, row};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Menu, MenuItem, TextInput};

impl Explorer {
    pub(super) fn overlay(&self, k: &Kit, layer: &mut Vec<El>) {
        if let Some((id, point)) = &self.menu
            && let Some(node) = self.tree.get(id)
        {
            let mut menu = Menu::new(format!("file-menu-{id}"))
                .open(true)
                .focus_return("project-tree")
                .on_close(|s: &mut State| files(s).menu = None);
            if let Some(p) = point {
                menu = menu.at(p.x, p.y);
            }
            let parent = if node.dir { id } else { split(id).0 };
            menu = menu.item(item("New file…", Action::Create(parent.to_owned())));
            if !node.dir {
                menu = menu
                    .item(item("Rename…", Action::Rename(id.clone())))
                    .separator()
                    .item(item("Delete…", Action::Delete(id.clone())).danger(true));
            }
            menu.build_overlay(k, layer);
        }
        let Some(prompt) = &self.prompt else { return };
        let (title, label, context) = match &prompt.action {
            Action::Create(dir) => (
                "New file",
                "Create",
                format!("In {}/", if dir.is_empty() { &self.name } else { dir }),
            ),
            Action::Rename(path) => ("Rename file", "Rename", path.clone()),
            Action::Delete(path) => (
                "Delete file?",
                "Delete permanently",
                format!(
                    "This permanently deletes “{path}” from disk. This action cannot be undone."
                ),
            ),
        };
        let deleting = matches!(prompt.action, Action::Delete(_));
        let busy = prompt.pending.is_some();
        let mut content = col().w_full().gap(12.).child(body(context));
        if !deleting {
            content = content.child(
                TextInput::new(&prompt.name)
                    .label("File name")
                    .placeholder("File name")
                    .width(None)
                    .on_edit(|s: &mut State| &mut files(s).prompt.as_mut().unwrap().name)
                    .on_submit(|s: &mut State, _| files(s).submit())
                    .build(k)
                    .key("file-name")
                    .w_full()
                    .disabled(busy),
            );
        }
        if let Some(error) = &prompt.error {
            content = content.child(
                body(error)
                    .key("file-error")
                    .color(k.c.danger.fg)
                    .role("alert"),
            );
        }
        let submit = if deleting {
            Button::new(label).variant(ButtonVariant::Danger)
        } else {
            primary(label)
        };
        let unchanged =
            matches!(&prompt.action, Action::Rename(path) if split(path).1 == prompt.name.text);
        let footer = row()
            .w_full()
            .gap(8.)
            .center_y()
            .justify_end()
            .child(
                Button::new("Cancel")
                    .variant(ButtonVariant::Outline)
                    .disabled(busy)
                    .on_press(cancel)
                    .build(k)
                    .key("file-cancel"),
            )
            .child(
                submit
                    .disabled(
                        busy || unchanged || (!deleting && prompt.name.text.trim().is_empty()),
                    )
                    .on_press(|s: &mut State| files(s).submit())
                    .build(k)
                    .key("file-confirm"),
            );
        Dialog::new("file-action", title)
            .open(true)
            .width(432.)
            .fit()
            .body_padded(true)
            .body_scrollable(true)
            .close_disabled(busy)
            .child(content)
            .footer(footer)
            .on_close(cancel)
            .build(k, layer);
    }
}

fn item(label: &str, action: Action) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut State, tx: &mut Tx| {
        files(s).ask(action.clone(), tx);
    })
}

fn cancel(s: &mut State) {
    let f = files(s);
    if f.prompt.as_ref().is_some_and(|p| p.pending.is_none()) {
        f.prompt = None;
    }
}
