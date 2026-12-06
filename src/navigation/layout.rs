use super::item;
use crate::state::State;
use rune::El;
use rune_kit::{Kit, Menu, MenuItem, Placement};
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
    choosing: bool,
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
        self.choosing = false;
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

    pub(crate) fn overlay(&self) -> bool {
        self.mode == Mode::Hover
    }

    pub(crate) fn reserves_icons(&self, width: f32) -> bool {
        self.mode != Mode::Responsive || width < 760.
    }

    pub(crate) fn compact(&self, width: f32) -> bool {
        self.reserves_icons(width)
            && !(self.overlay() && (self.hovered || self.keyboard_focus || self.choosing))
    }
}

pub(super) fn menu(s: &State, compact: bool, k: &Kit, layer: &mut Vec<El>) -> El {
    let trigger = item(
        "Sidebar layout",
        &rune_kit::shell::SIDEBAR,
        compact,
        s.rail.choosing,
        k,
        |s, _| {
            s.rail.choosing = !s.rail.choosing;
        },
    );
    let mut menu = Menu::new("sidebar-layout")
        .trigger(trigger)
        .placement(Placement::TopStart)
        .min_width(176.)
        .open(s.rail.choosing)
        .on_close(|s: &mut State| s.rail.choosing = false);
    for (mode, label, value) in Mode::OPTIONS {
        menu = menu.item(MenuItem::new(label).checked(s.rail.mode == mode).on_select(
            move |s: &mut State| {
                if let Err(error) = s.rail.select(mode, value) {
                    s.session
                        .report_error(format!("Could not save sidebar layout: {error}"));
                }
            },
        ));
    }
    menu.build(k, layer)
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
        assert!(!load().compact(1024.));
        load().select(Mode::Icons, "icons").unwrap();
        assert!(load().compact(1024.));
        load().select(Mode::Hover, "hover").unwrap();
        assert!(load().overlay());
        std::fs::write(&path, "unknown").unwrap();
        assert!(!load().compact(1024.));
    }
}
