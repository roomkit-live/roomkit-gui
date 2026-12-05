use super::{ChoiceRole, Entry, ProfileAction};
use crate::{
    cards::{activate, activate_entry},
    navigation::{EDIT, MODELS, MORE, TRASH},
    state::State,
    theme::*,
};
use rune::{Color, El, Icon, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, ListRow};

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
    let editor = entry.edit.as_deref().filter(|_| saved);
    let mut card = ListRow::new(label)
        .key(format!("choice-{generation}-{}", c.value))
        .control_size(ControlSize::Large)
        .selected(active);
    card = match (active, c.description.is_empty()) {
        (true, true) => card.description("In use"),
        (true, false) => card.description(format!("In use. {}", c.description)),
        (false, _) => card.description(&c.description),
    };
    if entry.role == ChoiceRole::Destructive {
        let title = label.to_owned();
        let danger = k.c.danger.fg;
        card = card.title_with(move |font, _| text(title).font(font).color(danger).wrap_anywhere());
    }
    let leading = match entry.role {
        ChoiceRole::Edit => Some(&EDIT),
        ChoiceRole::Models => Some(&MODELS),
        ChoiceRole::Destructive => Some(&TRASH),
        _ if saved || catalogue => Some(glyph),
        _ => None,
    };
    if let Some(glyph) = leading {
        let color = if entry.role == ChoiceRole::Destructive {
            k.c.danger.fg
        } else {
            *LIGHT
        };
        card = card.leading(icon(glyph, 18.).color(color));
    }
    card = if editor.is_some() {
        card.trailing_accessory(icon(&EDIT, 15.).color(*MUTED))
    } else {
        card.chevron()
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
    card = card.on_press(activate_entry(name, &c.value, target, generation));
    let shortcuts = if saved {
        shortcuts(entry, label, name, generation, k)
    } else {
        Vec::new()
    };
    let has_shortcuts = !shortcuts.is_empty();
    for shortcut in shortcuts {
        card = card.trailing(shortcut);
    }
    let mut card = card.build(k).min_w(0.);
    // With shortcuts Rune supplies a separate primary button. Otherwise the whole
    // row is the button, including standalone actions such as Delete and Cancel.
    if !has_shortcuts {
        card = card.role("button");
    }
    if editor.is_some() {
        card = card.help(format!("Edit {label}"));
    }
    if saved {
        card.fill(if active { *ACTIVE } else { *SLATE })
            .border(1., if active { *INDIGO } else { *LINE })
    } else {
        card.border_sides([0., 0., 1., 0.], *LINE)
    }
}

pub(super) fn shortcuts(
    entry: &Entry<'_>,
    label: &str,
    name: &str,
    generation: u64,
    k: &Kit,
) -> Vec<El> {
    let c = entry.choice;
    let active = entry.role == (ChoiceRole::Configured { active: true });
    let mut controls = Vec::new();
    if let Some(actions) = &entry.actions {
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
            let ink = if matches!(action, ProfileAction::Remove(_)) {
                k.c.danger.fg
            } else {
                *INK
            };
            controls.push(
                icon_action(
                    glyph,
                    &label,
                    ink,
                    disabled,
                    activate_entry(name, &c.value, target, generation),
                    k,
                )
                .key(format!("action-{generation}-{target}")),
            );
        }
    } else if entry.edit.is_some() {
        let more = format!("More actions for {label}");
        controls.push(
            icon_action(
                &MORE,
                &more,
                *INK,
                false,
                activate(name, &c.value, generation),
                k,
            )
            .key(format!("more-{generation}-{}", c.value)),
        );
    }
    controls
}

/// The row paints the hover surface. The button brightens its glyph and keeps its keyboard focus ring.
pub(super) fn icon_action(
    glyph: &'static Icon,
    label: &str,
    hover_ink: Color,
    disabled: bool,
    action: impl Fn(&mut State) + 'static,
    k: &Kit,
) -> El {
    let mut glyph = icon(glyph, 15.).color(*MUTED);
    if !disabled {
        glyph = glyph.group_color(hover_ink);
    }
    IconButton::from_el(glyph)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Small)
        .label(label)
        .help(label)
        .disabled(disabled)
        .on_press(action)
        .build(k)
        .hover_group_pointer()
        .hover(Color::TRANSPARENT)
        .press(Color::TRANSPARENT)
}
