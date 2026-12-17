mod agents;
mod composer;
mod decisions;
mod files;
mod library;
mod photo;
mod providers;
mod settings;
mod tabs;
mod transcript;

use super::State;
use roomkit_tui::protocol::{
    Actor, Command, CommandSpec, Event, ImageUpload, InputAction, Item, Message, Permission,
    Snapshot,
};
use roomkit_tui::{Host, SessionObserver, connection};
use rune::{Env, Runtime};
use std::num::NonZeroUsize;

fn state(snapshot: Snapshot) -> (State, Host) {
    let (client, host) = connection(NonZeroUsize::MIN);
    let mut s = State::connected(client, SessionObserver::default(), Default::default());
    s.apply(Event::Snapshot(snapshot));
    (s, host)
}

#[test]
fn native_picker_stages_in_the_open_conversation_and_discards_a_late_answer() {
    let mut snap = Snapshot::new("first", "Project", Actor::new("agent", "Agent"));
    snap.can_attach_images = true;
    let (mut s, _host) = state(snap);
    s.presentation.composer = Some(crate::presentation::Composer {
        placeholder: "Message",
        render: |view| {
            rune::row()
                .child(view.editor)
                .child(view.attach_image.unwrap())
        },
    });
    let mut rt = Runtime::new(s, crate::view::window, (960., 700.), Env::new(true, 1.));
    rt.frame(0.);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/roomkit-mark-512.png");
    let open = |rt: &mut Runtime<State>| {
        let (x, y) = rt.find("attach-image").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.);
        assert!(rt.file_dialog_handles());
    };
    open(&mut rt);
    rt.resolve_file_dialog(Some(path.clone())).unwrap();
    rt.frame(1. / 60.);
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while rt.state.session.images().is_empty() {
        crate::image_picker::poll(&mut rt.state);
        assert!(
            std::time::Instant::now() < limit,
            "file did not reach the composer"
        );
        std::thread::yield_now();
    }
    assert_eq!(rt.state.session.images()[0].name, "roomkit-mark-512.png");
    rt.invalidate();
    rt.frame(2. / 60.);
    open(&mut rt);
    let mut second = Snapshot::new("second", "Project", Actor::new("agent", "Agent"));
    second.can_attach_images = true;
    rt.state.apply(Event::Snapshot(second));
    rt.resolve_file_dialog(Some(path)).unwrap();
    rt.frame(2. / 60.);
    assert!(rt.state.image_pick.is_none());
    assert!(rt.state.session.images().is_empty());
}

#[test]
fn setup_opens_the_advertised_command_and_a_ready_snapshot_restores_the_editor() {
    let mut snap = Snapshot::new("room", "Project", Actor::new("code", "Code"));
    let mut step = CommandSpec::new("connect", "Choose your model.");
    step.setup_label = Some("Set up an agent".into());
    snap.commands.push(step);
    let (s, host) = state(snap.clone());
    let mut rt = Runtime::new(s, crate::view::window, (640., 520.), Env::new(true, 1.));
    rt.frame(0.);
    assert!(rt.find("composer").is_none());
    press_label(&mut rt, "Set up an agent");
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("connect", "")
    );
    snap.commands.clear();
    rt.state.apply(Event::Snapshot(snap));
    rt.invalidate();
    rt.frame(0.);
    assert!(rt.find("start-setup").is_none());
    assert!(rt.find("composer").is_some());
}

#[test]
fn native_voice_controls_keep_the_typed_draft_and_follow_the_host() {
    use roomkit_tui::protocol::BackgroundStatus;
    use rune::{Key, KeyEvent, Mods};

    let mut snap = Snapshot::new("room", "Test", Actor::new("agent", "Agent"));
    let (s, host) = state(snap.clone());
    let mut rt = Runtime::new(s, crate::view::window, (1024., 740.), Env::new(true, 1.));
    rt.frame(0.);
    assert!(rt.find("voice-start").is_none());
    snap.commands.push(CommandSpec::new("voice", "Voice"));
    rt.state.apply(Event::Snapshot(snap.clone()));
    rt.state.edit.replace_text("Keep my draft");
    rt.invalidate();
    rt.frame(0.);
    let click = |rt: &mut Runtime<State>, key| {
        let (x, y) = rt
            .find(key)
            .unwrap_or_else(|| panic!("Missing control {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.);
    };
    let expect = |args| {
        let request = host
            .try_recv()
            .unwrap_or_else(|e| panic!("Expected voice {args}: {e}"));
        assert_eq!(request.conversation.as_str(), "room");
        assert_eq!(request.command, crate::view::invoke("voice", args));
        request.id
    };
    click(&mut rt, "voice-settings");
    let id = expect("settings");
    rt.state.apply(Event::Reply {
        request: id,
        error: None,
    });
    click(&mut rt, "voice-start");
    let id = expect("start");
    rt.state.apply(Event::Reply {
        request: id,
        error: None,
    });
    rt.state.apply(Event::BackgroundChanged {
        conversation: "room".into(),
        status: Some(BackgroundStatus::new(
            "Mic › provisional words",
            "voice",
            "stop",
        )),
    });
    rt.invalidate();
    rt.frame(0.);
    let visible = |rt: &Runtime<State>, words: &str| {
        rt.elements()
            .into_iter()
            .any(|e| e.text.as_deref() == Some(words))
    };
    assert!(visible(&rt, "provisional words"));
    assert_eq!(rt.state.edit.text, "Keep my draft");
    assert!(rt.find("voice-stop").is_some());
    rt.key(KeyEvent {
        key: Key::Text("g".into()),
        mods: Mods {
            ctrl: true,
            ..Mods::default()
        },
    });
    rt.frame(0.);
    let id = expect("stop");
    rt.state.apply(Event::Reply {
        request: id,
        error: None,
    });
    rt.state.apply(Event::BackgroundChanged {
        conversation: "room".into(),
        status: None,
    });
    snap.actors.push(Actor::new("voice:test", "Voice agent"));
    snap.items.push(Item::Message(Message::new(
        "spoken",
        "voice:test",
        "⏸ Short reply",
    )));
    snap.items
        .push(Item::Message(Message::new("text", "agent", "Tool results")));
    rt.state.apply(Event::Snapshot(snap));
    rt.invalidate();
    rt.frame(0.);
    assert!(visible(&rt, "Voice agent · interrupted"));
    assert!(visible(&rt, "Short reply"));
    assert_eq!(crate::voice::partial(&rt.state), None);
    rt.frame(1.);
    assert!(!visible(&rt, "provisional words"));
    assert_eq!(rt.state.edit.text, "Keep my draft");
    assert!(rt.find("voice-start").is_some());
    assert!(host.try_recv().is_err());
}

#[test]
fn reply_field_grows_with_wrapping_and_returns_to_one_line() {
    let mut snap = Snapshot::new("room", "Test", Actor::new("agent", "Agent"));
    snap.items
        .push(Item::Message(Message::new("first", "agent", "Hello")));
    snap.commands.push(CommandSpec::new("voice", "Voice"));
    let (s, _host) = state(snap);
    let mut rt = Runtime::new(s, crate::view::window, (520., 740.), Env::new(true, 1.));
    rt.frame(0.);
    let height = |rt: &Runtime<State>| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("composer"))
            .unwrap()
            .target[3]
    };
    let one = height(&rt);
    assert!(one < 44.);
    let (wave_x, wave_y) = rt.find("voice-start").unwrap();
    let (send_x, send_y) = rt.find("send").unwrap();
    assert!(wave_y > send_y && (wave_x - send_x).abs() < 12.);
    assert!(rt.find("voice-settings").unwrap().0 < wave_x);
    let mut draft = |value: &str| {
        rt.state.edit.replace_text(value);
        rt.invalidate();
        rt.frame(0.);
        height(&rt)
    };
    let two = draft("First line\nSecond line");
    assert!(two > one + 8.);
    assert!(draft(&"words ".repeat(25)) > one);
    let six = draft(&["line"; 6].join("\n"));
    assert!((six - (one + 5. * (two - one))).abs() < 1.);
    assert_eq!(draft(&"w".repeat(1500)), six);
    assert_eq!(draft(""), one);
}

