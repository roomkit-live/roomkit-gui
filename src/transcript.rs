mod activity;
pub(crate) mod images;
mod output;
pub(crate) mod paging;
mod thinking;

use crate::state::State;
use crate::theme::*;
use crate::view::{body, body_font, render_markdown};
use roomkit_tui::protocol::{Decision, Item, Message, PermissionDecision, Snapshot, Thinking};
use rune::{El, TextStyle, col, el, row, text};
use rune_kit::{Kit, Markdown, MarkdownStyle};

const PAGE: usize = 64;

/// Group before taking a page. Only mounted blocks need widgets or Markdown.
enum Block<'a> {
    Message(std::borrow::Cow<'a, Message>),
    Tools(activity::Group<'a>),
    Thinking(&'a Thinking),
    Approval(&'a PermissionDecision),
}

fn blocks<'a>(s: &State, snap: &'a Snapshot) -> Vec<Block<'a>> {
    let mut blocks = Vec::new();
    let mut items = snap.items.iter().peekable();
    while let Some(item) = items.next() {
        blocks.push(match item {
            Item::Message(m)
                if !m.text.trim().is_empty() && !roomkit_tui::render::empty_voice_cut(m) =>
            {
                let start = snap.items.len() - items.len() - 1;
                if let Some((spoken, count)) =
                    roomkit_tui::render::joined_spoken_turn(&snap.items[start..], &s.session)
                {
                    items.nth(count - 2);
                    Block::Message(std::borrow::Cow::Owned(spoken))
                } else {
                    Block::Message(std::borrow::Cow::Borrowed(m))
                }
            }
            Item::Tool { actor, run, call } => {
                Block::Tools(activity::Group::collect(actor, run, call, &mut items))
            }
            Item::Thinking(t) if !t.text.is_empty() => Block::Thinking(t),
            Item::Approval(a) => Block::Approval(a),
            _ => continue,
        });
    }
    blocks
}

pub(crate) fn transcript(s: &State, snap: &Snapshot, k: &Kit, timeline: &str) -> (El, usize) {
    let blocks = blocks(s, snap);
    let tail = blocks.len().saturating_sub(PAGE);
    let first = s.timeline_start.unwrap_or(tail).min(tail);
    let mut list = col();
    if blocks.is_empty() && snap.history_before.is_some() {
        list = list.child(paging::watch(
            el().key("empty-timeline").w_full().h(0.).a11y_hidden(),
            snap,
            timeline,
            0,
        ));
    }
    for (i, block) in blocks.into_iter().skip(first).enumerate() {
        let mut entry = match block {
            Block::Message(m) => {
                message(s, snap, &m, k).key(format!("msg-{}-{}", m.actor.as_str(), m.id.as_str()))
            }
            Block::Tools(group) => group.view(s, snap, k),
            Block::Thinking(t) => thinking::block(s, snap, t, k),
            Block::Approval(a) => {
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
        };
        if i == 0 {
            entry = paging::watch(entry, snap, timeline, first);
        }
        list = list.child(entry);
    }
    (list, first)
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
            Some(roomkit_tui::Steering::Handed) => s.labels.composer.handed,
            Some(roomkit_tui::Steering::Read) => s.labels.composer.read,
            Some(roomkit_tui::Steering::OwnTurn) => s.labels.composer.own_turn,
            _ => return bubble,
        };
        return col().w_full().gap(3.0).child(bubble).child(caption(note));
    }
    let markdown = || {
        let md = Markdown::new(words)
            .windowed(true)
            .streaming(s.session.is_message_streaming(m))
            .style(MarkdownStyle::from_kit(k).body_font(font));
        let body = render_markdown(s, md, k);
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
