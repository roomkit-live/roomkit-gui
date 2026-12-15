use super::{press_label, press_role, state};
use crate::{files::Explorer, state::State};
use roomkit_tui::protocol::{Actor, Event, Permission, Snapshot};
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use std::{
    fs,
    time::{Duration, Instant},
};

fn snapshot() -> Snapshot {
    Snapshot::new("room", "Project", Actor::new("agent", "Agent"))
}

fn wait_for(rt: &mut Runtime<State>, key: &str) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while rt.find(key).is_none() {
        rt.update(|s, tx| {
            s.files.as_mut().unwrap().poll(tx);
        });
        rt.frame(1. / 60.);
        assert!(Instant::now() < deadline, "Missing {key}");
        std::thread::yield_now();
    }
    rt.frame(0.5);
}

fn shortcut(rt: &mut Runtime<State>, c: char, shift: bool) {
    rt.key(KeyEvent {
        key: Key::Command(c),
        mods: Mods {
            cmd: true,
            shift,
            ..Mods::default()
        },
    });
    rt.frame(0.);
}

#[test]
fn startup_menu_keeps_the_project_tree_available_on_demand() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("note.txt"), "hello").unwrap();
    let mut workspace = crate::Workspace::default()
        .with_file_explorer(root.path())
        .with_menu_on_startup();
    let (mut s, host) = state(snapshot());
    s.files = Explorer::from_workspace(&mut workspace).unwrap();
    let mut rt = Runtime::new(s, crate::view::window, (1180., 800.), Env::new(true, 1.));
    rt.frame(0.);
    assert!(rt.find("navigation-scroll").is_some());
    assert!(rt.find("project-tree").is_none());
    assert!(rt.find("composer").is_some());
    press_role(&mut rt, "radio", "Files");
    wait_for(&mut rt, "note.txt");
    shortcut(&mut rt, 'e', true);
    assert!(rt.find("navigation-scroll").is_some());
    assert!(rt.find("project-tree").is_none());
    assert!(host.try_recv().is_err());
}

#[test]
fn files_are_opt_in_and_never_displace_a_permission_request() {
    let (s, host) = state(snapshot());
    let mut rt = Runtime::new(s, crate::view::window, (960., 680.), Env::new(true, 1.));
    rt.frame(0.);
    shortcut(&mut rt, 'e', true);
    assert!(rt.find("Files").is_none());
    assert!(rt.find("project-workspace").is_none());
    let temp = tempfile::tempdir().unwrap();
    let mut workspace = crate::Workspace::default().with_file_explorer(temp.path());
    rt.state.files = Explorer::from_workspace(&mut workspace).unwrap();
    rt.invalidate();
    rt.frame(0.);
    assert!(rt.find("project-tree").is_some());
    rt.state.apply(Event::RunStarted {
        conversation: "room".into(),
        run: "run".into(),
        answers: None,
    });
    rt.state.apply(Event::PermissionRequested {
        conversation: "room".into(),
        permission: Permission::new("permit", "agent", "run", "Write a note", "note.txt"),
    });
    rt.invalidate();
    rt.frame(0.);
    shortcut(&mut rt, 'e', true);
    assert!(rt.find("project-workspace").is_none());
    assert!(rt.find("project-tree").is_none());
    assert_eq!(rt.state.session.permissions().len(), 1);
    assert!(host.try_recv().is_err());
}

