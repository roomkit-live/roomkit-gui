use super::History;
use crate::{
    state::{Page, State},
    theme::*,
    view::invoke,
};
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use roomkit_tui::protocol::{Choice, Item, Snapshot};
use rune::{El, Icon, ScrollSpec, TextStyle, col, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit, TextInput};

static REFRESH: Icon = Icon {
    name: "roomkit-refresh",
    view: 24.0,
    body: r#"<path d="M19 9a7.5 7.5 0 1 0 .3 5M19 4v5h-5" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub fn offered(s: &State, snap: &Snapshot) -> bool {
    s.history.is_some() && snap.commands.iter().any(|c| c.name == "resume")
}

pub fn list(s: &State, snap: &Snapshot, page: bool, k: &Kit) -> El {
    let Some(history) = &s.history else {
        return col();
    };
    let words = &s.labels.history;
    let refresh = IconButton::new(&REFRESH)
        .variant(IconButtonVariant::GhostMuted)
        .label(words.refresh)
        .help(words.refresh)
        .disabled(history.pending.is_some() || s.navigation_locked())
        .on_press(|s: &mut State| {
            if let Some(history) = &mut s.history {
                history.refresh();
            }
        })
        .build(k);
    let search = TextInput::new(&s.history_filter)
        .width(None)
        .label(words.search)
        .placeholder(words.search_placeholder)
        .leading_icon(k.glyph.search)
        .clear_button()
        .on_edit(|s: &mut State| &mut s.history_filter)
        .build(k)
        .key("history-search")
        .disabled(s.navigation_locked());
    let rows = matching_rows(s, snap, history, page, k);
    if page {
        let close = crate::settings::close_button(k)
            .label(words.back)
            .help(words.back)
            .on_press(close_history)
            .build(k);
        return crate::settings::page(
            crate::settings::Header {
                title: words.title,
                subtitle: "",
                glyph: &crate::navigation::HISTORY,
            },
            row().center_y().gap(4.).child(refresh).child(close),
            Some(search),
            rows.padding(16.),
            "history-scroll".into(),
            k,
        )
        .on_escape(close_history);
    }
    let header = row()
        .w_full()
        .center_y()
        .child(
            text(words.title)
                .color(*INK)
                .font(FontRole::Emphasis.or(TextStyle::new(13.0, 600.0)))
                .grow(1.0),
        )
        .child(refresh);

    // The rail itself scrolls on shorter windows. Reserve enough space inside it
    // to read and scroll recent conversations even with all settings visible.
    let visible_rows = history.entries.len().clamp(1, 4) as f32;
    let list_height = 24. + 36. * visible_rows;
    col()
        .w_full()
        .min_h(68. + list_height)
        .grow(1.0)
        .gap(6.0)
        .child(header)
        .child(search)
        .child(
            rows.key("history-scroll")
                .grow(1.0)
                .min_h(list_height)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                }),
        )
}

fn close_history(s: &mut State, tx: &mut rune::Tx) {
    if s.page == Page::History && !s.navigation_locked() {
        s.page = Page::Conversation;
        tx.focus_when_shown("composer", false);
    }
}

fn day_label(day: Date, today: Date, words: &crate::HistoryListLabels) -> String {
    let month = words.months[usize::try_from(day.month() - 1).unwrap_or_default()];
    if day == today {
        words.today.into()
    } else if Some(day) == today.yesterday().ok() {
        words.yesterday.into()
    } else if day.year() == today.year() {
        let weekday = day.weekday().to_monday_zero_offset();
        let weekday = words.weekdays[usize::try_from(weekday).unwrap_or_default()];
        (words.this_year)(weekday, day.day(), month)
    } else {
        (words.other_year)(day.day(), month, day.year())
    }
}

