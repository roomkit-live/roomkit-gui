//! Host-provided first-argument choices beside either message editor.
use crate::{
    state::State,
    theme::{ACTIVE, INK, LIGHT, LINE, MUTED, RAIL, caption},
};
use rune::{El, Key, KeyEvent, ScrollSpec, Tx, col, text};
use rune_kit::Kit;

const LIST: &str = "composer-choices";

pub(crate) fn with_choices(container: El, s: &State, k: &Kit) -> El {
    let Some(menu) = s.composer_choices() else {
        return container;
    };
    let Some(snap) = s.session.snapshot() else {
        return container;
    };
    let mut list = col()
        .w_full()
        .min_w(0.0)
        .gap(2.0)
        .padding(4.0)
        .fill(*RAIL)
        .border(1.0, *LINE)
        .radius(7.0);
    if menu.entries().is_empty() {
        return container
            .child(list.child(caption(menu.empty_message().unwrap_or("No matches")).padding(5.0)));
    }
    for (i, entry) in menu.entries().iter().enumerate() {
        let room = snap.conversation.clone();
        let address = entry.replacement.clone();
        let selected = menu.selected() == i;
        let mut item = col().w_full().min_w(0.0).px(9.0).py(4.0).radius(5.0);
        if selected {
            item = item.fill(*ACTIVE);
        }
        let mut item = k
            .interactive(item)
            .role("button")
            .label(&entry.label)
            .description(&entry.description)
            .focusable(true)
            .child(
                text(&entry.label)
                    .font(k.ty.ui)
                    .color(if selected { *LIGHT } else { *INK })
                    .truncate()
                    .a11y_hidden(),
            );
        if !entry.description.is_empty() {
            item = item.child(
                caption(&entry.description)
                    .color(*MUTED)
                    .truncate()
                    .a11y_hidden(),
            );
        }
        list = list.child(
            item.key(format!("{LIST}-{i}"))
                .on_press(move |s: &mut State| {
                    s.sync_input();
                    if s.session
                        .snapshot()
                        .is_some_and(|snap| snap.conversation == room)
                        && s.composer_choices()
                            .and_then(|m| m.entries().get(i))
                            .is_some_and(|e| e.replacement == address)
                    {
                        s.choose_argument(i);
                    }
                }),
        );
    }
    container.child(k.scroll_bar(list.key(LIST).max_h(185.0).scroll(ScrollSpec {
        stick_bottom: false,
    })))
}

pub(crate) fn key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    if key.mods.ctrl || key.mods.cmd || key.mods.alt || key.mods.shift {
        return false;
    }
    s.sync_input();
    let Some(menu) = s.composer_choices() else {
        return false;
    };
    match key.key {
        Key::Up | Key::Down => {
            let menu = s.session.menu_mut();
            menu.navigate(key.key == Key::Up);
            tx.scroll_into_view_in(LIST, format!("{LIST}-{}", menu.selected()));
        }
        Key::Escape => s.session.menu_mut().dismiss(),
        Key::Tab | Key::Enter => s.choose_argument(menu.selected()),
        _ => return false,
    }
    true
}