#[test]
fn files_open_by_path_beside_the_conversation_and_preserve_the_draft() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(root.join("src/demo.rs"), "fn main() {}").unwrap();
    fs::write(root.join("demo.rs"), "fn other() {}").unwrap();
    let (mut s, host) = state(snapshot());
    s.files = Some(Explorer::new(root.into(), false).unwrap());
    s.edit.replace_text("keep this");
    let mut rt = Runtime::new(s, crate::view::window, (1180., 740.), Env::new(true, 1.));
    rt.frame(0.);
    wait_for(&mut rt, "demo.rs");
    assert!(
        rt.elements()
            .iter()
            .all(|e| e.label.as_deref() != Some("New file"))
    );
    assert!(rt.find("src/demo.rs").is_none());
    press_role(&mut rt, "treeitem", "demo.rs");
    wait_for(&mut rt, "source-demo.rs");
    press_role(&mut rt, "treeitem", "src");
    wait_for(&mut rt, "src/demo.rs");
    press_role(&mut rt, "treeitem", "demo.rs");
    wait_for(&mut rt, "source-src/demo.rs");
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("fn main() {}"))
    );
    press_role(&mut rt, "tab", "demo.rs");
    assert!(rt.find("source-demo.rs").is_some());
    press_role(&mut rt, "treeitem", "demo.rs");
    assert_eq!(rt.elements().iter().filter(|e| e.role == "tab").count(), 2);
    shortcut(&mut rt, 'w', false);
    assert!(rt.find("source-demo.rs").is_some());
    let tree = rt.find("project-tree").unwrap().0;
    let chat = rt.find("composer").unwrap().0;
    let preview = rt.find("file-preview").unwrap().0;
    assert!(tree < chat && chat < preview && preview < 1180.);
    assert!(rt.find("navigation-scroll").is_none());
    assert!(rt.find("navigation-rail").unwrap().0 < 125.);
    let divider = rt.find("file-divider").unwrap();
    press_role(&mut rt, "radio", "Menu");
    assert!(rt.find("navigation-scroll").is_some());
    assert_eq!(rt.find("file-divider"), Some(divider));
    assert!(rt.find("source-demo.rs").is_some());
    assert!(rt.find("project-tree").is_none());
    assert!(rt.find("composer").is_some());
    assert_eq!(rt.state.edit.text, "keep this");
    press_role(&mut rt, "radio", "Files");
    assert!(rt.find("src/demo.rs").is_some());
    assert!(rt.find("navigation-scroll").is_none());
    assert_eq!(rt.find("file-divider"), Some(divider));
    assert!(rt.find("source-demo.rs").is_some());
    shortcut(&mut rt, 'w', false);
    assert!(rt.find("file-preview").is_none());
    assert!(host.try_recv().is_err());
}

#[test]
fn narrow_window_can_switch_between_tree_and_preview_and_reload_changes() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("résumé.txt");
    fs::write(&path, "Version 1").unwrap();
    let (mut s, _host) = state(snapshot());
    s.files = Some(Explorer::new(root.path().into(), false).unwrap());
    let mut rt = Runtime::new(s, crate::view::window, (480., 610.), Env::new(true, 1.));
    rt.frame(0.);
    press_label(&mut rt, "Files");
    wait_for(&mut rt, "résumé.txt");
    press_role(&mut rt, "treeitem", "résumé.txt");
    wait_for(&mut rt, "source-résumé.txt");
    assert!(rt.find("project-tree").is_none());
    fs::write(&path, "Version 2").unwrap();
    press_label(&mut rt, "Reload file");
    wait_for(&mut rt, "source-résumé.txt");
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Version 2"))
    );
    press_label(&mut rt, "Files");
    assert!(rt.find("file-preview").is_none());
    assert!(rt.find("project-tree").is_some());
    press_label(&mut rt, "Show open files");
    assert!(rt.find("source-résumé.txt").is_some());
    press_label(&mut rt, "Back to conversation");
    assert!(rt.find("composer").is_some());
}

#[test]
fn switching_tabs_restores_the_reading_position() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("long.txt"),
        format!("{}\n", "line ".repeat(40)).repeat(120),
    )
    .unwrap();
    fs::write(root.path().join("second.txt"), "short").unwrap();
    let (mut s, _host) = state(snapshot());
    s.files = Some(Explorer::new(root.path().into(), false).unwrap());
    let mut rt = Runtime::new(s, crate::view::window, (1080., 650.), Env::new(true, 1.));
    rt.frame(0.);
    rt.update(|_, tx| tx.focus("composer", true));
    shortcut(&mut rt, 'e', true);
    assert!(rt.find("navigation-scroll").is_some());
    shortcut(&mut rt, 'e', true);
    wait_for(&mut rt, "long.txt");
    press_role(&mut rt, "treeitem", "long.txt");
    let key = "source-long.txt";
    wait_for(&mut rt, key);
    let (max_x, max_y) = rt.scroll_max_f64(key).unwrap();
    assert_eq!(max_x, 0.);
    assert!(max_y > 100.);
    rt.update(|_, tx| tx.scroll_to_instant(key, 0., 240.));
    rt.frame(0.);
    let position = rt.scroll_offset_f64(key).unwrap();
    assert!(position.1 > 100.);
    press_role(&mut rt, "radio", "Menu");
    assert_eq!(rt.scroll_offset_f64(key), Some(position));
    press_role(&mut rt, "radio", "Files");
    assert_eq!(rt.scroll_offset_f64(key), Some(position));
    press_role(&mut rt, "treeitem", "second.txt");
    wait_for(&mut rt, "source-second.txt");
    press_role(&mut rt, "tab", "long.txt");
    rt.frame(0.5);
    assert_eq!(rt.scroll_offset_f64(key), Some(position));
}

