use crate::state::State;
use crate::theme::*;
use crate::view::{body, button, markdown};
use roomkit_tui::protocol::{Item, Snapshot};
use rune::{El, TextStyle, col, text};
use rune_kit::Kit;

pub(crate) fn transcript(s: &State, snap: &Snapshot, k: &Kit) -> El {
    let mut list = col();
    let first = snap.items.len().saturating_sub(s.visible_items);
    if first > 0 {
        list = list.child(button(
            "Show earlier messages",
            |s| s.visible_items = s.visible_items.saturating_add(64),
            k,
        ));
    }
    for item in &snap.items[first..] {
        let (label, content, key) = match item {
            Item::Message(m) if !m.text.trim().is_empty() => {
                let local = snap.local_actor.as_ref() == Some(&m.actor);
                (
                    s.session.actor_name(&m.actor).to_owned(),
                    if local {
                        body(&m.text)
                    } else {
                        markdown(&m.text, k)
                    },
                    format!("msg-{}-{}", m.actor.as_str(), m.id.as_str()),
                )
            }
            Item::Tool { actor, run, call } => {
                let (actor, run, id) = (actor.clone(), run.clone(), call.id.clone());
                let expanded = s.session.tool_expanded(&actor, &run, &id);
                let key = format!("tool-{}-{}-{}", actor.as_str(), run.as_str(), id.as_str());
                let mut entry = col().gap(6.0).child(button(
                    format!("{} · {:?}", call.name, call.state),
                    move |s| s.session.toggle_tool_details(&actor, &run, &id),
                    k,
                ));
                if let Some(intent) = &call.intent {
                    entry = entry.child(body(intent));
                }
                if let Some(tool) = s.tools.get(call.name.as_str()) {
                    let lines = tool.render_styled(call, expanded);
                    let detail = lines
                        .into_iter()
                        .take(if expanded { 128 } else { 3 })
                        .map(|line| line.into_iter().map(|span| span.text).collect::<String>())
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !detail.is_empty() {
                        entry = entry.child(body(detail));
                    }
                } else if expanded {
                    entry = entry.child(body(call.arguments.to_string()));
                    if !call.text.is_empty() {
                        entry = entry.child(body(&call.text));
                    }
                    if let Some(data) = &call.data {
                        entry = entry.child(body(format!("{data:#}")));
                    }
                }
                ("Tool".into(), entry, key)
            }
            Item::Thinking(t) if !t.text.is_empty() => (
                "Reasoning".into(),
                body(&t.text),
                format!("thinking-{}-{}", t.run.as_str(), t.id.as_str()),
            ),
            Item::Approval(a) => (
                format!("Permission · {:?}", a.decision),
                body(&a.permission.title),
                format!("approval-{}", a.permission.id.as_str()),
            ),
            _ => continue,
        };
        let local = matches!(item, Item::Message(m) if snap.local_actor.as_ref() == Some(&m.actor));
        let accent = if local { *LIGHT } else { *CYAN };
        list = list.child(
            col()
                .key(key)
                .w_full()
                .gap(6.0)
                .padding(14.0)
                .radius(8.0)
                .fill(if local { *SLATE } else { *NAVY })
                .border_sides([0.0, 0.0, 0.0, 2.0], accent)
                .child(text(label).font(TextStyle::new(13.0, 650.0)).color(accent))
                .child(content),
        );
    }
    list
}
