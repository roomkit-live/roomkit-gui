use super::{ChoiceRole, Entry, ProfileAction};
use crate::{
    cards::{activate, activate_entry},
    navigation::{EDIT, MODELS, MORE, TRASH},
    theme::*,
};
use rune::{El, Icon, TextStyle, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};

pub(super) fn choice_row(
    entry: &Entry<'_>,
    catalogue: bool,
    glyph: &'static Icon,
    name: &str,
    generation: u64,
    k: &Kit,
) -> El {
    let c = entry.choice;
    let saved = catalogue && matches!(entry.role, ChoiceRole::Configured { .. });
    let active = saved && entry.role == (ChoiceRole::Configured { active: true });
    let label = if active {
        c.label.strip_prefix("● ").unwrap_or(&c.label)
    } else {
        &c.label
    };
    if entry.role == ChoiceRole::Select {
        let select = Button::new(label)
            .variant(ButtonVariant::Outline)
            .icon(k.glyph.check)
            .on_press(activate(name, &c.value, generation))
            .build(k)
            .description(&c.description);
        return row()
            .w_full()
            .center_y()
            .flex_wrap()
            .gap(9.0)
            .py(5.0)
            .key(format!("choice-{generation}-{}", c.value))
            .child(select)
            .child(caption(&c.description).min_w(0.0).wrap_anywhere());
    }
    let ink = match entry.role {
        ChoiceRole::Destructive => k.c.danger.fg,
        _ => *INK,
    };
    let editor = entry.edit.as_deref().filter(|_| saved);
    let mut line = row()
        .min_w(0.)
        .grow(1.)
        .center_y()
        .gap(10.)
        .px(12.)
        .py(10.)
        .radius(8.);
    let leading = match entry.role {
        ChoiceRole::Edit => Some(&EDIT),
        ChoiceRole::Models => Some(&MODELS),
        ChoiceRole::Destructive => Some(&TRASH),
        _ if saved || catalogue => Some(glyph),
        _ => None,
    };
    if let Some(glyph) = leading {
        line = line.child(
            icon(glyph, 18.)
                .color(if entry.role == ChoiceRole::Destructive {
                    ink
                } else {
                    *LIGHT
                })
                .a11y_hidden(),
        );
    }
    let mut copy = col().min_w(0.0).grow(1.0).gap(3.0).child(
        text(label)
            .font(TextStyle::new(14.0, 600.0))
            .color(ink)
            .wrap_anywhere(),
    );
    if !c.description.is_empty() {
        copy = copy.child(caption(&c.description).wrap_anywhere().max_lines(2));
    }
    line = line.child(copy.a11y_hidden());
    if active {
        line = line.child(
            text("In use")
                .font(TextStyle::new(11.0, 600.0))
                .color(*LIGHT)
                .a11y_hidden(),
        );
    }
    let arrow = if editor.is_some() {
        &EDIT
    } else {
        k.glyph.caret_right
    };
    // A host can offer a configured entry as Cancel on its removal confirmation.
    // Desktop shortcuts return to the catalogue instead of reopening the actions menu.
    let target = if !catalogue
        && entry.actions.is_some()
        && matches!(entry.role, ChoiceRole::Configured { .. })
    {
        ""
    } else {
        editor.unwrap_or(&c.value)
    };
    let primary = k
        .interactive(line.child(icon(arrow, 15.).color(*MUTED).a11y_hidden()))
        .role("button")
        .label(label)
        .description(if active {
            format!("In use. {}", c.description)
        } else {
            c.description.clone()
        })
        .help(if editor.is_some() {
            format!("Edit {label}")
        } else {
            c.description.clone()
        })
        .focusable(true)
        .key(format!("choice-{generation}-{}", c.value))
        .on_press(activate_entry(name, &c.value, target, generation));
    let mut card = row().w_full().min_w(0.).center_y().radius(8.);
    card = if saved {
        card.fill(if active { *ACTIVE } else { *SLATE })
            .border(1., if active { *INDIGO } else { *LINE })
    } else {
        card.border_sides([0., 0., 1., 0.], *LINE)
    };
    card = card.child(primary);
    if saved && let Some(actions) = &entry.actions {
        for action in actions {
            let (glyph, label, target, disabled) = match action {
                ProfileAction::Activate(value) => (
                    k.glyph.check,
                    if active {
                        format!("{label} is active")
                    } else {
                        format!("Activate {label}")
                    },
                    value,
                    active,
                ),
                ProfileAction::Models(value) => {
                    (&MODELS, format!("Models for {label}"), value, false)
                }
                ProfileAction::Remove(value) => (&TRASH, format!("Delete {label}"), value, false),
            };
            card = card.child(
                IconButton::new(glyph)
                    .variant(IconButtonVariant::GhostMuted)
                    .control_size(ControlSize::Small)
                    .label(&label)
                    .help(&label)
                    .on_press(activate_entry(name, &c.value, target, generation))
                    .build(k)
                    .disabled(disabled)
                    .key(format!("action-{generation}-{target}")),
            );
        }
        card = card.pr(6.);
    } else if editor.is_some() {
        let more = format!("More actions for {label}");
        card = card.pr(6.).child(
            IconButton::new(&MORE)
                .variant(IconButtonVariant::GhostMuted)
                .control_size(ControlSize::Small)
                .label(&more)
                .help(&more)
                .on_press(activate(name, &c.value, generation))
                .build(k)
                .key(format!("more-{generation}-{}", c.value)),
        );
    }
    card
}