#[test]
fn welcome_effort_gauge_exposes_the_budget_with_or_without_a_picker() {
    use roomkit_tui::protocol::ModelInfo;

    for (has_picker, role) in [(false, "img"), (true, "button")] {
        let mut snap = Snapshot::new("room", "Test", Actor::new("agent", "Llama"));
        snap.model = Some(ModelInfo::new("local", "model").with_effort("2048 tokens"));
        if has_picker {
            snap.commands.push(CommandSpec::new("effort", "Effort"));
        }
        let (s, host) = state(snap);
        let mut rt = Runtime::new(s, crate::view::window, (1000., 740.), Env::new(true, 1.));
        rt.frame(0.);
        let elements = rt.elements();
        let gauge = elements
            .iter()
            .find(|e| e.role == role && e.label.as_deref() == Some("Effort · 2048 tokens"))
            .unwrap();
        assert!(
            !elements
                .iter()
                .any(|e| e.text.as_deref().is_some_and(|t| t.contains("2048")))
        );
        if has_picker {
            let [x, y, w, h] = gauge.rect;
            rt.pointer_down(x + w / 2., y + h / 2.);
            rt.pointer_up(x + w / 2., y + h / 2.);
            rt.frame(0.);
            assert_eq!(
                host.try_recv().unwrap().command,
                crate::view::invoke("effort", "")
            );
        }
    }
}

#[test]
fn reply_toolbar_centers_the_note_and_keeps_voice_and_settings_apart() {
    use roomkit_tui::protocol::{BackgroundStatus, Choice, ModeState, ModelInfo};
    let mut snap = Snapshot::new("room", "Test", Actor::new("agent", "Llama"));
    snap.items
        .push(Item::Message(Message::new("first", "agent", "Hello")));
    for name in ["mode", "agents", "model", "effort", "voice"] {
        snap.commands.push(CommandSpec::new(name, name));
    }
    snap.mode = Some(ModeState::new(
        "mode",
        "ask",
        vec![Choice::new("ask", "Ask")],
    ));
    let mut model = ModelInfo::new("local", "Ornith-1.5-35B · Q8_0");
    model.effort = Some("2048 tokens".into());
    snap.model = Some(model);
    let (s, host) = state(snap);
    let mut rt = Runtime::new(s, crate::view::window, (1320., 740.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    for width in [1320., 1000., 700., 390.] {
        rt.set_viewport((width, 740.), 1.);
        for status in [
            None,
            Some(BackgroundStatus::new(
                "GPT-Live · speaking",
                "voice",
                "stop",
            )),
        ] {
            let call = if status.is_some() {
                "End voice"
            } else {
                "Start voice"
            };
            rt.state.apply(Event::BackgroundChanged {
                conversation: "room".into(),
                status,
            });
            rt.invalidate();
            rt.frame(0.);
            let elements = rt.elements();
            let bounds = |label: &str| {
                elements
                    .iter()
                    .find(|e| {
                        !e.exiting
                            && (e.label.as_deref() == Some(label)
                                || e.text.as_deref() == Some(label))
                    })
                    .unwrap_or_else(|| panic!("Missing {label}"))
                    .target
            };
            let wide = width >= 1000.;
            let left_labels: &[&str] = if wide {
                &[
                    "Mode · Ask",
                    "Agent · Llama",
                    "Model · Ornith-1.5-35B · Q8_0",
                    "Effort · 2048 tokens",
                ]
            } else if width == 700. {
                &["Mode · Ask", "Conversation settings"]
            } else {
                &["Conversation settings"]
            };
            let [note_x, note_y, note_w, note_h] = bounds("AI can make mistakes.");
            let mid = note_y + note_h / 2.;
            let mut end = 0.;
            for label in left_labels {
                let [x, y, w, h] = bounds(label);
                assert!(
                    x >= end && x + w < note_x && w > 0. && (mid - y - h / 2.).abs() < 2.,
                    "{width}: {label}"
                );
                end = x + w;
            }
            let [right, y, w, h] = bounds(call);
            let [send_x, _, send_w, _] = bounds("Send");
            assert!((right + w - (send_x + send_w)).abs() < 12.);
            assert!((bounds(left_labels[0])[0] + right + w - (2. * note_x + note_w)).abs() < 3.);
            assert!(note_x + note_w < bounds("Voice settings")[0] && (mid - y - h / 2.).abs() < 2.);
            assert!(
                !elements
                    .iter()
                    .any(|e| e.text.as_deref() == Some("effort 2048 tokens"))
            );
        }
    }
    // The compact settings button keeps the exact budget and the host's effort picker reachable.
    let (x, y) = rt.find("reply-settings").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
    let bounds = rt
        .elements()
        .into_iter()
        .find(|e| {
            !e.exiting && e.role == "button" && e.label.as_deref() == Some("Effort · 2048 tokens")
        })
        .unwrap()
        .rect;
    let (x, y) = (bounds[0] + bounds[2] / 2., bounds[1] + bounds[3] / 2.);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("effort", "")
    );
}

#[test]
fn voice_wave_animates_only_during_speech_and_respects_reduced_motion() {
    use roomkit_tui::protocol::BackgroundStatus;
    let mut snap = Snapshot::new("room", "Test", Actor::new("agent", "Agent"));
    snap.items
        .push(Item::Message(Message::new("first", "agent", "Hello")));
    snap.commands.push(CommandSpec::new("voice", "Voice"));
    let (s, _host) = state(snap);
    let mut rt = Runtime::new(s, crate::view::window, (760., 740.), Env::new(true, 1.));
    rt.set_system_reduced_motion(false);
    let change = |rt: &mut Runtime<State>, label: Option<&str>| {
        rt.state.apply(Event::BackgroundChanged {
            conversation: "room".into(),
            status: label.map(|v| BackgroundStatus::new(v, "voice", "stop")),
        });
        rt.invalidate();
        for _ in 0..50 {
            rt.frame(1. / 60.);
        }
    };
    let scales = |rt: &Runtime<State>| {
        let elements = rt.elements();
        let parent = elements
            .iter()
            .position(|e| e.key.as_deref() == Some("voice-wave") && !e.exiting)
            .unwrap();
        elements
            .iter()
            .filter(|e| e.parent == Some(parent))
            .map(|e| e.scale)
            .collect::<Vec<_>>()
    };
    for (label, moves) in [
        ("Mic · connecting", false),
        ("Mic › ", true),
        ("Mic · listening", false),
        ("GPT-Live · speaking", true),
    ] {
        change(&mut rt, Some(label));
        let before = scales(&rt);
        assert_eq!(before.len(), 5);
        for _ in 0..12 {
            rt.frame(1. / 60.);
        }
        assert_eq!(before != scales(&rt), moves, "{label}");
    }
    rt.set_system_reduced_motion(true);
    change(&mut rt, Some("Mic › live words"));
    let before = scales(&rt);
    for _ in 0..12 {
        rt.frame(1. / 60.);
    }
    assert_eq!(before, scales(&rt));
    change(&mut rt, None);
    assert!(rt.find("voice-wave").is_none());
}

#[test]
fn composer_identifies_each_staged_image_by_its_dimensions() {
    let mut snap = Snapshot::new("room", "Test", Actor::new("agent", "Agent"));
    snap.can_attach_images = true;
    let (mut s, _host) = state(snap);
    for (width, height) in [(60, 45), (160, 90)] {
        s.session
            .add_image(ImageUpload::png("pasted.png", "AA==", width, height))
            .unwrap();
    }
    let mut rt = Runtime::new(
        s,
        |s, _| crate::composer::input::with_choices(rune::col(), s, &s.kit),
        (460., 320.),
        Env::new(true, 1.),
    );
    rt.frame(0.);
    let labels: Vec<_> = rt.elements().into_iter().filter_map(|e| e.text).collect();
    for image in ["Image 1 · 60×45", "Image 2 · 160×90"] {
        assert!(labels.iter().any(|label| label == image));
    }
}

#[test]
fn editing_a_recalled_message_or_restoring_its_draft_never_runs_a_shell_command() {
    let mut snap = Snapshot::new("parent", "Test", Actor::new("agent", "Agent"));
    snap.local_actor = Some("me".into());
    snap.commands
        .push(CommandSpec::new("shell", "Run a command"));
    snap.input_actions
        .push(InputAction::new('!', "shell", "Run here"));
    snap.items
        .push(Item::Message(Message::new("old", "me", "!literal")));
    let (mut s, host) = state(snap.clone());
    s.session.recall_input(true);
    s.edit.replace_text(s.session.draft());
    s.edit.insert(" after resume");
    s.sync_input();
    assert!(s.session.input_action().is_none());
    s.apply(Event::Snapshot(Snapshot::new(
        "other",
        "Other",
        Actor::new("agent", "Agent"),
    )));
    s.apply(Event::Snapshot(snap));
    s.submit();
    assert!(
        matches!(host.try_recv().unwrap().command, Command::Submit { text, .. } if text == "!literal after resume")
    );
}

#[test]
fn opening_a_delegated_permission_keeps_it_pending_for_review() {
    let mut snap = Snapshot::new("parent", "Test", Actor::new("agent", "Agent"));
    snap.cycle_command = Some("tasks".into());
    snap.commands
        .push(CommandSpec::new("tasks", "Related tasks"));
    let (mut s, host) = state(snap);
    s.apply(Event::PermissionRequested {
        conversation: "parent".into(),
        permission: Permission::new("permit", "worker", "remote-run", "Write a note", "note.txt")
            .with_origin("child"),
    });
    s.armed = true;
    let mut rt = Runtime::new(
        s,
        |s, _| crate::cards::current(s, 1, &s.kit).unwrap(),
        (900., 650.),
        Env::new(true, 1.),
    );
    rt.frame(0.);
    let (x, y) = rt.find("open-permission-room").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
    assert!(
        matches!(host.try_recv().unwrap().command, Command::Invoke {name, arguments} if name == "tasks" && arguments == "open child")
    );
    assert_eq!(rt.state.session.permissions().len(), 1);
    assert!(host.try_recv().is_err());
}

#[test]
fn a_named_markdown_link_opens_and_copies_its_destination() {
    const URL: &str = "https://example.com/sign-in?request=sample";
    let clipboard = rune::clipboard::memory();
    let mut rt = Runtime::new(
        State::default(),
        |s, _| crate::view::markdown(s, &format!("[Open sign-in page](<{URL}>)"), &s.kit),
        (640., 240.),
        Env::new(true, 1.),
    );
    rt.use_clipboard(&clipboard);
    rt.frame(0.);
    let (x, y) = rt.find(URL).unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
    assert_eq!(rt.take_url_requests(), [URL]);
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.);
    rt.resolve_popup(Some("copy-link")).unwrap();
    rt.frame(0.);
    assert_eq!(clipboard.text().as_deref().map(String::as_str), Some(URL));
}

