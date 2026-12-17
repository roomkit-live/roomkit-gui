use super::*;
use roomkit_tui::protocol::{ToolCall, ToolState};

const TIMELINE: &str = "timeline-room";

fn chat(count: usize) -> Snapshot {
    let mut snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
    snap.actors.push(Actor::new("me", "Me"));
    snap.local_actor = Some("me".into());
    for i in 0..count {
        snap.items.push(Item::Message(Message::new(
            format!("m{i}"),
            "me",
            format!("Question {i}"),
        )));
    }
    snap
}

fn window(snap: Snapshot) -> (Runtime<State>, Host) {
    let (s, host) = state(snap);
    let mut rt = Runtime::new(s, crate::view::window, (950., 680.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    settle(&mut rt);
    (rt, host)
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..5 {
        rt.frame(1. / 60.);
    }
}

fn tools(snap: &mut Snapshot) {
    for i in 0..271 {
        snap.items.push(Item::Tool {
            actor: "agent".into(),
            run: "run".into(),
            call: ToolCall::new(
                format!("call{i}"),
                "read",
                Default::default(),
                ToolState::Succeeded,
            ),
        });
        if i % 7 != 0 {
            continue;
        }
        snap.items.push(Item::Message(Message::new(
            format!("empty{i}"),
            "agent",
            " ",
        )));
    }
}

fn mounted(rt: &Runtime<State>, key: &str) -> bool {
    rt.elements()
        .iter()
        .any(|e| !e.exiting && e.key.as_deref() == Some(key))
}

#[test]
fn a_single_request_survives_hundreds_of_collapsed_tool_calls() {
    let mut snap = chat(1);
    tools(&mut snap);
    let (rt, _host) = window(snap);
    assert!(mounted(&rt, "msg-me-m0"));
    assert!(mounted(&rt, "tools-agent-run-call0"));
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.label.as_deref() == Some("read · 271 calls"))
    );
    assert!(
        !rt.elements()
            .iter()
            .any(|e| e.label.as_deref() == Some("Show earlier messages"))
    );
    assert_eq!(rt.scroll_max_f64(TIMELINE).unwrap().1, 0.);
}

#[test]
fn pagination_counts_whole_groups_and_spoken_turns() {
    let mut snap = chat(1);
    tools(&mut snap);
    for i in 0..80 {
        snap.items.push(Item::Message(Message::new(
            format!("voice-input-abc:{i}"),
            "me",
            "a",
        )));
    }
    for i in 0..62 {
        snap.items.push(Item::Message(Message::new(
            format!("other{i}"),
            "me",
            "Next",
        )));
    }
    let (mut rt, _host) = window(snap);
    assert!(!mounted(&rt, "msg-me-m0"));
    assert!(mounted(&rt, "tools-agent-run-call0"));
    assert!(mounted(&rt, "msg-me-voice-input-abc:0"));
    rt.update(|_, tx| tx.scroll_to_instant(TIMELINE, 0., 0.));
    settle(&mut rt);
    assert!(mounted(&rt, "msg-me-m0"));
    assert!(mounted(&rt, "tools-agent-run-call0"));
}

#[test]
fn scrolling_up_prepends_pages_without_moving_the_reader() {
    let (mut rt, _host) = window(chat(150));
    assert!(mounted(&rt, "msg-me-m86"));
    assert!(!mounted(&rt, "msg-me-m85"));
    assert_eq!(rt.scroll_at_bottom(TIMELINE), Some(true));
    // The jump-to-bottom control takes space when the reader leaves the tail.
    rt.update(|_, tx| tx.scroll_to_instant(TIMELINE, 0., 400.));
    settle(&mut rt);
    for (next, y) in [(22, 80.), (0, 0.)] {
        let old_max = rt.scroll_max_f64(TIMELINE).unwrap().1;
        rt.update(|_, tx| tx.scroll_to_instant(TIMELINE, 0., y));
        settle(&mut rt);
        assert_eq!(rt.state.timeline_start, Some(next));
        assert!(mounted(&rt, &format!("msg-me-m{next}")));
        let added = rt.scroll_max_f64(TIMELINE).unwrap().1 - old_max;
        let now = rt.scroll_offset_f64(TIMELINE).unwrap().1;
        assert!(
            added > 500. && (now - added - f64::from(y)).abs() < 1.,
            "added={added} offset={now} y={y}"
        );
    }
    rt.update(|_, tx| tx.scroll_to_bottom_instant(TIMELINE));
    settle(&mut rt);
    assert_eq!(rt.scroll_at_bottom(TIMELINE), Some(true));
    assert!(rt.state.timeline_start.is_none());
}

type Reply = std::sync::mpsc::Sender<Result<roomkit_tui::TimelinePage, String>>;

#[derive(Debug)]
struct Reader(std::sync::mpsc::Sender<(String, u64, Reply)>);
impl roomkit_tui::TimelineReader for Reader {
    fn earlier(
        &self,
        room: &str,
        before: u64,
    ) -> std::sync::mpsc::Receiver<Result<roomkit_tui::TimelinePage, String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.0.send((room.to_owned(), before, tx)).unwrap();
        rx
    }
}

