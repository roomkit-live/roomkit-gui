//! Consecutive calls from one actor and run share an inline disclosure.
use super::output;
use crate::{state::State, theme::*};
use roomkit_tui::protocol::{ActorId, Item, RunId, Snapshot, ToolCall, ToolState};
use rune::{Color, El, TextStyle, col, icon, row, text};
use rune_kit::Kit;
use std::{iter::Peekable, slice::Iter};

pub(super) struct Group<'a> {
    actor: &'a ActorId,
    run: &'a RunId,
    first: &'a ToolCall,
    rest: Vec<&'a ToolCall>,
}

impl<'a> Group<'a> {
    pub fn collect(
        actor: &'a ActorId,
        run: &'a RunId,
        first: &'a ToolCall,
        items: &mut Peekable<Iter<'a, Item>>,
    ) -> Self {
        let mut rest = Vec::new();
        while let Some(item) = items.next_if(|item| match item {
            Item::Tool {
                actor: a, run: r, ..
            } => a == actor && r == run,
            Item::Message(m) => m.text.trim().is_empty(),
            _ => false,
        }) {
            if let Item::Tool { call, .. } = item {
                rest.push(call);
            }
        }
        Self {
            actor,
            run,
            first,
            rest,
        }
    }

    fn calls(&self) -> impl DoubleEndedIterator<Item = &'a ToolCall> + '_ {
        std::iter::once(self.first).chain(self.rest.iter().copied())
    }

    fn current(&self) -> &ToolCall {
        for state in [ToolState::Running, ToolState::Pending] {
            if let Some(call) = self.calls().rev().find(|call| call.state == state) {
                return call;
            }
        }
        self.rest.last().copied().unwrap_or(self.first)
    }

    fn outcome(&self, current: &ToolCall) -> (ToolState, String) {
        if self.rest.is_empty() {
            return (current.state, state_label(current.state).1.to_owned());
        }
        let mut adverse = None;
        let mut notes = vec![format!("{} calls", 1 + self.rest.len())];
        let ongoing = self
            .calls()
            .filter(|c| matches!(c.state, ToolState::Running | ToolState::Pending))
            .count();
        for state in [ToolState::Failed, ToolState::Denied, ToolState::Cancelled] {
            let count = self.calls().filter(|c| c.state == state).count();
            if count > 0 {
                adverse.get_or_insert(state);
                notes.push(format!("{count} {}", state_label(state).1));
            }
        }
        if ongoing > 0 {
            notes.push(format!("{ongoing} ongoing"));
        }
        let indicator = if ongoing > 0 {
            current.state
        } else {
            adverse.unwrap_or(current.state)
        };
        (indicator, notes.join(" · "))
    }

    pub fn view(&self, s: &State, snap: &Snapshot, k: &Kit) -> El {
        let expanded = s
            .session
            .tool_expanded(self.actor, self.run, &self.first.id);
        let current = self.current();
        let action = activity_label(s, current, true);
        let (indicator, outcome) = self.outcome(current);
        let header = header(&action, &outcome, indicator, expanded, k);
        let (room, actor, run, id) = (
            snap.conversation.clone(),
            self.actor.clone(),
            self.run.clone(),
            self.first.id.clone(),
        );
        let mut group = col()
            .key(format!(
                "tools-{}-{}-{}",
                actor.as_str(),
                run.as_str(),
                id.as_str()
            ))
            .w_full()
            .min_w(0.0)
            .gap(3.0)
            .child(
                k.interactive(header)
                    .role("button")
                    .label(format!("{action} · {outcome}"))
                    .expanded(expanded)
                    .focusable(true)
                    .on_press(move |s: &mut State| {
                        if s.session
                            .snapshot()
                            .is_some_and(|snap| snap.conversation == room)
                        {
                            s.session.toggle_tool_details(&actor, &run, &id);
                        }
                    }),
            );
        if expanded {
            for call in self.calls() {
                group = group.child(self.detail(s, call, k));
            }
        } else if let Some(preview) = output::body(s, current, false, k) {
            group = group.child(preview);
        }
        group
    }

    fn detail(&self, s: &State, call: &ToolCall, k: &Kit) -> El {
        let (_, state) = state_label(call.state);
        let mut label = format!("{} · {state}", call.name);
        if let Some(ms) = call.duration_ms {
            if ms < 1000 {
                label.push_str(&format!(" · {ms} ms"));
            } else {
                label.push_str(&format!(" · {:.1}s", ms as f64 / 1000.0));
            }
        }
        if !self.rest.is_empty() {
            let action = activity_label(s, call, false);
            if action != call.name {
                label.push_str(&format!(" · {action}"));
            }
        }
        let mut block = col().min_w(0.0).gap(2.0).child(caption(label).px(20.0));
        if let Some(body) = output::body(s, call, true, k) {
            block = block.child(body);
        }
        block
    }
}

