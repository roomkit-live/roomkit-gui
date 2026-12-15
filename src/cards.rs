use crate::state::State;
use crate::theme::{LIGHT, caption, choice_grid, empty_state, highlighted_row, no_matches, panel};
use crate::view::{body, button, invoke, sheet};
use roomkit_tui::protocol::{Choice, Decision, Permission};
use rune::{El, Key, KeyEvent, Tx, col, row};
use rune_kit::{Kit, TextInput};
use std::time::Instant;

pub(crate) fn current(s: &State, columns: usize, k: &Kit) -> Option<El> {
    if let Some(p) = s.session.permissions().first() {
        return Some(permission(s, p, k));
    }
    if let Some(q) = s.session.question() {
        return Some(crate::questions::question(s, q.question(), k));
    }
    if s.dialogs.hidden {
        return None;
    }
    if let Some(form) = s.session.form() {
        return Some(crate::forms::form_view(s, form.spec(), columns, k));
    }
    let generation = s.dialogs.generation;
    if let Some(panel) = s.session.panel() {
        let spec = panel.spec();
        if let Some(page) = crate::model_library::panel(spec, generation, k) {
            return Some(page);
        }
        if let Some(page) = crate::processes::detail(spec, generation, columns, k) {
            return Some(page);
        }
        if let Some(page) = crate::settings::pages::panel(s, spec, columns, k) {
            return Some(page);
        }
        if s.task_rooms && spec.command == "tasks" {
            return Some(task_list(spec, generation, k));
        }
        let mut card = col().gap(6.0).child(match &spec.empty_title {
            Some(title) => empty_state(&rune_kit::glyphs::INFO, title, &spec.body),
            None => body(&spec.body),
        });
        for choice in &spec.actions {
            card = card.child(choice_button(choice, &spec.command, generation, false, k));
        }
        let close = close_action(&spec.command, Some(&spec.dismiss), generation);
        return Some(
            sheet(
                &spec.title,
                None,
                card,
                dismiss(&spec.command, Some(&spec.dismiss), generation, k),
            )
            .on_escape(move |s, _| close(s)),
        );
    }
    let picker = s.session.picker()?;
    if let Some(page) = crate::model_library::home(s, picker, columns, k) {
        return Some(page);
    }
    let search = picker.is_search();
    if !search && let Some(menu) = crate::menus::profile_menu(s, picker, columns, k) {
        return Some(menu);
    }
    let mut filter = TextInput::new(&s.dialogs.filter)
        .width(None)
        .on_edit(|s: &mut State| &mut s.dialogs.filter)
        .on_change(|s: &mut State, _: &mut Tx| filter_changed(s))
        .on_key(choice_key);
    filter = if search {
        let hint = match picker.placeholder() {
            "" => "Search",
            hint => hint,
        };
        let filter = filter
            .label("Search")
            .placeholder(hint)
            .leading_icon(k.glyph.search)
            .clear_button();
        if picker.searching() {
            filter.trailing(rune_kit::Spinner::new().size(14.0).color(*LIGHT).build(k))
        } else {
            filter
        }
    } else {
        filter.label("Filter choices").placeholder("Filter choices")
    };
    if crate::settings::pages::supported(picker.command()) {
        filter = filter
            .label("Filter entries")
            .placeholder("Filter entries…")
            .leading_icon(k.glyph.search)
            .clear_button();
        let shown = shown_choices(s);
        return crate::settings::pages::picker(
            s,
            picker,
            &shown,
            filter.build(k).key("choice-filter"),
            k,
        );
    }
    let filter = filter.build(k).key("choice-filter");
    let shown = shown_choices(s);
    if picker.is_search() && picker.command() == "models"
        || picker.entries().iter().any(|c| c.model_library.is_some())
    {
        return Some(crate::model_library::listing(
            s, picker, &shown, filter, columns, k,
        ));
    }
    let mut list = choice_grid(columns);
    if let Some(error) = picker.search_error() {
        list = list.child(caption(error));
    } else if shown.is_empty() {
        list = if picker.searching() {
            col().child(caption("Searching…"))
        } else if !s.dialogs.filter.text.trim().is_empty() {
            no_matches("No matching choices", k)
        } else {
            empty_state(
                k.glyph.search,
                "No choices available",
                if search {
                    "Enter a search term to look for available choices."
                } else {
                    "Choices offered by this command will appear here."
                },
            )
        };
    }
    for (index, choice) in shown.iter().enumerate() {
        let highlighted = index == s.dialogs.choice;
        list = list.child(choice_button(
            choice,
            picker.command(),
            generation,
            highlighted,
            k,
        ));
    }
    let close = close_action(picker.command(), None, generation);
    let page = if let Some(glyph) = crate::settings::glyph(picker.command()) {
        crate::settings::page(
            crate::settings::Header::from_title(picker.title(), glyph),
            crate::settings::close(picker.command(), None, generation, k),
            Some(filter),
            list.padding(16.),
            format!("settings-choices-{generation}"),
            k,
        )
    } else {
        sheet(
            picker.title(),
            Some(filter),
            list,
            dismiss(picker.command(), None, generation, k),
        )
    };
    Some(page.on_escape(move |s, _| close(s)))
}

