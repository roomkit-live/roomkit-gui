use crate::{
    cards,
    composer::{composer, mode_menu},
    navigation,
    state::{Page, State},
    theme::*,
};
use roomkit_tui::protocol::{Command, Snapshot};
use rune::{Cx, El, Family, ScrollSpec, TextEdit, TextStyle, col, row, text};
use rune_kit::{Button, ButtonVariant, Kit, Markdown, TextInput};

pub(crate) fn button(
    label: impl Into<String>,
    action: impl Fn(&mut State) + 'static,
    k: &Kit,
) -> El {
    Button::new(label)
        .variant(ButtonVariant::Outline)
        .control_size(rune_kit::ControlSize::Large)
        .on_press(action)
        .build(k)
}

pub(crate) fn body_font() -> TextStyle {
    FontRole::Body.or(TextStyle::new(15., 400.))
}

pub(crate) fn body(content: impl Into<String>) -> El {
    text(content.into())
        .font(body_font())
        .color(*INK)
        .wrap()
        .selectable(true)
}

pub(crate) fn heading(content: impl Into<String>) -> El {
    text(content.into())
        .font(
            FontRole::Title.or(TextStyle::new(23.0, 600.0).family(Family::Named("Space Grotesk"))),
        )
        .color(*INK)
        .wrap()
}

pub(crate) fn invoke(name: &str, arg: &str) -> Command {
    Command::Invoke {
        name: name.into(),
        arguments: arg.into(),
    }
}

pub(crate) fn markdown(s: &State, content: &str, k: &Kit) -> El {
    render_markdown(s, Markdown::new(content), k)
}

pub(crate) fn render_markdown(s: &State, md: Markdown, k: &Kit) -> El {
    crate::copy::markdown(md, s.labels.status, k)
        .selectable(true)
        .tasks_read_only()
        .on_link_tx(|s: &mut State, url, tx| {
            let result = tx.open_url_then(url, |s: &mut State, result, _| {
                if result.is_err() {
                    s.session.report_error(s.labels.status.link_failed);
                }
            });
            if result.is_err() {
                s.session.report_error(s.labels.status.link_refused);
            }
        })
        .wrap_anywhere(true)
        .wrap_code(true)
        .build(k)
}

pub(crate) fn window(s: &State, cx: &mut Cx<State>) -> El {
    crate::theme::with_theme(s.presentation.light, s.presentation.typography, || {
        draw_window(s, cx)
    })
}