#[test]
fn long_tokens_wrap_to_the_preview_width_without_changing_the_source() {
    let root = tempfile::tempdir().unwrap();
    let source = format!("// https://example.org/{}\nfn main() {{}}", "a".repeat(480));
    fs::write(root.path().join("long.rs"), &source).unwrap();
    let (mut s, _host) = state(snapshot());
    s.files = Some(Explorer::new(root.path().into(), false).unwrap());
    let mut rt = Runtime::new(s, crate::view::window, (1080., 650.), Env::new(true, 1.));
    rt.frame(0.);
    wait_for(&mut rt, "long.rs");
    press_role(&mut rt, "treeitem", "long.rs");
    wait_for(&mut rt, "source-long.rs");

    let mut measure = |width| {
        rt.set_viewport((width, 650.), 1.);
        rt.frame(0.);
        rt.frame(0.5);
        let elements = rt.elements();
        let code = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("code") && e.path.contains("source-long.rs"))
            .unwrap();
        let preview = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("file-preview"))
            .unwrap()
            .target;
        assert_eq!(code.text.as_deref(), Some(source.as_str()));
        assert_eq!(rt.scroll_max_f64("source-long.rs").unwrap().0, 0.);
        assert!(code.target[0] + code.target[2] <= preview[0] + preview[2]);
        code.target
    };
    let narrow = measure(1080.);
    let wide = measure(2200.);
    let wider = measure(2600.);
    assert!(narrow[3] > wide[3]);
    assert!(wide[2] > narrow[2] && wide[2] <= 800.);
    assert_eq!(wide[2], wider[2]);
    assert_eq!(wide[3], wider[3]);
    assert_eq!(measure(1080.), narrow);
}

#[test]
fn the_keyboard_opens_an_image_and_closing_a_loading_tab_discards_its_reply() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("logo.png");
    image::RgbImage::new(12, 8).save(&path).unwrap();
    let (mut s, host) = state(snapshot());
    s.files = Some(Explorer::new(root.path().into(), false).unwrap());
    let mut rt = Runtime::new(s, crate::view::window, (1120., 670.), Env::new(true, 1.));
    rt.frame(0.);
    shortcut(&mut rt, 'e', true);
    shortcut(&mut rt, 'e', true);
    wait_for(&mut rt, "logo.png");
    key(&mut rt, Key::Down);
    assert!(rt.find("file-preview").is_none());
    key(&mut rt, Key::Enter);
    wait_for(&mut rt, "file-image");
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("12 × 8"))
    );
    assert!(rt.state.session.images().is_empty());
    assert!(host.try_recv().is_err());
    press_label(&mut rt, "Reload file");
    shortcut(&mut rt, 'w', false);
    fs::write(root.path().join("new.txt"), "new").unwrap();
    press_label(&mut rt, "Refresh file tree");
    wait_for(&mut rt, "new.txt");
    assert!(rt.find("file-preview").is_none());
}

