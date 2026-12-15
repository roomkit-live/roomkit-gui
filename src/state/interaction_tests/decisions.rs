use super::*;
use roomkit_tui::protocol::{Decision, Question, QuestionItem, QuestionOption};
use rune::{Key, KeyEvent};

fn pending(event: Event, size: (f32, f32)) -> (Runtime<State>, Host) {
    let mut snap = Snapshot::new("room", "Project", Actor::new("agent", "Reviewer"));
    snap.active_run = Some("run".into());
    let (mut s, host) = state(snap);
    s.apply(event);
    let mut rt = Runtime::new(s, crate::view::window, size, Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    (rt, host)
}

fn ask(multi: bool, size: (f32, f32)) -> (Runtime<State>, Host) {
    let mut items = vec![
        QuestionItem::new(
            "Review",
            "The project is large. What should I review?",
            vec![
                QuestionOption::new("Source", "Review changes in src."),
                QuestionOption::new("Tests", "Review new tests."),
            ],
        )
        .with_multi_select(multi),
    ];
    if multi {
        items.push(QuestionItem::new("Focus", "What should I check?", vec![]));
    }
    let (mut rt, host) = pending(
        Event::QuestionAsked {
            conversation: "room".into(),
            question: Question::new("q", "agent", "run", items),
        },
        size,
    );
    rt.frame(0.);
    (rt, host)
}

fn write(rt: &mut Runtime<State>, key: &str, value: &str) {
    rt.click(key);
    rt.key(KeyEvent {
        key: Key::Text(value.into()),
        mods: Default::default(),
    });
    rt.frame(0.);
}

#[test]
fn single_choice_keeps_free_text_and_sends_only_once() {
    let (mut rt, host) = ask(false, (1150., 800.));
    let has = |value| {
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some(value))
    };
    assert!(has("The project is large.") && has("What should I review?"));
    press_label(&mut rt, "Answer");
    assert!(host.try_recv().is_err());
    press_label(&mut rt, "Source");
    write(&mut rt, "answer-q-0", "Look at integration tests");
    press_label(&mut rt, "Tests");
    press_label(&mut rt, "Answer");
    let Command::AnswerQuestion {
        answers: Some(answers),
        ..
    } = host.try_recv().unwrap().command
    else {
        panic!()
    };
    assert_eq!(answers[0].selected, ["Tests"]);
    assert_eq!(
        answers[0].other.as_deref(),
        Some("Look at integration tests")
    );
    press_label(&mut rt, "Answer");
    assert!(host.try_recv().is_err());
}

#[test]
fn multiple_choices_and_a_second_written_answer_are_required_before_submitting() {
    let (mut rt, host) = ask(true, (1150., 800.));
    press_label(&mut rt, "Source");
    press_label(&mut rt, "Tests");
    press_label(&mut rt, "Answer");
    assert!(host.try_recv().is_err());
    write(&mut rt, "answer-q-1", "Edge cases");
    press_label(&mut rt, "Answer");
    let Command::AnswerQuestion {
        answers: Some(answers),
        ..
    } = host.try_recv().unwrap().command
    else {
        panic!()
    };
    assert_eq!(answers[0].selected, ["Source", "Tests"]);
    assert_eq!(answers[1].other.as_deref(), Some("Edge cases"));
}

#[test]
fn short_window_keeps_actions_available_while_typing_an_alternative() {
    let (mut rt, host) = ask(false, (480., 420.));
    let bounds = |rt: &Runtime<State>| {
        rt.elements()
            .into_iter()
            .find(|e| e.role == "button" && e.label.as_deref() == Some("Answer"))
            .unwrap()
            .target
    };
    let button = bounds(&rt);
    assert!(button[1] + button[3] <= 420.);
    assert!(rt.scroll_max_f64("question-q").unwrap().1 > 0.);
    rt.update(|_, tx| tx.scroll_to_bottom("question-q"));
    rt.frame(0.2);
    rt.frame(0.5);
    write(&mut rt, "answer-q-0", "Something else");
    assert_eq!(bounds(&rt), button);
    press_label(&mut rt, "Answer");
    let Command::AnswerQuestion {
        answers: Some(answers),
        ..
    } = host.try_recv().unwrap().command
    else {
        panic!()
    };
    assert!(answers[0].selected.is_empty());
    assert_eq!(answers[0].other.as_deref(), Some("Something else"));
}

#[test]
fn host_review_separates_explanation_from_exact_command_and_checks_the_suffix() {
    for valid in [true, false] {
        let operation = "print example\n".repeat(45);
        let detail = format!("Inspect this.\n{operation}");
        let (mut rt, host) = pending(
            Event::PermissionRequested {
                conversation: "room".into(),
                permission: Permission::new("permit", "agent", "run", "Run command?", &detail)
                    .with_summary("print example…")
                    .with_origin("room"),
            },
            (480., 580.),
        );
        rt.state.presentation.permission_review = Some(|title, detail| {
            let (reason, operation) = detail.split_once('\n')?;
            Some(crate::PermissionReview {
                title,
                minutes: 5,
                reason: Some(reason),
                impact: "Can change files.",
                label: "Command",
                operation,
                is_command: true,
            })
        });
        if !valid {
            rt.state.presentation.permission_review = Some(|title, _| {
                Some(crate::PermissionReview {
                    title,
                    minutes: 5,
                    reason: None,
                    impact: "",
                    label: "Command",
                    operation: "different action",
                    is_command: true,
                })
            });
        }
        rt.state.armed = true;
        rt.frame(0.);
        let has = |value: &str| {
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some(value))
        };
        assert!(!has("Conversation · room"));
        if valid {
            assert!(has("Inspect this.") && has("Can change files."));
            assert!(!has("print example…"));
        }
        let scope = rt.find("permission-scope").unwrap();
        rt.update(|_, tx| tx.scroll_to_bottom("review-permit"));
        rt.frame(0.2);
        rt.frame(0.5);
        assert_eq!(scope, rt.find("permission-scope").unwrap());
        let actual = if valid { &operation } else { &detail };
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some(actual.as_str()))
        );
        press_label(&mut rt, "Deny");
        assert!(matches!(
            host.try_recv().unwrap().command,
            Command::Decide {
                decision: Decision::Deny,
                ..
            }
        ));
    }
}
