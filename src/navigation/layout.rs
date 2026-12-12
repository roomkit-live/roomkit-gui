use crate::state::State;
use rune_kit::{MenuEntry, MenuItem};
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Responsive,
    Icons,
    Hover,
}

impl Mode {
    const OPTIONS: [(Self, &str, &str); 3] = [
        (Self::Responsive, "Fit to window", "responsive"),
        (Self::Icons, "Icons only", "icons"),
        (Self::Hover, "Expand on hover", "hover"),
    ];
}

#[derive(Default)]
pub(crate) struct Rail {
    mode: Mode,
    pub(super) hovered: bool,
    pub(super) keyboard_focus: bool,
    pub(super) menu_open: bool,
    layout_open: bool,
    file: Option<PathBuf>,
}

impl Rail {
    pub(crate) fn load() -> Self {
        let config = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                if cfg!(windows) {
                    return env::var_os("APPDATA").map(PathBuf::from);
                }
                let home = env::home_dir()?;
                Some(home.join(if cfg!(target_os = "macos") {
                    "Library/Application Support"
                } else {
                    ".config"
                }))
            });
        Self::from_file(config.map(|dir| dir.join("roomkit-gui/sidebar-layout")))
    }

    fn from_file(file: Option<PathBuf>) -> Self {
        let saved = file.as_ref().and_then(|p| fs::read_to_string(p).ok());
        let mode = Mode::OPTIONS
            .iter()
            .find(|(_, _, value)| Some(*value) == saved.as_deref().map(str::trim))
            .map_or(Mode::default(), |(mode, _, _)| *mode);
        Self {
            mode,
            file,
            ..Self::default()
        }
    }

    fn select(&mut self, mode: Mode, value: &str) -> io::Result<()> {
        self.close_menu();
        self.mode = mode;
        if let Some(file) = &self.file {
            let directory = file.parent().ok_or(io::ErrorKind::InvalidInput)?;
            fs::create_dir_all(directory)?;
            let mut tmp = tempfile::NamedTempFile::new_in(directory)?;
            writeln!(tmp, "{value}")?;
            tmp.persist(file)?;
        }
        Ok(())
    }

    pub(super) fn close_menu(&mut self) {
        self.menu_open = false;
        self.layout_open = false;
    }

    pub(crate) fn overlay(&self) -> bool {
        self.mode == Mode::Hover
    }

    pub(crate) fn reserves_icons(&self, width: f32, project: bool) -> bool {
        self.mode != Mode::Responsive || width < if project { 920. } else { 760. }
    }

    pub(crate) fn compact(&self, width: f32, project: bool) -> bool {
        self.reserves_icons(width, project)
            && !(self.overlay() && (self.hovered || self.keyboard_focus || self.menu_open))
    }
}

pub(super) fn menu_item(s: &State) -> MenuItem {
    let options = Mode::OPTIONS
        .into_iter()
        .map(|(mode, label, value)| {
            MenuEntry::item(MenuItem::new(label).checked(s.rail.mode == mode).on_select(
                move |s: &mut State| {
                    if let Err(error) = s.rail.select(mode, value) {
                        s.session
                            .report_error(format!("Could not save sidebar layout: {error}"));
                    }
                },
            ))
        })
        .collect();
    MenuItem::new("Sidebar layout")
        .key("sidebar-layout")
        .icon(&rune_kit::shell::SIDEBAR)
        .submenu(options, s.rail.layout_open)
        .on_submenu(|s: &mut State, open| s.rail.layout_open = open)
        .on_select(|s: &mut State| s.rail.layout_open = true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_open_rail_intercepts_clicks_in_its_padding() {
        use roomkit_tui::protocol::{Actor, Event, Snapshot};
        let mut state = State::default();
        state.apply(Event::Snapshot(Snapshot::new(
            "room",
            "Project",
            Actor::new("a", "Agent"),
        )));
        state.rail.mode = Mode::Hover;
        let mut rt = rune::Runtime::new(
            state,
            |s, _| {
                let rail = crate::navigation::rail(
                    s,
                    s.session.snapshot().unwrap(),
                    1000.,
                    false,
                    0.,
                    &mut vec![],
                );
                rune::el()
                    .w_full()
                    .h_full()
                    .child(
                        rune::el()
                            .w_full()
                            .h_full()
                            .on_press(|s: &mut State| s.session.report_error("covered workspace")),
                    )
                    .child(rail.pin(Some(0.), Some(0.), None, Some(0.)))
            },
            (1000., 680.),
            rune::Env::new(true, 1.),
        );
        rt.set_system_reduced_motion(true);
        rt.frame(0.);
        rt.pointer_move(25., 350.);
        rt.frame(0.);
        assert!(rt.state.rail.hovered);
        rt.pointer_move(200., 350.);
        rt.frame(0.);
        assert!(rt.state.rail.hovered);
        rt.pointer_down(200., 350.);
        rt.pointer_up(200., 350.);
        rt.frame(0.);
        assert!(rt.state.session.error().is_none());
    }

    #[test]
    fn sidebar_layout_survives_relaunch_and_recovers_from_an_unknown_setting() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences/sidebar-layout");
        let load = || Rail::from_file(Some(path.clone()));
        assert!(!load().compact(1024., false));
        load().select(Mode::Icons, "icons").unwrap();
        assert!(load().compact(1024., false));
        load().select(Mode::Hover, "hover").unwrap();
        assert!(load().overlay());
        std::fs::write(&path, "unknown").unwrap();
        assert!(!load().compact(1024., false));
    }
}
