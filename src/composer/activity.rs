//! The current host-confirmed activity, elapsed time and available controls.
use crate::{state::State, theme::*};
use roomkit_tui::protocol::Snapshot;
use rune::{Beat, El, Family, Sequence, TextStyle, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Kit, glyphs};

fn elapsed(seconds: u64) -> String {
    match seconds {
        s @ 3600.. => format!("{}h {:02}m {:02}s", s / 3600, s / 60 % 60, s % 60),
        s @ 60.. => format!("{}m {:02}s", s / 60, s % 60),
        s => format!("{s}s"),
    }
}

fn active_status(s: &State, snap: &Snapshot) -> String {
    use roomkit_tui::ThoughtState;
    use roomkit_tui::protocol::{Item, ToolState};

    let words = &s.labels.status;
    if s.session.interrupting() {
        return words.stopping.into();
    }
    let Some(run) = s.session.active_run() else {
        return words.waiting_for_host.into();
    };
    for item in snap.items.iter().rev() {
        match item {
            Item::Tool {
                run: owner, call, ..
            } if owner == run => match call.state {
                ToolState::Running => return (words.running)(&call.name),
                ToolState::Pending => return (words.waiting_to_run)(&call.name),
                _ => (),
            },
            Item::Thinking(t)
                if &t.run == run
                    && !t.text.trim().is_empty()
                    && matches!(
                        s.session.thought_state(t, s.epoch.elapsed()),
                        ThoughtState::Open(_)
                    ) =>
            {
                return words.receiving_reasoning.into();
            }
            Item::Message(m) if s.session.is_message_streaming(m) && !m.text.trim().is_empty() => {
                return words.receiving_response.into();
            }
            _ => (),
        }
    }
    words.waiting_for_output.into()
}

// A repeating sequence stays on its first frame under reduced motion.
fn working_dots() -> El {
    const PULSE: &[Beat] = &[
        Beat::new(0.).scale(0.78),
        Beat::new(0.24).scale(1.12),
        Beat::new(0.48).scale(0.78),
        Beat::new(1.12).scale(0.78),
    ];
    row()
        .key("working-dots")
        .center_y()
        .gap(3.)
        .a11y_hidden()
        .children([0., 0.15, 0.30].map(|delay| {
            el().size(5., 5.)
                .radius(2.5)
                .fill(*LIGHT)
                .sequence(Sequence::new(PULSE).delay(delay).repeating())
        }))
}

pub(super) fn status(s: &State, snap: &Snapshot, k: &Kit, width: f32) -> El {
    use roomkit_tui::protocol::RunOutcome;
    let words = &s.labels.status;
    let compact = width < 490.;
    let mut bar = if compact {
        col().items_end()
    } else {
        row().center_y().justify_end().flex_wrap()
    }
    .w_full()
    .min_w(0.)
    .gap(8.);
    let status = if s.working() {
        Some((active_status(s, snap), working_dots()))
    } else {
        s.session.execution_outcome().map(|outcome| {
            let (label, glyph, ink) = match outcome {
                RunOutcome::Completed => (words.completed, &glyphs::CIRCLE_CHECK, k.c.success.fg),
                RunOutcome::Failed => {
                    let reason = if s.session.run_exceeded_context() {
                        words.context_exceeded
                    } else {
                        s.session
                            .run_stop_reason()
                            .map_or(words.failed, words.stop_reason)
                    };
                    (reason, &glyphs::WARNING, *ROSE)
                }
                RunOutcome::Interrupted => (words.interrupted, &glyphs::CIRCLE_X, *AMBER),
                _ => (words.finished, &glyphs::INFO, *MUTED),
            };
            (label.to_owned(), icon(glyph, 16.).color(ink).a11y_hidden())
        })
    };
    if let Some((label, mark)) = status {
        // Keep a readable label and timer together. Actions wrap below them as a group.
        let mut summary = if compact {
            row().w_full()
        } else {
            row().min_w(264.).grow(1.)
        }
        .center_y()
        .gap(10.)
        .child(
            row()
                .min_w(0.)
                .shrink()
                .center_y()
                .gap(9.)
                .role("status")
                .child(mark.shrink_by(0.))
                .child(
                    text(&label)
                        .font(FontRole::Emphasis.or(TextStyle::new(13., 550.)))
                        .color(if s.working() { *LIGHT } else { *INK })
                        .min_w(0.)
                        .shrink()
                        .truncate_middle()
                        .help(label),
                ),
        );
        let duration = match s.working_seconds {
            Some(seconds) if !s.working() || s.session.active_run().is_some() => {
                Some(elapsed(seconds))
            }
            None if s.session.active_run().is_some() => Some(words.elapsed_unknown.to_owned()),
            _ => None,
        };
        if let Some(duration) = duration {
            summary = summary.child(
                row()
                    .key("elapsed")
                    .shrink_by(0.)
                    .center_y()
                    .gap(5.)
                    .child(icon(&glyphs::CLOCK, 14.).color(*MUTED).a11y_hidden())
                    .child(caption(duration).font(TextStyle::new(12., 450.).family(Family::Mono))),
            );
        }
        bar = bar
            .child(summary)
            .pl(5.)
            .pb(6.)
            .border_sides([0., 0., 1., 0.], *LINE);
    }
    if let Some(background) = s
        .session
        .background()
        .filter(|b| !matches!(b.command.as_str(), "voice" | "downloads"))
    {
        let action = s.session.background_command();
        bar = bar.child(
            Button::new(&background.label)
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut State| {
                    if let Some(command) = &action
                        && s.session.background_command().as_ref() == Some(command)
                    {
                        s.send(command.clone());
                    }
                })
                .build(k),
        );
    }
    bar.children(super::work_actions(s, snap, k))
}
