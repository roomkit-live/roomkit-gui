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
    snapshot.commands.push(CommandSpec::new("models", "Models"));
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
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Model is required."))
    );
    assert!(rt.state.session.error().is_none());
    rt.state.dialogs.edits[1].replace_text("qwen");
    rt.invalidate();
    rt.frame(0.);
    assert!(
        !rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Model is required."))
    );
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

#[test]
fn the_editor_submits_the_assigned_id_and_both_multiline_fields() {
    let id = "6327bf9b-97db-4e06-b5bf-0131ff14454a";
    let (s, host) = profile(vec![
        FormField::new("id", "ID", FieldKind::Text)
            .with_value(id)
            .required(),
        FormField::new("description", "Description", FieldKind::Multiline),
        FormField::new("delegate_when", "When to delegate", FieldKind::Multiline),
    ]);
    let mut rt = Runtime::new(s, crate::view::window, (1040., 1000.), Env::new(true, 1.));
    rt.frame(0.);
    assert!(!rt.elements().iter().any(
        |e| e.text.as_deref() == Some(id) || matches!(e.label.as_deref(), Some("ID" | "ID *"))
    ));
    let generation = rt.state.dialogs.generation;
    for (i, label, value) in [
        (5, "Description", "Test specialist\nBrowser tests"),
        (
            6,
            "When to delegate",
            "Review failures\nInvestigate flaky tests",
        ),
    ] {
        let field = rt
            .elements()
            .into_iter()
            .find(|e| e.role == "textbox" && e.label.as_deref() == Some(label))
            .expect("textarea");
        let [x, y, w, h] = field.target;
        rt.pointer_down(x + w / 2., y + h / 2.);
        rt.pointer_up(x + w / 2., y + h / 2.);
        rt.paste(value);
        rt.frame(0.);
        assert!(rt.find(&format!("field-{generation}-{i}")).is_some());
        assert_eq!(rt.state.dialogs.edits[i].text, value);
    }
    save(&mut rt);
    let Command::SubmitForm { values, .. } = host.try_recv().unwrap().command else {
        panic!("expected form")
    };
    assert_eq!(values.get("id"), Some(id));
    assert_eq!(
        values.get("description"),
        Some("Test specialist\nBrowser tests")
    );
    assert_eq!(
        values.get("delegate_when"),
        Some("Review failures\nInvestigate flaky tests")
    );
}

#[test]
fn choosing_a_model_preserves_the_draft_and_opens_the_library_after_save() {
    let (mut s, host) = profile(vec![
        FormField::new("provider", "Connection", FieldKind::Text).with_value("local"),
    ]);
    s.model_search = Some(|form| format!("profile-models {form}"));
    s.dialogs.edits[2].replace_text("Unsaved instructions");
    let mut rt = Runtime::new(s, crate::view::window, (1100., 960.), Env::new(true, 1.));
    rt.frame(0.);
    click(&mut rt, "segment1");
    click(&mut rt, "agent-choose-model");
    let request = host.try_recv().unwrap();
    let Command::Search {
        name,
        search,
        query,
    } = request.command
    else {
        panic!("model lookup");
    };
    assert_eq!(name, "agents");
    assert_eq!(query.as_ref(), "local");
    assert_eq!(search.as_ref(), "profile-models profile");
    for room in ["elsewhere", "room"] {
        rt.state.apply(Event::SearchResults {
            conversation: room.into(),
            request: request.id,
            search: search.to_string(),
            choices: vec![Choice::new("new-model", "New model")],
        });
        rt.invalidate();
        rt.frame(0.);
        assert_eq!(rt.find("agent-model-new-model").is_some(), room == "room");
    }
    click(&mut rt, "agent-model-new-model");
    assert_eq!(rt.state.dialogs.edits[1].text, "new-model");
    click(&mut rt, "agent-model-library");
    let save = host.try_recv().unwrap();
    let Command::SubmitForm { values, .. } = save.command else {
        panic!("save first")
    };
    assert_eq!(values.get("model"), Some("new-model"));
    assert_eq!(values.get("instructions"), Some("Unsaved instructions"));
    assert!(host.try_recv().is_err());
    rt.state.apply(Event::Reply {
        request: save.id,
        error: None,
    });
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("models", "")
    );
}

