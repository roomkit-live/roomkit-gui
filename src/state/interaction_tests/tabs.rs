use super::*;
use roomkit_tui::protocol::{BackgroundStatus, Choice, Rejection};

fn room(id: &str) -> Snapshot {
    let mut snap = Snapshot::new(id, "Project", Actor::new("agent", "Agent"));
    snap.commands.push(CommandSpec::new("resume", "Resume"));
    snap.commands.push(CommandSpec::new("new", "New"));
    snap.commands.push(CommandSpec::new("voice", "Voice"));
    for i in 0..25 {
        snap.items.push(Item::Message(Message::new(
            format!("m-{i}"),
            "agent",
            format!("{id} message {i}"),
        )));
    }
    snap
}

fn window() -> (Runtime<State>, Host) {
    let (mut s, host) = state(room("alpha"));
    let mut history = crate::history::History::new(Box::new(|_| {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Ok(vec![
            Choice::new("alpha", "Review notes"),
            Choice::new("beta", "Update examples"),
        ]))
        .unwrap();
        rx
    }));
    history.tabs = Some(Default::default());
    history.poll(s.session.snapshot());
    s.history = Some(history);
    let mut rt = Runtime::new(s, crate::view::window, (1100., 720.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    (rt, host)
}

fn attach(rt: &mut Runtime<State>, id: &str) {
    rt.update(|s, tx| {
        s.apply(Event::Snapshot(room(id)));
        s.poll(0., tx);
    });
    rt.frame(0.);
    rt.frame(0.5);
}

#[test]
fn conversation_tabs_wait_for_the_host_and_restore_the_draft_and_scroll() {
    let (mut rt, host) = window();
    rt.update(|s, tx| {
        s.edit.replace_text("My first draft");
        tx.scroll_to_instant("timeline-alpha", 0., 175.);
    });
    rt.frame(0.);
    rt.frame(0.5);
    let (x, y) = rt.find("history-beta").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1. / 60.);
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("resume", "beta")
    );
    assert!(rt.find("t-chat-beta").is_none());
    attach(&mut rt, "beta");
    assert!(rt.state.edit.text.is_empty());
    rt.state.edit.replace_text("Other draft");
    rt.click("t-chat-alpha");
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("resume", "alpha")
    );
    assert_eq!(rt.state.edit.text, "Other draft");
    assert!(!rt.state.can_switch());
    attach(&mut rt, "alpha");
    assert_eq!(rt.state.edit.text, "My first draft");
    assert_eq!(rt.scroll_offset_f64("timeline-alpha").unwrap().1, 175.);
    rt.click("new-conversation-tab");
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("new", "")
    );
    assert!(host.try_recv().is_err());
}

#[test]
fn closing_a_conversation_tab_never_deletes_history_or_loses_a_rejected_switch() {
    let (mut rt, host) = window();
    attach(&mut rt, "beta");
    let close = |rt: &mut Runtime<State>, tab| {
        let (x, y) = rt.find(tab).unwrap();
        rt.pointer_move(x, y);
        rt.frame(0.5);
        rt.click_by_role_in(tab, "button", "Close tab");
    };
    close(&mut rt, "t-chat-beta");
    let request = host.try_recv().unwrap();
    assert_eq!(request.command, crate::view::invoke("resume", "alpha"));
    rt.state.apply(Event::Reply {
        request: request.id,
        error: Some(Rejection::refused("Busy")),
    });
    rt.invalidate();
    rt.frame(0.);
    assert!(rt.find("t-chat-beta").is_some());
    assert!(rt.state.can_switch());
    close(&mut rt, "t-chat-beta");
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("resume", "alpha")
    );
    attach(&mut rt, "alpha");
    assert!(rt.find("t-chat-beta").is_none());
    assert!(rt.find("history-beta").is_some());
    attach(&mut rt, "beta");
    close(&mut rt, "t-chat-alpha");
    rt.frame(0.);
    assert!(rt.find("t-chat-alpha").is_none());
    assert!(rt.find("history-alpha").is_some());
    assert!(host.try_recv().is_err());
}

#[test]
fn conversation_tabs_do_not_switch_during_a_call_a_run_or_a_decision() {
    let (mut rt, host) = window();
    attach(&mut rt, "beta");
    for event in [
        Event::BackgroundChanged {
            conversation: "beta".into(),
            status: Some(BackgroundStatus::new("Listening", "voice", "stop")),
        },
        Event::RunStarted {
            conversation: "beta".into(),
            run: "run".into(),
            answers: None,
        },
        Event::PermissionRequested {
            conversation: "beta".into(),
            permission: Permission::new("permit", "agent", "run", "Save a file", "note.txt")
                .with_origin("worker"),
        },
    ] {
        rt.state.apply(event);
        rt.invalidate();
        rt.frame(0.);
        assert!(!rt.state.can_switch());
        if let Some((x, y)) = rt.find("t-chat-alpha") {
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
        }
        assert!(host.try_recv().is_err());
        attach(&mut rt, "beta");
    }
}

#[test]
fn dragging_a_background_conversation_keeps_the_current_room_attached() {
    let (mut rt, host) = window();
    attach(&mut rt, "beta");
    let (x, y) = rt.find("t-chat-alpha").unwrap();
    let (end, _) = rt.find("t-chat-beta").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    for at in [x + 10., x + 60., end + 20.] {
        rt.pointer_move(at, y);
        rt.frame(1. / 60.);
    }
    rt.pointer_up(end + 20., y);
    rt.frame(0.5);
    assert!(rt.find("t-chat-beta").unwrap().0 < rt.find("t-chat-alpha").unwrap().0);
    assert!(rt.find("timeline-beta").is_some());
    assert!(host.try_recv().is_err());
    rt.state.history.as_mut().unwrap().removed("alpha");
    rt.invalidate();
    rt.frame(0.);
    assert!(rt.find("t-chat-alpha").is_none());
}

#[test]
fn new_tab_follows_the_last_conversation_and_stays_outside_the_scroll_area() {
    let (mut rt, host) = window();
    let bounds = |rt: &Runtime<State>, key: &str| {
        rt.elements()
            .iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap()
            .target
    };
    let plus = "new-conversation-tab";
    let assert_adjacent = |rt: &Runtime<State>, tab: &str| {
        let [x, _, width, _] = bounds(rt, tab);
        let gap = bounds(rt, plus)[0] - (x + width);
        assert!((0.0..=10.).contains(&gap), "gap after {tab} was {gap}");
    };
    assert_adjacent(&rt, "t-chat-alpha");
    attach(&mut rt, "beta");
    assert_adjacent(&rt, "t-chat-beta");

    rt.set_viewport((270., 540.), 1.);
    rt.frame(0.);
    rt.frame(0.5);
    let scroll = "conversation-tabs-scroll";
    assert!(rt.scroll_offset_f64(scroll).unwrap().0 > 0.);
    let [left, _, visible, _] = bounds(&rt, scroll);
    let [x, _, width, _] = bounds(&rt, plus);
    assert!(x >= left + visible && x + width <= 270.);
    rt.click(plus);
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("new", "")
    );
}
