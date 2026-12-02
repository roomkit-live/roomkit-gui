use super::{ChoiceRole, Entry};
use crate::{cards::activate, theme::*};
use rune::{Color, El, Icon, TextStyle, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, Kit};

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
    let surface = if active {
        *ACTIVE
    } else if saved {
        *SLATE
    } else {
        Color::TRANSPARENT
    };
    let mut line = row()
        .w_full()
        .min_w(0.0)
        .center_y()
        .gap(10.0)
        .px(12.0)
        .py(9.0)
        .radius(8.0)
        .fill(surface);
    line = if saved {
        line.border(1.0, if active { *INDIGO } else { *LINE })
    } else {
        line.border_sides([0.0, 0.0, 1.0, 0.0], *LINE)
    };
    if saved {
        line = line.child(icon(glyph, 16.0).color(*LIGHT).a11y_hidden());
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
    let arrow = if active {
        k.glyph.check
    } else {
        k.glyph.caret_right
    };
    k.interactive(
        line.child(
            icon(arrow, 15.0)
                .color(if active { *LIGHT } else { *MUTED })
                .a11y_hidden(),
        ),
    )
    .role("button")
    .label(label)
    .description(if active {
        format!("In use. {}", c.description)
    } else {
        c.description.clone()
    })
    .help(&c.description)
    .focusable(true)
    .key(format!("choice-{generation}-{}", c.value))
    .on_press(activate(name, &c.value, generation))
}