#[test]
fn downloads_appear_only_in_details_and_the_completed_card_can_be_dismissed() {
    use roomkit_tui::protocol::{
        BackgroundStatus, SidebarAction, SidebarContent, SidebarEntry, SidebarSection, SidebarSpec,
    };
    let mut snap = Snapshot::new("room", "Test", Actor::new("agent", "Agent"));
    snap.commands
        .push(CommandSpec::new("downloads", "Downloads"));
    snap.items
        .push(Item::Message(Message::new("1", "agent", "Hello")));
    let (mut s, host) = state(snap);
    s.details = Some(true);
    let section = |args| {
        SidebarSection::new(
            "Model downloads",
            SidebarContent::Entries {
                entries: vec![SidebarEntry::new("Example model")],
            },
        )
        .with_action(SidebarAction::new("downloads", args))
    };
    let sidebar = |args| Event::SidebarChanged {
        conversation: "room".into(),
        sidebar: Some(SidebarSpec::new("Session", vec![section(args)])),
    };
    s.apply(sidebar(""));
    s.apply(Event::BackgroundChanged {
        conversation: "room".into(),
        status: Some(BackgroundStatus::new("Mirai 90%", "downloads", "")),
    });
    let mut rt = Runtime::new(s, crate::view::window, (1320., 740.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Example model"))
    );
    assert!(
        !rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Mirai 90%")
                || e.label.as_deref() == Some("Dismiss completed downloads"))
    );
    rt.state.apply(sidebar("dismiss batch"));
    rt.invalidate();
    rt.frame(0.);
    let (x, y) = rt.find("dismiss-downloads").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("downloads", "dismiss batch")
    );
}

#[test]
fn a_truncated_reply_keeps_its_reason_in_the_desktop_status() {
    use roomkit_tui::protocol::{RunOutcome, RunStopReason};
    let (mut state, _host) = state(Snapshot::new(
        "room",
        "Review",
        Actor::new("agent", "Agent"),
    ));
    let room = "room".into();
    let run = "review".into();
    state.apply(Event::RunStarted {
        conversation: room,
        run,
        answers: None,
    });
    state.apply(Event::RunStopReason {
        conversation: "room".into(),
        run: "review".into(),
        reason: RunStopReason::TokenLimit,
    });
    state.apply(Event::RunFinished {
        conversation: "room".into(),
        run: "review".into(),
        outcome: RunOutcome::Failed,
    });
    state.apply(Event::Notice {
        error: false,
        conversation: "room".into(),
        text: "Settings saved".into(),
    });
    let mut rt = Runtime::new(
        state,
        crate::view::window,
        (1024., 740.),
        Env::new(true, 1.),
    );
    rt.frame(0.);
    assert!(rt.elements().iter().any(|e| {
        e.text
            .as_deref()
            .is_some_and(|t| t.starts_with("Response token limit reached"))
    }));
}

#[test]
fn spoken_fragments_share_one_message_and_both_speakers_use_the_body_font() {
    let mut snap = Snapshot::new("room", "Speech", Actor::new("agent", "Agent"));
    snap.local_actor = Some("me".into());
    for (id, actor, words) in [
        ("voice-input-call:1", "me", "[clear throat"),
        ("voice-input-call:2", "me", "] Salut, ça va bien"),
        ("voice-reply-call:3", "voice:gpt-live", "🔊 Mhm. Ok."),
        ("voice-reply-call:4", "voice:gpt-live", "🔊 C’est cool."),
        ("typed", "me", "Message au clavier"),
        ("voice-input-call:5", "me", "Autre tour"),
        ("voice-input-next:6", "me", "Nouvel appel"),
    ] {
        snap.items
            .push(Item::Message(Message::new(id, actor, words)));
    }
    let (s, _host) = state(snap);
    let mut rt = Runtime::new(s, crate::view::window, (1024., 740.), Env::new(true, 2.));
    rt.frame(0.);
    let elements = rt.elements();
    let size = |words: &str| {
        elements
            .iter()
            .find(|e| e.text.as_deref() == Some(words))
            .unwrap()
            .text_style
            .as_ref()
            .unwrap()
            .size
    };
    let normal = size("Mhm. Ok. C’est cool.");
    assert_eq!(normal, 15.);
    assert_eq!(size("[clear throat] Salut, ça va bien"), normal);
    assert_eq!(size("Autre tour"), normal);
    assert_eq!(size("Nouvel appel"), normal);
    assert_eq!(
        elements
            .iter()
            .filter(|e| e.text.as_deref().is_some_and(|t| t.ends_with(" · audio")))
            .count(),
        1
    );
}

#[test]
fn typed_messages_keep_the_same_size_as_spoken_messages_and_agent_replies() {
    let mut snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
    snap.local_actor = Some("me".into());
    snap.items
        .push(Item::Message(Message::new("mine", "me", "Saved message")));
    snap.items.push(Item::Message(Message::new(
        "theirs",
        "agent",
        "Agent response",
    )));
    snap.items.push(Item::Message(Message::new(
        "voice-input-call:1",
        "me",
        "Ah ouais",
    )));
    snap.items.push(Item::Message(Message::new(
        "voice-reply-call:2",
        "voice:gpt-live",
        "🔊 Avec plaisir.",
    )));
    let (mut s, _host) = state(snap);
    s.edit.replace_text("Draft message");
    let mut rt = Runtime::new(s, crate::view::window, (1024., 740.), Env::new(true, 2.));
    for width in [1024., 520.] {
        rt.set_viewport((width, 740.), 2.);
        rt.frame(0.);
        let elements = rt.elements();
        let style = |text: &str| {
            elements
                .iter()
                .find(|e| e.text.as_deref() == Some(text))
                .unwrap()
                .text_style
                .as_ref()
                .unwrap()
        };
        let draft = style("Draft message");
        assert_eq!(draft.line_height, 18.);
        let size = style("Avec plaisir.").size;
        for words in [
            "Saved message",
            "Draft message",
            "Agent response",
            "Ah ouais",
        ] {
            assert_eq!(style(words).size, size, "{words} at width {width}");
        }
    }
}