fn task_list(spec: &roomkit_tui::protocol::PanelSpec, generation: u64, k: &Kit) -> El {
    let mut rooms = col().w_full().padding(16.).gap(7.);
    if let Some(title) = &spec.empty_title {
        rooms = rooms.child(empty_state(&crate::navigation::AGENT, title, &spec.body));
    }
    for choice in &spec.actions {
        let open = activate(&spec.command, &choice.value, generation);
        rooms = rooms.child(
            crate::theme::list_row(&choice.label, &choice.description, false, k, move |s, _| {
                if visible(s, generation) {
                    open(s);
                    s.details = None;
                }
            })
            .key(format!("task-action-{}", choice.value)),
        );
    }
    let close = close_action(&spec.command, Some(&spec.dismiss), generation);
    crate::settings::page(
        crate::settings::Header::from_title(&spec.title, &crate::navigation::AGENT),
        dismiss(&spec.command, Some(&spec.dismiss), generation, k),
        spec.empty_title
            .is_none()
            .then(|| caption(&spec.body).wrap_anywhere()),
        rooms,
        format!("tasks-{}", spec.id),
        k,
    )
    .on_escape(move |s, _| close(s))
}

pub(crate) fn visible(s: &State, generation: u64) -> bool {
    s.dialogs.generation == generation
        && !s.dialogs.hidden
        && !s.closing
        && s.session.permissions().is_empty()
        && s.session.question().is_none()
}

pub(crate) fn choice_button(
    choice: &Choice,
    name: &str,
    generation: u64,
    highlighted: bool,
    k: &Kit,
) -> El {
    let activate = activate(name, &choice.value, generation);
    highlighted_row(
        &choice.label,
        &choice.description,
        highlighted,
        k,
        move |s, _| activate(s),
    )
    .key(choice_key_name(generation, &choice.value))
}

fn choice_key_name(generation: u64, value: &str) -> String {
    format!("choice-{generation}-{value}")
}

/// The open selector's entries as shown: a search shows its host's results,
/// other selectors what matches the filter.
fn shown_choices(s: &State) -> Vec<Choice> {
    let Some(picker) = s.session.picker() else {
        return Vec::new();
    };
    let entries = picker
        .entries()
        .into_iter()
        .filter(|c| !crate::model_library::navigation(c) && !crate::settings::pages::in_toolbar(c));
    if picker.is_search() {
        return entries.cloned().collect();
    }
    let query = s.dialogs.filter.text.trim().to_lowercase();
    let mut entries: Vec<_> = entries
        .filter(|c| {
            crate::settings::pages::matches(c, &query)
                || (c.model_library.is_some() && c.value.to_lowercase().contains(&query))
        })
        .collect();
    if crate::settings::pages::supported(picker.command()) {
        // Keyboard navigation follows the same section order as the visible rows.
        let mut groups = std::collections::BTreeMap::new();
        entries.sort_by_cached_key(|c| {
            let next = groups.len();
            let group = c.setting.as_ref().map_or("", |s| s.group.as_str());
            *groups.entry(group).or_insert(next)
        });
    }
    entries.into_iter().cloned().collect()
}