fn history_window(
    snap: Snapshot,
) -> (
    Runtime<State>,
    Host,
    std::sync::mpsc::Receiver<(String, u64, Reply)>,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    let (client, host) = connection(NonZeroUsize::MIN);
    let mut s = State::connected(
        client.with_timeline_reader(std::sync::Arc::new(Reader(tx))),
        SessionObserver::default(),
        Default::default(),
    );
    s.apply(Event::Snapshot(snap));
    let mut rt = Runtime::new(s, crate::view::window, (960., 690.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    settle(&mut rt);
    (rt, host, rx)
}

fn poll(rt: &mut Runtime<State>) {
    rt.update(|s, tx| {
        s.poll(0., tx);
    });
    settle(rt);
}

#[test]
fn a_resumed_review_gets_the_request_from_storage_when_all_recent_rows_collapse() {
    let mut snap = chat(0);
    tools(&mut snap);
    let rest = snap.items.split_off(24);
    let mut older = chat(1).items;
    older.extend(std::mem::replace(&mut snap.items, rest));
    snap.history_before = Some(47);
    let (mut rt, _host, rx) = history_window(snap);
    let (room, before, tx) = rx.try_recv().unwrap();
    assert_eq!((room.as_str(), before), ("room", 47));
    poll(&mut rt);
    assert!(rx.try_recv().is_err());
    tx.send(Ok(roomkit_tui::TimelinePage {
        items: older,
        before: None,
    }))
    .unwrap();
    poll(&mut rt);
    assert!(mounted(&rt, "msg-me-m0"));
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.label.as_deref() == Some("read · 271 calls"))
    );
    assert!(rx.try_recv().is_err());
}

#[test]
fn a_late_page_cannot_cross_conversations() {
    let mut snap = chat(1);
    snap.history_before = Some(500);
    let (mut rt, _host, rx) = history_window(snap);
    let (_, _, tx) = rx.try_recv().unwrap();
    let mut next = chat(0);
    next.conversation = "other".into();
    rt.update(|s, _| s.apply(Event::Snapshot(next)));
    let _ = tx.send(Ok(roomkit_tui::TimelinePage {
        items: chat(3).items,
        before: None,
    }));
    poll(&mut rt);
    assert!(rt.state.session.snapshot().unwrap().items.is_empty());
}

#[test]
fn reading_history_stays_put_when_an_answer_arrives() {
    let mut snap = chat(90);
    snap.active_run = Some("run".into());
    let (mut rt, _host) = window(snap);
    rt.update(|_, tx| tx.scroll_to_instant(TIMELINE, 0., 380.));
    settle(&mut rt);
    let offset = rt.scroll_offset_f64(TIMELINE);
    assert_eq!(rt.state.timeline_start, Some(26));
    rt.update(|s, _| {
        s.apply(Event::TextDelta {
            conversation: "room".into(),
            actor: "agent".into(),
            message: "draft".into(),
            run: "run".into(),
            text: "Working".into(),
        })
    });
    settle(&mut rt);
    assert!(mounted(&rt, "msg-me-m26"));
    assert_eq!(rt.scroll_offset_f64(TIMELINE), offset);
}

#[test]
fn wheel_fetches_one_storage_page_and_prepends_only_64_blocks() {
    let mut snap = chat(64);
    snap.history_before = Some(500);
    let (mut rt, _host, rx) = history_window(snap);
    assert!(rx.try_recv().is_err());
    let (x, y) = rt.find(TIMELINE).unwrap();
    rt.wheel(x, y, 10000.);
    for _ in 0..60 {
        rt.frame(1. / 60.);
    }
    let (_, before, send) = rx.try_recv().unwrap();
    assert_eq!(before, 500);
    assert!(rx.try_recv().is_err());
    let old_max = rt.scroll_max_f64(TIMELINE).unwrap().1;
    let old_offset = rt.scroll_offset_f64(TIMELINE).unwrap().1;
    let page = (0..140)
        .map(|i| {
            Item::Message(Message::new(
                format!("earlier{i}"),
                "me",
                format!("Earlier {i}"),
            ))
        })
        .collect();
    send.send(Ok(roomkit_tui::TimelinePage {
        items: page,
        before: None,
    }))
    .unwrap();
    poll(&mut rt);
    assert!(mounted(&rt, "msg-me-earlier76"));
    assert!(!mounted(&rt, "msg-me-earlier75"));
    let added = rt.scroll_max_f64(TIMELINE).unwrap().1 - old_max;
    assert!((rt.scroll_offset_f64(TIMELINE).unwrap().1 - old_offset - added).abs() < 1.);
    assert!(rx.try_recv().is_err());
}

#[test]
fn a_tab_can_restore_a_position_before_the_initial_storage_page() {
    let mut snap = chat(80);
    snap.history_before = Some(300);
    let (mut rt, _host, rx) = history_window(snap);
    rt.update(|s, _| crate::transcript::paging::restore(s, Some((128, 220.))));
    settle(&mut rt);
    let (_, before, send) = rx.try_recv().unwrap();
    assert_eq!(before, 300);
    let older = (0..100)
        .map(|i| Item::Message(Message::new(format!("older{i}"), "me", "Earlier")))
        .collect();
    send.send(Ok(roomkit_tui::TimelinePage {
        items: older,
        before: None,
    }))
    .unwrap();
    poll(&mut rt);
    assert!(mounted(&rt, "msg-me-older52"));
    assert!(!mounted(&rt, "msg-me-older51"));
    assert_eq!(rt.scroll_offset_f64(TIMELINE).unwrap().1, 220.);
    assert_eq!(
        crate::transcript::paging::position(&rt.state),
        Some((128, 220.))
    );
}
