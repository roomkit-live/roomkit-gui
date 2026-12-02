use crate::state::State;
use crate::theme::*;
use crate::view::{body, button, markdown};
use roomkit_tui::protocol::{
    ActorId, Decision, Item, Message, RunId, Snapshot, ToolCall, ToolState,
};
use rune::{Color, El, Family, TextStyle, col, el, icon, row, text};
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
        let entry = match item {
            Item::Message(m) if !m.text.trim().is_empty() => {
                message(s, snap, m, k).key(format!("msg-{}-{}", m.actor.as_str(), m.id.as_str()))
            }
            Item::Tool { actor, run, call } => tool(s, snap, actor, run, call, k),
            Item::Thinking(t) if !t.text.is_empty() => col()
                .key(format!("thinking-{}-{}", t.run.as_str(), t.id.as_str()))
                .gap(4.0)
                .child(caption("Reasoning"))
                .child(body(&t.text).color(*MUTED)),
            Item::Approval(a) => {
                let decision = match a.decision {
                    Decision::Allow => "Allowed",
                    Decision::Deny => "Denied",
                    _ => "Permission decision",
                };
                caption(format!("{decision} · {}", a.permission.title))
                    .key(format!("approval-{}", a.permission.id.as_str()))
            }
            _ => continue,
        };
        list = list.child(entry);
    }
    list
}

fn message(s: &State, snap: &Snapshot, m: &Message, k: &Kit) -> El {
    if snap.local_actor.as_ref() == Some(&m.actor) {
        return row()
            .w_full()
            .min_w(0.0)
            .gap(10.0)
            .px(14.0)
            .py(11.0)
            .fill(*SLATE)
            .radius(8.0)
            .child(text("›").color(*LIGHT).a11y_hidden())
            .child(body(&m.text).wrap_anywhere().min_w(0.0).grow(1.0));
    }
    let author = row()
        .center_y()
        .gap(7.0)
        .child(el().size(6.0, 6.0).radius(3.0).fill(*CYAN).a11y_hidden())
        .child(
            text(s.session.actor_name(&m.actor))
                .font(TextStyle::new(13.0, 600.0))
                .color(*MUTED),
        );
    col()
        .w_full()
        .min_w(0.0)
        .gap(5.0)
        .child(author)
        .child(markdown(&m.text, k))
}

fn status(state: ToolState, k: &Kit) -> (&'static str, Color) {
    match state {
        ToolState::Pending => ("pending", k.c.warning.fg),
        ToolState::Running => ("running", *LIGHT),
        ToolState::Succeeded => ("completed", k.c.success.fg),
        ToolState::Failed => ("failed", k.c.danger.fg),
        ToolState::Denied => ("refused", k.c.warning.fg),
        ToolState::Cancelled => ("cancelled", *MUTED),
        _ => ("unknown state", *MUTED),
    }
}

fn tool(s: &State, snap: &Snapshot, actor: &ActorId, run: &RunId, call: &ToolCall, k: &Kit) -> El {
    let expanded = s.session.tool_expanded(actor, run, &call.id);
    let (label, ink) = status(call.state, k);
    let activity = s
        .tools
        .get(call.name.as_str())
        .and_then(|tool| tool.activity(call))
        .or_else(|| call.intent.clone())
        .unwrap_or_default();
    let header = tool_header(call, &activity, label, ink, expanded, k);
    let key = format!(
        "tool-{}-{}-{}",
        actor.as_str(),
        run.as_str(),
        call.id.as_str()
    );
    let (room, actor, run, id) = (
        snap.conversation.clone(),
        actor.clone(),
        run.clone(),
        call.id.clone(),
    );
    let control = k
        .interactive(header)
        .role("button")
        .label(format!("{} · {label}", call.name))
        .description(&activity)
        .help(&activity)
        .expanded(expanded)
        .focusable(true)
        .on_press(move |s: &mut State| {
            if s.session
                .snapshot()
                .is_some_and(|snap| snap.conversation == room)
            {
                s.session.toggle_tool_details(&actor, &run, &id);
            }
        });
    let mut entry = col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .fill(*RAIL)
        .border(1.0, *LINE)
        .radius(7.0)
        .child(control);
    if expanded {
        entry = entry.child(tool_details(s, call));
    }
    entry
}

fn tool_header(
    call: &ToolCall,
    activity: &str,
    label: &str,
    ink: Color,
    expanded: bool,
    k: &Kit,
) -> El {
    let mut header = row()
        .w_full()
        .min_w(0.0)
        .center_y()
        .gap(8.0)
        .px(10.0)
        .py(7.0)
        .radius(6.0)
        .child(
            icon(
                if expanded {
                    k.glyph.chevron_down
                } else {
                    k.glyph.caret_right
                },
                14.0,
            )
            .color(*MUTED),
        )
        .child(
            text(&call.name)
                .font(TextStyle::new(13.0, 600.0).family(Family::Mono))
                .color(*INK),
        )
        .child(
            text(activity)
                .truncate()
                .grow(1.0)
                .min_w(0.0)
                .color(*MUTED)
                .font(TextStyle::new(12.0, 400.0)),
        );
    if let Some(ms) = call.duration_ms {
        header = header.child(caption(format!("{ms} ms")));
    }
    header.child(text(label).font(TextStyle::new(12.0, 550.0)).color(ink))
}

fn tool_details(s: &State, call: &ToolCall) -> El {
    let mut lines = Vec::new();
    if let Some(intent) = &call.intent {
        lines.push(intent.clone());
    }
    if let Some(tool) = s.tools.get(call.name.as_str()) {
        lines.extend(
            tool.render_styled(call, true)
                .into_iter()
                .take(128)
                .map(|line| line.into_iter().map(|span| span.text).collect::<String>()),
        );
    } else {
        lines.push(format!("{:#}", call.arguments));
        if !call.text.is_empty() {
            lines.push(call.text.clone());
        }
        if let Some(data) = &call.data {
            lines.push(format!("{data:#}"));
        }
    }
    body(lines.join("\n"))
        .wrap_anywhere()
        .font(TextStyle::new(13.0, 400.0).family(Family::Mono))
        .px(12.0)
        .py(8.0)
}
