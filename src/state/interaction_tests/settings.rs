use super::*;
use roomkit_tui::protocol::{Choice, PanelSection, PanelSpec, SettingRole};

#[test]
fn tool_switches_keep_the_filtered_list_scrolled_and_focused() {
    let mut snap = Snapshot::new("room", "Test", Actor::new("agent", "Agent"));
    snap.commands.push(CommandSpec::new("mcp", "Servers"));
    let (mut s, host) = state(snap);
    let panel = |last_on| {
        let actions = (0..30)
            .map(|i| {
                let checked = i == 29 && last_on;
                Choice::new(format!("toggle-{i}"), format!("export-{i}"))
                    .with_setting_switch("Tools", checked)
            })
            .collect();
        PanelSpec::new("tools", "mcp", "MCP tools", "").with_actions(actions)
    };
    s.apply(Event::Panel {
        conversation: "room".into(),
        panel: panel(false),
    });
    s.dialogs.filter.replace_text("export");
    let mut rt = Runtime::new(s, crate::view::window, (820., 560.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let scroll = "settings-panel-tools";
    let (x, y) = rt.find(scroll).unwrap();
    rt.wheel(x, y, -10_000.);
    for _ in 0..60 {
        rt.frame(1. / 60.);
    }
    assert_eq!(rt.scroll_at_bottom(scroll), Some(true));
    let switch = |rt: &Runtime<State>| {
        rt.elements()
            .into_iter()
            .find(|e| e.role == "switch" && e.label.as_deref() == Some("export-29"))
            .unwrap()
    };
    let node = switch(&rt);
    assert!(
        node.visible[3] > 0.,
        "switch bounds {:?}, rect {:?}, visible {:?}",
        node.target,
        node.rect,
        node.visible
    );
    let [left, top, width, height] = node.visible;
    let (x, y) = (left + width - 30., top + height / 2.);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
    let request = host.try_recv().unwrap();
    assert_eq!(request.command, crate::view::invoke("mcp", "toggle-29"));
    rt.state.apply(Event::PanelUpdated {
        conversation: "room".into(),
        panel: panel(true),
    });
    rt.state.apply(Event::Reply {
        request: request.id,
        error: None,
    });
    rt.invalidate();
    rt.frame(0.);
    assert_eq!(rt.state.dialogs.filter.text, "export");
    assert_eq!(rt.scroll_at_bottom(scroll), Some(true));
    assert_eq!(switch(&rt).visible[1], top);
    assert!(switch(&rt).focused);
    rt.key(rune::KeyEvent {
        key: rune::Key::Text(" ".into()),
        mods: Default::default(),
    });
    rt.frame(0.);
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("mcp", "toggle-29")
    );
}

#[test]
fn skills_reload_and_switch_keep_the_catalogue_open_while_the_name_opens_details() {
    let mut snap = Snapshot::new("room", "Test", Actor::new("agent", "Agent"));
    snap.commands.push(CommandSpec::new("skills", "Skills"));
    let (mut s, host) = state(snap);
    let list = |enabled| Event::Choices {
        conversation: "room".into(),
        command: "skills".into(),
        title: "Skills for Reviewer".into(),
        choices: vec![
            Choice::new("reload", "Reload skills").with_setting("", SettingRole::Refresh, ""),
            Choice::new("open:review", "review")
                .with_setting(
                    "User",
                    SettingRole::Row,
                    if enabled { "enabled" } else { "disabled" },
                )
                .with_inline_switch(
                    if enabled {
                        "disable-review"
                    } else {
                        "enable-review"
                    },
                    enabled,
                ),
        ],
    };
    s.apply(list(false));
    s.dialogs.filter.replace_text("review");
    let mut rt = Runtime::new(s, crate::view::window, (680., 580.), Env::new(true, 1.));
    rt.frame(0.);
    let original = rt.state.dialogs.generation;
    for (role, label, arg, checked) in [
        ("button", "Reload skills", "reload", false),
        (
            "switch",
            "Enable review for this agent",
            "enable-review",
            true,
        ),
        (
            "switch",
            "Enable review for this agent",
            "disable-review",
            false,
        ),
    ] {
        press_role(&mut rt, role, label);
        let request = host.try_recv().unwrap();
        assert_eq!(request.command, crate::view::invoke("skills", arg));
        rt.state.apply(Event::Reply {
            request: request.id,
            error: None,
        });
        rt.invalidate();
        rt.frame(0.);
        assert!(rt.state.session.picker().is_some());
        rt.state.apply(list(checked));
        rt.invalidate();
        rt.frame(0.);
        assert_eq!(rt.state.dialogs.generation, original);
        assert_eq!(rt.state.dialogs.filter.text, "review");
    }
    press_role(&mut rt, "button", "review");
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("skills", "open:review")
    );
}