#[test]
fn native_window_buttons_fit_inside_the_rail_above_the_logo() {
    let snap = Snapshot::new("room", "Test", Actor::new("agent", "Agent"));
    let (mut s, _host) = state(snap);
    s.brand = Some(crate::theme::Brand::load(
        &rune::ImageCache::new(std::sync::Arc::new(|| {})),
        false,
    ));
    let mut rt = Runtime::new(s, crate::view::window, (1024., 740.), Env::new(true, 2.));
    for width in [1024., 650.] {
        rt.set_viewport((width, 740.), 2.);
        let mut header = |inset| {
            rt.set_titlebar_inset(inset);
            rt.frame(0.);
            let elements = rt.elements();
            let logo = elements
                .iter()
                .find(|e| e.role == "img" && e.label.as_deref() == Some("RoomKit"))
                .unwrap();
            let next = elements
                .iter()
                .find(|e| {
                    if width >= 760. {
                        e.text.as_deref() == Some("Workspace")
                    } else {
                        e.role == "button" && e.label.as_deref() == Some("Commands")
                    }
                })
                .unwrap();
            (
                logo.target,
                next.target,
                elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some("navigation-rail") && !e.exiting)
                    .unwrap()
                    .target,
            )
        };
        let (plain, nav, normal_rail) = header(0.);
        let (with_controls, after, rail) = header(70.);
        assert_eq!(with_controls[1], plain[1] + 16.);
        assert_eq!(nav[1], after[1]);
        assert!(with_controls[1] + with_controls[3] < after[1]);
        if width >= 760. {
            assert_eq!(with_controls[0], after[0] + 12.);
            assert_eq!(normal_rail, rail);
        } else {
            assert_eq!(normal_rail[2], 60.);
            assert_eq!(rail[2], 78.);
            assert!((with_controls[0] + with_controls[2] / 2. - rail[2] / 2.).abs() <= 1.);
        }
    }
}

fn press_label(rt: &mut Runtime<State>, label: &str) {
    press_role(rt, "button", label);
}

fn press_role(rt: &mut Runtime<State>, role: &str, label: &str) {
    let element = rt
        .elements()
        .into_iter()
        .find(|e| e.role == role && e.label.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("Missing {role} {label}"));
    let [left, top, width, height] = element.target;
    let (x, y) = (left + width / 2., top + height / 2.);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
}

#[test]
fn deletion_names_the_conversation_and_confirms_the_selected_duplicate() {
    use roomkit_tui::protocol::Choice;
    use std::sync::mpsc;

    let mut snap = Snapshot::new("current", "Project", Actor::new("agent", "Agent"));
    snap.commands.push(CommandSpec::new("resume", "Resume"));
    let (mut s, _host) = state(snap.clone());
    let mut history = crate::history::History::new(Box::new(|_| {
        let (tx, rx) = mpsc::channel();
        tx.send(Ok(vec![
            Choice::new("session-a", "New session").with_description("First copy"),
            Choice::new("session-b", "New session").with_description("Second copy"),
        ]))
        .unwrap();
        rx
    }));
    history.poll(Some(&snap));
    s.history = Some(history);
    s.page = super::Page::History;
    s.history_filter.replace_text("Second");
    let (deleted, received) = mpsc::channel();
    s.prepare_removal = Some(Box::new(move |id| {
        let id = id.to_owned();
        let deleted = deleted.clone();
        let (done, result) = mpsc::channel();
        (
            Box::new(move || {
                deleted.send(id).unwrap();
                done.send(Ok(())).unwrap();
            }),
            result,
        )
    }));
    let mut rt = Runtime::new(s, crate::view::window, (1000., 740.), Env::new(true, 1.));
    rt.frame(0.);
    press_label(&mut rt, "Delete New session");
    let elements = rt.elements();
    assert!(elements.iter().any(|e| e.text.as_deref()
        == Some("“New session” and its local message history will be permanently deleted.")));
    assert!(
        !elements
            .iter()
            .any(|e| e.text.as_ref().is_some_and(|t| t.contains("session-b")))
    );
    press_label(&mut rt, "Delete permanently");
    assert_eq!(received.try_recv().unwrap(), "session-b");
    crate::removal::poll(&mut rt.state);
    assert!(rt.state.page == super::Page::History);
    assert_eq!(rt.state.history_filter.text, "Second");
}

#[test]
fn deleting_the_active_conversation_keeps_the_history_and_hides_the_empty_replacement() {
    use roomkit_tui::protocol::Choice;
    use std::sync::mpsc;

    let mut snap = Snapshot::new("current", "My project", Actor::new("agent", "Agent"));
    snap.commands.push(CommandSpec::new("resume", "Resume"));
    snap.commands.push(CommandSpec::new("new", "New"));
    let (mut s, host) = state(snap.clone());
    let mut history = crate::history::History::new(Box::new(|room| {
        let (tx, rx) = mpsc::channel();
        tx.send(Ok(vec![Choice::new(
            room,
            if room == "current" {
                "My project"
            } else {
                "New draft"
            },
        )]))
        .unwrap();
        rx
    }));
    history.poll(Some(&snap));
    s.history = Some(history);
    s.page = super::Page::History;
    s.history_filter.replace_text("project");
    s.prepare_removal = Some(Box::new(|_| {
        let (tx, result) = mpsc::channel();
        (Box::new(move || tx.send(Ok(())).unwrap()), result)
    }));
    let mut rt = Runtime::new(s, crate::view::window, (1000., 740.), Env::new(true, 1.));
    rt.frame(0.);
    press_label(&mut rt, "Delete My project");
    press_label(&mut rt, "Delete permanently");
    let request = host.try_recv().unwrap();
    assert!(
        matches!(request.command, Command::Invoke { name, arguments } if name == "new" && arguments == "fresh")
    );
    rt.state.apply(Event::Reply {
        request: request.id,
        error: None,
    });
    snap.conversation = "replacement".into();
    snap.title = "New draft".into();
    rt.state.apply(Event::Snapshot(snap.clone()));
    crate::removal::poll(&mut rt.state);
    let history = rt.state.history.as_mut().unwrap();
    history.poll(Some(&snap));
    history.poll(Some(&snap));
    assert!(rt.state.page == super::Page::History);
    assert_eq!(rt.state.history_filter.text, "project");
    rt.state.history_filter.replace_text("");
    rt.invalidate();
    rt.frame(0.);
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("No conversations yet"))
    );
    rt.state.apply(Event::Item {
        conversation: snap.conversation.clone(),
        item: Item::Message(Message::new("first", "agent", "Hello")),
    });
    rt.invalidate();
    rt.frame(0.);
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.label.as_deref() == Some("New draft"))
    );
}

#[test]
fn history_groups_by_local_activity_and_searches_the_date_and_preview() {
    use jiff::{Zoned, civil::Date, tz::TimeZone};
    use roomkit_tui::protocol::Choice;

    let snap = {
        let mut snap = Snapshot::new("active", "Current work", Actor::new("agent", "Agent"));
        snap.commands.push(CommandSpec::new("resume", "Resume"));
        snap
    };
    let (mut s, _) = state(snap.clone());
    s.page = super::Page::History;
    let today = Zoned::now().date();
    let yesterday = today.yesterday().unwrap();
    let local_time = |day: Date, hour| {
        day.at(hour, 15, 0, 0)
            .to_zoned(TimeZone::system())
            .unwrap()
            .timestamp()
            .as_millisecond()
    };
    let mut recent = Choice::new("active", "Current work").with_description("Review the changes");
    recent.last_activity_ms = Some(local_time(today, 10));
    let mut older = Choice::new("second", "Current work").with_description("Read the logs");
    older.last_activity_ms = Some(local_time(yesterday, 9));
    let mut history = crate::history::History::new(Box::new(move |_| {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Ok(vec![
            Choice::new("legacy", "Old record"),
            older.clone(),
            recent.clone(),
        ]))
        .unwrap();
        rx
    }));
    history.poll(Some(&snap));
    s.history = Some(history);
    let mut rt = Runtime::new(s, crate::view::window, (720., 700.), Env::new(true, 1.));
    rt.frame(0.);
    let positions = |rt: &Runtime<State>, values: &[&str]| {
        values
            .iter()
            .map(|text| {
                rt.elements()
                    .into_iter()
                    .find(|e| e.text.as_deref() == Some(text))
                    .unwrap()
                    .target[1]
            })
            .collect::<Vec<_>>()
    };
    let order = positions(
        &rt,
        &[
            "Today",
            "10:15",
            "Yesterday",
            "09:15",
            "Date unavailable",
            "Old record",
        ],
    );
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Current"))
    );
    for query in ["Read the logs".to_owned(), yesterday.to_string()] {
        rt.state.history_filter.replace_text(&query);
        rt.invalidate();
        rt.frame(0.);
        assert!(rt.find("history-second").is_some());
        assert!(rt.find("history-active").is_none());
        assert!(rt.find("history-legacy").is_none());
    }
}

