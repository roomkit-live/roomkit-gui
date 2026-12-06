use super::*;
use roomkit_tui::protocol::{Choice, PanelSection, PanelSpec, SettingRole};

#[test]
fn empty_settings_share_typography_and_keep_their_actions_at_both_widths() {
    for width in [520., 1240.] {
        let mut styles = Vec::new();
        for command in ["skills", "mcp"] {
            let mut snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
            snap.commands.push(CommandSpec::new(command, command));
            let (mut s, host) = state(snap);
            let (title, detail, action, event) = if command == "skills" {
                (
                    "No skills discovered",
                    "Open Skill directories",
                    "Reload skills",
                    Event::Choices {
                        conversation: "room".into(),
                        command: command.into(),
                        title: "Skills".into(),
                        choices: vec![Choice::new("reload", "Reload skills").with_setting(
                            "",
                            SettingRole::Toolbar,
                            "",
                        )],
                    },
                )
            } else {
                (
                    "No MCP servers configured",
                    "Add a server to connect external tools.",
                    "Add a server",
                    Event::Panel {
                        conversation: "room".into(),
                        panel: PanelSpec::new("servers", command, "MCP servers", "")
                            .with_empty_state(
                                "No MCP servers configured",
                                "Add a server to connect external tools.",
                            )
                            .with_actions(vec![Choice::new("add", "Add a server").with_setting(
                                "",
                                SettingRole::Toolbar,
                                "",
                            )]),
                    },
                )
            };
            s.apply(event);
            let mut rt = Runtime::new(s, crate::view::window, (width, 800.), Env::new(true, 1.));
            rt.frame(0.);
            let elements = rt.elements();
            let label = |prefix: &str| {
                elements
                    .iter()
                    .find(|e| e.text.as_deref().is_some_and(|v| v.starts_with(prefix)))
                    .unwrap()
            };
            let title = label(title);
            let help = label(detail);
            assert_eq!(title.target[0], help.target[0]);
            assert!(help.target[1] >= title.target[1] + title.target[3]);
            assert!(help.target[0] + help.target[2] <= width && !help.text_cut);
            styles.push((
                title.text_style.clone().unwrap(),
                help.text_style.clone().unwrap(),
            ));
            press_label(&mut rt, action);
            let argument = if command == "skills" { "reload" } else { "add" };
            assert_eq!(
                host.try_recv().unwrap().command,
                crate::view::invoke(command, argument)
            );
        }
        assert_eq!(styles[0], styles[1]);
    }
}

#[test]
fn diagnostics_navigation_and_report_actions_keep_the_host_command_at_both_widths() {
    for width in [520., 1240.] {
        let mut snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
        for command in ["voice", "mcp", "skills", "diagnostics"] {
            snap.commands.push(CommandSpec::new(command, command));
        }
        let (s, host) = state(snap);
        let mut rt = Runtime::new(s, crate::view::window, (width, 800.), Env::new(true, 1.));
        rt.frame(0.);
        press_label(&mut rt, "Voice");
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("voice", "settings")
        );
        let panel = PanelSpec::new("summary", "diagnostics", "Diagnostics · Overview", "Report")
            .with_sections(vec![PanelSection::new(
                "Recent incident",
                "The provider refused this request.",
            )])
            .with_actions(vec![
                Choice::new("checks", "Run local checks").with_setting(
                    "",
                    SettingRole::Toolbar,
                    "",
                ),
            ])
            .with_dismiss("dismiss");
        rt.state.apply(Event::Panel {
            conversation: "room".into(),
            panel,
        });
        rt.invalidate();
        rt.frame(0.);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.label.as_deref() == Some("Copy diagnostic report"))
        );
        press_label(&mut rt, "Run local checks");
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("diagnostics", "checks")
        );
        press_label(&mut rt, "Skills");
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("skills", "")
        );
    }
}
