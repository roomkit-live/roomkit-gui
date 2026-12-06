use super::*;
use roomkit_tui::protocol::{Choice, PanelSection, PanelSpec, SettingRole};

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
