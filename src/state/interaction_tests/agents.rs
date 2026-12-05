use super::*;

fn agent_directory() -> (State, Host) {
    use crate::{ChoiceRole, ProfileAction};
    use roomkit_tui::protocol::{AgentProfileSummary, Choice};
    let mut snap = Snapshot::new("room", "RoomKit Code", Actor::new("uzu", "Uzu"));
    for command in ["agents", "models", "providers"] {
        snap.commands.push(CommandSpec::new(command, command));
    }
    let (mut s, host) = state(snap);
    s.choice_roles = Some(|_, value, _| {
        if value == "new" {
            ChoiceRole::Create
        } else {
            ChoiceRole::Configured {
                active: value == "Uzu",
            }
        }
    });
    s.profile_editor = Some(|_, value| Some(format!("edit:{value}")));
    s.profile_actions = Some(|_, value| {
        vec![
            ProfileAction::Activate(format!("use:{value}")),
            ProfileAction::Remove(format!("delete:{value}")),
        ]
    });
    let mut choices = vec![Choice::new("new", "+ Add agent")];
    let long_model = "x".repeat(320);
    for (group, name, model, connection) in [
        (
            "Global agents",
            "Uzu",
            "trymirai/Qwen4-35B-A3B-M",
            "Uzu local",
        ),
        (
            "Global agents",
            "Llama",
            "Qwen4-35B-A3B-UD · Q4_K_XL",
            "llama.cpp",
        ),
        ("Project agents", "Reviewer", &long_model, "Team connection"),
    ] {
        let mut c = Choice::new(name, name)
            .with_description("global · provider-6 · full-internal-model-id");
        c.agent_profile = Some(Box::new(AgentProfileSummary {
            group: group.into(),
            purpose: String::new(),
            model: model.into(),
            connection: connection.into(),
        }));
        choices.push(c);
    }
    s.apply(Event::Choices {
        conversation: "room".into(),
        command: "agents".into(),
        title: "Agents · global and project profiles".into(),
        choices,
    });
    (s, host)
}

#[test]
fn the_agent_directory_aligns_rows_and_keeps_search_and_actions_independent() {
    for width in [520., 1508.] {
        let (s, host) = agent_directory();
        let mut rt = Runtime::new(s, crate::view::window, (width, 850.), Env::new(true, 1.));
        rt.frame(0.);
        let elements = rt.elements();
        let bounds = |label: &str| {
            elements
                .iter()
                .find(|e| e.role == "button" && e.label.as_deref() == Some(label))
                .unwrap()
                .target
        };
        let long_model = elements
            .iter()
            .find(|e| e.text.as_ref().is_some_and(|t| t.starts_with("xxxxxxxx")))
            .unwrap();
        assert!(long_model.text_cut);
        assert!(long_model.target[0] + long_model.target[2] <= bounds("Edit Reviewer")[0]);
        let agent = bounds("Llama");
        let other = bounds("Uzu");
        let model = elements
            .iter()
            .find(|e| e.text.as_deref() == Some("Qwen4-35B-A3B-UD · Q4_K_XL"))
            .unwrap();
        assert_eq!(agent[0], other[0]);
        assert!(agent[1] + agent[3] <= other[1]);
        assert!(
            model.target[0] >= agent[0]
                && model.target[0] + model.target[2] <= bounds("Edit Llama")[0]
        );
        assert!(bounds("Delete Llama")[0] + bounds("Delete Llama")[2] <= width);
        assert!(
            !elements
                .iter()
                .any(|e| e.text.as_ref().is_some_and(|s| s.contains("provider-6")))
        );
        assert_eq!(
            elements
                .iter()
                .any(|e| e.text.as_deref() == Some("Connection")),
            width > 1000.
        );
        rt.state.dialogs.filter.replace_text("llama.cpp");
        rt.invalidate();
        rt.frame(0.);
        assert!(
            !rt.elements()
                .iter()
                .any(|e| !e.exiting && e.label.as_deref() == Some("Edit Uzu"))
        );
        press_label(&mut rt, "Edit Llama");
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("agents", "edit:Llama")
        );
    }
}