fn draw_window(s: &State, cx: &mut Cx<State>) -> El {
    let k = &s.kit;
    cx.foreground(*INK);
    cx.focus_ring(2.0, 2.0, *LIGHT);
    cx.caption_color(*NAVY);
    let (width, height) = cx.window_size();
    let titlebar_inset = cx.titlebar_inset();
    let sidebar = s.presentation.sidebar.as_ref();
    let menu_width = sidebar.map_or_else(
        || {
            navigation::rail_width(
                s.rail.reserves_icons(width, s.files.is_some()),
                titlebar_inset,
            )
        },
        |bar| bar.width(width, titlebar_inset),
    );
    let workspace_width = width - menu_width;
    let columns = choice_columns(workspace_width);
    let shell = row().w_full().h_full().fill(*NAVY).color(*INK);
    let shell = shell.on_key_preview(|s: &mut State, key, tx| {
        if s.previews.as_ref().is_some_and(|p| p.viewer.is_some()) {
            return false; // Let the dialog handle Escape and keyboard activation.
        }
        if let Some(window) = &s.camera_window {
            window.focus();
            return true;
        }
        if key.key == rune::Key::Escape {
            if tx.key_repeat() {
                return true;
            }
            if s.session.error().is_some() {
                s.session.dismiss_notice();
                return true;
            }
            if s.photo.take().is_some() {
                tx.focus_when_shown("attach-image", false);
                return true;
            }
        }
        crate::voice::shortcut(s, key, tx)
    });
    let Some(snap) = s.session.snapshot() else {
        let opening = crate::notification::banner(s, height, k)
            .unwrap_or_else(|| body(s.labels.status.opening));
        return shell.padding(16.).child(opening);
    };
    let show_history = s.page == Page::History
        && (sidebar.is_some() || s.rail.reserves_icons(width, s.files.is_some()))
        && crate::history::offered(s, snap);
    let modal = (s.modal() && s.camera_window.is_none())
        || s.closing
        || show_history
        || matches!(
            s.page,
            Page::Commands | Page::Modes | Page::ReplySettings | Page::FontLicenses
        );
    let show_details = s.presentation.navigation.details
        && s.details
            .unwrap_or(s.files.is_none() && width >= 1000.0 && !snap.items.is_empty());
    let details = if !modal && show_details {
        crate::sidebar::details(s, snap, k)
    } else {
        None
    };
    let files = s
        .files
        .as_ref()
        .filter(|_| s.page == Page::Conversation && !modal && details.is_none());
    let layout = files
        .map(|f| f.layout(width, menu_width))
        .unwrap_or_default();
    let center_width = if layout.chat > 0. {
        layout.chat
    } else {
        workspace_width
    };
    let shell = if s.files.is_some() {
        shell.key_layer(move |s: &mut State, key, tx| crate::files::shortcut(s, key, tx, layout))
    } else {
        shell
    };
    let mut band = header(snap);
    if s.task_rooms
        && !modal
        && let Some(back) = crate::sidebar::back_button(s, snap, k)
    {
        band = row()
            .w_full()
            .center_y()
            .pr(14.)
            .child(band.min_w(0.).grow(1.))
            .child(back);
    }
    if (modal || (show_details && width < 1000.0)) && crate::voice::status(s).is_some() {
        band = row()
            .w_full()
            .center_y()
            .child(band.grow(1.0).min_w(0.0))
            .child(crate::voice::end_button(s, snap, k, false));
    }
    let configuring = !s.dialogs.hidden
        && !s.closing
        && s.session.permissions().is_empty()
        && s.session.question().is_none()
        && (matches!(s.page, Page::ReplySettings | Page::FontLicenses)
            || s.session
                .form()
                .is_some_and(|f| crate::settings::glyph(&f.spec().command).is_some())
            || s.session.picker().is_some_and(|p| {
                crate::settings::glyph(p.command()).is_some()
                    || p.entries().iter().any(|c| c.model_library.is_some())
            })
            || s.session.panel().is_some_and(|p| {
                crate::settings::glyph(&p.spec().command).is_some()
                    || p.spec()
                        .actions
                        .iter()
                        .any(crate::model_library::navigation)
            }));
    let welcome = snap.items.is_empty()
        && !s.working()
        && s.session.execution_outcome().is_none()
        && s.session
            .background()
            .is_none_or(|b| matches!(b.command.as_str(), "voice" | "downloads"));
    let host_welcome =
        welcome && !modal && snap.setup_action().is_none() && s.presentation.welcome.is_some();
    let main = col().grow(1.0).min_w(0.0).h_full();
    let main = if !modal && let Some(tabs) = crate::history::tabs::strip(s, snap, center_width, k) {
        main.child(tabs)
    } else {
        main
    };
    let main = if (configuring || show_history || host_welcome) && crate::voice::status(s).is_none()
    {
        main
    } else {
        main.child(band.key("workspace-header"))
    };
    let mut space = if s.closing {
        sheet(
            s.labels.status.close_title,
            None,
            body(
                s.session
                    .exit_warning()
                    .unwrap_or(s.labels.status.close_warning),
            ),
            row()
                .gap(8.0)
                .child(button(s.labels.status.keep_open, |s| s.closing = false, k))
                .child(
                    primary(s.labels.status.close_window)
                        .on_press(|_: &mut State, tx: &mut rune::Tx| tx.quit())
                        .build(k),
                ),
        )
    } else if let Some(card) = cards::current(s, columns, k) {
        card
    } else if let Some(photo) = crate::photo::sheet(s, k) {
        photo.key("camera-photo")
    } else if let Some(dialog) = crate::removal::sheet_for(s, k) {
        dialog.key("conversation-removal")
    } else if show_history {
        crate::history::list(s, snap, true, k).key("history-page")
    } else if s.page == Page::Modes
        && let Some(mode) = &snap.mode
    {
        mode_menu(s, snap, mode, k)
    } else if s.page == Page::ReplySettings {
        crate::composer::settings_sheet(s, snap, k)
    } else if s.page == Page::FontLicenses {
        crate::settings::font_licenses(k)
    } else if s.page == Page::Commands {
        catalogue(s, snap, columns, k)
    } else if host_welcome && let Some(render) = &s.presentation.welcome {
        render(
            crate::WelcomeView {
                width: center_width,
                composer: crate::welcome::connected_composer(s, snap, center_width),
            },
            crate::WelcomeActions {
                state: s,
                snapshot: snap,
            },
        )
        .key("host-welcome")
    } else if welcome {
        crate::welcome::screen(s, snap, center_width, height)
    } else {
        let pane_width = if details.is_some() && width >= 1000.0 {
            crate::sidebar::WIDTH
        } else {
            0.0
        };
        conversation(s, snap, k, center_width - pane_width)
    };
    if let Some(pane) = details {
        space = if width >= 1000.0 {
            row().w_full().grow(1.0).min_h(0.0).child(space).child(pane)
        } else {
            pane.w_full().h(0.0).grow(1.0)
        };
    }
    let mut layer = Vec::new();
    let rail = if let Some(explorer) = files.filter(|_| layout.tree > 0.) {
        explorer.sidebar(s, layout, titlebar_inset)
    } else if let Some(sidebar) = sidebar {
        let menu = (sidebar.render)(crate::SidebarView {
            state: s,
            snapshot: snap,
            window_width: width,
            compact: sidebar.compact(width),
            titlebar_inset,
        });
        let rail = if s.files.is_some() {
            let compact = menu_width < 200.;
            col()
                .fill(*RAIL)
                .child(
                    navigation::sidebar_switch(s, false, compact, titlebar_inset, None)
                        .px(if compact { 8. } else { 12. }),
                )
                .child(menu.min_h(0.).grow(1.))
        } else {
            menu
        };
        rail.key("navigation-rail")
            .w(menu_width)
            .min_w(menu_width)
            .h_full()
    } else {
        navigation::rail(s, snap, width, show_details, titlebar_inset, &mut layer)
    };
    if !modal {
        crate::image_picker::overlay(s, snap, k, &mut layer);
    }
    crate::transcript::images::viewer::overlay(s, width, height, k, &mut layer);
    let mut main = main.key("workspace");
    if let Some(notification) = crate::notification::banner(s, height, k) {
        main = main.child(notification.key("workspace-notification"));
    }
    let main = main.child(
        col()
            .key("workspace-content")
            .w_full()
            .min_h(0.)
            .grow(1.)
            .child(space.min_h(0.).grow(1.)),
    );
    let main = if let Some(explorer) = files {
        explorer
            .panels(s, layout, main, &mut layer)
            .min_w(0.)
            .grow(1.)
    } else {
        main
    };
    let mut shell = if layout.tree == 0. && sidebar.is_none() && s.rail.overlay() {
        shell
            .child(rune::el().key("rail-space").w(menu_width).min_w(menu_width))
            .child(main)
            .child(rail.pin(Some(0.), Some(0.), None, Some(0.)))
    } else {
        shell.child(rail).child(main)
    };
    for el in layer {
        shell = shell.child(el);
    }
    if let Some(window) = &s.camera_window {
        let window = window.clone();
        return shell.child(
            rune::el()
                .key("camera-modal-parent")
                .pin(Some(0.), Some(0.), Some(0.), Some(0.))
                .modal(false, |_: &mut State| {})
                .on_press(move |_: &mut State| window.focus()),
        );
    }
    if s.copied_until.is_some() {
        shell.child(
            row()
                .pin(None, Some(12.), Some(16.), None)
                .center_y()
                .gap(6.)
                .px(12.)
                .py(6.)
                .radius(8.)
                .fill(*SLATE)
                .border(1., *LINE)
                .child(rune::icon(k.glyph.check, 14.).color(k.c.success.fg))
                .child(caption(s.labels.status.copied).color(*INK))
                .a11y_hidden(),
        )
    } else {
        shell
    }
}

