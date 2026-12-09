mod activity;
pub(crate) mod images;
mod output;
mod thinking;

use crate::state::State;
use crate::theme::*;
use crate::view::{body, body_font, button, render_markdown};
use roomkit_tui::protocol::{Decision, Item, Message, Snapshot};
use rune::{El, TextStyle, col, el, row, text};
use rune_kit::{Kit, Markdown, MarkdownStyle};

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
    let mut items = snap.items[first..].iter().peekable();
    while let Some(item) = items.next() {
        let entry = match item {
            Item::Message(m)
                if !m.text.trim().is_empty() && !roomkit_tui::render::empty_voice_cut(m) =>
            {
                let start = snap.items.len() - items.len() - 1;
                let turn =
                    roomkit_tui::render::joined_spoken_turn(&snap.items[start..], &s.session);
                let m = if let Some((ref spoken, count)) = turn {
                    items.nth(count - 2);
                    spoken
                } else {
                    m
                };
                message(s, snap, m, k).key(format!("msg-{}-{}", m.actor.as_str(), m.id.as_str()))
            }
            Item::Tool { actor, run, call } => {
                activity::Group::collect(actor, run, call, &mut items).view(s, snap, k)
            }
            Item::Thinking(t) if !t.text.is_empty() => thinking::block(s, snap, t, k),
            Item::Approval(a) => {
                let decision = match a.decision {
                    Decision::Allow => "Allowed",
                    Decision::Deny => "Denied",
                    _ => "Permission decision",
                };
                caption(format!(
                    "{} · {decision} · {} · {} · this time",
                    s.session.actor_name(&a.decided_by),
                    s.session.actor_name(&a.permission.actor),
                    a.permission
                        .summary
                        .as_deref()
                        .unwrap_or(&a.permission.title)
                ))
                .key(format!("approval-{}", a.permission.id.as_str()))
            }
            _ => continue,
        };
        list = list.child(entry);
    }
    list
}

fn message(s: &State, snap: &Snapshot, m: &Message, k: &Kit) -> El {
    let font = if s.italic_messages.is_some_and(|style| style(m)) {
        body_font().italic()
    } else {
        body_font()
    };
    let attachments = m
        .images
        .as_ref()
        .filter(|images| s.previews.is_some() && images.fits(&m.text));
    let words = attachments.map_or(m.text.as_str(), |images| &m.text[..images.text_end]);
    if snap.local_actor.as_ref() == Some(&m.actor) {
        let spoken = m.id.as_str().starts_with("voice-input-");
        let content = body(words).font(font);
        let content = if spoken {
            content.color(*CYAN)
        } else {
            content
        };
        let content = if let Some(images) = attachments {
            let mut group = col().gap(8.).min_w(0.);
            if !words.is_empty() {
                group = group.child(content.key("words").wrap_anywhere());
            }
            group.child(images::gallery(s, &snap.conversation, m, images))
        } else {
            content.wrap_anywhere()
        };
        let bubble = row()
            .w_full()
            .min_w(0.0)
            .gap(10.0)
            .px(14.0)
            .py(11.0)
            .fill(*SLATE)
            .radius(8.0)
            .child(text("›").font(body_font()).color(*LIGHT).a11y_hidden())
            .child(content.min_w(0.0).grow(1.0));
        let note = match s.session.steering(&m.id) {
            Some(roomkit_tui::Steering::Handed) => {
                "Sent to the running turn · waiting for its next step"
            }
            Some(roomkit_tui::Steering::Read) => "Read by the running turn",
            Some(roomkit_tui::Steering::OwnTurn) => "Answered in its own turn",
            _ => return bubble,
        };
        return col().w_full().gap(3.0).child(bubble).child(caption(note));
    }
    let markdown = || {
        let md = Markdown::new(words)
            .streaming(s.session.is_message_streaming(m))
            .style(MarkdownStyle::from_kit(k).body_font(font));
        let body = render_markdown(md, k);
        if let Some(images) = attachments {
            let mut group = col().gap(8.);
            if !words.is_empty() {
                group = group.child(body.key("words"));
            }
            group.child(images::gallery(s, &snap.conversation, m, images))
        } else {
            body
        }
    };
    if m.actor.as_str().starts_with("voice:") {
        let speaker = s.session.actor_name(&m.actor);
        let (label, words) = if let Some(text) = m.text.strip_prefix("⏸ ") {
            (format!("{speaker} · interrupted"), text)
        } else if let Some(text) = m.text.strip_prefix("🔊 ") {
            (format!("{speaker} · audio"), text)
        } else {
            return col().gap(5.0).child(caption(speaker)).child(markdown());
        };
        let author = row()
            .center_y()
            .gap(6.0)
            .child(
                rune::icon(&crate::voice::WAVE, 15.0)
                    .color(*MUTED)
                    .a11y_hidden(),
            )
            .child(caption(label).color(*CYAN));
        return col()
            .w_full()
            .min_w(0.0)
            .gap(5.0)
            .child(author)
            .child(body(words).color(*CYAN).wrap_anywhere());
    }
    let author = row()
        .center_y()
        .gap(7.0)
        .child(el().size(6.0, 6.0).radius(3.0).fill(*CYAN).a11y_hidden())
        .child(
            text(s.session.actor_name(&m.actor))
                .font(FontRole::Emphasis.or(TextStyle::new(13.0, 600.0)))
                .color(*MUTED),
        );
    col()
        .w_full()
        .min_w(0.0)
        .gap(5.0)
        .child(author)
        .child(markdown())
}