#[test]
fn mcp_auth_selection_shows_its_own_fields_and_advanced_keeps_the_draft() {
    let (client, host) = connection(NonZeroUsize::MIN);
    let mut s = State::connected(client, SessionObserver::default(), Default::default());
    let mut snapshot = Snapshot::new("room", "Workspace", Actor::new("code", "Code"));
    snapshot
        .commands
        .push(CommandSpec::new("mcp", "MCP servers"));
    s.apply(Event::Snapshot(snapshot));
    s.apply(Event::Form {
        conversation: "room".into(),
        form: FormSpec::new(
            "server",
            "mcp",
            "MCP HTTP server",
            vec![
                FormField::new("url", "Endpoint URL", FieldKind::Text)
                    .with_value("https://example.org/mcp"),
                FormField::new(
                    "auth",
                    "Authentication",
                    FieldKind::Choice {
                        choices: vec![
                            Choice::new("none", "Public"),
                            Choice::new("oauth2", "OAuth 2.0"),
                        ],
                    },
                ),
                FormField::new("client_id", "OAuth client", FieldKind::Text)
                    .when_choice("auth", "oauth2"),
                FormField::new(
                    "next",
                    "On submit",
                    FieldKind::Choice {
                        choices: vec![
                            Choice::new("save", "Save"),
                            Choice::new("advanced", "Advanced settings"),
                        ],
                    },
                ),
            ],
        ),
    });
    let mut rt = Runtime::new(s, crate::view::window, (1050., 860.), Env::new(true, 1.));
    rt.frame(0.);
    let key = format!("field-{}-2", rt.state.dialogs.generation);
    assert!(rt.find(&key).is_none());
    rt.state.dialogs.edits[1].replace_text("oauth2");
    rt.invalidate();
    rt.frame(0.);
    assert!(rt.find(&key).is_some());
    click(&mut rt, "mcp-edit-mode");
    let Command::SubmitForm { values, .. } = host.try_recv().unwrap().command else {
        panic!("Expected a form submission")
    };
    assert_eq!(values.get("next"), Some("advanced"));
    assert_eq!(values.get("auth"), Some("oauth2"));
    assert_eq!(values.get("url"), Some("https://example.org/mcp"));
}

#[test]
fn mcp_variables_have_their_own_group() {
    let (client, _host) = connection(NonZeroUsize::MIN);
    let mut s = State::connected(client, SessionObserver::default(), Default::default());
    let mut snapshot = Snapshot::new("room", "Workspace", Actor::new("code", "Code"));
    snapshot
        .commands
        .push(CommandSpec::new("mcp", "MCP servers"));
    s.apply(Event::Snapshot(snapshot));
    s.apply(Event::Form {
        conversation: "room".into(),
        form: FormSpec::new(
            "server",
            "mcp",
            "MCP stdio server",
            vec![
                FormField::new("program", "Program", FieldKind::Text).with_value("uvx"),
                FormField::new("environment-0", "CLIENT_SECRET · saved", FieldKind::Secret),
                FormField::new("environment", "Add variables", FieldKind::Multiline),
                FormField::new("timeout", "Timeout", FieldKind::Text).with_value("30"),
            ],
        ),
    });
    let mut rt = Runtime::new(s, crate::view::window, (1050., 860.), Env::new(true, 1.));
    rt.frame(0.);
    let elements = rt.elements();
    let heading = |title: &str| elements.iter().any(|e| e.text.as_deref() == Some(title));
    for title in ["Server", "Environment variables", "Connection options"] {
        assert!(heading(title), "{title}");
    }
    assert!(!heading("Authentication"));
    // A configuration pasted in a field of one line keeps all its text.
    let field = elements
        .iter()
        .find(|e| e.role == "textbox" && e.label.as_deref() == Some("Program"))
        .unwrap();
    let [x, y, w, h] = field.target;
    rt.pointer_down(x + w - 4., y + h / 2.);
    rt.pointer_up(x + w - 4., y + h / 2.);
    rt.paste("{\n  \"command\": \"uvx\",\n  \"args\": []\n}");
    rt.frame(0.);
    let text: String = rt.state.dialogs.edits[0].text.split_whitespace().collect();
    assert_eq!(text, r#"uvx{"command":"uvx","args":[]}"#);
}
