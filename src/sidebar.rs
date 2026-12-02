use crate::state::State;
use crate::theme::{LINE, RAIL};
use crate::view::{body, button, heading, invoke};
use roomkit_tui::protocol::{SidebarAction, SidebarContent, Snapshot};
use rune::{El, ScrollSpec, col};
use rune_kit::Kit;

pub(crate) fn details(s: &State, snap: &Snapshot, k: &Kit) -> Option<El> {
    let sidebar = s.session.sidebar()?.spec();
    let mut pane = col()
        .key("details")
        .w(245.0)
        .h_full()
        .padding(14.0)
        .gap(10.0)
        .fill(*RAIL)
        .border_sides([0.0, 0.0, 0.0, 1.0], *LINE)
        .child(heading(&sidebar.title));
    for section in &sidebar.sections {
        pane = pane.child(label(&section.title, section.action.as_ref(), snap, k));
        match &section.content {
            SidebarContent::Agent => {
                pane = pane.child(body(s.session.actor_name(&snap.selected_agent)));
                if let Some(model) = &snap.model {
                    pane = pane.child(body(&model.model));
                }
            }
            SidebarContent::Context => {
                if let Some(ctx) = s.session.context() {
                    let usage = ctx.capacity.map_or_else(
                        || format!("{} tokens", ctx.tokens),
                        |capacity| format!("{} / {capacity} tokens", ctx.tokens),
                    );
                    pane = pane.child(body(usage));
                }
                if let Some(cost) = s.session.total_cost() {
                    pane = pane.child(body(format!(
                        "{}.{:04} {}",
                        cost.micros / 1_000_000,
                        (cost.micros % 1_000_000) / 100,
                        cost.currency
                    )));
                }
            }
            SidebarContent::Entries { entries } => {
                for entry in entries {
                    pane = pane.child(label(&entry.label, entry.action.as_ref(), snap, k));
                    if !entry.detail.is_empty() {
                        pane = pane.child(body(&entry.detail));
                    }
                }
            }
            SidebarContent::ContextBreakdown { parts, .. }
            | SidebarContent::Meter {
                segments: parts, ..
            } => {
                for part in parts {
                    pane = pane.child(body(format!("{}  {}", part.label, part.value)));
                }
            }
            _ => {}
        }
    }
    Some(pane.scroll(ScrollSpec {
        stick_bottom: false,
    }))
}

fn label(value: &str, action: Option<&SidebarAction>, snap: &Snapshot, k: &Kit) -> El {
    let Some(action) = action.cloned() else {
        return body(value);
    };
    let room = snap.conversation.clone();
    button(
        value,
        move |s| {
            if s.modal() || !s.session.snapshot().is_some_and(|v| v.conversation == room) {
                return;
            }
            let Some(spec) = s.session.sidebar().map(|bar| bar.spec()) else {
                return;
            };
            let current = spec.sections.iter().any(|section| {
            section.action.as_ref() == Some(&action)
                || matches!(&section.content, SidebarContent::Entries { entries } if entries.iter().any(|e| e.action.as_ref() == Some(&action)))
        });
            if current {
                s.send(invoke(&action.command, &action.arguments));
            }
        },
        k,
    )
}
