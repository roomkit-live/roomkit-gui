//! The desktop process inspector. Navigation and output cursors belong to the host.
use crate::{
    cards::{activate, close_action},
    navigation::COMMAND,
    settings::{self, Header},
    theme::{INK, LINE, NAVY, caption, empty_state},
};
use roomkit_tui::protocol::{Choice, PanelSection, PanelSpec, SettingRole, SidebarTone};
use rune::{El, Family, ScrollSpec, TextStyle, col, row, text};
use rune_kit::{Button, ButtonVariant, DescriptionList, DescriptionListLayout, Kit, glyphs};

fn action(c: &Choice, generation: u64, k: &Kit) -> El {
    let role = c.setting.as_ref().map(|s| s.role);
    let mut button = Button::new(&c.label).help(&c.description);
    button = match role {
        Some(SettingRole::Destructive) => button.variant(ButtonVariant::Danger),
        Some(SettingRole::Back) => button
            .variant(ButtonVariant::Outline)
            .icon(&glyphs::CHEVRON_LEFT),
        _ => button.variant(ButtonVariant::Outline),
    };
    button
        .on_press(activate("processes", &c.value, generation))
        .build(k)
}

fn console(label: &str, value: &str, copy_label: &str, content: El, k: &Kit) -> El {
    let head = row()
        .w_full()
        .min_w(0.)
        .center_y()
        .gap(8.)
        .child(caption(label).grow(1.).min_w(0.).wrap_anywhere())
        .child(crate::copy::button(copy_label, value.to_owned(), k));
    col()
        .w_full()
        .min_w(0.)
        .gap(4.)
        .padding(10.)
        .radius(7.)
        .fill(*NAVY)
        .border(1., *LINE)
        .child(head)
        .child(content)
}

fn code(value: &str) -> El {
    text(value)
        .w_full()
        .min_w(0.)
        .font(TextStyle::new(13., 450.).family(Family::Mono))
        .color(*INK)
        .wrap_anywhere()
        .selectable(true)
}

fn output(section: &PanelSection, controls: Option<El>, generation: u64, k: &Kit) -> El {
    if section.details.is_empty() {
        return col()
            .w_full()
            .min_w(0.)
            .gap(8.)
            .children(controls)
            .child(empty_state(&COMMAND, &section.title, &section.body));
    }
    let mut streams = col()
        .w_full()
        .min_w(0.)
        .gap(8.)
        .child(caption(&section.body))
        .children(controls);
    for field in &section.details {
        let stream = field.label.split(" · ").next().unwrap_or(&field.label);
        let viewport = col()
            .w_full()
            .min_w(0.)
            .key(format!("process-{generation}-{stream}"))
            .max_h(240.)
            .scroll(ScrollSpec {
                stick_bottom: section.tone == SidebarTone::Accent,
            })
            .child(code(&field.value));
        streams = streams.child(console(
            &field.label,
            &field.value,
            &format!("Copy {stream}"),
            k.scroll_bar(viewport),
            k,
        ));
    }
    settings::group(&section.title, streams)
}

pub(crate) fn detail(spec: &PanelSpec, generation: u64, columns: usize, k: &Kit) -> Option<El> {
    if spec.command != "processes" {
        return None;
    }
    let [command, facts, streams] = spec.sections.as_slice() else {
        return None;
    };
    let [shell] = command.details.as_slice() else {
        return None;
    };
    let cancel = Some(spec.dismiss.as_str());
    let mut back = row().center_y().gap(6.);
    let mut manage = row().center_y().gap(6.);
    let mut paging = Vec::new();
    for choice in &spec.actions {
        let button = action(choice, generation, k);
        match choice.setting.as_ref()?.role {
            SettingRole::Back => back = back.child(button),
            SettingRole::Destructive => manage = manage.child(button),
            _ => paging.push(button),
        }
    }
    let toolbar = row()
        .w_full()
        .min_w(0.)
        .flex_wrap()
        .gap(8.)
        .justify_between()
        .child(back)
        .child(manage);
    let mut metadata = DescriptionList::new()
        .label(&facts.title)
        .dividers(true)
        .layout(DescriptionListLayout::Stacked);
    for field in &facts.details {
        metadata = if field.monospace {
            metadata.item_mono(&field.label, &field.value)
        } else {
            metadata.item(&field.label, &field.value)
        };
    }
    let facts = settings::group(&facts.title, metadata.build(k));
    let paging = (!paging.is_empty()).then(|| {
        row()
            .w_full()
            .min_w(0.)
            .flex_wrap()
            .gap(6.)
            .children(paging)
    });
    let log = output(streams, paging, generation, k);
    let below = if columns > 1 {
        row()
            .w_full()
            .min_w(0.)
            .gap(14.)
            .child(log.grow(1.).min_w(0.))
            .child(facts.w(235.).shrink_by(0.))
    } else {
        col().w_full().min_w(0.).gap(12.).child(log).child(facts)
    };
    let content = col()
        .w_full()
        .min_w(0.)
        .padding(16.)
        .gap(12.)
        .child(console(
            &shell.label,
            &shell.value,
            "Copy command",
            code(&shell.value),
            k,
        ))
        .child(below);
    let close = close_action(&spec.command, cancel, generation);
    Some(
        settings::page(
            Header::from_title(&spec.title, &COMMAND),
            settings::close(&spec.command, cancel, generation, k),
            Some(toolbar),
            content,
            "process-inspector".into(),
            k,
        )
        .on_escape(move |s, _| close(s)),
    )
}
