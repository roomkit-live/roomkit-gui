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
    s.brand = Some(crate::theme::Brand::load(
        &rune::ImageCache::new(std::sync::Arc::new(|| {})),
        false,
    ));
    s.choice_roles = Some(|_, value, _| match value {
        "add" => ChoiceRole::Create,
        "add-local:uzu" | "add-local:llamacpp" => ChoiceRole::LocalRuntime,
        "hardware" => ChoiceRole::DeviceHardware,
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
        Choice::new("add", "Other API or server"),
        Choice::new("add-local:uzu", "Set up Uzu").with_provider_brand("uzu"),
        Choice::new("add-local:llamacpp", "Set up llama.cpp").with_provider_brand("llamacpp"),
        Choice::new("hardware", "Device hardware")
            .with_description("Example processor · 32 GiB system RAM"),
        Choice::new("openai", "+ Add OpenAI API").with_provider_brand("openai"),
        Choice::new("chatgpt", "Sign in with ChatGPT").with_provider_brand("chatgpt"),
        Choice::new("opencode", "Connect OpenCode Go").with_provider_brand("opencode-go"),
        Choice::new("google", "Sign in with Google").with_provider_brand("google"),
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
        choice.provider_brand = match id {
            "provider-6" => Some("uzu".into()),
            "router" => Some("openrouter".into()),
            "chat" => Some("chatgpt".into()),
            _ => None,
        };
        choice.provider_profile = Some(Box::new(ProviderProfileSummary {
            kind: kind.into(),
            endpoint: endpoint.into(),
            authentication: authentication.into(),
        }));
        let group = if id == "provider-6" {
            "Local connections"
        } else {
            "API and account connections"
        };
        choices.push(choice.with_setting(group, roomkit_tui::protocol::SettingRole::Row, ""));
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
fn bundled_provider_marks_decode_for_actions_and_saved_connections() {
    let brand =
        crate::theme::Brand::load(&rune::ImageCache::new(std::sync::Arc::new(|| {})), false);
    for id in [
        "openai",
        "chatgpt",
        "google",
        "opencode-go",
        "gemini",
        "openrouter",
        "anthropic",
        "uzu",
        "llamacpp",
    ] {
        let size = brand.provider(id).unwrap().wait().unwrap();
        assert!(
            size.into_iter().all(|n| n > 0),
            "empty provider mark for {id}"
        );
    }
    assert!(brand.provider("custom").is_none());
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
        let filter = nodes
            .iter()
            .find(|e| e.key.as_deref() == Some("choice-filter"))
            .unwrap()
            .target;
        for action in [
            "Other API or server",
            "Set up Uzu",
            "Set up llama.cpp",
            "Device hardware",
            "Add OpenAI API",
            "Sign in with ChatGPT",
            "Connect OpenCode Go",
            "Sign in with Google",
        ] {
            let [x, y, w, h] = button(action);
            assert!(w > 0. && h > 0. && x >= 0. && x + w <= width && y + h <= filter[1]);
        }
        let local = button("Set up Uzu");
        let hosted = button("Add OpenAI API");
        if width > 1000. {
            assert!(local[0] + local[2] <= hosted[0]);
        } else {
            assert!(local[1] + local[3] <= hosted[1]);
        }
        for text in [
            "Run locally",
            "Hosted services & APIs",
            "Local connections",
            "API and account connections",
            "Example processor · 32 GiB system RAM",
        ] {
            assert!(
                nodes.iter().any(|e| e.text.as_deref() == Some(text)),
                "{text}"
            );
        }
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
        assert!(
            rt.elements()
                .iter()
                .any(|e| !e.exiting && e.label.as_deref() == Some("Sign in with Google"))
        );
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
        ("Other API or server", "add"),
        ("Set up Uzu", "add-local:uzu"),
        ("Set up llama.cpp", "add-local:llamacpp"),
        ("Device hardware", "hardware"),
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
