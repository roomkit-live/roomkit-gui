//! Readable settings directories, detail reports and their host-owned actions.
use super::*;
use crate::typography::FontRole;
use crate::{
    cards::{activate, close_action},
    state::State,
    view::body,
};
use roomkit_tui::{
    ChoicePicker,
    protocol::{Choice, PanelSpec, SettingRole, SidebarTone},
};
use rune_kit::{
    Button, ButtonVariant, DescriptionList, DescriptionListLayout, Switch, TextInput, glyphs,
};

pub(crate) fn supported(command: &str) -> bool {
    matches!(
        command,
        "voice" | "skills" | "mcp" | "executors" | "diagnostics"
    )
}

pub(crate) fn in_toolbar(c: &Choice) -> bool {
    c.setting.as_ref().is_some_and(|s| {
        matches!(
            s.role,
            SettingRole::Back | SettingRole::Toolbar | SettingRole::Refresh
        )
    })
}

pub(crate) fn matches(c: &Choice, query: &str) -> bool {
    c.label.to_lowercase().contains(query)
        || c.description.to_lowercase().contains(query)
        || c.setting.as_ref().is_some_and(|s| {
            s.group.to_lowercase().contains(query) || s.status.to_lowercase().contains(query)
        })
}

fn directory(
    rows: &[&Choice],
    command: &str,
    highlighted: Option<usize>,
    generation: u64,
    k: &Kit,
) -> El {
    let mut groups: Vec<(&str, Vec<El>)> = Vec::new();
    for (index, c) in rows.iter().enumerate() {
        let setting = c.setting.as_deref();
        let status = setting.map_or("", |s| &s.status);
        let title = c
            .label
            .trim_start_matches("● ")
            .trim_start_matches("[on] ")
            .trim_start_matches("[off] ");
        let title = title
            .rsplit_once(" · ")
            .filter(|(_, suffix)| suffix.eq_ignore_ascii_case(status))
            .map_or(title, |(name, _)| name);
        let destructive = setting.is_some_and(|s| s.role == SettingRole::Destructive);
        let color = if destructive { k.c.danger.fg } else { *INK };
        let mut copy = col().min_w(0.).grow(1.).gap(3.).child(
            text(title)
                .font(FontRole::Emphasis.or(TextStyle::new(14., 600.)))
                .color(color)
                .wrap_anywhere(),
        );
        if !c.description.is_empty() {
            copy = copy.child(caption(&c.description).wrap_anywhere());
        }
        let mut entry = row()
            .w_full()
            .min_w(0.)
            .center_y()
            .gap(10.)
            .px(14.)
            .py(10.)
            .child(copy.a11y_hidden());
        if Some(index) == highlighted {
            entry = entry.fill(*ACTIVE);
        }
        let entry = if let Some((checked, action)) =
            setting.and_then(|s| s.checked.zip(s.switch_action.as_deref()))
        {
            let open = k
                .interactive(
                    entry.grow(1.).child(
                        rune::icon(k.glyph.caret_right, 15.)
                            .color(*MUTED)
                            .a11y_hidden(),
                    ),
                )
                .hover(LIGHT.alpha(0.075))
                .role("button")
                .focusable(true)
                .label(title)
                .description(&c.description)
                .on_press(activate(command, &c.value, generation));
            let switch = Switch::new(checked)
                .flat()
                .label(format!("Enable {title} for this agent"))
                .hide_label()
                .on_toggle(activate(command, action, generation))
                .build(k)
                .px(14.)
                .py(10.)
                .shrink_by(0.);
            row()
                .w_full()
                .min_w(0.)
                .center_y()
                .child(open)
                .child(switch)
        } else if let Some(checked) = setting.and_then(|s| s.checked) {
            let track = Switch::new(checked).flat().build(k).inert().a11y_hidden();
            rune_kit::headless::Switch::new(
                checked,
                k.interactive(entry.child(track)).hover(LIGHT.alpha(0.075)),
            )
            .label(title)
            .description(&c.description)
            .on_toggle(activate(command, &c.value, generation))
            .build()
        } else {
            if !status.is_empty() {
                let (ink, background) = match (command, status) {
                    ("executors", "Online") | ("processes", "Completed") => {
                        (k.c.success.fg, k.c.success.fg.alpha(0.14))
                    }
                    ("processes", "Failed" | "Timed out") => {
                        (k.c.danger.fg, k.c.danger.fg.alpha(0.14))
                    }
                    ("processes", "Stopped" | "Finished") => (*MUTED, *SLATE),
                    ("executors", "Busy") => (k.c.warning.fg, k.c.warning.fg.alpha(0.14)),
                    ("executors", "Offline") => (*MUTED, *SLATE),
                    _ => (*LIGHT, *ACTIVE),
                };
                entry = entry.child(
                    text(status)
                        .font(k.ty.text_xsmall)
                        .color(ink)
                        .fill(background)
                        .px(7.)
                        .py(3.)
                        .radius(6.)
                        .a11y_hidden(),
                );
            }
            entry = entry.child(
                rune::icon(
                    if destructive {
                        &crate::navigation::TRASH
                    } else {
                        k.glyph.caret_right
                    },
                    15.,
                )
                .color(if destructive { color } else { *MUTED })
                .a11y_hidden(),
            );
            k.interactive(entry)
                .hover(LIGHT.alpha(0.075))
                .role("button")
                .focusable(true)
                .label(title)
                .description(
                    [status, c.description.as_str()]
                        .into_iter()
                        .filter(|v| !v.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · "),
                )
                .on_press(activate(command, &c.value, generation))
        }
        .border_sides([0., 0., 1., 0.], *LINE)
        .key(format!("choice-{generation}-{}", c.value));
        let group = setting.map_or("", |s| s.group.as_str());
        if let Some((_, contents)) = groups.iter_mut().find(|(heading, _)| *heading == group) {
            contents.push(entry);
        } else {
            groups.push((group, vec![entry]));
        }
    }
    let mut out = col().w_full().min_w(0.).gap(16.);
    for (title, entries) in groups {
        let mut group = col().w_full().min_w(0.).gap(6.);
        if !title.is_empty() {
            group = group.child(section_label(title));
        }
        out = out.child(
            group.child(
                col()
                    .w_full()
                    .min_w(0.)
                    .radius(10.)
                    .clip_rounded(10.)
                    .fill(*RAIL)
                    .border(1., *LINE)
                    .children(entries),
            ),
        );
    }
    out
}

fn toolbar(
    command: &str,
    choices: &[&Choice],
    generation: u64,
    filter: Option<El>,
    k: &Kit,
) -> Option<El> {
    let mut buttons = Vec::new();
    for c in choices.iter().filter(|c| in_toolbar(c)) {
        let mut button = Button::new(c.label.trim_start_matches("+ "))
            .variant(ButtonVariant::Outline)
            .help(&c.description);
        if c.setting
            .as_ref()
            .is_some_and(|s| s.role == SettingRole::Back)
        {
            button = button.icon(&glyphs::CHEVRON_LEFT);
        }
        buttons.push(
            button
                .on_press(activate(command, &c.value, generation))
                .build(k),
        );
    }
    if buttons.is_empty() && filter.is_none() {
        return None;
    }
    let mut content = col().w_full().gap(9.);
    if !buttons.is_empty() {
        content = content.child(
            row()
                .w_full()
                .min_w(0.)
                .flex_wrap()
                .gap(7.)
                .children(buttons),
        );
    }
    Some(content.children(filter))
}

pub(crate) fn picker(
    s: &State,
    picker: &ChoicePicker,
    shown: &[Choice],
    filter: El,
    k: &Kit,
) -> Option<El> {
    let command = picker.command();
    if !supported(command) {
        return None;
    }
    let gen_id = s.dialogs.generation;
    let all = picker.entries();
    let count = all.iter().filter(|c| !in_toolbar(c)).count();
    let filter =
        (count > 6 || matches!(command, "skills" | "executors") && count > 0).then_some(filter);
    let highlighted = filter.is_some().then_some(s.dialogs.choice);
    let tools = toolbar(command, &all, gen_id, filter, k);
    let mut content = col().w_full().min_w(0.).padding(16.);
    if shown.is_empty() {
        let empty = if count > 0 {
            no_matches("No matching settings", k)
        } else if command == "skills" {
            empty_state(
                glyph(command)?,
                "No skills discovered",
                "Open Skill directories and diagnostics to find an install location. Add a folder containing SKILL.md there, then select Reload skills.",
            )
        } else {
            empty_state(
                glyph(command)?,
                "No settings available",
                "Settings for this configuration will appear here when they are available.",
            )
        };
        content = content.child(empty);
    } else {
        content = content.child(directory(
            &shown.iter().collect::<Vec<_>>(),
            command,
            highlighted,
            gen_id,
            k,
        ));
    }
    let cancel = (command == "voice").then_some("dismiss-settings");
    let dismiss = close_action(command, cancel, gen_id);
    Some(
        page(
            crate::settings::Header::from_title(picker.title(), glyph(command)?),
            close(command, cancel, gen_id, k),
            tools,
            content,
            format!("settings-list-{gen_id}"),
            k,
        )
        .on_escape(move |s, _| dismiss(s)),
    )
}

pub(crate) fn panel(s: &State, p: &PanelSpec, columns: usize, k: &Kit) -> Option<El> {
    let command = p.command.as_str();
    let glyph = glyph(command)?;
    let generation = s.dialogs.generation;
    let cancel = Some(p.dismiss.as_str());
    let mut actions = row().center_y().gap(6.);
    if command == "diagnostics" {
        actions = actions.child(crate::copy::button(
            "Copy diagnostic report",
            p.body.clone(),
            k,
        ));
    }
    actions = actions.child(close(command, cancel, generation, k));
    let all: Vec<_> = p.actions.iter().collect();
    let count = all.iter().filter(|c| !in_toolbar(c)).count();
    let filter = (count > 6).then(|| {
        TextInput::new(&s.dialogs.filter)
            .label("Filter entries")
            .placeholder("Filter entries…")
            .leading_icon(k.glyph.search)
            .clear_button()
            .width(None)
            .on_edit(|s: &mut State| &mut s.dialogs.filter)
            .build(k)
    });
    let tools = toolbar(command, &all, generation, filter, k);
    let mut content = col().w_full().min_w(0.).padding(16.).gap(14.);
    if let Some(title) = &p.empty_title {
        content = content.child(empty_state(glyph, title, &p.body));
    } else if p.sections.is_empty()
        && !p.body.is_empty()
        && !(command == "processes" && p.actions.iter().any(|c| c.setting.is_some()))
    {
        content = content.child(body(&p.body).wrap_anywhere());
    }
    let mut entries = (count > 0).then(|| {
        let query = s.dialogs.filter.text.trim().to_lowercase();
        let shown: Vec<_> = all
            .into_iter()
            .filter(|c| !in_toolbar(c) && matches(c, &query))
            .collect();
        if shown.is_empty() {
            no_matches("No matching entries", k)
        } else {
            directory(&shown, command, None, generation, k)
        }
    });
    if command != "executors" {
        content = content.children(entries.take());
    }
    for section in &p.sections {
        let (mark, ink) = match section.tone {
            SidebarTone::Error => (&glyphs::WARNING, k.c.danger.fg),
            SidebarTone::Warning => (&glyphs::WARNING, k.c.warning.fg),
            SidebarTone::Success => (&glyphs::CIRCLE_CHECK, k.c.success.fg),
            _ => (&glyphs::INFO, *MUTED),
        };
        let heading = row()
            .center_y()
            .gap(8.)
            .child(rune::icon(mark, 16.).color(ink).a11y_hidden())
            .child(
                text(&section.title)
                    .font(FontRole::Emphasis.or(TextStyle::new(15., 600.)))
                    .color(*INK)
                    .wrap_anywhere(),
            );
        let value = if section.details.is_empty() {
            body(&section.body)
                .font(k.ty.body)
                .wrap_anywhere()
                .selectable(true)
        } else {
            let (layout, label_width) = detail_layout(&section.details, columns, k);
            let mut list = DescriptionList::new()
                .label(&section.title)
                .dividers(true)
                .layout(layout);
            if let Some(width) = label_width {
                list = list.label_width(width);
            }
            for detail in &section.details {
                list = if detail.monospace {
                    list.item_mono(&detail.label, &detail.value)
                } else {
                    list.item(&detail.label, &detail.value)
                };
            }
            list.build(k)
        };
        content = content.child(group(
            "",
            col().w_full().min_w(0.).gap(8.).child(heading).child(value),
        ));
    }
    content = content.children(entries);
    let dismiss = close_action(command, cancel, generation);
    Some(
        page(
            crate::settings::Header::from_title(&p.title, glyph),
            actions,
            tools,
            content,
            format!("settings-panel-{}", p.id),
            k,
        )
        .on_escape(move |s, _| dismiss(s)),
    )
}

/// Rune's aligned label column, and the widest this page gives it.
const LABEL_COLUMN: f32 = 112.0;
const LABEL_COLUMN_MAX: f32 = 240.0;
/// Wider than most caption glyphs: a label's words break only at spaces, and
/// one wider than its column runs into the value beside it.
const LABEL_CHARACTER: f32 = 8.0;

/// How a section's details are laid out: side by side, the label column wide
/// enough for the longest word of a label, or stacked once it would be too wide.
fn detail_layout(
    details: &[roomkit_tui::protocol::PanelDetail],
    columns: usize,
    k: &Kit,
) -> (DescriptionListLayout, Option<f32>) {
    if columns == 1 {
        return (DescriptionListLayout::Stacked, None);
    }
    let words = details.iter().flat_map(|d| d.label.split_whitespace());
    let longest = words.map(|word| word.chars().count()).max().unwrap_or(0);
    let needed = k.text_size(LABEL_CHARACTER * longest as f32);
    if needed <= k.text_size(LABEL_COLUMN) {
        (DescriptionListLayout::Horizontal, None)
    } else if needed <= k.text_size(LABEL_COLUMN_MAX) {
        (DescriptionListLayout::Horizontal, Some(needed))
    } else {
        (DescriptionListLayout::Stacked, None)
    }
}
