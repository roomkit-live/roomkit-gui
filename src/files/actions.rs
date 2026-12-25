//! File operations are initiated by the user and scoped to the host's directory.
use super::{Explorer, Job, finish, load};
use cap_std::fs::{Dir, OpenOptions};
use rune::{TextEdit, Tx, task::spawn_reply};
use std::io;

#[derive(Clone)]
pub(super) enum Action {
    Create(String), // Parent directory, empty at the root.
    Rename(String),
    Delete(String),
}

#[derive(Debug)]
pub(super) enum Change {
    Created(String),
    Renamed(String, String),
    Deleted(String),
}

#[cfg(unix)]
fn identity(metadata: &cap_std::fs::Metadata) -> u64 {
    use cap_std::fs::MetadataExt;
    metadata.ino()
}

/// Not the creation time: Windows gives a new file the one of the file that
/// had its name a few seconds before.
#[cfg(windows)]
pub(super) fn identity(metadata: &cap_std::fs::Metadata) -> u64 {
    use cap_fs_ext::MetadataExt;
    metadata.ino()
}

pub(super) struct Prompt {
    pub action: Action,
    pub name: TextEdit,
    pub error: Option<String>,
    pub pending: Option<Job<Change>>,
}

pub(super) fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

impl Explorer {
    pub(super) fn ask(&mut self, action: Action, tx: &mut Tx) {
        self.menu = None;
        if !self.writable || self.prompt.is_some() {
            return;
        }
        let mut name = TextEdit::default();
        if let Action::Rename(path) = &action {
            let file = split(path).1;
            name = TextEdit::new(file);
            let end = file.rfind('.').filter(|i| *i > 0).unwrap_or(file.len());
            name.set_selection(0, end);
        }
        tx.focus_when_shown(
            if matches!(action, Action::Delete(_)) {
                "file-cancel"
            } else {
                "file-name"
            },
            false,
        );
        self.prompt = Some(Prompt {
            action,
            name,
            error: None,
            pending: None,
        });
    }

    pub(super) fn submit(&mut self) {
        let Some(prompt) = self.prompt.as_mut() else {
            return;
        };
        if !self.writable || prompt.pending.is_some() {
            return;
        }
        let action = prompt.action.clone();
        let expected = match &action {
            Action::Create(_) => None,
            Action::Rename(path) | Action::Delete(path) => {
                self.tree.get(path).and_then(|node| node.data)
            }
        };
        let name = prompt.name.text.clone();
        let root = self.root.clone();
        prompt.error = None;
        match spawn_reply("change project file", None, move || {
            action.apply(&root, &name, expected)
        }) {
            Ok(job) => prompt.pending = Some(job),
            Err(error) => prompt.error = Some(error.to_string()),
        }
    }

    pub(super) fn poll_action(&mut self, tx: &mut Tx) -> bool {
        let Some(result) = self
            .prompt
            .as_mut()
            .and_then(|p| p.pending.as_mut())
            .and_then(finish)
        else {
            return false;
        };
        let mut prompt = self.prompt.take().unwrap();
        let change = match result {
            Ok(path) => path,
            Err(error) => {
                prompt.pending = None;
                prompt.error = Some(if error.kind() == io::ErrorKind::AlreadyExists {
                    "That name is already in use. Choose a different name.".into()
                } else {
                    error.to_string()
                });
                if !matches!(prompt.action, Action::Delete(_)) {
                    tx.focus_when_shown("file-name", false);
                }
                self.prompt = Some(prompt);
                return true;
            }
        };
        self.refresh();
        match &change {
            Change::Created(path) => {
                let parent = split(path).0;
                if !parent.is_empty() {
                    self.expanded.insert(parent.to_owned());
                }
                self.close(path, tx); // A stale tab can outlive the file on disk.
                self.open_path(path, tx);
            }
            Change::Renamed(old, path) => {
                self.close(path, tx);
                if let Some(tab) = self.tabs.iter_mut().find(|t| &t.path == old) {
                    tab.stale = false;
                    tab.path.clone_from(path);
                    tab.content = load(self.root.clone(), path.clone());
                    if self.active.as_ref() == Some(old) {
                        self.active = Some(path.clone());
                        tx.scroll_into_view_in("file-tabs", format!("t-{path}"));
                    }
                }
            }
            Change::Deleted(path) => self.close(path, tx),
        }
        true
    }
}