fn header(snap: &Snapshot) -> El {
    let (title, context) = snap.title.split_once(" · ").unwrap_or((&snap.title, ""));
    let mut band = col()
        .w_full()
        .gap(3.0)
        .px(24.0)
        .py(12.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], *LINE);
    if !context.is_empty() {
        band = band.child(
            text(context)
                .truncate_middle()
                .font(FontRole::Caption.or(TextStyle::new(12.0, 450.0)))
                .color(*MUTED)
                .help(context),
        );
    }
    band.child(
        text(title)
            .font(
                FontRole::Title
                    .or(TextStyle::new(18.0, 600.0).family(Family::Named("Space Grotesk"))),
            )
            .color(*INK)
            .truncate()
            .help(&snap.title),
    )
}

fn conversation(s: &State, snap: &Snapshot, k: &Kit, width: f32) -> El {
    const MAX_WIDTH: f32 = 860.0;
    const INSET: f32 = 18.0;
    let mut area = col().grow(1.0).min_h(0.0).min_w(0.0).items_center();
    let room = snap.conversation.clone();
    let timeline = format!("timeline-{}", room.as_str());
    let feed = crate::transcript::transcript(s, snap, k)
        .w_full()
        .max_w(MAX_WIDTH)
        .gap(14.0)
        .px(INSET)
        .py(18.0);
    // Mounting the split pane changes the timeline's path. Restore where the reader
    // was, while leaving a conversation already pinned to the bottom there.
    let offset = s.timeline_offset.clone();
    let restore = (!s.timeline_at_bottom).then(|| (timeline.clone(), offset.get()));
    area = area.child(
        col()
            .key(&timeline)
            .w_full()
            .items_center()
            .min_h(0.0)
            .grow(1.0)
            .scroll(ScrollSpec { stick_bottom: true })
            .on_scroll_offset(move |position| offset.set(position.offset[1]))
            .on_mount(move |_: &mut State, tx| {
                if let Some((key, y)) = &restore {
                    tx.scroll_to_instant(key, 0., *y);
                }
                tx.live_only();
            })
            .on_at_bottom_if(move |s: &mut State, at| {
                if !s
                    .session
                    .snapshot()
                    .is_some_and(|snap| snap.conversation == room)
                {
                    return false;
                }
                std::mem::replace(&mut s.timeline_at_bottom, at) != at
            })
            .child(feed),
    );
    if !s.timeline_at_bottom {
        area = area.child(
            Button::new(s.labels.status.back_to_bottom)
                .variant(ButtonVariant::Outline)
                .on_press(move |_: &mut State, tx: &mut rune::Tx| tx.scroll_to_bottom(&timeline))
                .build(k)
                .key("back-to-bottom"),
        );
    }
    area = area.child(activity_status(s, snap, k));
    area.child(
        col()
            .w_full()
            .max_w(MAX_WIDTH)
            .px(INSET)
            .py(10.0)
            .child(composer(s, snap, k, width.min(MAX_WIDTH) - 2.0 * INSET)),
    )
}

