use super::*;
use roomkit_tui::protocol::{Choice, ModeState, RunOutcome};
use rune::{Key, KeyEvent};

fn modes() -> ModeState {
    ModeState::new(
        "mode",
        "ask",
        vec![
            Choice::new("ask", "Ask").with_description("Review actions before they run."),
            Choice::new("plan", "Plan").with_description("Prepare an implementation plan."),
            Choice::new("yolo", "Yolo").with_description("Enabled tools may run automatically."),
            Choice::new("custom", "Custom")
                .with_description("An additional mode supplied by the host."),
        ],
    )
}

fn fixture(width: f32, interruptible: bool) -> (Runtime<State>, Host) {
    let mut snap = Snapshot::new("room", "Project", Actor::new("agent", "Agent"));
    snap.commands
        .push(CommandSpec::new("mode", "Interaction mode"));
    snap.mode = Some(modes());
    snap.can_interrupt = interruptible;
    snap.can_cut_to_send = interruptible;
    snap.can_steer = interruptible;
    let (mut s, host) = state(snap);
    s.apply(Event::RunStarted {
        conversation: "room".into(),
        run: "run".into(),
        answers: None,
    });
    s.working_seconds = Some(112);
    let mut rt = Runtime::new(s, crate::view::window, (width, 540.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    (rt, host)
}

#[test]
fn mode_card_waits_for_confirmation_and_keeps_the_draft() {
    let (mut rt, host) = fixture(1200., true);
    rt.state.edit.replace_text("Keep this draft");
    press_label(&mut rt, "Mode · Ask");
    assert_eq!(
        rt.elements()
            .iter()
            .filter(|e| e.text.as_deref() == Some("Current"))
            .count(),
        1
    );
    press_label(&mut rt, "Ask");
    assert!(host.try_recv().is_err());
    press_label(&mut rt, "Mode · Ask");
    press_label(&mut rt, "Plan");
    let request = host.try_recv().unwrap();
    assert_eq!(request.command, crate::view::invoke("mode", "plan"));
    // The host still reports Ask. Switching again is disabled until it replies.
    press_label(&mut rt, "Mode · Ask");
    press_label(&mut rt, "Yolo");
    assert!(host.try_recv().is_err());
    press_label(&mut rt, "Close");
    let mut mode = modes();
    mode.selected = "plan".into();
    rt.state.apply(Event::ModeChanged {
        conversation: "room".into(),
        mode,
    });
    rt.state.apply(Event::Reply {
        request: request.id,
        error: None,
    });
    rt.invalidate();
    rt.frame(0.);
    press_label(&mut rt, "Mode · Plan");
    press_label(&mut rt, "Custom");
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("mode", "custom")
    );
    assert_eq!(rt.state.edit.text, "Keep this draft");
}

#[test]
fn compact_mode_card_keeps_close_visible_and_escape_does_not_interrupt() {
    let (mut rt, host) = fixture(390., true);
    press_label(&mut rt, "Conversation settings");
    press_label(&mut rt, "Mode · Ask");
    let close = rt.find("close-modes").unwrap();
    assert!(rt.scroll_max_f64("modes-room").unwrap().1 > 0.);
    rt.update(|_, tx| tx.scroll_to_bottom("modes-room"));
    rt.frame(0.4);
    assert_eq!(rt.find("close-modes").unwrap(), close);
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Default::default(),
    });
    rt.frame(0.);
    assert!(rt.find("composer").is_some());
    assert!(host.try_recv().is_err());
}

#[test]
fn interrupt_waits_for_the_host_and_keeps_the_draft() {
    for width in [390., 480., 700., 1180.] {
        let (mut rt, host) = fixture(width, true);
        let initial_x = rt.find("interrupt").unwrap().0;
        rt.state.edit.replace_text("Unsent");
        rt.invalidate();
        rt.frame(0.);
        let nodes = rt.elements();
        let bounds = |label: &str| {
            nodes
                .iter()
                .find(|e| {
                    !e.exiting
                        && (e.label.as_deref() == Some(label) || e.text.as_deref() == Some(label))
                })
                .unwrap_or_else(|| panic!("Missing {label}"))
                .target
        };
        let [x, y, w, h] = bounds("Waiting for the agent");
        let [clock, _, cw, _] = bounds("1m 52s");
        let [stop, sy, sw, _] = bounds("Interrupt");
        let [send, _, send_w, _] = bounds("Send now");
        assert!(
            x + w <= clock && (clock + cw <= send || y + h <= sy),
            "overlap at {width}"
        );
        assert!(send + send_w <= stop && stop + sw <= width);
        assert!((rt.find("interrupt").unwrap().0 - initial_x).abs() < 1.);
        press_label(&mut rt, "Interrupt");
        let request = host.try_recv().unwrap();
        assert_eq!(request.command, Command::Interrupt { run: "run".into() });
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("Stopping…"))
        );
        press_label(&mut rt, "Interrupt");
        assert!(host.try_recv().is_err());
        rt.state.apply(Event::Reply {
            request: request.id,
            error: None,
        });
        rt.state.apply(Event::RunFinished {
            conversation: "room".into(),
            run: "run".into(),
            outcome: RunOutcome::Interrupted,
        });
        rt.invalidate();
        rt.frame(0.);
        assert!(rt.find("interrupt").is_none());
        assert!(rt.find("working-dots").is_none());
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("Execution interrupted"))
        );
        assert_eq!(rt.state.edit.text, "Unsent");
    }
}

#[test]
fn non_interruptible_run_has_a_timer_and_no_stop_action() {
    let (mut rt, host) = fixture(760., false);
    assert!(rt.find("elapsed").is_some());
    assert!(rt.find("interrupt").is_none());
    rt.click("composer");
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Default::default(),
    });
    rt.frame(0.);
    assert!(host.try_recv().is_err());
}

#[test]
fn activity_dots_respect_reduced_motion() {
    let (mut rt, _host) = fixture(760., true);
    let scales = |rt: &Runtime<State>| {
        let nodes = rt.elements();
        let parent = nodes
            .iter()
            .position(|e| !e.exiting && e.key.as_deref() == Some("working-dots"))
            .unwrap();
        nodes
            .iter()
            .filter(|e| e.parent == Some(parent))
            .map(|e| e.scale)
            .collect::<Vec<_>>()
    };
    for reduced in [false, true] {
        rt.set_system_reduced_motion(reduced);
        rt.frame(0.);
        let before = scales(&rt);
        assert_eq!(before.len(), 3);
        for _ in 0..15 {
            rt.frame(1. / 60.);
        }
        assert_eq!(before == scales(&rt), reduced);
    }
}

#[test]
fn steering_hint_preserves_the_focused_editor() {
    let (mut rt, _host) = fixture(1100., true);
    rt.update(|_, tx| tx.focus("composer", true));
    rt.frame(0.);
    let focused_editor = |rt: &Runtime<State>| {
        rt.elements()
            .into_iter()
            .find(|e| e.focused && e.role == "textbox")
            .expect("message editor should keep focus")
            .path
    };
    let editor = focused_editor(&rt);
    for draft in ["à vérifier", ""] {
        rt.state.edit.replace_text(draft);
        rt.invalidate();
        rt.frame(0.);
        let hint = rt.state.labels.composer.steer_hint;
        assert_eq!(
            rt.elements()
                .iter()
                .any(|e| !e.exiting && e.text.as_deref() == Some(hint)),
            !draft.is_empty()
        );
        assert_eq!(focused_editor(&rt), editor);
    }
}