fn matching_rows(s: &State, snap: &Snapshot, history: &History, page: bool, k: &Kit) -> El {
    let words = &s.labels.history;
    let query = s.history_filter.text.trim().to_lowercase();
    let matches = |v: &str| query.is_empty() || v.to_lowercase().contains(&query);
    let current = snap.conversation.as_str();
    let first_message = snap
        .items
        .iter()
        .find_map(|item| match item {
            Item::Message(m) if Some(&m.actor) == snap.local_actor.as_ref() => {
                Some(m.text.as_str())
            }
            _ => None,
        })
        .unwrap_or_default();
    let first_preview: String = first_message.chars().take(150).collect();
    let zone = TimeZone::system();
    let today = Timestamp::now().to_zoned(zone.clone()).date();
    let hide_current = history.replacement_draft.as_ref() == Some(&snap.conversation)
        && !snap
            .items
            .iter()
            .any(|item| matches!(item, Item::Message(_)));
    let mut entries: Vec<_> = history
        .entries
        .iter()
        .filter(|entry| !(hide_current && entry.value == current))
        .map(|entry| {
            let date = entry
                .last_activity_ms
                .and_then(|ms| Timestamp::from_millisecond(ms).ok());
            (entry, date)
        })
        .collect();
    // Stable sorting preserves the host's order among undated entries and equal timestamps.
    entries.sort_by_key(|(_, date)| std::cmp::Reverse(*date));
    let has_dates = entries.first().is_some_and(|(_, date)| date.is_some());
    let mut rows = col().gap(if page { 4. } else { 2. }).w_full().min_w(0.);
    let mut previous_day = None;
    let mut count = 0;
    for (choice, activity) in entries {
        let date = activity.map(|stamp| stamp.to_zoned(zone.clone()));
        let active = choice.value == current;
        let day = date.as_ref().map(|d| d.date());
        let heading = day.map_or_else(|| words.undated.into(), |d| day_label(d, today, words));
        let timestamp = date
            .as_ref()
            .map(|d| d.strftime("%Y-%m-%d %H:%M %:z").to_string());
        let preview = if active
            && choice.last_activity_ms.is_none()
            && choice.description.is_empty()
            && !first_preview.starts_with(&choice.label)
        {
            &first_preview
        } else {
            &choice.description
        };
        if !(matches(&choice.label)
            || matches(&choice.value)
            || matches(preview)
            || (active && matches(first_message))
            || timestamp
                .as_ref()
                .is_some_and(|value| matches(value) || matches(&heading)))
        {
            continue;
        }
        if has_dates && (count == 0 || day != previous_day) {
            rows = rows.child(
                text(heading)
                    .role("heading")
                    .font(FontRole::Caption.or(TextStyle::new(12., 600.)))
                    .color(*MUTED)
                    .px(8.)
                    .pt(if count == 0 { 2. } else { 12. })
                    .pb(3.),
            );
        }
        previous_day = day;
        let label = if choice.label.is_empty() || choice.label == choice.value {
            words.untitled
        } else {
            &choice.label
        };
        let time = date.as_ref().map(|d| d.strftime("%H:%M").to_string());
        rows = rows.child(entry(
            s,
            snap,
            HistoryRow {
                choice,
                label,
                preview,
                time,
                timestamp,
                page,
                active,
            },
            k,
        ));
        count += 1;
    }
    if let Some(reason) = &history.error {
        rows = rows.child(caption(reason));
    } else if history.pending.is_some() && history.entries.is_empty() {
        rows = rows.child(caption(words.loading));
    } else if count == 0 {
        rows = rows.child(if query.is_empty() {
            empty_state(&crate::navigation::HISTORY, words.empty, words.empty_help)
        } else {
            empty_state(k.glyph.search, words.no_matches, words.no_matches_help)
        });
    }
    rows
}

struct HistoryRow<'a> {
    choice: &'a Choice,
    label: &'a str,
    preview: &'a str,
    time: Option<String>,
    timestamp: Option<String>,
    page: bool,
    active: bool,
}

