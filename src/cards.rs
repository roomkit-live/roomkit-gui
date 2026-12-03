use crate::state::State;
use crate::theme::{caption, choice_grid, list_row, panel};
use crate::view::{body, button, invoke, sheet};
use roomkit_tui::protocol::{Choice, Decision, Permission};
use rune::{El, col, row};
use rune_kit::{Kit, TextInput};
use std::time::Instant;

pub(crate) fn current(s: &State, columns: usize, k: &Kit) -> Option<El> {
    if let Some(p) = s.session.permissions().first() {
        return Some(permission(s, p, k));
    }
    if let Some(q) = s.session.question() {
        return Some(crate::questions::question(s, q.question(), k));
    }
    if s.dialogs.hidden {
        return None;
    }
    if let Some(form) = s.session.form() {
        return Some(crate::forms::form_view(s, form.spec(), columns, k));
    }
    let generation = s.dialogs.generation;
    if let Some(panel) = s.session.panel() {
        let spec = panel.spec();
        let mut card = col().gap(6.0).child(body(&spec.body));
        for choice in &spec.actions {
            card = card.child(choice_button(choice, &spec.command, generation, k));
        }
        let close = close_action(&spec.command, Some(&spec.dismiss), generation);
        return Some(
            sheet(
                &spec.title,
                None,
                card,
                dismiss(&spec.command, Some(&spec.dismiss), generation, k),
            )
            .on_escape(move |s, _| close(s)),
        );
    }
    let picker = s.session.picker()?;
    if let Some(menu) = crate::menus::profile_menu(s, picker, columns, k) {
        return Some(menu);
    }
    let filter = TextInput::new(&s.dialogs.filter)
        .width(None)
        .label("Filter choices")
        .placeholder("Filter choices")
        .on_edit(|s: &mut State| &mut s.dialogs.filter)
        .build(k)
        .key("choice-filter");
    let query = s.dialogs.filter.text.trim().to_lowercase();
    let mut list = choice_grid(columns);
    let mut matches = picker
        .entries()
        .into_iter()
        .filter(|c| {
            c.label.to_lowercase().contains(&query) || c.description.to_lowercase().contains(&query)
        })
        .peekable();
    if matches.peek().is_none() {
        list = list.child(caption("No matching choices."));
    }
    for choice in matches {
        list = list.child(choice_button(choice, picker.command(), generation, k));
    }
    let close = close_action(picker.command(), None, generation);
    Some(
        sheet(
            picker.title(),
            Some(filter),
            list,
            dismiss(picker.command(), None, generation, k),
        )
        .on_escape(move |s, _| close(s)),
    )
}

pub(crate) fn visible(s: &State, generation: u64) -> bool {
    s.dialogs.generation == generation
        && !s.dialogs.hidden
        && !s.closing
        && s.session.permissions().is_empty()
        && s.session.question().is_none()
}

fn choice_button(choice: &Choice, name: &str, generation: u64, k: &Kit) -> El {
    let activate = activate(name, &choice.value, generation);
    list_row(&choice.label, &choice.description, false, k, move |s, _| {
        activate(s)
    })
    .key(format!("choice-{generation}-{}", choice.value))
}

pub(crate) fn activate(name: &str, value: &str, generation: u64) -> impl Fn(&mut State) + use<> {
    let (name, value) = (name.to_owned(), value.to_owned());
    move |s| {
        if !visible(s, generation) {
            return;
        }
        let offered = if let Some(panel) = s.session.panel() {
            panel.spec().command == name && panel.spec().actions.iter().any(|a| a.value == value)
        } else {
            s.session.picker().is_some_and(|p| {
                p.command() == name && p.entries().iter().any(|a| a.value == value)
            })
        };
        if offered {
            s.send(invoke(&name, &value));
        }
    }
}

pub(crate) fn dismiss(name: &str, arg: Option<&str>, generation: u64, k: &Kit) -> El {
    button("Close", close_action(name, arg, generation), k)
}

pub(crate) fn close_action(
    name: &str,
    arg: Option<&str>,
    generation: u64,
) -> impl Fn(&mut State) + use<> {
    let command = arg.map(|value| invoke(name, value));
    move |s| {
        if visible(s, generation) && command.as_ref().is_none_or(|c| s.send(c.clone()).is_some()) {
            s.dialogs.dismiss();
        }
    }
}

// Direction overrides and invisible controls in approval details should be inspectable.
fn literal(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        if (c.is_control() && c != '\n')
            || matches!(c, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
        {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    out
}

fn permission(s: &State, p: &Permission, k: &Kit) -> El {
    if s.shown.get().is_none() {
        s.shown.set(Some(Instant::now()));
    }
    let mut card = panel()
        .child(body(literal(&p.title)))
        .child(caption(format!(
            "Requested by {}",
            literal(s.session.actor_name(&p.actor))
        )));
    if let Some(origin) = &p.origin {
        card = card.child(body(format!("Conversation · {}", literal(origin.as_str()))));
    }
    if let Some(summary) = &p.summary {
        card = card.child(body(literal(summary)));
    }
    let mut actions = row().gap(10.0).flex_wrap();
    if s.session.open_permission_room().is_some() {
        let id = p.id.clone();
        actions = actions.child(
            button(
                "Open conversation",
                move |s| {
                    if !s.closing
                        && s.approve_ready(&id)
                        && let Some(cmd) = s.session.open_permission_room()
                    {
                        s.send(cmd);
                    }
                },
                k,
            )
            .key("open-permission-room")
            .disabled(!s.approve_ready(&p.id)),
        );
    }
    for (label, decision) in [("Deny", Decision::Deny), ("Allow", Decision::Allow)] {
        let id = p.id.clone();
        actions = actions.child(
            button(
                label,
                move |s| {
                    if !s.closing
                        && s.approve_ready(&id)
                        && let Some(cmd) = s.session.decide(decision)
                    {
                        s.send(cmd);
                    }
                },
                k,
            )
            .disabled(!s.approve_ready(&p.id)),
        );
    }
    sheet(
        "Permission requested",
        None,
        card.child(body(literal(&p.detail))),
        actions,
    )
}
