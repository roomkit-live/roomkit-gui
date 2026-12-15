use crate::{
    decisions,
    state::State,
    theme::*,
    view::{body, button},
};
use roomkit_tui::protocol::{Decision, Permission};
use rune::{El, Family, TextStyle, col, icon, row, text};
use rune_kit::{Kit, glyphs};
use std::time::Instant;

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

/// Converts the title and body of a permission into a review. Only trusted
/// host code supplies this callback. Keep the actual operation intact.
/// Return `None` for unfamiliar formats, which are shown in full.
pub type PermissionReviewer = for<'a> fn(&'a str, &'a str) -> Option<PermissionReview<'a>>;

/// A single permission, with the host's assessment separate from the agent's words.
pub struct PermissionReview<'a> {
    /// Question about the pending action.
    pub title: &'a str,
    /// Time limit for replying, measured from creation of the request.
    pub minutes: u32,
    /// Optional untrusted explanation attributed to the agent.
    pub reason: Option<&'a str>,
    /// The host's explanation of the access or effects.
    pub impact: &'a str,
    /// Label for the operation.
    pub label: &'a str,
    /// The unchanged suffix of the original detail, including all parameters,
    /// previews and identifiers. The view falls back to the full detail if this
    /// is empty or does not match.
    pub operation: &'a str,
    /// When the full command is shown, its abbreviated queue label is redundant.
    pub is_command: bool,
}

fn operation(review: &PermissionReview<'_>) -> El {
    let glyph = if review.is_command {
        &crate::navigation::COMMAND
    } else {
        &glyphs::FILE_CODE
    };
    col()
        .w_full()
        .min_w(0.)
        .radius(9.)
        .fill(*NAVY)
        .border(1., *LINE)
        .child(
            row()
                .w_full()
                .min_w(0.)
                .gap(8.)
                .center_y()
                .px(14.)
                .py(9.)
                .border_sides([0., 0., 1., 0.], *LINE)
                .child(icon(glyph, 16.).color(*MUTED).a11y_hidden())
                .child(caption(literal(review.label)).color(*MUTED).wrap_anywhere()),
        )
        .child(
            text(literal(review.operation))
                .key("permission-detail")
                .font(TextStyle::new(13., 400.).family(Family::Mono).lh(20.))
                .color(*INK)
                .w_full()
                .min_w(0.)
                .px(14.)
                .py(12.)
                .wrap_anywhere()
                .selectable(true),
        )
}

pub(crate) fn review(s: &State, p: &Permission, k: &Kit) -> El {
    if s.shown.get().is_none() {
        s.shown.set(Some(Instant::now()));
    }
    let view = s
        .presentation
        .permission_review
        .and_then(|render| render(&p.title, &p.detail))
        .filter(|v| !v.operation.trim().is_empty() && p.detail.ends_with(v.operation));
    let expiry = view.as_ref().map(|v| {
        row()
            .gap(6.)
            .center_y()
            .child(icon(&glyphs::CLOCK, 14.).color(*MUTED).a11y_hidden())
            .child(caption(format!("Expires after {} min", v.minutes)))
    });
    let actor = literal(s.session.actor_name(&p.actor));
    let mut content = col().gap(18.).child(decisions::header(
        &glyphs::LOCK,
        "Permission request",
        expiry,
    ));
    let mut title = col().w_full().min_w(0.).gap(6.).child(
        crate::view::heading(literal(view.as_ref().map_or(&p.title, |v| v.title))).wrap_anywhere(),
    );
    if let Some(origin) = &p.origin
        && !s
            .session
            .snapshot()
            .is_some_and(|snap| snap.conversation == *origin)
    {
        title = title
            .child(body(format!("Conversation · {}", literal(origin.as_str()))).wrap_anywhere());
    }
    if !view.as_ref().is_some_and(|v| v.is_command)
        && let Some(summary) = &p.summary
    {
        title = title.child(body(literal(summary)).color(*LIGHT).wrap_anywhere());
    }
    let by = if let Some(reason) = view.as_ref().and_then(|v| v.reason) {
        col()
            .w_full()
            .min_w(0.)
            .pl(14.)
            .gap(6.)
            .border_sides([0., 0., 0., 3.], *INDIGO)
            .child(
                section_label(&format!("Why {actor} is asking"))
                    .color(*LIGHT)
                    .wrap_anywhere(),
            )
            .child(
                body(literal(reason))
                    .font(FontRole::Body.or(TextStyle::new(16., 400.).lh(23.)))
                    .wrap_anywhere(),
            )
    } else {
        caption(format!("Requested by {actor}")).wrap_anywhere()
    };
    content = content.child(title).child(by);
    if let Some(v) = view {
        if !v.impact.is_empty() {
            content = content.child(
                row()
                    .w_full()
                    .min_w(0.)
                    .gap(10.)
                    .child(icon(&glyphs::INFO, 17.).color(*AMBER).a11y_hidden())
                    .child(
                        col()
                            .grow(1.)
                            .min_w(0.)
                            .gap(5.)
                            .child(section_label("What this allows").color(*AMBER))
                            .child(
                                body(literal(v.impact))
                                    .font(FontRole::Label.or(TextStyle::new(14., 400.).lh(20.)))
                                    .wrap_anywhere(),
                            ),
                    ),
            );
        }
        content = content.child(operation(&v));
    } else {
        content = content.child(
            body(literal(&p.detail))
                .wrap_anywhere()
                .key("permission-detail"),
        );
    }
    if s.session.open_permission_room().is_some() {
        let id = p.id.clone();
        content = content.child(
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
    let mut actions = row().flex_wrap().center_y().justify_end().gap(10.);
    for (label, decision) in [("Deny", Decision::Deny), ("Allow once", Decision::Allow)] {
        let id = p.id.clone();
        actions = actions.child(
            decisions::action(label, false)
                .skin_with(move |skin| {
                    if decision == Decision::Allow {
                        skin.fill(*ACTIVE).ink(*LIGHT).ring(Some((1., *INDIGO)))
                    } else {
                        skin.ring(Some((1., *LINE)))
                    }
                })
                .disabled(!s.approve_ready(&p.id))
                .on_press(move |s: &mut State| {
                    if !s.closing
                        && s.approve_ready(&id)
                        && let Some(cmd) = s.session.decide(decision)
                    {
                        s.send(cmd);
                    }
                })
                .build(k),
        );
    }
    let footer = row()
        .center_y()
        .gap(14.)
        .flex_wrap()
        .justify_between()
        .child(
            col()
                .min_w(0.)
                .gap(3.)
                .key("permission-scope")
                .child(section_label("One action only").wrap_anywhere())
                .child(caption("Changes can last. Deny skips this step.").wrap_anywhere()),
        )
        .child(actions);
    decisions::prompt(format!("review-{}", p.id.as_str()), content, footer, k)
}
