//! Exercise the complete editor through Rune, including switching tabs and saving the host form.
use super::*;
use roomkit_tui::{
    Host, SessionObserver, connection,
    protocol::{Actor, CommandSpec, Event, Snapshot},
};
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use std::num::NonZeroUsize;

fn profile(extra: Vec<FormField>) -> (State, Host) {
    let (client, host) = connection(NonZeroUsize::MIN);
    let mut s = State::connected(client, SessionObserver::default(), Default::default());
    s.agent_tools = vec![
        ("Project exploration", "read", "Read files"),
        ("File changes", "edit", "Edit files"),
        ("Terminal", "shell", "Run shell commands"),
        ("Pool workers", "cargo_test", "Run Cargo tests"),
    ];
    let mut snapshot = Snapshot::new("room", "Workspace", Actor::new("code", "Code"));
    snapshot.commands.push(CommandSpec::new("agents", "Agents"));
    s.apply(Event::Snapshot(snapshot));
    let mut form = FormSpec::new(
        "profile",
        "agents",
        "Agent profile",
        vec![
            FormField::new("label", "Name", FieldKind::Text)
                .with_value("Local Uzu")
                .required(),
            FormField::new("model", "Model", FieldKind::Text)
                .with_value("trymirai/Qwen3.5-0.8B-M")
                .required(),
            FormField::new("instructions", "Instructions", FieldKind::Multiline)
                .with_value("Review the project."),
            FormField::new("tools", "Tools", FieldKind::Text).with_value("read, shell"),
        ],
    );
    form.fields.extend(extra);
    s.apply(Event::Form {
        conversation: "room".into(),
        form,
    });
    (s, host)
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("Missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
}

fn save(rt: &mut Runtime<State>) {
    rt.key(KeyEvent {
        key: Key::Text("s".into()),
        mods: Mods {
            ctrl: true,
            ..Default::default()
        },
    });
    rt.frame(0.);
}

#[test]
fn filtered_tools_round_trip_across_tabs_at_both_window_widths() {
    for width in [620.0, 1240.0] {
        let (s, host) = profile(vec![]);
        let mut rt = Runtime::new(s, crate::view::window, (width, 740.), Env::new(true, 1.));
        rt.frame(0.);
        click(&mut rt, "segment2");
        click(&mut rt, "agent-tool-filter");
        rt.paste("edit");
        rt.frame(0.);
        assert!(rt.find("agent-tool-shell").is_none());
        click(&mut rt, "agent-tool-edit");
        click(&mut rt, "segment0");
        click(&mut rt, "segment2");
        assert_eq!(rt.state.dialogs.filter.text, "edit");
        click(&mut rt, "agent-tool-edit");
        rt.state.dialogs.filter.replace_text("shell");
        rt.invalidate();
        rt.frame(0.);
        click(&mut rt, "agent-tool-shell");
        save(&mut rt);
        let Command::SubmitForm { values, .. } = host.try_recv().unwrap().command else {
            panic!("expected profile submission");
        };
        assert_eq!(values.get("tools"), Some("read"));
        assert_eq!(values.get("instructions"), Some("Review the project."));
        assert_eq!(values.get("model"), Some("trymirai/Qwen3.5-0.8B-M"));
    }
}

#[test]
fn validation_reveals_the_missing_field_and_cancel_discards_tool_changes() {
    let (mut s, host) = profile(vec![]);
    s.dialogs.edits[1].replace_text("");
    let mut rt = Runtime::new(s, crate::view::window, (900., 670.), Env::new(true, 1.));
    rt.frame(0.);
    click(&mut rt, "segment2");
    click(&mut rt, "agent-tool-read");
    save(&mut rt);
    assert_eq!(rt.state.dialogs.agent_tab, AgentTab::Model);
    assert!(rt.state.error.contains("Model"));
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Default::default(),
    });
    rt.frame(0.);
    assert!(rt.state.dialogs.hidden);
    assert!(host.try_recv().is_err());
}

#[test]
fn gguf_controls_are_editable_on_the_model_tab() {
    let (s, host) = profile(vec![
        FormField::new("temperature", "Temperature", FieldKind::Text).with_value("0.8"),
        FormField::new(
            "preserve_thinking",
            "Preserve thinking",
            FieldKind::Choice {
                choices: vec![Choice::new("default", "Model default")],
            },
        )
        .with_value("default"),
        FormField::new(
            "provider",
            "Provider",
            FieldKind::Choice {
                choices: vec![
                    Choice::new("local", "Local llama.cpp"),
                    Choice::new("hosted", "Hosted"),
                ],
            },
        )
        .with_value("local"),
    ]);
    let generation = s.dialogs.generation;
    let temperature = format!("field-{generation}-4");
    let thinking = format!("select-{generation}-5");
    let mut rt = Runtime::new(s, crate::view::window, (1024., 840.), Env::new(true, 1.));
    rt.frame(0.);
    assert!(rt.find(&temperature).is_none());
    assert!(rt.find(&thinking).is_none());
    click(&mut rt, "segment1");
    assert!(rt.find(&temperature).is_some());
    assert!(rt.find(&thinking).is_some());
    rt.state.dialogs.edits[6].replace_text("hosted");
    rt.invalidate();
    rt.frame(0.);
    assert!(rt.find(&temperature).is_none());
    rt.state.dialogs.edits[6].replace_text("local");
    rt.invalidate();
    rt.frame(0.);
    assert!(rt.find(&temperature).is_some());
    rt.state.dialogs.edits[4].replace_text("0.7");
    click(&mut rt, "segment0");
    save(&mut rt);
    let Command::SubmitForm { values, .. } = host.try_recv().unwrap().command else {
        panic!("expected profile submission")
    };
    assert_eq!(values.get("temperature"), Some("0.7"));
    assert_eq!(values.get("preserve_thinking"), Some("default"));
}
