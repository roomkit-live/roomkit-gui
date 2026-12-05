use super::*;
use crate::{ChoiceRole, ProfileAction};
use roomkit_tui::protocol::{Choice, FieldKind, FormField, FormSpec, ProviderProfileSummary};

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..24 {
        rt.frame(1. / 60.);
    }
}

fn provider_directory() -> (State, Host) {
    let mut snap = Snapshot::new("room", "RoomKit Code", Actor::new("code", "Code"));
    for command in ["agents", "models", "providers"] {
        snap.commands.push(CommandSpec::new(command, command));
    }
    let (mut s, host) = state(snap);
    s.choice_roles = Some(|_, value, _| match value {
        "add" => ChoiceRole::Create,
        value if value.starts_with("open:") => ChoiceRole::Configured { active: false },
        _ => ChoiceRole::Plain,
    });
    s.profile_editor = Some(|_, value| {
        value
            .strip_prefix("open:")
            .map(|id| format!("configure:{id}"))
    });
    s.profile_actions = Some(|_, value| {
        value.strip_prefix("open:").map_or_else(Vec::new, |id| {
            vec![
                ProfileAction::Models(format!("test:{id}")),
                ProfileAction::Remove(format!("delete:{id}")),
            ]
        })
    });
    let mut choices = vec![
        Choice::new("add", "+ Add provider"),
        Choice::new("openai", "+ Add OpenAI API"),
        Choice::new("chatgpt", "Sign in with ChatGPT"),
        Choice::new("opencode", "Connect OpenCode Go"),
        Choice::new("google", "Sign in with Google"),
    ];
    for (id, name, kind, endpoint, authentication) in [
        (
            "provider-6",
            "Uzu",
            "Uzu",
            "On this device",
            "No credentials",
        ),
        (
            "team",
            "Inference lab",
            "OpenAI compatible",
            "https://inference.example.org/v1",
            "Environment variable",
        ),
        (
            "router",
            "OpenRouter",
            "OpenAI compatible",
            "https://openrouter.ai/api/v1",
            "Saved API key",
        ),
        (
            "chat",
            "ChatGPT",
            "ChatGPT",
            "https://chatgpt.com/backend-api/codex",
            "ChatGPT account",
        ),
    ] {
        let mut choice = Choice::new(format!("open:{id}"), name).with_description(id);
        choice.provider_profile = Some(Box::new(ProviderProfileSummary {
            kind: kind.into(),
            endpoint: endpoint.into(),
            authentication: authentication.into(),
        }));
        choices.push(choice);
    }
    s.apply(Event::Choices {
        conversation: "room".into(),
        command: "providers".into(),
        title: "Providers · saved connections".into(),
        choices,
    });
    (s, host)
}

#[test]
fn saved_providers_align_and_filter_by_connection_details() {
    for width in [520., 1240.] {
        let (s, host) = provider_directory();
        let mut rt = Runtime::new(s, crate::view::window, (width, 850.), Env::new(true, 1.));
        rt.frame(0.);
        let nodes = rt.elements();
        let button = |name: &str| {
            nodes
                .iter()
                .find(|e| e.role == "button" && e.label.as_deref() == Some(name))
                .unwrap()
                .target
        };
        let mut previous = button("ChatGPT");
        for label in ["Inference lab", "OpenRouter", "Uzu"] {
            let next = button(label);
            assert_eq!(next[0], previous[0]);
            assert!(next[1] >= previous[1] + previous[3]);
            previous = next;
        }
        let remove = button("Delete Uzu");
        assert!(remove[0] + remove[2] <= width);
        for header in ["Endpoint", "Authentication"] {
            assert_eq!(
                nodes.iter().any(|e| e.text.as_deref() == Some(header)),
                width > 1000.
            );
        }
        assert!(
            nodes
                .iter()
                .any(|e| e.text.as_deref() == Some("On this device"))
        );
        assert!(
            !nodes
                .iter()
                .any(|e| e.text.as_deref() == Some("provider-6"))
        );
        rt.state.dialogs.filter.replace_text("environment variable");
        rt.invalidate();
        rt.frame(0.);
        assert!(
            !rt.elements()
                .iter()
                .any(|e| !e.exiting && e.label.as_deref() == Some("Uzu"))
        );
        settle(&mut rt);
        press_label(&mut rt, "Models for Inference lab");
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("providers", "test:team")
        );
    }
}

#[test]
fn provider_setup_and_saved_actions_route_independently() {
    for (label, value) in [
        ("Add provider", "add"),
        ("Sign in with Google", "google"),
        ("Uzu", "configure:provider-6"),
        ("Edit Uzu", "configure:provider-6"),
        ("Delete Uzu", "delete:provider-6"),
    ] {
        let (s, host) = provider_directory();
        let mut rt = Runtime::new(s, crate::view::window, (1000., 850.), Env::new(true, 1.));
        rt.frame(0.);
        press_label(&mut rt, label);
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("providers", value)
        );
    }
}

#[test]
fn changing_authentication_restores_the_draft_for_each_method() {
    let (mut s, _) = provider_directory();
    let form = FormSpec::new(
        "provider",
        "providers",
        "Provider connection",
        vec![
            FormField::new(
                "auth",
                "Authentication",
                FieldKind::Choice {
                    choices: vec![
                        Choice::new("none", "No credentials"),
                        Choice::new("stored", "Saved key"),
                        Choice::new("environment", "From environment"),
                    ],
                },
            )
            .with_value("stored"),
            FormField::new("key", "API key", FieldKind::Secret),
            FormField::new("variable", "Variable name", FieldKind::Text).with_value("TEAM_KEY"),
        ],
    );
    s.apply(Event::Form {
        conversation: "room".into(),
        form,
    });
    let mut rt = Runtime::new(s, crate::view::window, (1000., 850.), Env::new(true, 1.));
    rt.state.dialogs.edits[1].replace_text("example draft");
    rt.frame(0.);
    let visible = |rt: &Runtime<State>, name| {
        rt.elements()
            .iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some(name))
    };
    for (current, next, key, variable) in [
        ("Saved key", "From environment", false, true),
        ("From environment", "No credentials", false, false),
        ("No credentials", "Saved key", true, false),
    ] {
        press_label(&mut rt, &format!("Authentication · {current}"));
        settle(&mut rt);
        press_label(&mut rt, next);
        settle(&mut rt);
        assert_eq!(visible(&rt, "API key"), key);
        assert_eq!(visible(&rt, "Variable name"), variable);
        assert!(!visible(&rt, "example draft"));
    }
    assert_eq!(rt.state.dialogs.edits[1].text, "example draft");
    assert_eq!(rt.state.dialogs.edits[2].text, "TEAM_KEY");
}
