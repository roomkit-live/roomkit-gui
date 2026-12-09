//! The desktop model catalogue, from source selection to local files and transfers.
use crate::{
    cards::{activate, close_action},
    navigation::MODELS,
    settings,
    state::State,
    theme::*,
};
use roomkit_tui::{
    ChoicePicker,
    protocol::{Choice, ModelLibraryEntry as Entry, PanelSpec},
};
use rune::{El, SurfaceFit, TextStyle, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Kit};

fn action(
    choice: &Choice,
    command: &str,
    generation: u64,
    label: &str,
    primary: bool,
    k: &Kit,
) -> El {
    Button::new(label)
        .variant(if primary {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Outline
        })
        .help(&choice.description)
        .on_press(activate(command, &choice.value, generation))
        .build(k)
        .label(&choice.label)
}

pub(crate) fn home(s: &State, picker: &ChoicePicker, columns: usize, k: &Kit) -> Option<El> {
    let choices = picker.entries();
    if !choices
        .iter()
        .any(|c| matches!(c.model_library.as_deref(), Some(Entry::Source { .. })))
    {
        return None;
    }
    let generation = s.dialogs.generation;
    let command = picker.command();
    let mut transfers = Vec::new();
    let mut grid = choice_grid(columns.clamp(1, 2));
    for choice in &choices {
        match choice.model_library.as_deref() {
            Some(Entry::Transfers) => {
                transfers.push(action(choice, command, generation, &choice.label, false, k))
            }
            Some(Entry::Source {
                name,
                runtime,
                available,
            }) => {
                let mark = choice
                    .provider_brand
                    .as_deref()
                    .and_then(|id| s.brand.as_ref()?.provider(id))
                    .map(|img| {
                        el().size(32., 32.)
                            .pixels_fit(img.pixels(), SurfaceFit::Fit)
                            .a11y_hidden()
                    })
                    .unwrap_or_else(|| icon(&MODELS, 28.).color(*LIGHT));
                let identity = row().gap(12.).center_y().child(mark).child(
                    col()
                        .min_w(0.)
                        .gap(2.)
                        .child(
                            text(name)
                                .font(FontRole::Title.or(TextStyle::new(18., 600.)))
                                .color(*INK),
                        )
                        .child(caption(runtime)),
                );
                let mut buttons = row().flex_wrap().gap(8.).child(
                    action(choice, command, generation, "Browse models", true, k)
                        .disabled(!available),
                );
                for other in choices
                    .iter()
                    .filter(|c| c.provider_brand == choice.provider_brand)
                {
                    let label = match other.model_library.as_deref() {
                        Some(Entry::Installed) => "Installed",
                        Some(Entry::SearchAll) => "Search all GGUF",
                        _ => continue,
                    };
                    buttons = buttons.child(action(other, command, generation, label, false, k));
                }
                grid = grid.child(settings::group(
                    "",
                    col()
                        .min_w(0.)
                        .w_full()
                        .gap(12.)
                        .child(identity)
                        .child(caption(&choice.description))
                        .child(buttons),
                ));
            }
            _ => {}
        }
    }
    let close = close_action(command, None, generation);
    Some(
        settings::page(
            crate::settings::Header::from_title(picker.title(), &MODELS),
            settings::close(command, None, generation, k),
            (!transfers.is_empty()).then(|| row().gap(8.).flex_wrap().children(transfers)),
            grid.padding(16.),
            format!("model-sources-{generation}"),
            k,
        )
        .on_escape(move |s, _| close(s)),
    )
}

pub(crate) fn navigation(choice: &Choice) -> bool {
    matches!(
        choice.model_library.as_deref(),
        Some(Entry::Back | Entry::Browse)
    )
}