#[test]
fn font_licenses_are_available_offline_without_a_host_command() {
    let snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
    let (s, host) = state(snap);
    let mut rt = Runtime::new(s, crate::view::window, (1180., 720.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    press_label(&mut rt, "Settings");
    press_role(&mut rt, "menuitem", "Font licenses");
    assert!(rt.scroll_max_f64("font-licenses").unwrap().1 > 0.);
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some(crate::FONT_LICENSES))
    );
    press_label(&mut rt, "Close");
    assert!(rt.find("font-licenses").is_none());
    assert!(host.try_recv().is_err());
}

#[test]
fn settings_menu_and_submenu_use_the_rail_typography() {
    let mut snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
    snap.commands.push(CommandSpec::new("agents", "Agents"));
    let (s, _host) = state(snap);
    let mut rt = Runtime::new(s, crate::view::window, (1180., 800.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let font = |rt: &Runtime<State>, label: &str| {
        rt.elements()
            .into_iter()
            .find(|e| e.text.as_deref() == Some(label))
            .unwrap_or_else(|| panic!("Missing text {label}"))
            .text_style
            .unwrap()
    };
    let item = font(&rt, "Settings");
    let section = font(&rt, "Workspace");
    press_label(&mut rt, "Settings");
    assert_eq!(font(&rt, "Agents"), item);
    assert_eq!(font(&rt, "AI setup"), section);
    press_role(&mut rt, "menuitem", "Sidebar layout");
    assert_eq!(font(&rt, "Fit to window"), item);
}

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
        for command in ["voice", "mcp", "skills", "diagnostics", "executors"] {
            snap.commands.push(CommandSpec::new(command, command));
        }
        let (s, host) = state(snap);
        let mut rt = Runtime::new(s, crate::view::window, (width, 800.), Env::new(true, 1.));
        rt.frame(0.);
        rt.set_system_reduced_motion(true);
        assert!(
            !rt.elements()
                .iter()
                .any(|e| e.label.as_deref() == Some("Executors"))
        );
        press_label(&mut rt, "Settings");
        assert!(
            !rt.elements()
                .iter()
                .any(|e| e.label.as_deref() == Some("Providers"))
        );
        press_role(&mut rt, "menuitem", "Executors");
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("executors", "")
        );
        press_label(&mut rt, "Settings");
        press_role(&mut rt, "menuitem", "Voice");
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("voice", "settings")
        );
        let panel = PanelSpec::new("summary", "diagnostics", "Diagnostics · Overview", "Report")
            .with_sections(vec![PanelSection::from_details(
                "Storage",
                vec![
                    roomkit_tui::protocol::PanelDetail::new(
                        "Log file",
                        "/project/logs/diagnostics.jsonl",
                    )
                    .mono(),
                ],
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
        let nodes = rt.elements();
        assert!(
            nodes
                .iter()
                .any(|e| e.role == "description-list" && e.label.as_deref() == Some("Storage"))
        );
        assert!(nodes.iter().any(|e| e.role == "term"));
        assert!(
            nodes
                .iter()
                .any(|e| e.text.as_deref() == Some("/project/logs/diagnostics.jsonl"))
        );
        press_label(&mut rt, "Run local checks");
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("diagnostics", "checks")
        );
        press_label(&mut rt, "Settings");
        press_role(&mut rt, "menuitem", "Skills");
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("skills", "")
        );
    }
}