fn entry(s: &State, snap: &Snapshot, record: HistoryRow<'_>, k: &Kit) -> El {
    let HistoryRow {
        choice,
        label,
        preview,
        time,
        timestamp,
        page,
        active: current,
    } = record;
    let id = &choice.value;
    if s.renaming.as_ref().and_then(|r| r.target.as_deref()) == Some(id.as_str()) {
        return super::rename::editor(s, k);
    }
    let room = snap.conversation.clone();
    let target = id.clone();
    let disabled = s.navigation_locked() || (!current && !s.can_switch());
    let mut name = col().min_w(0.).grow(1.).gap(3.).child(
        text(label)
            .truncate()
            .font(FontRole::Emphasis.or(TextStyle::new(if page { 15. } else { 13. }, 600.)))
            .color(if current { *LIGHT } else { *INK }),
    );
    if page && !preview.is_empty() {
        name = name.child(text(preview).font(k.ty.ui).truncate().color(*MUTED));
    }
    let mut line = row()
        .w_full()
        .min_w(0.)
        .min_h(if page { 54. } else { 34. })
        .px(if page { 12. } else { 8. })
        .py(5.)
        .gap(8.)
        .center_y();
    if page {
        line = line.child(
            rune::icon(&crate::navigation::CHAT, 18.)
                .color(if current { *LIGHT } else { *MUTED })
                .a11y_hidden(),
        );
    }
    line = line.child(name.a11y_hidden());
    if current && page {
        line = line.child(
            text(s.labels.history.current)
                .font(k.ty.text_xsmall)
                .color(*LIGHT)
                .a11y_hidden(),
        );
    }
    if let Some(time) = time {
        line = line.child(
            text(time)
                .font(k.ty.text_xsmall)
                .color(*MUTED)
                .a11y_hidden(),
        );
    }
    let mut detail = Vec::new();
    if current {
        detail.push(s.labels.history.current_conversation);
    }
    if let Some(timestamp) = timestamp.as_deref() {
        detail.push(timestamp);
    }
    if !preview.is_empty() {
        detail.push(preview);
    }
    let detail = detail.join(" · ");
    let select = k
        .interactive(line)
        .hover(rune::Color::TRANSPARENT)
        .key(format!("history-{id}"))
        .role("button")
        .label(label)
        .description(&detail)
        .help(if detail.is_empty() {
            label.to_owned()
        } else {
            format!("{label}\n{detail}")
        })
        .focusable(true)
        .disabled(disabled)
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
            if s.navigation_locked()
                || !s
                    .session
                    .snapshot()
                    .is_some_and(|snap| snap.conversation == room && offered(s, snap))
            {
                return;
            }
            if target == room.as_str() {
                s.leave_dialog();
                s.page = Page::Conversation;
                s.details = s.details.map(|_| false);
                tx.focus_when_shown("composer", false);
            } else if s
                .history
                .as_ref()
                .is_some_and(|h| h.entries.iter().any(|c| c.value == target))
            {
                s.switch(invoke("resume", &target));
            }
        });
    let select = if current {
        select.current(rune::Current::Page)
    } else {
        select
    };
    let mut surface = row()
        .w_full()
        .min_w(0.)
        .center_y()
        .gap(2.)
        .pr(4.)
        .radius(6.)
        .fill(if current {
            *ACTIVE
        } else if page {
            *RAIL
        } else {
            rune::Color::TRANSPARENT
        })
        .group_fill(if current {
            ACTIVE.mix(*INDIGO, 0.18)
        } else {
            *SLATE
        });
    if page {
        surface = surface
            .border(1., if current { *INDIGO } else { *LINE })
            .group_border(*MUTED);
    }
    surface = surface.child(select.grow(1.).min_w(0.));
    if s.renaming.is_some() {
        surface = surface.child(super::rename::trigger(s, id, label, k));
    }
    if s.prepare_removal.is_some() {
        surface = surface.child(crate::removal::trigger(s, &snap.conversation, id, label, k));
    }
    col()
        .key(format!("conversation-{id}"))
        .w_full()
        .min_w(0.)
        .hover_group_pointer()
        .child(surface)
}
