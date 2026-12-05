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

#[test]
fn hovering_a_profile_or_its_shortcuts_paints_one_continuous_row() {
    let (s, _) = agent_directory();
    let mut rt = Runtime::new(s, crate::view::window, (1100., 850.), Env::new(true, 1.));
    rt.frame(0.);
    let nodes = rt.elements();
    let row = nodes
        .iter()
        .find(|e| {
            e.key
                .as_deref()
                .is_some_and(|k| k.starts_with("profile-row-") && k.ends_with("-Llama"))
        })
        .unwrap();
    let key = row.key.as_deref().unwrap();
    let [left, top, w, h] = row.target;
    let button = |label: &str| {
        nodes
            .iter()
            .find(|e| e.role == "button" && e.label.as_deref() == Some(label))
            .unwrap()
            .target
    };
    let [edit_x, edit_y, edit_w, edit_h] = button("Edit Llama");
    let [delete_x, _, delete_w, _] = button("Delete Llama");
    let rest = rt.capture_subtree_pixels(key).unwrap().rgba();
    let mut previous_glyph = None;
    for x in [
        left + 4.,
        edit_x + edit_w / 2.,
        delete_x + delete_w / 2.,
        left + w - 3.,
    ] {
        rt.pointer_move(x, top + h / 2.);
        for _ in 0..24 {
            rt.frame(1. / 60.);
        }
        let pixels = rt.capture_subtree_pixels(key).unwrap();
        let stride = pixels.size().0 as usize;
        let rgba = pixels.rgba();
        let sample = |x: f32, y: f32| 4 * (y as usize * stride + x as usize);
        let first = sample(3., h / 2.);
        let hovered = &rgba[first..first + 4];
        assert_ne!(hovered, &rest[first..first + 4], "no row highlight at {x}");
        for local_x in [edit_x - left + 3., delete_x - left + 3., w - 3.] {
            let i = sample(local_x, h / 2.);
            assert_eq!(
                &rgba[i..i + 4],
                hovered,
                "different background under the action at {x}"
            );
        }
        // The edit glyph changes tint while its background keeps the row's colour.
        let mut glyph = Vec::new();
        for y in (edit_y - top) as usize..(edit_y - top + edit_h) as usize {
            let i = sample(edit_x - left + 6., y as f32);
            glyph.extend_from_slice(&rgba[i..i + 15 * 4]);
        }
        if x == edit_x + edit_w / 2. {
            assert!(
                previous_glyph.as_ref() != Some(&glyph),
                "edit glyph did not brighten"
            );
        }
        previous_glyph = Some(glyph);
    }
    rt.pointer_move(left - 4., top - 4.);
    for _ in 0..24 {
        rt.frame(1. / 60.);
    }
    assert!(
        rt.capture_subtree_pixels(key).unwrap().rgba() == rest,
        "row remained highlighted after exit"
    );
}