#[test]
fn settings_headers_align_titles_subtitles_and_close_at_both_widths() {
    use roomkit_tui::protocol::ModelLibraryEntry;

    for width in [520., 1240.] {
        let mut bounds = Vec::new();
        for (command, title, subtitle) in [
            (
                "models",
                "Model library",
                "Browse and download local models",
            ),
            ("voice", "Voice settings", "Voice agents and audio devices"),
            ("skills", "Skills", "Global and project skills"),
        ] {
            let mut snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
            snap.commands.push(CommandSpec::new(command, command));
            let (mut s, host) = state(snap);
            let choices = if command == "models" {
                vec![
                    Choice::new("source", "Browse").with_model_library(ModelLibraryEntry::Source {
                        name: "Mirai".into(),
                        runtime: "Uzu".into(),
                        available: true,
                    }),
                    Choice::new("transfers", "Downloads")
                        .with_model_library(ModelLibraryEntry::Transfers),
                ]
            } else {
                vec![Choice::new("item", "Entry")]
            };
            s.apply(Event::Choices {
                conversation: "room".into(),
                command: command.into(),
                title: format!("{title} · {subtitle}"),
                choices,
            });
            let mut rt = Runtime::new(s, crate::view::window, (width, 740.), Env::new(true, 1.));
            rt.frame(0.);
            let elements = rt.elements();
            let by_text = |value| {
                elements
                    .iter()
                    .find(|e| e.text.as_deref() == Some(value))
                    .unwrap()
            };
            let title = elements
                .iter()
                .find(|e| e.role == "heading" && e.text.as_deref() == Some(title))
                .unwrap();
            let subtitle = by_text(subtitle);
            let close = elements
                .iter()
                .find(|e| e.label.as_deref() == Some("Close"))
                .unwrap();
            assert!(
                subtitle.target[1] >= title.target[1] + title.target[3],
                "{command} {width}: {:?} {:?}",
                title.target,
                subtitle.target
            );
            assert!(!title.text_cut && !subtitle.text_cut);
            if command == "models" {
                assert!(by_text("Downloads").target[1] >= close.target[1] + close.target[3]);
            }
            bounds.push((
                title.target[..2].to_vec(),
                subtitle.target[..2].to_vec(),
                close.target,
                title.text_style.clone(),
                subtitle.text_style.clone(),
            ));
            if command == "voice" {
                press_label(&mut rt, "Close");
                assert_eq!(
                    host.try_recv().unwrap().command,
                    crate::view::invoke("voice", "dismiss-settings")
                );
            }
        }
        assert!(
            bounds.windows(2).all(|pair| pair[0] == pair[1]),
            "{bounds:?}"
        );
    }
}

#[test]
fn process_output_refreshes_in_place_and_uses_the_current_host_actions() {
    use roomkit_tui::protocol::PanelDetail;
    for width in [520., 1240.] {
        let mut snap = Snapshot::new("room", "Review", Actor::new("agent", "Agent"));
        snap.commands
            .push(CommandSpec::new("processes", "Processes"));
        let (mut s, host) = state(snap);
        let spec = |output: &str| {
            let command = PanelSection::from_details(
                "Command",
                vec![PanelDetail::new("Command", "cargo test").mono()],
            );
            let facts =
                PanelSection::from_details("Execution", vec![PanelDetail::new("Agent", "Build")]);
            let mut streams = PanelSection::new("Output", "Following latest output");
            streams
                .details
                .push(PanelDetail::new("stdout", output).mono());
            PanelSpec::new("job", "processes", "Process details · Running", "")
                .with_sections(vec![command, facts, streams])
                .with_actions(vec![
                    Choice::new("job:stop", "Stop process").with_setting(
                        "",
                        SettingRole::Destructive,
                        "",
                    ),
                    Choice::new("job:list", "Back to running processes").with_setting(
                        "",
                        SettingRole::Back,
                        "",
                    ),
                ])
                .with_dismiss("job:dismiss")
        };
        s.apply(Event::Panel {
            conversation: "room".into(),
            panel: spec("Building…"),
        });
        let mut rt = Runtime::new(s, crate::view::window, (width, 780.), Env::new(true, 1.));
        let clipboard = rune::clipboard::memory();
        rt.use_clipboard(&clipboard);
        rt.frame(0.);
        let generation = rt.state.dialogs.generation;
        rt.state.apply(Event::PanelUpdated {
            conversation: "room".into(),
            panel: spec("Built.\n"),
        });
        rt.invalidate();
        rt.frame(0.);
        assert_eq!(generation, rt.state.dialogs.generation);
        press_label(&mut rt, "Copy stdout");
        assert_eq!(&*clipboard.text().unwrap(), "Built.\n");
        press_label(&mut rt, "Copy command");
        assert_eq!(&*clipboard.text().unwrap(), "cargo test");
        press_label(&mut rt, "Stop process");
        assert_eq!(
            host.try_recv().unwrap().command,
            crate::view::invoke("processes", "job:stop")
        );
    }
}