#[test]
fn file_tabs_shrink_by_title_before_scrolling_to_the_active_file() {
    let root = tempfile::tempdir().unwrap();
    let names = [
        "a.rs",
        "project-configuration-schema.json",
        "settings.rs",
        "timeline.rs",
        "response.txt",
    ];
    for name in names {
        fs::write(root.path().join(name), name).unwrap();
    }
    let (mut s, _host) = state(snapshot());
    s.files = Some(Explorer::new(root.path().into(), false).unwrap());
    let mut rt = Runtime::new(s, crate::view::window, (2100., 690.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    wait_for(&mut rt, names[0]);
    for name in names {
        press_role(&mut rt, "treeitem", name);
        wait_for(&mut rt, &format!("source-{name}"));
    }
    let mut measure = |width| {
        rt.set_viewport((width, 690.), 1.);
        rt.frame(0.);
        rt.frame(0.5);
        let elements = rt.elements();
        let rect = |key| {
            elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap()
                .target
        };
        let short = rect("t-a.rs");
        let long = rect("t-project-configuration-schema.json");
        let strip = rect("file-tabs");
        let max = rt.scroll_max_f64("file-tabs-scroll").unwrap().0;
        let (x, _) = rt.find("t-response.txt").unwrap();
        let half = rect("t-response.txt")[2] / 2.;
        assert!(x - half >= strip[0] - 1. && x + half <= strip[0] + strip[2] + 1.);
        (short[2], long[2], max)
    };
    let wide = measure(2100.);
    let medium = measure(1450.);
    let narrow = measure(1020.);
    assert!(wide.1 > wide.0);
    assert!(medium.1 < wide.1 && medium.1 > medium.0);
    assert_eq!(medium.2, 0.);
    assert!(narrow.2 > 0.);
    assert_eq!(narrow.0, narrow.1);
}

#[test]
fn dragging_a_tab_keeps_its_file_active_and_close_follows_the_new_order() {
    let root = tempfile::tempdir().unwrap();
    let names = ["first.rs", "second.rs", "third.rs"];
    for name in names {
        fs::write(root.path().join(name), name).unwrap();
    }
    let (mut s, _host) = state(snapshot());
    s.files = Some(Explorer::new(root.path().into(), false).unwrap());
    let mut rt = Runtime::new(s, crate::view::window, (1210., 690.), Env::new(true, 1.));
    rt.frame(0.);
    wait_for(&mut rt, names[0]);
    for name in names {
        press_role(&mut rt, "treeitem", name);
        wait_for(&mut rt, &format!("source-{name}"));
    }
    let (x, y) = rt.find("t-first.rs").unwrap();
    let (end, _) = rt.find("t-second.rs").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    for delta in [10., 60., end - x] {
        rt.pointer_move(x + delta, y);
        rt.frame(1. / 60.);
    }
    rt.pointer_up(end, y);
    for _ in 0..30 {
        rt.frame(1. / 60.);
    }
    assert!(rt.find("source-first.rs").is_some());
    assert!(rt.find("t-second.rs").unwrap().0 < rt.find("t-first.rs").unwrap().0);
    shortcut(&mut rt, 'w', false);
    assert!(rt.find("source-third.rs").is_some());
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.);
}

#[test]
fn project_file_actions_change_the_disk_and_keep_the_correct_tabs() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(root.join("keep.txt"), "keep me").unwrap();
    let (mut s, host) = state(snapshot());
    s.files = Some(Explorer::new(root.into(), true).unwrap());
    let mut rt = Runtime::new(s, crate::view::window, (1380., 760.), Env::new(true, 1.));
    rt.frame(0.);
    wait_for(&mut rt, "src");
    press_role(&mut rt, "treeitem", "keep.txt");
    wait_for(&mut rt, "source-keep.txt");
    press_label(&mut rt, "Actions for src");
    rt.frame(0.4);
    press_role(&mut rt, "menuitem", "New file…");
    wait_for(&mut rt, "file-name");
    key(&mut rt, Key::Text("demo.rs".into()));
    key(&mut rt, Key::Enter);
    wait_for(&mut rt, "src/demo.rs");
    wait_for(&mut rt, "source-src/demo.rs");
    assert_eq!(fs::read(root.join("src/demo.rs")).unwrap(), b"");
    fs::write(root.join("src/demo.rs"), "fn demo() {}").unwrap();
    let (x, y) = rt.find("src/demo.rs").unwrap();
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.);
    rt.frame(0.4);
    press_role(&mut rt, "menuitem", "Rename…");
    wait_for(&mut rt, "file-name");
    key(&mut rt, Key::Text("renamed".into()));
    press_label(&mut rt, "Rename");
    wait_for(&mut rt, "src/renamed.rs");
    wait_for(&mut rt, "source-src/renamed.rs");
    assert!(!root.join("src/demo.rs").exists());
    assert_eq!(
        fs::read_to_string(root.join("src/renamed.rs")).unwrap(),
        "fn demo() {}"
    );
    assert!(rt.find("t-src/demo.rs").is_none());
    for confirm in [false, true] {
        press_label(&mut rt, "Actions for renamed.rs");
        rt.frame(0.4);
        press_role(&mut rt, "menuitem", "Delete…");
        wait_for(&mut rt, "file-confirm");
        assert!(root.join("src/renamed.rs").is_file());
        if confirm {
            press_label(&mut rt, "Delete permanently");
        } else {
            key(&mut rt, Key::Escape);
            assert!(rt.find("file-confirm").is_none());
        }
        rt.frame(0.5);
    }
    wait_for(&mut rt, "source-keep.txt");
    assert!(!root.join("src/renamed.rs").exists());
    assert!(rt.find("t-src/renamed.rs").is_none());
    assert_eq!(
        fs::read_to_string(root.join("keep.txt")).unwrap(),
        "keep me"
    );
    assert!(host.try_recv().is_err());
}

