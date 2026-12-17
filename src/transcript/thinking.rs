//! Reveal a bounded tail while reasoning streams and fold it when the block ends.
use super::super::{state::State, theme::*};
use roomkit_tui::{
    ThoughtState,
    protocol::{Snapshot, Thinking},
};
use rune::{El, TextStyle, col, text};
use rune_kit::{Button, ButtonVariant, Kit};

pub(super) fn block(s: &State, snap: &Snapshot, t: &Thinking, k: &Kit) -> El {
    let (open, duration) = match s.session.thought_state(t, s.epoch.elapsed()) {
        ThoughtState::Open(duration) => (true, duration),
        ThoughtState::Ended(duration) => (false, duration),
        _ => (false, None),
    };
    let words = &s.labels.status;
    let label = match (open, duration) {
        (true, Some(d)) => (words.thinking_for)(d.as_secs_f64()),
        (false, Some(d)) => (words.thought_for)(d.as_secs_f64()),
        (true, None) => words.thinking.into(),
        (false, None) => words.reasoning.into(),
    };
    let (room, actor, run, id) = (
        snap.conversation.clone(),
        t.actor.clone(),
        t.run.clone(),
        t.id.clone(),
    );
    let expanded = s.session.tool_expanded(&actor, &run, &id);
    let mut block = col()
        .key(format!("thinking-{}-{}", run.as_str(), id.as_str()))
        .gap(4.0)
        .child(
            Button::new(label)
                .variant(ButtonVariant::GhostMuted)
                .icon(if expanded {
                    k.glyph.chevron_down
                } else {
                    k.glyph.caret_right
                })
                .on_press(move |s: &mut State| {
                    if s.session
                        .snapshot()
                        .is_some_and(|snap| snap.conversation == room)
                    {
                        s.session.toggle_tool_details(&actor, &run, &id);
                    }
                })
                .build(k)
                .self_start()
                .pl(0.0),
        );
    if expanded || open {
        let lines = if expanded { 100 } else { 3 };
        let tail = t.text.trim_end();
        let start = tail
            .rmatch_indices('\n')
            .nth(lines - 1)
            .map_or(0, |(i, _)| i + 1);
        let tail = &tail[start..];
        block = block.child(
            text(tail)
                .key("thinking-text")
                .font(FontRole::Label.or(TextStyle::new(13.0, 400.0)).italic())
                .color(*MUTED)
                .wrap_anywhere()
                .max_lines(lines)
                .elide_head()
                .selectable(true),
        );
    }
    block
}