#[test]
fn host_labels_word_the_conversation_list_voice_and_refusals() {
    use jiff::{Zoned, civil::Date, tz::TimeZone};
    use roomkit_tui::protocol::Choice;

    let snap = {
        let mut snap = Snapshot::new("active", "Current work", Actor::new("agent", "Agent"));
        snap.commands.push(CommandSpec::new("resume", "Resume"));
        snap.commands.push(CommandSpec::new("voice", "Voice"));
        snap
    };
    let (mut s, _) = state(snap.clone());
    s.labels = crate::InterfaceLabels {
        voice: crate::VoiceLabels {
            start: "Démarrer la voix",
            ..Default::default()
        },
        history: crate::HistoryListLabels {
            today: "Aujourd’hui",
            months: [
                "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.",
                "nov.", "déc.",
            ],
            other_year: |day, month, year| format!("{day} {month} {year}"),
            untitled: "Sans titre",
            ..Default::default()
        },
        composer: crate::ComposerLabels {
            session_error: |error| {
                matches!(error, roomkit_tui::SessionError::EmptyMessage)
                    .then(|| "Écrivez un message".to_owned())
            },
            ..Default::default()
        },
        ..Default::default()
    };
    s.page = super::Page::History;
    let at = |day: Date| {
        day.at(10, 15, 0, 0)
            .to_zoned(TimeZone::system())
            .unwrap()
            .timestamp()
            .as_millisecond()
    };
    let mut recent = Choice::new("active", "Current work");
    recent.last_activity_ms = Some(at(Zoned::now().date()));
    let mut old = Choice::new("old", "old");
    old.last_activity_ms = Some(at(Date::new(2020, 3, 5).unwrap()));
    let mut history = crate::history::History::new(Box::new(move |_| {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Ok(vec![old.clone(), recent.clone()])).unwrap();
        rx
    }));
    history.poll(Some(&snap));
    s.history = Some(history);
    let mut rt = Runtime::new(s, crate::view::window, (720., 700.), Env::new(true, 1.));
    rt.frame(0.);
    let shown = |rt: &Runtime<State>, value: &str| {
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some(value) || e.label.as_deref() == Some(value))
    };
    for text in ["Aujourd’hui", "5 mars 2020", "Sans titre"] {
        assert!(shown(&rt, text), "{text}");
    }
    rt.state.page = super::Page::Conversation;
    rt.invalidate();
    rt.frame(0.);
    assert!(shown(&rt, "Démarrer la voix"));
    rt.state.submit();
    assert_eq!(rt.state.session.error(), Some("Écrivez un message"));
}