fn elapsed(seconds: u64) -> String {
    match seconds {
        s @ 3600.. => format!("{}h {:02}m {:02}s", s / 3600, s / 60 % 60, s % 60),
        s @ 60.. => format!("{}m {:02}s", s / 60, s % 60),
        s => format!("{s}s"),
    }
}

fn active_status(s: &State, snap: &Snapshot) -> String {
    use roomkit_tui::ThoughtState;
    use roomkit_tui::protocol::{Item, ToolState};

    let words = &s.labels.status;
    let Some(run) = s.session.active_run() else {
        return words.waiting_for_host.into();
    };
    for item in snap.items.iter().rev() {
        match item {
            Item::Tool {
                run: owner, call, ..
            } if owner == run => match call.state {
                ToolState::Running => return (words.running)(&call.name),
                ToolState::Pending => return (words.waiting_to_run)(&call.name),
                _ => (),
            },
            Item::Thinking(t)
                if &t.run == run
                    && !t.text.trim().is_empty()
                    && matches!(
                        s.session.thought_state(t, s.epoch.elapsed()),
                        ThoughtState::Open(_)
                    ) =>
            {
                return words.receiving_reasoning.into();
            }
            Item::Message(m) if s.session.is_message_streaming(m) && !m.text.trim().is_empty() => {
                return words.receiving_response.into();
            }
            _ => (),
        }
    }
    words.waiting_for_output.into()
}