fn activity_label(s: &State, call: &ToolCall, include_name: bool) -> String {
    fn label(value: &str) -> Option<String> {
        roomkit_tui::render::sanitize(value)
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map(str::to_owned)
    }
    call.intent
        .as_deref()
        .and_then(label)
        .map(|intent| {
            if include_name {
                format!("{} · {intent}", roomkit_tui::render::sanitize(&call.name))
            } else {
                intent
            }
        })
        .or_else(|| label(&s.tools.get(call.name.as_str())?.activity(call)?))
        .unwrap_or_else(|| roomkit_tui::render::sanitize(&call.name))
}

fn state_label(state: ToolState) -> (&'static str, &'static str) {
    match state {
        ToolState::Pending => ("◇", "pending"),
        ToolState::Running => ("◌", "running"),
        ToolState::Succeeded => ("✓", "completed"),
        ToolState::Failed => ("×", "failed"),
        ToolState::Denied => ("⊘", "refused"),
        ToolState::Cancelled => ("−", "cancelled"),
        _ => ("?", "unknown state"),
    }
}

fn state_color(state: ToolState, k: &Kit) -> Color {
    match state {
        ToolState::Running => *LIGHT,
        ToolState::Succeeded => k.c.success.fg,
        ToolState::Failed => k.c.danger.fg,
        ToolState::Denied | ToolState::Pending => k.c.warning.fg,
        _ => *MUTED,
    }
}

fn header(action: &str, outcome: &str, state: ToolState, expanded: bool, k: &Kit) -> El {
    let mark = if state == ToolState::Running {
        rune_kit::Spinner::new().size(13.0).color(*LIGHT).build(k)
    } else {
        text(state_label(state).0)
            .color(state_color(state, k))
            .font(FontRole::Emphasis.or(TextStyle::new(13.0, 600.0)))
    };
    let arrow = if expanded {
        k.glyph.chevron_down
    } else {
        k.glyph.caret_right
    };
    row()
        .min_w(0.0)
        .w_full()
        .center_y()
        .gap(7.0)
        .py(4.0)
        .radius(4.0)
        .child(mark.a11y_hidden())
        .child(
            text(action)
                .min_w(0.0)
                .truncate()
                .help(action)
                .font(FontRole::Label.or(TextStyle::new(13.0, 550.0)))
                .color(*INK),
        )
        .child(caption(outcome))
        .child(icon(arrow, 12.0).color(*MUTED).a11y_hidden())
}

#[cfg(test)]
mod tests {
    use super::*;
    use roomkit_tui::protocol::Message;

    fn tool(actor: &str, run: &str, id: &str, state: ToolState) -> Item {
        Item::Tool {
            actor: actor.into(),
            run: run.into(),
            call: ToolCall::new(id, "read", Default::default(), state),
        }
    }

    fn first_group(items: &[Item]) -> (Group<'_>, usize) {
        let mut iter = items.iter().peekable();
        let Some(Item::Tool { actor, run, call }) = iter.next() else {
            panic!("expected tool fixture")
        };
        let group = Group::collect(actor, run, call, &mut iter);
        (group, iter.count())
    }

    #[test]
    fn the_activity_header_names_the_tool_before_its_public_intention() {
        let state = State::default();
        let call = ToolCall::new("id", "shell", Default::default(), ToolState::Running)
            .with_intent("Inspect the workspace");
        assert_eq!(
            activity_label(&state, &call, true),
            "shell · Inspect the workspace"
        );
        assert_eq!(
            activity_label(&state, &call, false),
            "Inspect the workspace"
        );
        assert_eq!(
            activity_label(&state, &call.with_intent("  "), true),
            "shell"
        );
    }

    #[test]
    fn in_flight_calls_and_refusals_remain_visible_as_other_calls_finish() {
        use ToolState::*;
        let items = [
            tool("a", "r", "live", Running),
            Item::Message(Message::new("empty", "a", "  ")),
            tool("a", "r", "refused", Denied),
            tool("a", "r", "queued", Pending),
            tool("a", "r", "complete", Succeeded),
        ];
        let (group, left) = first_group(&items);
        assert_eq!(left, 0);
        assert_eq!(group.current().id.as_str(), "live");
        assert_eq!(
            group.outcome(group.current()),
            (Running, "4 calls · 1 refused · 2 ongoing".into())
        );
        let items = [items[2].clone(), items[4].clone()];
        let (settled, _) = first_group(&items);
        assert_eq!(
            settled.outcome(settled.current()),
            (Denied, "2 calls · 1 refused".into())
        );
    }

    #[test]
    fn an_actor_change_run_change_or_visible_message_ends_a_group() {
        for boundary in [
            tool("b", "r", "next", ToolState::Pending),
            tool("a", "other", "next", ToolState::Running),
            Item::Message(Message::new("message", "a", "Here is what I found.")),
        ] {
            let items = [tool("a", "r", "first", ToolState::Succeeded), boundary];
            let (group, left) = first_group(&items);
            assert_eq!(group.calls().count(), 1);
            assert_eq!(left, 1);
        }
    }
}