#[test]
fn sidebar_modes_keep_history_reachable_and_hover_keeps_the_conversation_in_place() {
    let mut snap = Snapshot::new("room", "Project", Actor::new("agent", "Agent"));
    snap.commands.push(CommandSpec::new("resume", "Resume"));
    let (mut s, _host) = state(snap);
    s.history = Some(crate::history::History::new(Box::new(|_| {
        std::sync::mpsc::channel().1
    })));
    let mut rt = Runtime::new(s, crate::view::window, (1240., 740.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.set_titlebar_inset(70.);
    rt.frame(0.);
    let choose = |rt: &mut Runtime<State>, option: &str| {
        press_label(rt, "Settings");
        press_role(rt, "menuitem", "Sidebar layout");
        for _ in 0..3 {
            rt.frame(1. / 60.);
        }
        press_role(rt, "menuitemcheckbox", option);
    };
    let rail_x = |rt: &Runtime<State>| rt.find("navigation-rail").unwrap().0;
    assert!(rail_x(&rt) > 100.);
    choose(&mut rt, "Icons only");
    rt.pointer_move(24., 135.);
    rt.frame(0.);
    assert_eq!(rail_x(&rt), 39.);
    press_label(&mut rt, "Conversations");
    assert!(rt.find("history-search").is_some());
    press_label(&mut rt, "Conversations");
    for width in [1240., 620.] {
        rt.set_viewport((width, 740.), 1.);
        rt.frame(0.);
        choose(&mut rt, "Expand on hover");
        rt.pointer_move(550., 460.);
        rt.frame(0.);
        assert_eq!(rail_x(&rt), 39.);
        let composer = rt.find("composer").unwrap();
        rt.pointer_move(25., 135.);
        rt.frame(0.);
        assert!(rail_x(&rt) > 100.);
        rt.pointer_move(209., 250.);
        rt.frame(0.);
        assert!(rail_x(&rt) > 100.);
        assert_eq!(rt.find("composer"), Some(composer));
        rt.pointer_move(550., 460.);
        rt.frame(0.);
        assert!(rail_x(&rt) < 40.);
        choose(&mut rt, "Fit to window");
        assert_eq!(rail_x(&rt) < 40., width < 760.);
    }
}

#[test]
fn block_buttons_copy_only_their_own_source() {
    let mut snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
    let source = "Run these first.\n\n```sh\nprintf 'héllo'\n  echo done\n```\n\n```rust\nfn f() {\n    run();\n}\n```\n\n```diff\n-old\n+new\n```";
    snap.items
        .push(Item::Message(Message::new("reply", "agent", source)));
    let (s, _host) = state(snap);
    let mut rt = Runtime::new(s, crate::view::window, (880., 840.), Env::new(true, 2.));
    let clipboard = rune::clipboard::memory();
    rt.use_clipboard(&clipboard);
    rt.frame(0.);
    for (label, expected) in [
        ("Copy command", "printf 'héllo'\n  echo done"),
        ("Copy code", "fn f() {\n    run();\n}"),
        ("Copy patch", "-old\n+new"),
    ] {
        press_label(&mut rt, label);
        let copied = clipboard.text().expect("clipboard write");
        assert_eq!(copied.trim_end_matches('\n'), expected);
        rt.frame(0.);
        assert!(rt.state.copied_until.is_some());
    }
}

#[test]
fn a_long_streaming_table_tracks_the_bottom_until_the_reader_scrolls_up() {
    let mut snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
    snap.active_run = Some("run".into());
    let (s, _host) = state(snap);
    let mut rt = Runtime::new(s, crate::view::window, (1040., 720.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let append = |rt: &mut Runtime<State>, text: String| {
        rt.state.apply(Event::TextDelta {
            conversation: "room".into(),
            actor: "agent".into(),
            message: "draft".into(),
            run: "run".into(),
            text,
        });
        rt.invalidate();
        rt.frame(0.);
        rt.frame(0.5);
    };
    let mounted = |rt: &Runtime<State>, value: &str| {
        rt.elements()
            .iter()
            .any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.contains(value)))
    };
    let mut table = String::from("| Item | Count |\n| --- | --- |\n");
    for i in 0..180 {
        table.push_str(&format!("| entry-{i:03} | {i} |\n"));
    }
    append(&mut rt, table);
    assert!(mounted(&rt, "entry-179"));
    assert!(!mounted(&rt, "entry-000"));
    append(&mut rt, "| entry-180 | 180 |\n".into());
    assert!(mounted(&rt, "entry-180"));
    rt.update(|_, tx| tx.scroll_to_instant("timeline-room", 0., 0.));
    rt.frame(0.);
    rt.frame(0.5);
    append(&mut rt, "| entry-181 | 181 |\n".into());
    assert!(mounted(&rt, "entry-000"));
    assert!(!mounted(&rt, "entry-181"));
    let (x, y) = rt.find("back-to-bottom").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
    rt.frame(0.5);
    assert!(mounted(&rt, "entry-181"));
}

#[test]
fn a_long_streaming_reply_updates_its_copy_button_and_settles_its_markdown() {
    let mut snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
    snap.active_run = Some("run".into());
    snap.items
        .push(Item::Message(Message::new("old", "agent", "**Earlier")));
    let (s, _host) = state(snap);
    let mut rt = Runtime::new(
        s,
        |s, _| {
            rune::col()
                .w_full()
                .h_full()
                .scroll(rune::ScrollSpec { stick_bottom: true })
                .child(
                    crate::transcript::transcript(
                        s,
                        s.session.snapshot().unwrap(),
                        &s.kit,
                        "timeline-room",
                    )
                    .0
                    .w_full(),
                )
        },
        (700., 2200.),
        Env::new(true, 1.),
    );
    let clipboard = rune::clipboard::memory();
    rt.use_clipboard(&clipboard);
    let delta = |text: &str| Event::TextDelta {
        conversation: "room".into(),
        actor: "agent".into(),
        message: "draft".into(),
        run: "run".into(),
        text: text.into(),
    };
    let has_text = |rt: &Runtime<State>, value: &str| {
        rt.elements().iter().any(|e| {
            !e.exiting
                && e.text
                    .as_ref()
                    .is_some_and(|t| t.trim_matches(['\u{2066}', '\u{2069}']) == value)
        })
    };
    let prefix = (0..35)
        .map(|i| format!("Paragraph {i}\n\n"))
        .collect::<String>();
    let source = format!("{prefix}```sh\necho one");
    rt.state.apply(delta(&source));
    rt.frame(0.);
    press_label(&mut rt, "Copy command");
    assert_eq!(clipboard.text().unwrap().trim_end(), "echo one");

    let tail = " two\n```\n\n**Latest";
    rt.state.apply(delta(tail));
    rt.invalidate();
    rt.frame(0.);
    press_label(&mut rt, "Copy command");
    assert_eq!(clipboard.text().unwrap().trim_end(), "echo one two");
    assert!(has_text(&rt, "**Earlier"));
    assert!(has_text(&rt, "Latest"));

    rt.state.apply(Event::MessageFinalized {
        conversation: "room".into(),
        draft: "draft".into(),
        message: Message::new("stored", "agent", source + tail),
    });
    rt.invalidate();
    rt.frame(0.);
    assert!(has_text(&rt, "**Latest"));
}

#[test]
fn a_shell_call_copies_the_command_without_the_display_prefix_or_output() {
    use roomkit_tui::protocol::{ToolCall, ToolState};
    let mut snap = Snapshot::new("room", "Test", Actor::new("agent", "Agent"));
    let mut call = ToolCall::new("call", "shell", Default::default(), ToolState::Succeeded);
    call.arguments["command"] = "ls -a\necho \"$PWD\"".into();
    call.text = "Result".into();
    snap.items.push(Item::Tool {
        actor: "agent".into(),
        run: "run".into(),
        call,
    });
    let (s, _host) = state(snap);
    let mut rt = Runtime::new(s, crate::view::window, (820., 740.), Env::new(true, 1.));
    let clipboard = rune::clipboard::memory();
    rt.use_clipboard(&clipboard);
    rt.frame(0.);
    press_label(&mut rt, "Copy command");
    assert_eq!(clipboard.text().unwrap().as_str(), "ls -a\necho \"$PWD\"");
}

#[test]
fn agent_cards_edit_activate_and_remove_directly_at_both_widths() {
    use crate::ChoiceRole;
    use roomkit_tui::protocol::Choice;
    let mut snap = Snapshot::new("room", "Project", Actor::new("agent", "Agent"));
    snap.commands.push(CommandSpec::new("agents", "Agents"));
    for width in [620., 1240.] {
        let (mut s, host) = state(snap.clone());
        s.choice_roles = Some(|_, value, _| {
            if value == "create" {
                ChoiceRole::Create
            } else {
                ChoiceRole::Configured {
                    active: value == "current",
                }
            }
        });
        s.profile_editor = Some(|_, value| (value == "profile-42").then(|| "edit-42".into()));
        s.profile_actions = Some(|_, _| {
            vec![
                crate::ProfileAction::Activate("activate-42".into()),
                crate::ProfileAction::Remove("delete-42".into()),
            ]
        });
        s.apply(Event::Choices {
            conversation: "room".into(),
            command: "agents".into(),
            title: "Agents".into(),
            choices: vec![
                Choice::new("create", "Add agent"),
                Choice::new("current", "● Code").with_description("Default agent"),
                Choice::new("profile-42", "Reviewer"),
            ],
        });
        let mut rt = Runtime::new(s, crate::view::window, (width, 740.), Env::new(true, 2.));
        rt.frame(0.);
        assert!(rt.elements().iter().any(|e| e.role == "button"
            && e.label.as_deref() == Some("Code")
            && e.description.as_deref() == Some("In use. Default agent")));
        assert!(
            !rt.elements()
                .iter()
                .any(|e| e.label.as_deref() == Some("More actions for Reviewer"))
        );
        for (label, command) in [
            ("Reviewer", "edit-42"),
            ("Activate Reviewer", "activate-42"),
            ("Delete Reviewer", "delete-42"),
        ] {
            press_label(&mut rt, label);
            assert_eq!(
                host.try_recv().unwrap().command,
                crate::view::invoke("agents", command)
            );
        }
    }
}

#[test]
fn grouped_provider_fields_keep_credentials_masked_and_submit_extensions() {
    use roomkit_tui::protocol::{FieldKind, FormField, FormSpec};
    let mut snap = Snapshot::new("room", "Project", Actor::new("agent", "Agent"));
    snap.commands
        .push(CommandSpec::new("providers", "Providers"));
    for width in [520., 1240.] {
        let (mut s, host) = state(snap.clone());
        let form = FormSpec::new(
            "provider",
            "providers",
            "Provider connection",
            vec![
                FormField::new("id", "ID", FieldKind::Text).with_value("legacy-id"),
                FormField::new("label", "Name", FieldKind::Text).with_value("Local connection"),
                FormField::new("key", "API key", FieldKind::Secret).with_value("fixture-secret"),
                FormField::new("url", "API base URL", FieldKind::Text),
                FormField::new("extra", "Custom field", FieldKind::Text).with_value("custom value"),
            ],
        );
        s.apply(Event::Form {
            conversation: "room".into(),
            form,
        });
        let mut rt = Runtime::new(s, crate::view::window, (width, 840.), Env::new(true, 1.));
        rt.frame(0.);
        for section in ["Identity", "Connection", "Credentials", "Settings"] {
            assert!(
                rt.elements()
                    .iter()
                    .any(|e| e.text.as_deref() == Some(section))
            );
        }
        assert!(!rt.elements().iter().any(|e| matches!(
            e.text.as_deref(),
            Some("fixture-secret" | "ID" | "legacy-id")
        )));
        press_label(&mut rt, "Save");
        let Command::SubmitForm { values, .. } = host.try_recv().unwrap().command else {
            panic!("expected provider form")
        };
        assert_eq!(values.get("key"), Some(""));
        assert_eq!(values.get("extra"), Some("custom value"));
        assert_eq!(values.get("id"), Some("legacy-id"));
    }
}

#[test]
fn the_version_opens_updates_from_the_bottom_of_scrolled_details() {
    use roomkit_tui::protocol::{
        SidebarAction, SidebarContent, SidebarEntry, SidebarSection, SidebarSpec,
    };

    let mut snap = Snapshot::new("room", "Project", Actor::new("a", "Agent"));
    snap.commands.push(CommandSpec::new("update", "Updates"));
    let (mut s, host) = state(snap);
    s.details = Some(true);
    let tasks = SidebarSection::new(
        "Tasks",
        SidebarContent::Entries {
            entries: (0..50)
                .map(|i| SidebarEntry::new(format!("Task {i}")))
                .collect(),
        },
    );
    let version = SidebarSection::new("v1.2.3", SidebarContent::Entries { entries: vec![] })
        .with_action(SidebarAction::new("update", ""));
    s.apply(Event::SidebarChanged {
        conversation: "room".into(),
        sidebar: Some(SidebarSpec::new("Session", vec![tasks, version])),
    });
    let mut rt = Runtime::new(s, crate::view::window, (620., 680.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let point = rt.find("application-version").unwrap();
    assert!(
        (630.0..680.0).contains(&point.1),
        "version at {point:?}, scroll at {:?}",
        rt.find("details-scroll-room")
    );
    let (x, y) = rt.find("details-scroll-room").unwrap();
    rt.wheel(x, y, -10_000.);
    for _ in 0..60 {
        rt.frame(1. / 60.);
    }
    assert_eq!(rt.scroll_at_bottom("details-scroll-room"), Some(true));
    assert_eq!(rt.find("application-version"), Some(point));
    press_label(&mut rt, "v1.2.3");
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("update", "")
    );
}

#[test]
fn task_actions_survive_refresh_and_leave_compact_details_for_the_room() {
    use roomkit_tui::protocol::{
        Choice, PanelSpec, SidebarAction, SidebarContent, SidebarEntry, SidebarSection, SidebarSpec,
    };
    for width in [620., 1240.] {
        let mut snap = Snapshot::new("root", "Project", Actor::new("agent", "Agent"));
        snap.commands.push(CommandSpec::new("tasks", "Tasks"));
        snap.commands.push(CommandSpec::new("back", "Back"));
        let (mut s, host) = state(snap.clone());
        s.task_rooms = true;
        s.details = Some(true);
        let sidebar = |room: &str, entry: SidebarEntry| Event::SidebarChanged {
            conversation: room.into(),
            sidebar: Some(SidebarSpec::new(
                "Session",
                vec![SidebarSection::new(
                    "Tasks",
                    SidebarContent::Entries {
                        entries: vec![entry],
                    },
                )],
            )),
        };
        let entry = |seconds| {
            SidebarEntry::new("Review the diff")
                .with_action(SidebarAction::new("tasks", "task-a"))
                .with_detail(format!("running {seconds} s · mac-worker"))
        };
        s.apply(sidebar("root", entry(8)));
        let mut rt = Runtime::new(s, crate::view::window, (width, 680.), Env::new(true, 1.));
        rt.set_system_reduced_motion(true);
        rt.frame(0.);
        let (x, y) = rt.find("task-room-task-a").unwrap();
        rt.pointer_down(x, y);
        rt.state.apply(sidebar("root", entry(12)));
        rt.invalidate();
        rt.frame(0.);
        rt.pointer_up(x, y);
        rt.frame(0.);
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("tasks", "task-a")
        );
        assert_eq!(rt.state.details, None);
        snap.conversation = "worker".into();
        rt.state.apply(Event::Snapshot(snap));
        rt.state.apply(sidebar(
            "worker",
            SidebarEntry::new("Back to conversation").with_action(SidebarAction::new("back", "")),
        ));
        rt.invalidate();
        rt.frame(0.);
        press_label(&mut rt, "Back to conversation");
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("back", "")
        );
        let panel = |stamp| {
            PanelSpec::new(
                "overview",
                "tasks",
                "Tasks · this conversation",
                "40 active · 0 finished",
            )
            .with_actions(
                (0..40)
                    .map(|n| {
                        Choice::new(format!("overview:open:{n}"), format!("Task {n}"))
                            .with_description(format!("running {stamp} s · worker"))
                    })
                    .collect(),
            )
            .with_dismiss("overview:dismiss")
        };
        rt.state.apply(Event::Panel {
            conversation: "worker".into(),
            panel: panel(9),
        });
        rt.invalidate();
        rt.frame(0.);
        let (left, top) = rt.find("tasks-overview").unwrap();
        rt.wheel(left, top, -10_000.);
        for _ in 0..60 {
            rt.frame(1. / 60.);
        }
        let last = "task-action-overview:open:39";
        let point = rt.find(last).unwrap();
        assert_eq!(rt.scroll_at_bottom("tasks-overview"), Some(true));
        rt.pointer_down(point.0, point.1);
        rt.state.apply(Event::PanelUpdated {
            conversation: "worker".into(),
            panel: panel(10),
        });
        rt.invalidate();
        rt.frame(0.);
        assert_eq!(rt.find(last), Some(point));
        rt.pointer_up(point.0, point.1);
        rt.frame(0.);
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("tasks", "overview:open:39")
        );
    }
}