/// The highlight starts over, and a search sends what is typed after a pause.
fn filter_changed(s: &mut State) {
    s.dialogs.choice = 0;
    if s.session.picker().is_some_and(|p| p.is_search()) {
        let text = s.dialogs.filter.text.clone();
        s.session.set_picker_filter(&text);
    }
}

/// Up and Down move the highlight; Enter chooses the highlighted entry.
fn choice_key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    if key.mods.ctrl || key.mods.cmd || key.mods.alt || key.mods.shift {
        return false;
    }
    let shown = shown_choices(s);
    let generation = s.dialogs.generation;
    match key.key {
        Key::Up | Key::Down if !shown.is_empty() => {
            let count = shown.len();
            let current = s.dialogs.choice.min(count - 1);
            s.dialogs.choice = if key.key == Key::Up {
                (current + count - 1) % count
            } else {
                (current + 1) % count
            };
            tx.scroll_into_view(choice_key_name(generation, &shown[s.dialogs.choice].value));
            true
        }
        Key::Enter => {
            let name = s.session.picker().map(|p| p.command().to_owned());
            if let (Some(name), Some(choice)) = (name, shown.get(s.dialogs.choice)) {
                activate(&name, &choice.value, generation)(s);
            }
            true
        }
        _ => false,
    }
}

pub(crate) fn activate(name: &str, value: &str, generation: u64) -> impl Fn(&mut State) + use<> {
    activate_entry(name, value, value, generation)
}

pub(crate) fn activate_entry(
    name: &str,
    value: &str,
    target: &str,
    generation: u64,
) -> impl Fn(&mut State) + use<> {
    let (name, value, target) = (name.to_owned(), value.to_owned(), target.to_owned());
    move |s| {
        if !visible(s, generation) {
            return;
        }
        let offers = |c: &Choice| {
            c.value == value
                || c.setting
                    .as_ref()
                    .is_some_and(|s| s.switch_action.as_deref() == Some(value.as_str()))
        };
        let offered = if let Some(panel) = s.session.panel() {
            panel.spec().command == name && panel.spec().actions.iter().any(offers)
        } else {
            s.session
                .picker()
                .is_some_and(|p| p.command() == name && p.entries().into_iter().any(offers))
        };
        if offered
            && let Some(panel) = s.session.panel()
            && s.files
                .as_mut()
                .is_some_and(|files| files.request_link(&name, &target))
        {
            let close = close_action(&name, Some(&panel.spec().dismiss), generation);
            close(s);
            s.details = Some(false);
        } else if offered {
            s.send(invoke(&name, &target));
        }
    }
}

pub(crate) fn dismiss(name: &str, arg: Option<&str>, generation: u64, k: &Kit) -> El {
    button("Close", close_action(name, arg, generation), k)
}

pub(crate) fn close_action(
    name: &str,
    arg: Option<&str>,
    generation: u64,
) -> impl Fn(&mut State) + use<> {
    let command = arg.map(|value| invoke(name, value));
    move |s| {
        if visible(s, generation) && command.as_ref().is_none_or(|c| s.send(c.clone()).is_some()) {
            s.dialogs.dismiss();
        }
    }
}

