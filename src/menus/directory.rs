//! Compare saved profiles in a responsive list with independent row actions.
use super::{
    ChoiceRole, Entry,
    row::{icon_action, shortcuts},
};
use crate::{
    cards::activate_entry,
    navigation::{CONNECT, EDIT, MODELS},
    theme::*,
};
use rune::{El, Icon, TextStyle, col, icon, row, text};
use rune_kit::{Kit, glyphs};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(super) enum Directory {
    Agents,
    Providers,
}

struct Details<'a> {
    group: &'a str,
    subtitle: &'a str,
    columns: [&'a str; 2],
}

impl Directory {
    fn command(self) -> &'static str {
        match self {
            Self::Agents => "agents",
            Self::Providers => "providers",
        }
    }

    fn headings(self) -> [&'static str; 3] {
        match self {
            Self::Agents => ["Agent", "Model", "Connection"],
            Self::Providers => ["Provider", "Endpoint", "Authentication"],
        }
    }

    fn details(self, choice: &roomkit_tui::protocol::Choice) -> Option<Details<'_>> {
        match self {
            Self::Agents => choice.agent_profile.as_ref().map(|p| Details {
                group: &p.group,
                subtitle: &p.purpose,
                columns: [&p.model, &p.connection],
            }),
            Self::Providers => choice.provider_profile.as_ref().map(|p| Details {
                group: choice
                    .setting
                    .as_ref()
                    .map_or("Configured providers", |s| s.group.as_str()),
                subtitle: &p.kind,
                columns: [&p.endpoint, &p.authentication],
            }),
        }
    }

    pub(super) fn catalogue<'a>(
        self,
        entries: impl Iterator<Item = &'a Entry<'a>>,
        wide: bool,
        generation: u64,
        k: &Kit,
    ) -> El {
        let mut groups = BTreeMap::<&str, Vec<&Entry<'_>>>::new();
        for entry in entries {
            let group = self
                .details(entry.choice)
                .map(|d| d.group)
                .filter(|g| !g.is_empty())
                .unwrap_or(match self {
                    Self::Agents => "Configured agents",
                    Self::Providers => "Configured providers",
                });
            groups.entry(group).or_default().push(entry);
        }
        let mut directory = col().w_full().min_w(0.).gap(20.);
        for (group, mut entries) in groups {
            entries.sort_by_cached_key(|e| name(e).to_lowercase());
            directory = directory.child(
                col()
                    .key(format!("{}-group-{group}", self.command()))
                    .w_full()
                    .gap(8.)
                    .child(section_label(group))
                    .child(self.table(entries, wide, generation, k)),
            );
        }
        directory
    }

    fn table(self, entries: Vec<&Entry<'_>>, wide: bool, generation: u64, k: &Kit) -> El {
        let columns = wide && entries.iter().any(|e| self.details(e.choice).is_some());
        let rows: Vec<_> = entries
            .into_iter()
            .map(|entry| (entry, self.actions(entry, generation, k)))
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
            let [name, second, third] = self.headings().map(caption);
            let headings = columns_of(name, second, third);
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
            table = table.child(self.profile_row(entry, actions, columns, rail, generation, k));
        }
        table
    }

    fn actions(self, entry: &Entry<'_>, generation: u64, k: &Kit) -> Vec<El> {
        let mut actions = shortcuts(entry, name(entry), self.command(), generation, k);
        if let Some(target) = &entry.edit {
            let label = format!("Edit {}", name(entry));
            actions.insert(
                0,
                icon_action(
                    &EDIT,
                    &label,
                    *INK,
                    false,
                    activate_entry(self.command(), &entry.choice.value, target, generation),
                    k,
                ),
            );
        }
        actions
    }

    fn profile_row(
        self,
        entry: &Entry<'_>,
        actions: Vec<El>,
        columns: bool,
        rail: f32,
        generation: u64,
        k: &Kit,
    ) -> El {
        let active = entry.role == (ChoiceRole::Configured { active: true });
        let mut identity = row().min_w(0.).gap(8.).center_y().child(
            line(
                name(entry),
                FontRole::Emphasis.or(TextStyle::new(14., 600.)),
                *INK,
            )
            .shrink(),
        );
        if active {
            identity = identity.child(
                text("In use")
                    .font(FontRole::Caption.or(TextStyle::new(11., 600.)))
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
        if let Some(p) = self.details(entry.choice) {
            if !p.subtitle.is_empty() && !p.subtitle.eq_ignore_ascii_case(name(entry)) {
                body = body.child(line(p.subtitle, k.ty.text_xsmall, *MUTED));
                details.push(p.subtitle);
            }
            let [second, third] = p.columns;
            details.extend([second, third, p.group]);
            if matches!(self, Self::Providers) {
                let mark = entry
                    .logo(20.)
                    .unwrap_or_else(|| icon(&CONNECT, 18.).color(*MUTED));
                body = row()
                    .min_w(0.)
                    .gap(10.)
                    .center_y()
                    .child(row().w(22.).center_y().justify_center().child(mark))
                    .child(body.grow(1.));
            }
            if columns {
                body = columns_of(
                    body,
                    line(second, k.ty.ui, *INK),
                    line(third, k.ty.ui, *MUTED),
                );
            } else {
                body = col().w_full().min_w(0.).gap(3.).child(body);
                let icons = match self {
                    Self::Agents => [&MODELS, &CONNECT],
                    Self::Providers => [&CONNECT, &glyphs::LOCK],
                };
                for (value, icon) in p.columns.into_iter().zip(icons) {
                    body = body.child(compact_detail(icon, value, k));
                }
            }
        } else if !entry.choice.description.is_empty() {
            details.push(&entry.choice.description);
            body = body.child(line(&entry.choice.description, k.ty.text_xsmall, *MUTED));
        }
        details.retain(|s| !s.is_empty());
        let choice = entry.choice;
        let target = entry.edit.as_deref().unwrap_or(&choice.value);
        let trigger = row()
            .min_w(0.)
            .grow(1.)
            .center_y()
            .px(12.)
            .py(9.)
            .min_h(52.)
            .child(body.w_full().a11y_hidden())
            .role("button")
            .label(name(entry))
            .description(details.join(". "))
            .focusable(true)
            .press_on_return()
            .key(format!("choice-{generation}-{}", choice.value))
            .on_press(activate_entry(
                self.command(),
                &choice.value,
                target,
                generation,
            ));
        let mut item = row()
            .group_fill(if active {
                INDIGO.mix(*ACTIVE, 0.82)
            } else {
                *SLATE
            })
            .group_border(LIGHT.alpha(0.44))
            .w_full()
            .min_w(0.)
            .center_y()
            .pr(12.)
            .border_sides([0., 0., 1., 0.], *LINE);
        if active {
            item = item.fill(*ACTIVE);
        }
        let surface = item.child(trigger).child(
            row()
                .w(rail)
                .center_y()
                .justify_end()
                .children(actions.into_iter().map(|action| action.w(30.).h(30.))),
        );
        col()
            .key(format!("profile-row-{generation}-{}", choice.value))
            .w_full()
            .min_w(0.)
            .hover_group_pointer()
            .child(surface)
    }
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

fn columns_of(identity: El, second: El, third: El) -> El {
    row()
        .min_w(0.)
        .grow(1.)
        .center_y()
        .gap(12.)
        .child(identity.w(0.).min_w(0.).grow(4.))
        .child(second.w(0.).min_w(0.).grow(4.))
        .child(third.w(0.).min_w(0.).grow(3.))
}