#[test]
fn reasoning_stays_at_the_transcript_margin_when_streaming_folded_and_expanded() {
    use roomkit_tui::protocol::{ToolCall, ToolState};

    for width in [540., 1440.] {
        let mut snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
        snap.items.push(Item::Message(Message::new(
            "intro",
            "agent",
            "Checking files.",
        )));
        let (mut s, _host) = state(snap);
        s.apply(Event::RunStarted {
            conversation: "room".into(),
            run: "turn".into(),
            answers: None,
        });
        s.apply(Event::ThinkingDelta {
            conversation: "room".into(),
            actor: "agent".into(),
            run: "turn".into(),
            text: "Checking the file list.".into(),
        });
        let mut rt = Runtime::new(s, crate::view::window, (width, 740.), Env::new(true, 1.));
        rt.set_system_reduced_motion(true);
        rt.frame(0.);
        let check = |rt: &Runtime<State>, prefix: &str, show_text| {
            let nodes = rt.elements();
            let message = nodes
                .iter()
                .find(|e| e.key.as_deref() == Some("msg-agent-intro"))
                .unwrap();
            let button = nodes
                .iter()
                .find(|e| {
                    e.role == "button" && e.label.as_deref().is_some_and(|l| l.starts_with(prefix))
                })
                .unwrap();
            assert!((button.rect[0] - message.rect[0]).abs() < 1.);
            assert!(
                button.rect[2] < message.rect[2] / 2.,
                "Button spans the transcript: {:?}",
                button.rect
            );
            assert_eq!(
                nodes
                    .iter()
                    .any(|e| !e.exiting && e.text.as_deref() == Some("Checking the file list.")),
                show_text
            );
            button.label.clone().unwrap()
        };
        check(&rt, "Thinking", true);
        rt.state.apply(Event::Item {
            conversation: "room".into(),
            item: Item::Tool {
                actor: "agent".into(),
                run: "turn".into(),
                call: ToolCall::new("read", "read", Default::default(), ToolState::Succeeded),
            },
        });
        rt.invalidate();
        rt.frame(0.);
        let label = check(&rt, "Thought for", false);
        press_label(&mut rt, &label);
        check(&rt, "Thought for", true);
    }
}

#[test]
fn activity_waits_for_observed_output_and_tool_execution() {
    use roomkit_tui::protocol::{ToolCall, ToolState};

    let (mut s, _host) = state(Snapshot::new(
        "room",
        "Review",
        Actor::new("agent", "Agent"),
    ));
    s.apply(Event::RunStarted {
        conversation: "room".into(),
        run: "turn".into(),
        answers: None,
    });
    let mut rt = Runtime::new(s, crate::view::window, (1024., 740.), Env::new(true, 1.));
    let check = |rt: &mut Runtime<State>, expected: &str| {
        rt.invalidate();
        rt.frame(0.);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref().is_some_and(|s| s.starts_with(expected))),
            "{expected}"
        );
    };
    check(&mut rt, "Waiting for the agent");
    rt.state.apply(Event::ThinkingDelta {
        conversation: "room".into(),
        actor: "agent".into(),
        run: "turn".into(),
        text: "Checking".into(),
    });
    check(&mut rt, "Receiving reasoning");
    for (state, label) in [
        (ToolState::Pending, "Waiting to run read"),
        (ToolState::Running, "Running read"),
        (ToolState::Succeeded, "Waiting for the agent"),
    ] {
        rt.state.apply(Event::Item {
            conversation: "room".into(),
            item: Item::Tool {
                actor: "agent".into(),
                run: "turn".into(),
                call: ToolCall::new("first", "read", Default::default(), state),
            },
        });
        check(&mut rt, label);
    }
    rt.state.apply(Event::TextDelta {
        conversation: "room".into(),
        actor: "agent".into(),
        run: "turn".into(),
        message: "draft".into(),
        text: "Done".into(),
    });
    check(&mut rt, "Receiving a response");
}

#[test]
fn error_banner_reserves_space_and_dismisses_without_leaving_the_conversation() {
    let mut snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
    snap.items.push(Item::Message(Message::new(
        "last",
        "agent",
        "Earlier reply",
    )));
    for width in [530., 1300.] {
        let (mut state, host) = state(snap.clone());
        state.edit.replace_text("Unsent draft");
        let mut rt = Runtime::new(
            state,
            crate::view::window,
            (width, 560.),
            Env::new(true, 1.),
        );
        rt.set_system_reduced_motion(true);
        rt.frame(0.);
        let composer_path = |rt: &Runtime<State>| {
            rt.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("composer") && !e.exiting)
                .unwrap()
                .path
        };
        let original = composer_path(&rt);
        rt.state.apply(Event::Notice {
            conversation: "room".into(),
            text: format!("Model unavailable. {} /model", "word ".repeat(120)),
            error: true,
        });
        rt.invalidate();
        rt.frame(0.);
        assert_eq!(composer_path(&rt), original);
        let elements = rt.elements();
        let banner = elements
            .iter()
            .find(|e| e.role == "alert")
            .expect("error box")
            .rect;
        let reply = elements
            .iter()
            .find(|e| e.text.as_deref() == Some("Earlier reply"))
            .expect("transcript")
            .rect;
        assert!(
            banner[3] > 20. && banner[1] + banner[3] <= reply[1] + 1.,
            "{banner:?} {reply:?}"
        );
        let (x, y) = rt.find("dismiss-notification").expect("close button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.);
        assert!(rt.find("dismiss-notification").is_none());
        assert_eq!(composer_path(&rt), original);
        assert_eq!(rt.state.edit.text, "Unsent draft");
        assert!(host.try_recv().is_err());
    }
}