#[test]
fn creation_error_keeps_the_dialog_open_for_correction() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("taken"), "existing").unwrap();
    let (mut s, _host) = state(snapshot());
    s.files = Some(Explorer::new(temp.path().into(), true).unwrap());
    let mut rt = Runtime::new(s, crate::view::window, (1200., 720.), Env::new(true, 1.));
    rt.frame(0.);
    press_label(&mut rt, "New file");
    wait_for(&mut rt, "file-name");
    key(&mut rt, Key::Text("taken".into()));
    key(&mut rt, Key::Enter);
    wait_for(&mut rt, "file-error");
    assert_eq!(
        fs::read_to_string(temp.path().join("taken")).unwrap(),
        "existing"
    );
    press_label(&mut rt, "Cancel");
    rt.frame(0.5);
    press_label(&mut rt, "New file");
    wait_for(&mut rt, "file-name");
    key(&mut rt, Key::Text("résumé.md".into()));
    press_label(&mut rt, "Create");
    wait_for(&mut rt, "source-résumé.md");
    assert!(temp.path().join("résumé.md").is_file());
}

#[cfg(any(unix, windows))]
#[test]
fn deletion_refuses_a_replacement_at_the_same_path() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("demo");
    fs::write(&path, "old").unwrap();
    let (mut s, _host) = state(snapshot());
    s.files = Some(Explorer::new(temp.path().into(), true).unwrap());
    let mut rt = Runtime::new(s, crate::view::window, (1200., 720.), Env::new(true, 1.));
    rt.frame(0.);
    wait_for(&mut rt, "demo");
    press_label(&mut rt, "Actions for demo");
    rt.frame(0.4);
    press_role(&mut rt, "menuitem", "Delete…");
    wait_for(&mut rt, "file-confirm");
    fs::rename(&path, temp.path().join("old")).unwrap();
    fs::write(&path, "new").unwrap();
    press_label(&mut rt, "Delete permanently");
    wait_for(&mut rt, "file-error");
    assert_eq!(fs::read_to_string(&path).unwrap(), "new");
}

#[test]
fn the_agent_can_receive_a_message_while_reading_a_file() {
    use roomkit_tui::protocol::{Command, Item, Message};
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("note"), "local text").unwrap();
    let mut snap = snapshot();
    for id in 0..30 {
        snap.items.push(Item::Message(Message::new(
            id.to_string(),
            "agent",
            "Previous turn",
        )));
    }
    let (mut s, host) = state(snap);
    s.files = Some(Explorer::new(temp.path().into(), true).unwrap());
    let mut rt = Runtime::new(s, crate::view::window, (1180., 720.), Env::new(true, 1.));
    rt.frame(0.);
    wait_for(&mut rt, "note");
    rt.update(|_, tx| tx.scroll_to_instant("timeline-room", 0., 125.));
    rt.frame(0.);
    press_role(&mut rt, "treeitem", "note");
    wait_for(&mut rt, "source-note");
    assert_eq!(rt.scroll_offset_f64("timeline-room").unwrap().1, 125.);
    let (x, y) = rt.find("file-divider").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(x + 70., y);
    rt.frame(0.);
    rt.pointer_up(x + 70., y);
    rt.frame(0.3);
    let resized = rt.find("file-divider").unwrap();
    assert!(resized.0 > x + 40.);
    press_role(&mut rt, "radio", "Menu");
    assert_eq!(rt.find("file-divider"), Some(resized));
    assert_eq!(rt.scroll_offset_f64("timeline-room").unwrap().1, 125.);
    press_role(&mut rt, "radio", "Files");
    assert_eq!(rt.find("file-divider"), Some(resized));
    assert_eq!(rt.scroll_offset_f64("timeline-room").unwrap().1, 125.);
    rt.update(|_, tx| tx.focus("composer", true));
    rt.frame(0.);
    key(&mut rt, Key::Text("How do I run this?".into()));
    key(&mut rt, Key::Enter);
    assert!(
        matches!(host.try_recv().unwrap().command, Command::Submit {text,..} if text=="How do I run this?")
    );
    assert!(rt.find("source-note").is_some());
    assert!(rt.find("project-tree").is_some());
}