pub(crate) fn listing(
    s: &State,
    picker: &ChoicePicker,
    shown: &[Choice],
    filter: El,
    columns: usize,
    k: &Kit,
) -> El {
    let entries = picker.entries();
    let command = picker.command();
    let generation = s.dialogs.generation;
    let mut toolbar = col().w_full().gap(10.);
    let mut links = row().gap(8.).flex_wrap();
    for c in entries.iter().filter(|c| navigation(c)) {
        links = links.child(action(c, command, generation, &c.label, false, k));
    }
    if picker.is_search()
        && let Some(snap) = s.session.snapshot()
        && snap.commands.iter().any(|c| c.name == "models")
    {
        let room = snap.conversation.clone();
        links = links.child(crate::view::button(
            "Model library",
            move |s| {
                if crate::cards::visible(s, generation) {
                    crate::navigation::open_host_page(s, &room, "models");
                }
            },
            k,
        ));
    }
    toolbar = toolbar.child(links);
    if picker.is_search() || entries.iter().any(|c| !navigation(c)) {
        toolbar = toolbar.child(filter);
    }
    let mut list = col().w_full().min_w(0.).padding(16.);
    if let Some(error) = picker.search_error() {
        list = list.child(caption(error));
    } else if shown.is_empty() {
        list = list.child(if picker.searching() {
            caption("Searching…")
        } else if !s.dialogs.filter.text.trim().is_empty() {
            no_matches("No matching models", k)
        } else if picker.is_search() {
            empty_state(
                &MODELS,
                "No models returned",
                "Search for a model by name or open the model library to choose a source.",
            )
        } else {
            empty_state(
                &MODELS,
                "No models listed here",
                "Browse the model library to find a model to download.",
            )
        });
    } else {
        let mut table = col()
            .w_full()
            .min_w(0.)
            .fill(*RAIL)
            .border(1., *LINE)
            .radius(10.)
            .clip_rounded(10.);
        for (i, c) in shown.iter().enumerate() {
            let row = if let Some(Entry::Item {
                name,
                detail,
                metric,
                status,
            }) = c.model_library.as_deref()
            {
                let mut identity = col().min_w(0.).grow(1.).gap(4.).child(
                    text(name)
                        .font(FontRole::Emphasis.or(TextStyle::new(14., 600.)))
                        .color(*INK)
                        .wrap_anywhere(),
                );
                if !detail.is_empty() {
                    identity = identity.child(caption(detail).wrap_anywhere());
                }
                let mut metadata = row().gap(8.).flex_wrap();
                if !metric.is_empty() {
                    metadata = metadata.child(caption(metric));
                }
                if !status.is_empty() {
                    metadata = metadata.child(caption(status).color(*LIGHT));
                }
                let mut content = row()
                    .w_full()
                    .min_w(0.)
                    .px(12.)
                    .py(10.)
                    .gap(12.)
                    .center_y()
                    .border_sides([0., 0., 1., 0.], *LINE);
                content = if metric.is_empty() && status.is_empty() {
                    content.child(identity)
                } else if columns == 1 {
                    content.child(identity.child(metadata))
                } else {
                    content.child(identity).child(metadata.shrink_by(0.))
                };
                if i == s.dialogs.choice {
                    content = content.fill(*ACTIVE);
                }
                let open = activate(command, &c.value, generation);
                k.interactive(content)
                    .hover(LIGHT.alpha(0.075))
                    .role("button")
                    .label(&c.label)
                    .description(&c.description)
                    .focusable(true)
                    .on_press(move |s: &mut State| open(s))
                    .child(icon(k.glyph.caret_right, 14.).color(*MUTED).a11y_hidden())
            } else {
                super::cards::choice_button(c, command, generation, i == s.dialogs.choice, k)
            };
            table = table.child(row.key(format!("choice-{generation}-{}", c.value)));
        }
        list = list.child(table);
    }
    let close = close_action(command, None, generation);
    settings::page(
        crate::settings::Header::from_title(picker.title(), &MODELS),
        settings::close(command, None, generation, k),
        Some(toolbar),
        list,
        format!("model-results-{generation}"),
        k,
    )
    .on_escape(move |s, _| close(s))
}

pub(crate) fn panel(spec: &PanelSpec, generation: u64, k: &Kit) -> Option<El> {
    let back = spec.actions.iter().find(|c| navigation(c))?;
    let cancel = (!spec.dismiss.is_empty()).then_some(spec.dismiss.as_str());
    let buttons = spec
        .actions
        .iter()
        .filter(|c| !navigation(c))
        .fold(row().gap(8.).flex_wrap(), |r, c| {
            r.child(action(c, &spec.command, generation, &c.label, false, k))
        });
    let detail = if let Some(title) = &spec.empty_title {
        col()
            .w_full()
            .child(empty_state(&MODELS, title, &spec.body))
            .child(buttons)
    } else {
        settings::group(
            "",
            col()
                .min_w(0.)
                .w_full()
                .gap(14.)
                .child(crate::view::body(&spec.body).wrap_anywhere())
                .child(buttons),
        )
    };
    let close = close_action(&spec.command, cancel, generation);
    Some(
        settings::page(
            crate::settings::Header::from_title(&spec.title, &MODELS),
            settings::close(&spec.command, cancel, generation, k),
            Some(row().child(action(
                back,
                &spec.command,
                generation,
                &back.label,
                false,
                k,
            ))),
            col().padding(16.).child(detail),
            format!("model-panel-{}", spec.id),
            k,
        )
        .on_escape(move |s, _| close(s)),
    )
}