#[test]
fn auxiliary_navigation_can_be_hidden_independently_of_history_and_slash_commands() {
    let mut snap = Snapshot::new("room", "Test", Actor::new("agent", "Agent"));
    for name in ["resume", "new", "rename"] {
        snap.commands.push(CommandSpec::new(name, name));
    }
    let (mut s, _host) = state(snap.clone());
    s.history = Some(crate::history::History::new(Box::new(|_| {
        std::sync::mpsc::channel().1
    })));
    let mut rt = Runtime::new(s, crate::view::window, (620., 720.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    for (commands, settings, details) in [
        (true, true, true),
        (false, true, false),
        (true, false, true),
        (false, false, false),
    ] {
        rt.state.presentation.navigation = crate::NavigationOptions {
            commands,
            settings,
            details,
        };
        rt.invalidate();
        rt.frame(0.);
        let visible = |label: &str| {
            rt.elements()
                .iter()
                .any(|e| !e.exiting && e.role == "button" && e.label.as_deref() == Some(label))
        };
        assert_eq!(visible("Commands"), commands);
        assert_eq!(visible("Settings"), settings);
        assert_eq!(visible("Details"), details);
        assert!(visible("Conversations") && visible("New conversation"));
    }
    press_label(&mut rt, "Conversations");
    assert!(rt.find("history-search").is_some());
    press_label(&mut rt, "Back to conversation");
    snap.items
        .push(Item::Message(Message::new("1", "agent", "Hi")));
    rt.state.apply(Event::Snapshot(snap));
    rt.invalidate();
    rt.frame(0.);
    assert!(rt.find("reply-settings").is_none());
    assert!(rt.find("composer").is_some());
}

#[test]
fn a_host_welcome_keeps_the_editor_and_defers_to_required_setup() {
    let mut snap = Snapshot::new("room", "Test", Actor::new("agent", "Agent"));
    let (mut s, host) = state(snap.clone());
    s.presentation.welcome = Some(Box::new(|view, _| {
        rune::col()
            .child(rune::text("Custom welcome"))
            .child(view.composer)
    }));
    let mut rt = Runtime::new(s, crate::view::window, (1200., 760.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let welcome = |rt: &Runtime<State>| {
        rt.elements()
            .iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("Custom welcome"))
    };
    assert!(welcome(&rt) && rt.find("composer").is_some());
    let mut setup = CommandSpec::new("connect", "Choose a model");
    setup.setup_label = Some("Connect".into());
    snap.commands.push(setup);
    rt.state.apply(Event::Snapshot(snap.clone()));
    rt.invalidate();
    rt.frame(0.);
    assert!(!welcome(&rt));
    press_label(&mut rt, "Connect");
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("connect", "")
    );
    snap.commands.clear();
    snap.items
        .push(Item::Message(Message::new("1", "agent", "Reply")));
    rt.state.apply(Event::Snapshot(snap));
    rt.invalidate();
    rt.frame(0.);
    assert!(!welcome(&rt) && rt.find("composer").is_some());
}

#[test]
fn a_starter_submits_one_literal_message_and_preserves_existing_drafts() {
    let snap = Snapshot::new("first", "Project", Actor::new("agent", "Agent"));
    let (mut s, host) = state(snap);
    s.presentation = crate::Workspace::default()
        .with_welcome_actions(|view, actions| {
            rune::col()
                .child(actions.starter("/example", rune::text("Start here").key("sample-card")))
                .child(view.composer)
        })
        .presentation;
    s.edit = rune::TextEdit::new("My draft");
    let mut rt = Runtime::new(s, crate::view::window, (960., 700.), Env::new(true, 1.));
    let press = |rt: &mut Runtime<State>| {
        rt.invalidate();
        rt.frame(0.);
        let (x, y) = rt.find("sample-card").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.);
    };
    press(&mut rt);
    assert!(host.try_recv().is_err());
    assert_eq!(rt.state.edit.text, "My draft");
    rt.state.edit = rune::TextEdit::default();
    press(&mut rt);
    assert!(
        matches!(host.try_recv().unwrap().command, Command::Submit { text, .. } if text == "/example")
    );
    assert!(host.try_recv().is_err());
}

#[test]
fn workspace_typography_follows_text_roles_across_history_and_chat() {
    use rune::TextStyle;
    let fonts = crate::Typography {
        title: TextStyle::new(21., 600.),
        body: TextStyle::new(17., 400.).lh(24.),
        label: TextStyle::new(16., 400.),
        emphasis: TextStyle::new(16., 500.),
        caption: TextStyle::new(14., 400.),
    };
    let mut snap = Snapshot::new("room", "Test room", Actor::new("agent", "Assistant"));
    snap.commands.push(CommandSpec::new("resume", "Resume"));
    snap.items
        .push(Item::Message(Message::new("1", "agent", "Sample reply")));
    let (mut s, _host) = state(snap.clone());
    s.presentation.typography = Some(fonts);
    fonts.apply(&mut s.kit);
    s.edit.replace_text("Draft text");
    let mut history = crate::history::History::new(Box::new(|_| {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Ok(Vec::new())).unwrap();
        rx
    }));
    history.poll(Some(&snap));
    s.history = Some(history);
    s.page = super::Page::History;
    s.history_filter.replace_text("Test");
    let mut rt = Runtime::new(s, crate::view::window, (640., 700.), Env::new(true, 1.));
    let assert_font = |rt: &Runtime<State>, words: &str, expected: TextStyle| {
        let elements = rt.elements();
        let style = elements
            .iter()
            .find(|el| el.text.as_deref() == Some(words))
            .unwrap_or_else(|| panic!("missing {words}"))
            .text_style
            .as_ref()
            .unwrap();
        assert_eq!(
            (style.size, style.weight),
            (expected.size, expected.weight),
            "{words}"
        );
    };
    rt.frame(0.);
    assert_font(&rt, "Conversations", fonts.title);
    assert_font(&rt, "Test room", fonts.emphasis);
    assert_font(&rt, "Current", fonts.caption);
    assert_font(&rt, "Test", fonts.label);
    rt.state.page = super::Page::Conversation;
    rt.invalidate();
    rt.frame(0.);
    assert_font(&rt, "Test room", fonts.title);
    assert_font(&rt, "Sample reply", fonts.body);
    assert_font(&rt, "Draft text", fonts.body);
}

#[test]
fn permission_scope_and_choices_stay_visible_while_reviewing_a_long_action() {
    use roomkit_tui::protocol::Decision;
    let mut snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
    snap.active_run = Some("run".into());
    let (mut s, host) = state(snap);
    let detail = format!("This writes a file.\n\n{}\nlast line", "line\n".repeat(100));
    s.apply(Event::PermissionRequested {
        conversation: "room".into(),
        permission: Permission::new("permit", "agent", "run", "Write a note", detail.clone()),
    });
    let mut rt = Runtime::new(s, crate::view::window, (480., 580.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    press_label(&mut rt, "Allow once");
    assert!(host.try_recv().is_err());
    let key = "review-permit";
    let scope = rt.find("permission-scope").unwrap();
    assert!(scope.1 < 580.);
    assert!(rt.scroll_max_f64(key).unwrap().1 > 0.);
    rt.update(|s, tx| {
        s.armed = true;
        tx.scroll_to_bottom(key);
    });
    rt.frame(0.);
    rt.frame(0.5);
    assert_eq!(rt.find("permission-scope"), Some(scope));
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some(detail.as_str()))
    );
    press_label(&mut rt, "Allow once");
    assert_eq!(
        host.try_recv().unwrap().command,
        Command::Decide {
            permission: "permit".into(),
            decision: Decision::Allow
        }
    );
    press_label(&mut rt, "Deny");
    assert!(host.try_recv().is_err());
}