thread_local! {
    static MEASURED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Each text of `MEASURED` on one line, as wide as it needs.
fn natural_lines(s: &State, _: &mut rune::Cx<State>) -> rune::El {
    let lines = MEASURED.with(|m| m.borrow().clone());
    rune::col().children(
        lines
            .iter()
            .map(|line| rune::row().child(rune::text(line).font(s.kit.caption()).nowrap())),
    )
}

/// How wide a description list label is on one line.
fn natural_width(label: &str) -> f32 {
    MEASURED.with(|m| *m.borrow_mut() = vec![label.to_owned()]);
    let (s, _host) = state(Snapshot::new("room", "Test", Actor::new("agent", "Agent")));
    let mut rt = Runtime::new(s, natural_lines, (2000., 200.), Env::new(true, 1.));
    rt.frame(0.);
    let line = rt
        .elements()
        .into_iter()
        .find(|e| e.text.as_deref() == Some(label));
    line.unwrap().rect[2]
}

/// A label's words break only at spaces: one wider than its column ran into
/// the value beside it.
#[test]
fn detail_labels_stay_inside_their_column() {
    use roomkit_tui::protocol::PanelDetail;
    let long = "A_VARIABLE_NAME_LONGER_THAN_ANY_COLUMN_HOLDS";
    let sections = [
        ("Server", vec!["Program", "Status"]),
        (
            "Variables",
            vec!["SPOTIFY_CLIENT_SECRET", "GITHUB_PERSONAL_ACCESS_TOKEN"],
        ),
        ("Others", vec![long, "Program"]),
    ]
    .map(|(title, labels)| {
        let details = labels
            .iter()
            .map(|l| PanelDetail::new(*l, "Saved privately"))
            .collect();
        PanelSection::from_details(title, details)
    });
    let mut snap = Snapshot::new("room", "Test", Actor::new("agent", "Agent"));
    snap.commands.push(CommandSpec::new("mcp", "Servers"));
    let (mut s, _host) = state(snap);
    let panel = PanelSpec::new("server", "mcp", "Server", "").with_sections(sections.to_vec());
    s.apply(Event::Panel {
        conversation: "room".into(),
        panel,
    });
    let mut rt = Runtime::new(s, crate::view::window, (1180., 800.), Env::new(true, 1.));
    rt.frame(0.);
    let labels: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|e| e.text.as_deref().is_some_and(|t| t != "Saved privately"))
        .filter_map(|e| Some((e.text?, e.rect)))
        .collect();
    let column = |label: &str| -> Vec<f32> {
        let shown = labels.iter().filter(|(t, _)| t == label);
        shown.map(|(_, r)| r[2]).collect()
    };
    for label in [
        "SPOTIFY_CLIENT_SECRET",
        "GITHUB_PERSONAL_ACCESS_TOKEN",
        long,
    ] {
        let width = column(label)[0];
        assert!(natural_width(label) <= width, "{label}: {width}");
    }
    // Short labels keep Rune's column; long ones widen theirs beside the
    // values, up to a point past which each label stands above its value.
    let [aligned, stacked] = column("Program")[..] else {
        panic!("Expected one label per section")
    };
    let widened = column("SPOTIFY_CLIENT_SECRET")[0];
    assert!(
        aligned == 112. && widened < stacked / 2.,
        "{aligned} {widened}"
    );
    assert_eq!(column(long)[0], stacked);
}