#[test]
fn medium_windows_keep_the_chat_visible_while_switching_file_panels() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("note"), "local text").unwrap();
    let (mut s, _host) = state(snapshot());
    s.files = Some(Explorer::new(temp.path().into(), false).unwrap());
    let mut rt = Runtime::new(s, crate::view::window, (860., 640.), Env::new(true, 1.));
    rt.frame(0.);
    wait_for(&mut rt, "note");
    press_role(&mut rt, "treeitem", "note");
    wait_for(&mut rt, "source-note");
    assert!(rt.find("project-tree").is_none());
    assert!(rt.find("composer").is_some());
    press_label(&mut rt, "Files");
    assert!(rt.find("project-tree").is_some());
    assert!(rt.find("composer").is_some());
    press_label(&mut rt, "Show open files");
    assert!(rt.find("source-note").is_some());
    assert!(rt.find("composer").is_some());
}

#[test]
fn the_sidebar_remembers_the_tree_scroll_position_when_returning_from_the_menu() {
    let root = tempfile::tempdir().unwrap();
    for i in 0..100 {
        fs::write(root.path().join(format!("row-{i:03}.txt")), "").unwrap();
    }
    let (mut s, _host) = state(snapshot());
    s.files = Some(Explorer::new(root.path().into(), false).unwrap());
    let mut rt = Runtime::new(s, crate::view::window, (1180., 650.), Env::new(true, 1.));
    rt.frame(0.);
    wait_for(&mut rt, "row-000.txt");
    rt.update(|_, tx| tx.scroll_key_to("row-060.txt", -7.));
    rt.frame(0.);
    let point = rt.find("row-061.txt").unwrap();
    press_role(&mut rt, "radio", "Menu");
    assert!(rt.find("project-tree").is_none());
    press_role(&mut rt, "radio", "Files");
    rt.frame(0.5);
    assert_eq!(rt.find("row-061.txt"), Some(point));
}

#[test]
fn the_project_tree_and_a_host_menu_share_the_same_sidebar() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("note"), "note").unwrap();
    let (mut s, _host) = state(snapshot());
    s.files = Some(Explorer::new(root.path().into(), false).unwrap());
    s.presentation = crate::Workspace::default()
        .with_sidebar(252., |_| rune::col().key("host-nav"))
        .presentation;
    let mut rt = Runtime::new(s, crate::view::window, (1260., 780.), Env::new(true, 1.));
    rt.frame(0.);
    wait_for(&mut rt, "note");
    assert!(rt.find("host-nav").is_none());
    press_role(&mut rt, "treeitem", "note");
    wait_for(&mut rt, "source-note");
    let divider = rt.find("file-divider").unwrap();
    press_role(&mut rt, "radio", "Menu");
    assert!(rt.find("host-nav").is_some());
    assert!(rt.find("project-tree").is_none());
    assert_eq!(rt.find("file-divider"), Some(divider));
    press_role(&mut rt, "radio", "Files");
    assert!(rt.find("host-nav").is_none());
    assert!(rt.find("project-tree").is_some());
    assert_eq!(rt.find("file-divider"), Some(divider));
}