impl Action {
    fn apply(&self, root: &Dir, name: &str, expected: Option<u64>) -> io::Result<Change> {
        let (parent, old) = match self {
            Self::Create(dir) => (dir.as_str(), None),
            Self::Rename(path) | Self::Delete(path) => {
                let (dir, file) = split(path);
                (dir, Some(file))
            }
        };
        if !matches!(self, Self::Delete(_))
            && (name.trim().is_empty()
                || matches!(name, "." | "..")
                || name.contains(['/', '\\', ':'])
                || name.chars().any(char::is_control))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Enter a single file name without path separators or control characters.",
            ));
        }
        let dir = root.open_dir(if parent.is_empty() { "." } else { parent })?;
        let new_path = || {
            if parent.is_empty() {
                name.to_owned()
            } else {
                format!("{parent}/{name}")
            }
        };
        if let Some(old) = old {
            let metadata = dir.symlink_metadata(old)?;
            if !metadata.is_file() {
                return Err(io::Error::other("Only regular files can be changed."));
            }
            #[cfg(any(unix, windows))]
            if expected.is_some_and(|id| identity(&metadata) != id) {
                return Err(io::Error::other(
                    "The file was replaced. Refresh the tree and check the new file first.",
                ));
            }
        }
        match self {
            Self::Delete(path) => {
                dir.remove_file(split(path).1)?;
                Ok(Change::Deleted(path.clone()))
            }
            Self::Rename(path) => {
                rename_new(&dir, split(path).1, name)?;
                Ok(Change::Renamed(path.clone(), new_path()))
            }
            Self::Create(_) => {
                dir.open_with(name, OpenOptions::new().write(true).create_new(true))?;
                Ok(Change::Created(new_path()))
            }
        }
    }
}

// A preflight existence check alone would let a concurrent writer lose data.
#[cfg(any(target_vendor = "apple", target_os = "linux", target_os = "android"))]
fn rename_new(dir: &Dir, old: &str, new: &str) -> io::Result<()> {
    use rustix::fs::{RenameFlags, renameat_with};
    // Both arguments are single names in the same opened parent directory.
    renameat_with(dir, old, dir, new, RenameFlags::NOREPLACE)?;
    Ok(())
}

#[cfg(not(any(target_vendor = "apple", target_os = "linux", target_os = "android")))]
fn rename_new(dir: &Dir, old: &str, new: &str) -> io::Result<()> {
    dir.hard_link(old, dir, new)?;
    dir.remove_file(old).map_err(|e| {
        io::Error::other(format!(
            "Both names now exist. Could not remove the original. {e}"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn operations_are_local_to_one_directory_and_never_overwrite() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path();
        let root = Dir::open_ambient_dir(project, cap_std::ambient_authority()).unwrap();
        fs::create_dir(project.join("src")).unwrap();
        fs::write(project.join("src/keep"), "original").unwrap();
        let create = Action::Create("src".into());
        let rename = Action::Rename("src/keep".into());
        for bad in [
            "", " ", ".", "..", "../out", "dir/a", "/out", "x\\y", "c:out", "a\0b", "a\nb",
        ] {
            assert_eq!(
                create.apply(&root, bad, None).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
            assert_eq!(
                rename.apply(&root, bad, None).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
        create.apply(&root, ".notes", None).unwrap();
        assert!(create.apply(&root, "keep", None).is_err());
        assert!(rename.apply(&root, ".notes", None).is_err());
        assert!(Action::Delete("src".into()).apply(&root, "", None).is_err());
        assert!(
            Action::Rename("src".into())
                .apply(&root, "out", None)
                .is_err()
        );
        assert_eq!(
            fs::read_to_string(project.join("src/keep")).unwrap(),
            "original"
        );
        assert_eq!(fs::read(project.join("src/.notes")).unwrap(), b"");
    }

    #[cfg(unix)]
    #[test]
    fn stale_entries_cannot_target_links_or_leave_the_project() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        fs::create_dir(&project).unwrap();
        fs::write(temp.path().join("keep"), "private").unwrap();
        symlink("..", project.join("outside")).unwrap();
        symlink("../keep", project.join("link")).unwrap();
        symlink("missing", project.join("dangling")).unwrap();
        fs::write(project.join("local"), "local").unwrap();
        let root = Dir::open_ambient_dir(&project, cap_std::ambient_authority()).unwrap();
        assert!(
            Action::Create("outside".into())
                .apply(&root, "x", None)
                .is_err()
        );
        assert!(
            Action::Rename("local".into())
                .apply(&root, "dangling", None)
                .is_err()
        );
        for path in ["outside/keep", "../keep", "link", "dangling"] {
            assert!(Action::Rename(path.into()).apply(&root, "x", None).is_err());
            assert!(Action::Delete(path.into()).apply(&root, "", None).is_err());
        }
        assert_eq!(
            fs::read_to_string(temp.path().join("keep")).unwrap(),
            "private"
        );
        assert!(project.join("link").is_symlink());
        assert!(project.join("dangling").is_symlink());
    }
}
