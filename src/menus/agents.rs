//! Saved agents share a directory, with comparable model and connection columns.
use super::{ChoiceRole, Entry, row::shortcuts};
use crate::{
    cards::activate_entry,
    navigation::{CONNECT, EDIT, MODELS},
    theme::*,
};
use rune::{El, Icon, TextStyle, col, icon, row, text};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit};
use std::collections::BTreeMap;

pub(super) fn catalogue<'a>(
    entries: impl Iterator<Item = &'a Entry<'a>>,
    wide: bool,
    generation: u64,
    k: &Kit,
) -> El {
    let mut groups = BTreeMap::<&str, Vec<&Entry<'_>>>::new();
    for entry in entries {
        let group = entry
            .choice
            .agent_profile
            .as_ref()
            .map(|p| p.group.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Configured agents");
        groups.entry(group).or_default().push(entry);
    }
    let mut directory = col().w_full().min_w(0.).gap(20.);
    for (group, mut entries) in groups {
        entries.sort_by_cached_key(|e| name(e).to_lowercase());
        directory = directory.child(
            col()
                .w_full()
                .gap(8.)
                .child(section_label(group))
                .child(table(entries, wide, generation, k)),
        );
    }
    directory
}

fn table(entries: Vec<&Entry<'_>>, wide: bool, generation: u64, k: &Kit) -> El {
    let columns = wide && entries.iter().any(|e| e.choice.agent_profile.is_some());
    let rows: Vec<_> = entries
        .into_iter()
        .map(|entry| (entry, actions(entry, generation, k)))
        .collect();
    let rail = rows.iter().map(|(_, a)| a.len()).max().unwrap_or(0) as f32 * 30.;
    let mut table = col()
        .w_full()
        .min_w(0.)
        .fill(*RAIL)
        .radius(10.)
        .clip_rounded(10.)
        .border(1., *LINE);
    if columns {
        let headings = columns_of(caption("Agent"), caption("Model"), caption("Connection"));
        table = table.child(
            row()
                .w_full()
                .center_y()
                .pr(12.)
                .min_h(32.)
                .fill(*SLATE)
                .child(row().min_w(0.).grow(1.).px(12.).child(headings))
                .children(
                    (rail > 0.).then(|| caption("Actions").w(rail).align(rune::Align::Center)),
                ),
        );
    }
    for (entry, actions) in rows {
        table = table.child(agent_row(entry, actions, columns, rail, generation, k));
    }
    table
}

fn actions(entry: &Entry<'_>, generation: u64, k: &Kit) -> Vec<El> {
    let mut actions = shortcuts(entry, name(entry), "agents", generation, k);
    if let Some(target) = &entry.edit {
        let label = format!("Edit {}", name(entry));
        actions.insert(
            0,
            IconButton::new(&EDIT)
                .variant(IconButtonVariant::GhostMuted)
                .control_size(ControlSize::Small)
                .label(&label)
                .help(label)
                .on_press(activate_entry(
                    "agents",
                    &entry.choice.value,
                    target,
                    generation,
                ))
                .build(k),
        );
    }
    actions
}

fn agent_row(
    entry: &Entry<'_>,
    actions: Vec<El>,
    columns: bool,
    rail: f32,
    generation: u64,
    k: &Kit,
) -> El {
    let active = entry.role == (ChoiceRole::Configured { active: true });
    let mut identity = row()
        .min_w(0.)
        .gap(8.)
        .center_y()
        .child(line(name(entry), TextStyle::new(14., 600.), *INK).shrink());
    if active {
        identity = identity.child(
            text("In use")
                .font(TextStyle::new(11., 600.))
                .color(*LIGHT)
                .px(7.)
                .py(2.)
                .fill(INDIGO.alpha(0.22))
                .border(1., LIGHT.alpha(0.4))
                .radius(8.),
        );
    }
    let mut body = col().min_w(0.).gap(3.).child(identity);
    let mut details = Vec::new();
    if active {
        details.push("In use");
    }
    if let Some(p) = entry.choice.agent_profile.as_deref() {
        if !p.purpose.is_empty() {
            body = body.child(line(&p.purpose, k.ty.text_xsmall, *MUTED));
        }
        details.extend([p.purpose.as_str(), &p.model, &p.connection, &p.group]);
        if columns {
            body = columns_of(
                body,
                line(&p.model, k.ty.ui, *INK),
                line(&p.connection, k.ty.ui, *MUTED),
            );
        } else {
            body = body
                .child(compact_detail(&MODELS, &p.model, k))
                .child(compact_detail(&CONNECT, &p.connection, k));
        }
    } else if !entry.choice.description.is_empty() {
        details.push(&entry.choice.description);
        body = body.child(line(&entry.choice.description, k.ty.text_xsmall, *MUTED));
    }
    details.retain(|s| !s.is_empty());
    let choice = entry.choice;
    let target = entry.edit.as_deref().unwrap_or(&choice.value);
    let trigger = k
        .interactive(
            row()
                .min_w(0.)
                .grow(1.)
                .center_y()
                .px(12.)
                .py(9.)
                .min_h(52.)
                .child(body.w_full().a11y_hidden()),
        )
        .role("button")
        .label(name(entry))
        .description(details.join(". "))
        .focusable(true)
        .press_on_return()
        .key(format!("choice-{generation}-{}", choice.value))
        .on_press(activate_entry("agents", &choice.value, target, generation));
    let mut item = row()
        .w_full()
        .min_w(0.)
        .center_y()
        .pr(12.)
        .border_sides([0., 0., 1., 0.], *LINE);
    if active {
        item = item.fill(*ACTIVE);
    }
    item.child(trigger).child(
        row()
            .w(rail)
            .center_y()
            .justify_end()
            .children(actions.into_iter().map(|action| action.w(30.))),
    )
}

fn name<'a>(entry: &'a Entry<'_>) -> &'a str {
    let label = &entry.choice.label;
    if entry.role == (ChoiceRole::Configured { active: true }) {
        label.strip_prefix("● ").unwrap_or(label)
    } else {
        label
    }
}

fn line(value: &str, font: TextStyle, color: rune::Color) -> El {
    let single = value.replace(['\r', '\n'], " ");
    text(single)
        .font(font)
        .color(color)
        .min_w(0.)
        .truncate()
        .help_when_truncated(value)
}

fn compact_detail(glyph: &'static Icon, value: &str, k: &Kit) -> El {
    row()
        .w_full()
        .min_w(0.)
        .center_y()
        .gap(6.)
        .child(icon(glyph, 12.).color(*MUTED))
        .child(line(value, k.ty.text_xsmall, *MUTED).shrink())
}

fn columns_of(agent: El, model: El, connection: El) -> El {
    row()
        .min_w(0.)
        .grow(1.)
        .center_y()
        .gap(12.)
        .child(agent.w(0.).min_w(0.).grow(4.))
        .child(model.w(0.).min_w(0.).grow(4.))
        .child(connection.w(0.).min_w(0.).grow(3.))
}