#[test]
fn icons_only_keeps_the_logo_above_the_project_and_navigation_buttons() {
    let root = tempfile::tempdir().unwrap();
    let (mut s, _host) = state(snapshot());
    s.files = Some(Explorer::new(root.path().into(), false).unwrap());
    s.brand = Some(crate::theme::Brand::load(
        &rune::ImageCache::new(std::sync::Arc::new(|| {})),
        false,
    ));
    let mut rt = Runtime::new(s, crate::view::window, (1180., 740.), Env::new(true, 2.));
    rt.set_system_reduced_motion(true);
    rt.set_titlebar_inset(67.);
    rt.frame(0.);
    press_role(&mut rt, "radio", "Menu");
    press_label(&mut rt, "Settings");
    press_role(&mut rt, "menuitem", "Sidebar layout");
    for _ in 0..3 {
        rt.frame(1. / 60.);
    }
    press_role(&mut rt, "menuitemcheckbox", "Icons only");
    for width in [1180., 620.] {
        rt.set_viewport((width, 740.), 2.);
        rt.frame(0.);
        let [brand, folder, chat, commands] =
            ["brand", "Files", "Conversation", "Commands"].map(|key| rt.find(key).unwrap());
        assert!(brand.1 >= 38. && brand.1 < folder.1, "{brand:?} {folder:?}");
        assert!(folder.1 < chat.1 && chat.1 < commands.1);
        assert_eq!(chat.1 - folder.1, commands.1 - chat.1);
        for point in [folder, chat, commands] {
            assert!((point.0 - brand.0).abs() <= 1.);
        }
        press_label(&mut rt, "Files");
        assert!(rt.find("project-tree").is_some());
        press_role(&mut rt, "radio", "Menu");
        assert_eq!(rt.find("Files"), Some(folder));
    }
}

#[test]
fn expanded_sidebar_keeps_the_wordmark_above_the_switch_in_both_views() {
    let root = tempfile::tempdir().unwrap();
    let (mut s, _host) = state(snapshot());
    s.files = Some(Explorer::new(root.path().into(), false).unwrap());
    s.load_images(std::sync::Arc::new(rune::ImageCache::new(
        std::sync::Arc::new(|| {}),
    )));
    let mut rt = Runtime::new(s, crate::view::window, (1180., 740.), Env::new(true, 2.));
    rt.set_system_reduced_motion(true);
    for inset in [0., 67.] {
        rt.set_titlebar_inset(inset);
        rt.frame(0.);
        let header = |rt: &Runtime<State>| {
            let elements = rt.elements();
            let choice = elements
                .iter()
                .find(|e| e.key.as_deref() == Some("sidebar-choice"))
                .unwrap()
                .target;
            let logo = elements
                .iter()
                .find(|e| {
                    e.role == "img"
                        && e.label.as_deref() == Some("RoomKit")
                        && e.path.contains("sidebar-switch")
                })
                .unwrap()
                .target;
            assert!(logo[1] + logo[3] < choice[1]);
            assert_eq!(logo[2], 124.);
            assert!(choice[2] > logo[2]);
            (choice, logo)
        };
        let files_header = header(&rt);
        press_role(&mut rt, "radio", "Menu");
        assert_eq!(header(&rt), files_header);
        press_role(&mut rt, "radio", "Files");
        assert_eq!(header(&rt), files_header);
    }
}

#[test]
fn host_links_open_unlisted_paths_and_updates_mark_only_changed_tabs() {
    let temp = tempfile::tempdir().unwrap();
    fs::create_dir(temp.path().join("src")).unwrap();
    fs::write(temp.path().join("src/demo.rs"), "fn first() {}").unwrap();
    let (mut s, _host) = state(snapshot());
    let mut files = Explorer::new(temp.path().into(), false).unwrap();
    files.link = Some(|command, arg| (command == "open").then(|| arg.to_owned()));
    assert!(!files.request_link("other", "src/demo.rs"));
    for bad in ["../outside", "/absolute", "dir/../file", "", "bad\nname"] {
        assert!(!files.request_link("open", bad));
    }
    assert!(files.request_link("open", "src/demo.rs"));
    s.files = Some(files);
    let mut rt = Runtime::new(s, crate::view::window, (1180., 740.), Env::new(true, 1.));
    rt.frame(0.);
    wait_for(&mut rt, "source-src/demo.rs");
    for (path, stale) in [("other", false), ("src/demo.rs", true)] {
        let mut batch = Some(vec![path.to_owned()]);
        rt.update(|s, tx| {
            let files = s.files.as_mut().unwrap();
            files.updates = Some(Box::new(move || batch.take()));
            files.poll(tx);
        });
        rt.frame(0.);
        assert_eq!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("Changed on disk · src/demo.rs")),
            stale
        );
    }
    press_label(&mut rt, "Reload file");
    wait_for(&mut rt, "source-src/demo.rs");
    assert!(
        !rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Changed on disk · src/demo.rs"))
    );
}

