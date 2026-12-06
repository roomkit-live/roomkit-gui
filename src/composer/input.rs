//! Shared hints, completions and history navigation for the two native composers.
use crate::{
    state::State,
    theme::{ACTIVE, INK, LIGHT, LINE, MUTED, RAIL, caption, empty_state},
};
use rune::{El, Key, KeyEvent, ScrollSpec, Tx, col, text};
use rune_kit::Kit;

const LIST: &str = "composer-choices";

pub(crate) fn with_choices(container: El, s: &State, k: &Kit) -> El {
    let mut container = container;
    for (index, image) in s.session.images().iter().enumerate() {
        container = container.child(caption(format!(
            "Image {} · {}×{}",
            index + 1,
            image.width,
            image.height
        )));
    }
    if let Some(action) = s.session.input_action()
        && !action.complete
    {
        container = container.child(caption(format!(
            "{} {} · Enter to run",
            action.prefix, action.description
        )));
    }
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
        let message = match menu.empty_message() {
            Some("No choices available") => empty_state(
                k.glyph.search,
                "No suggestions available",
                "This command has no suggested arguments here. Edit the command to see other options.",
            ),
            Some(status) => list.child(caption(status).padding(5.0)),
            None => empty_state(
                k.glyph.search,
                "No matching suggestions",
                "Edit the command or its argument to see other suggestions.",
            ),
        };
        return container.child(message);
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
                .on_press_tx(move |s: &mut State, tx| {
                    s.sync_input();
                    if s.session
                        .snapshot()
                        .is_some_and(|snap| snap.conversation == room)
                        && s.composer_choices()
                            .and_then(|m| m.entries().get(i))
                            .is_some_and(|e| e.replacement == address)
                    {
                        s.choose_argument(i);
                        if s.session.input_choices().is_none() {
                            tx.focus_when_shown("composer", false);
                        }
                    }
                }),
        );
    }
    container.child(k.scroll_bar(list.key(LIST).max_h(185.0).scroll(ScrollSpec {
        stick_bottom: false,
    })))
}

pub(crate) fn key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    s.sync_input();
    if key.mods.ctrl && !key.mods.alt && !key.mods.shift {
        let letter = match &key.key {
            Key::Command(c) => Some(*c),
            Key::Text(t) if t.len() == 1 => t.chars().next(),
            _ => None,
        };
        if matches!(letter, Some('p' | 'n')) {
            return recall(s, letter == Some('p'), true);
        }
    }
    if key.mods.ctrl || key.mods.cmd || key.mods.alt || key.mods.shift {
        return false;
    }
    let Some(menu) = s.composer_choices() else {
        return history_key(s, key);
    };
    match key.key {
        Key::Up | Key::Down => {
            let menu = s.session.menu_mut();
            menu.navigate(key.key == Key::Up);
            tx.scroll_into_view_in(LIST, format!("{LIST}-{}", menu.selected()));
        }
        Key::Escape => s.session.menu_mut().dismiss(),
        Key::Tab => {
            let edit = s.session.input_choices().is_none();
            s.choose_argument(menu.selected());
            if edit {
                tx.focus_when_shown("composer", false);
            }
        }
        Key::Enter => s.submit(),
        _ => return false,
    }
    true
}

fn history_key(s: &mut State, key: &KeyEvent) -> bool {
    let previous = match key.key {
        Key::Up => true,
        Key::Down => false,
        _ => return false,
    };
    recall(s, previous, false)
}

fn recall(s: &mut State, previous: bool, whole: bool) -> bool {
    if s.edit.anchor != s.edit.focus
        || s.session.images_pending()
        || s.session.sends_after_interruption()
    {
        return false;
    }
    let (before, after) = s.edit.text.split_at(s.edit.focus);
    if !whole
        && !s.session.browsing_inputs()
        && (if previous { before } else { after }).contains('\n')
    {
        return false;
    }
    s.session.recall_input(previous);
    if s.session.draft() == s.edit.text {
        return false;
    }
    s.edit.replace_text(s.session.draft());
    true
}