// Direction overrides and invisible controls in approval details should be inspectable.
fn literal(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        if (c.is_control() && c != '\n')
            || matches!(c, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
        {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    out
}

fn permission(s: &State, p: &Permission, k: &Kit) -> El {
    if s.shown.get().is_none() {
        s.shown.set(Some(Instant::now()));
    }
    let mut card = panel()
        .child(body(literal(&p.title)).wrap_anywhere())
        .child(caption(format!(
            "Requested by {}",
            literal(s.session.actor_name(&p.actor))
        )));
    if let Some(origin) = &p.origin {
        card = card.child(body(format!("Conversation · {}", literal(origin.as_str()))));
    }
    if let Some(summary) = &p.summary {
        card = card.child(body(literal(summary)).wrap_anywhere());
    }
    let mut actions = row().gap(10.0).flex_wrap();
    if s.session.open_permission_room().is_some() {
        let id = p.id.clone();
        actions = actions.child(
            button(
                "Open conversation",
                move |s| {
                    if !s.closing
                        && s.approve_ready(&id)
                        && let Some(cmd) = s.session.open_permission_room()
                    {
                        s.send(cmd);
                    }
                },
                k,
            )
            .key("open-permission-room")
            .disabled(!s.approve_ready(&p.id)),
        );
    }
    for (label, decision) in [("Deny", Decision::Deny), ("Allow once", Decision::Allow)] {
        let id = p.id.clone();
        actions = actions.child(
            button(
                label,
                move |s| {
                    if !s.closing
                        && s.approve_ready(&id)
                        && let Some(cmd) = s.session.decide(decision)
                    {
                        s.send(cmd);
                    }
                },
                k,
            )
            .disabled(!s.approve_ready(&p.id)),
        );
    }
    let content = col().gap(14.).child(card).child(
        body(literal(&p.detail))
            .wrap_anywhere()
            .key("permission-detail"),
    );
    // Keep the scope with the buttons even when a long diff is scrolled.
    let footer = col()
        .min_w(0.)
        .w_full()
        .gap(8.)
        .child(
            body("Allow once covers only this request. Changes it makes can last.")
                .key("permission-scope"),
        )
        .child(caption(
            "Deny skips this action. The agent may need another way to continue.",
        ))
        .child(actions);
    sheet("Review this action", None, content, footer)
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        reason = "Fixtures fail the test on invalid state"
    )]

    use super::*;
    use roomkit_tui::protocol::{Actor, Command, CommandSpec, Event, SearchSpec, Snapshot};
    use roomkit_tui::{SessionObserver, connection};
    use rune::Mods;
    use std::num::NonZeroUsize;

    fn press(s: &mut State, key: Key) -> bool {
        let key = KeyEvent {
            key,
            mods: Mods::default(),
        };
        choice_key(s, &key, &mut Tx::default())
    }

    #[test]
    fn a_search_sends_its_opening_query_and_enter_opens_the_highlighted_result() {
        let (client, host) = connection(NonZeroUsize::new(8).unwrap());
        let mut s = State::connected(client, SessionObserver::default(), Default::default());
        let mut snap = Snapshot::new("room", "Project", Actor::new("agent", "Agent"));
        snap.commands.push(CommandSpec::new("models", "Models"));
        s.apply(Event::Snapshot(snap));
        s.apply(Event::Search {
            conversation: "room".into(),
            search: SearchSpec::new("hub", "models", "Search Hugging Face").with_query("qwen"),
        });
        assert_eq!(s.dialogs.filter.text, "qwen");
        assert!(s.request_search());
        let query = host.try_recv().unwrap();
        assert_eq!(
            query.command,
            Command::Search {
                name: "models".into(),
                search: "hub".into(),
                query: "qwen".into()
            }
        );
        assert!(!press(&mut s, Key::Down), "No result to move to yet");
        s.apply(Event::Reply {
            request: query.id,
            error: None,
        });
        s.apply(Event::SearchResults {
            conversation: "room".into(),
            request: query.id,
            search: "hub".into(),
            choices: vec![
                Choice::new("repo owner/first", "owner/first"),
                Choice::new("repo owner/second", "owner/second"),
            ],
        });
        assert!(press(&mut s, Key::Down));
        assert!(press(&mut s, Key::Enter));
        assert_eq!(
            host.try_recv().unwrap().command,
            Command::Invoke {
                name: "models".into(),
                arguments: "repo owner/second".into()
            }
        );
    }
}