#[test]
fn clicking_an_offered_file_in_a_panel_or_sidebar_opens_the_local_preview() {
    use roomkit_tui::protocol::{
        Choice, CommandSpec, PanelSpec, SidebarAction, SidebarContent, SidebarEntry,
        SidebarSection, SidebarSpec,
    };
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("test.rs"), "fn first() {}").unwrap();
    for panel in [true, false] {
        let mut snap = snapshot();
        snap.commands.push(CommandSpec::new("files", "Files"));
        let (mut s, host) = state(snap);
        let mut files = Explorer::new(temp.path().into(), false).unwrap();
        files.link = Some(|command, arg| {
            if command == "files" {
                arg.strip_prefix("open:").map(str::to_owned)
            } else {
                None
            }
        });
        s.files = Some(files);
        s.details = Some(true);
        if panel {
            s.apply(Event::Panel {
                conversation: "room".into(),
                panel: PanelSpec::new(
                    "panel",
                    "files",
                    "Files · this conversation",
                    "Open a project file",
                )
                .with_actions(vec![
                    Choice::new("open:test.rs", "test.rs").with_description("Created"),
                ])
                .with_dismiss("dismiss"),
            });
        } else {
            s.apply(Event::SidebarChanged {
                conversation: "room".into(),
                sidebar: Some(SidebarSpec::new(
                    "Session",
                    vec![
                        SidebarSection::new(
                            "Files",
                            SidebarContent::Entries {
                                entries: vec![
                                    SidebarEntry::new("test.rs")
                                        .with_detail("Created")
                                        .with_action(SidebarAction::new("files", "open:test.rs")),
                                ],
                            },
                        )
                        .with_action(SidebarAction::new("files", "")),
                    ],
                )),
            });
        }
        let mut rt = Runtime::new(s, crate::view::window, (1240., 800.), Env::new(true, 1.));
        rt.set_system_reduced_motion(true);
        rt.frame(0.);
        press_label(&mut rt, "test.rs");
        wait_for(&mut rt, "source-test.rs");
        assert_eq!(rt.state.details, Some(false));
        if panel {
            assert_eq!(
                host.try_recv().unwrap().command,
                crate::view::invoke("files", "dismiss")
            );
        }
        assert!(host.try_recv().is_err());
    }
}

#[test]
fn icons_only_puts_new_conversation_immediately_below_the_logo_before_files() {
    use roomkit_tui::protocol::CommandSpec;
    let root = tempfile::tempdir().unwrap();
    let mut snap = snapshot();
    snap.commands.push(CommandSpec::new("new", "New"));
    snap.commands.push(CommandSpec::new("resume", "Resume"));
    let (mut s, host) = state(snap);
    s.history = Some(crate::history::History::new(Box::new(|_| {
        std::sync::mpsc::channel().1
    })));
    s.files = Some(Explorer::new(root.path().into(), false).unwrap());
    s.brand = Some(crate::theme::Brand::load(
        &rune::ImageCache::new(std::sync::Arc::new(|| {})),
        false,
    ));
    let mut rt = Runtime::new(s, crate::view::window, (1180., 740.), Env::new(true, 2.));
    rt.set_system_reduced_motion(true);
    rt.set_titlebar_inset(67.);
    rt.frame(0.);
    press_role(&mut rt, "radio", "Menu");
    press_label(&mut rt, "Settings");
    press_role(&mut rt, "menuitem", "Sidebar layout");
    for _ in 0..3 {
        rt.frame(1. / 60.);
    }
    press_role(&mut rt, "menuitemcheckbox", "Icons only");
    for width in [1180., 620.] {
        rt.set_viewport((width, 740.), 2.);
        rt.frame(0.);
        let [brand, new, files, history] = ["brand", "New conversation", "Files", "Conversations"]
            .map(|key| rt.find(key).unwrap());
        assert!(brand.1 < new.1 && new.1 < files.1 && files.1 < history.1);
        assert_eq!(new.1 - brand.1, files.1 - new.1);
        assert_eq!(files.1 - new.1, history.1 - files.1);
        press_label(&mut rt, "Files");
        press_role(&mut rt, "radio", "Menu");
        assert_eq!(rt.find("New conversation"), Some(new));
    }
    press_label(&mut rt, "New conversation");
    assert_eq!(
        host.try_recv().unwrap().command,
        crate::view::invoke("new", "")
    );
    assert!(host.try_recv().is_err());
}