fn activity_status(s: &State, snap: &Snapshot, k: &Kit) -> El {
    use roomkit_tui::protocol::RunOutcome;
    let mut bar = row()
        .w_full()
        .max_w(860.0)
        .px(20.0)
        .gap(8.0)
        .center_y()
        .role("status");
    let label = if s.working() {
        bar = bar.child(rune_kit::Spinner::new().size(14.0).color(*LIGHT).build(k));
        Some(active_status(s, snap))
    } else {
        let words = &s.labels.status;
        s.session
            .execution_outcome()
            .map(|outcome| match outcome {
                RunOutcome::Completed => words.completed,
                RunOutcome::Failed if s.session.run_exceeded_context() => words.context_exceeded,
                RunOutcome::Failed => s
                    .session
                    .run_stop_reason()
                    .map_or(words.failed, words.stop_reason),
                RunOutcome::Interrupted => words.interrupted,
                _ => words.finished,
            })
            .map(str::to_owned)
    };
    if let Some(label) = label {
        let status = match s.working_seconds {
            Some(seconds) if !s.working() || s.session.active_run().is_some() => {
                format!("{label} · {}", elapsed(seconds))
            }
            None if s.session.active_run().is_some() => {
                format!("{label} · {}", s.labels.status.elapsed_unknown)
            }
            _ => label.to_owned(),
        };
        bar = bar.child(caption(status));
    }
    if let Some(background) = s
        .session
        .background()
        .filter(|b| !matches!(b.command.as_str(), "voice" | "downloads"))
    {
        let action = s.session.background_command();
        bar = bar.child(
            Button::new(&background.label)
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut State| {
                    if let Some(command) = &action
                        && s.session.background_command().as_ref() == Some(command)
                    {
                        s.send(command.clone());
                    }
                })
                .build(k),
        );
    }
    crate::composer::work_actions(bar.flex_wrap(), s, snap, k)
}

/// The title, filter and actions stay visible while the body scrolls.
pub(crate) fn sheet(title: &str, filter: Option<El>, content: El, actions: El) -> El {
    let frame = col()
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .items_center()
        .px(18.0)
        .py(14.0);
    let mut card = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(12.0)
        .radius(13.0)
        .border(1.0, *LINE)
        .fill(*RAIL)
        .padding(16.0)
        .child(heading(title));
    if let Some(filter) = filter {
        card = card.child(filter);
    } else {
        card = card.max_w(780.0);
    }
    card = card
        .child(
            col()
                .key(format!("sheet-{title}"))
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(content.w_full()),
        )
        .child(
            row()
                .w_full()
                .py(6.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], *LINE)
                .child(actions),
        );
    frame.child(card)
}

fn catalogue(s: &State, snap: &Snapshot, columns: usize, k: &Kit) -> El {
    let filter = TextInput::new(&s.command_filter)
        .width(None)
        .label("Find a command")
        .placeholder("Find a command")
        .on_edit(|s: &mut State| &mut s.command_filter)
        .build(k)
        .key("command-filter");
    let query = s
        .command_filter
        .text
        .trim()
        .trim_start_matches('/')
        .to_lowercase();
    let mut list = choice_grid(columns);
    let mut matches = snap
        .commands
        .iter()
        .filter(|c| c.name.contains(&query) || c.description.to_lowercase().contains(&query))
        .peekable();
    if matches.peek().is_none() {
        list = if query.is_empty() {
            empty_state(
                &navigation::COMMAND,
                "No commands available",
                "Commands offered for this conversation will appear here.",
            )
        } else {
            no_matches("No matching commands", k)
        };
    }
    for cmd in matches {
        let name = cmd.name.clone();
        let room = snap.conversation.clone();
        list = list.child(
            list_row(
                &format!("/{name}"),
                &cmd.description,
                false,
                k,
                move |s, tx| {
                    if s.modal() || !s.session.snapshot().is_some_and(|v| v.conversation == room) {
                        return;
                    }
                    s.session.set_draft(format!("/{name} "));
                    s.edit = TextEdit::new(s.session.draft());
                    s.page = Page::Conversation;
                    tx.focus_when_shown("composer", false);
                },
            )
            .key(format!("command-{}", cmd.name)),
        );
    }
    let close = Button::new("Close")
        .variant(ButtonVariant::Outline)
        .on_press(navigation::toggle_commands)
        .build(k);
    sheet("Commands", Some(filter), list, close).on_escape(navigation::toggle_commands)
}
