//! The root belongs to the window, never to a conversation or an agent message.
mod actions;
mod menu;
mod view;

use cap_std::fs::Dir;
use rune::task::{Reply, spawn_reply};
use rune_kit::{FileNode, TreeModel, natural_cmp, shell::TabDragState};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read},
    path::PathBuf,
    sync::Arc,
};

use actions::{Action, Prompt};
pub(crate) use view::{shortcut, toggle};

const MAX_TEXT_BYTES: usize = 512 * 1024;
const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;
// Cache the listing's identity so a stale prompt cannot silently act on a replacement.
type Node = FileNode<u64>;
type Job<T> = Reply<io::Result<T>>;

pub(crate) type Link = fn(&str, &str) -> Option<String>;
pub(crate) type Updates = Box<dyn FnMut() -> Option<Vec<String>>>;

pub(crate) struct Explorer {
    pub(crate) link: Option<Link>,
    pub(crate) updates: Option<Updates>,
    requested: Option<String>,
    root: Arc<Dir>,
    name: String,
    tree: TreeModel<Node>,
    folders: BTreeMap<String, Job<Vec<Node>>>,
    notice: Option<String>,
    tabs: Vec<Tab>,
    active: Option<String>,
    drag: TabDragState,
    // Only the focused pane survives when the window has room for one.
    pane: Pane,
    show_tree: bool,
    tree_anchor: Option<(String, f32)>,
    chat_ratio: f32,
    expanded: BTreeSet<String>,
    writable: bool,
    menu: Option<(String, Option<rune::PointerPress>)>,
    prompt: Option<Prompt>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pane {
    Conversation,
    Tree,
    Preview,
}

struct Tab {
    stale: bool,
    path: String,
    content: Content,
    offset: std::rc::Rc<std::cell::Cell<f32>>,
}

enum Content {
    Loading(Job<Preview>),
    Ready(Preview),
    Error(String),
}

enum Preview {
    Text(String),
    Image(rune::Pixels, String),
}

fn finish<T>(job: &mut Job<T>) -> Option<io::Result<T>> {
    job.take()
        .map(|result| result.unwrap_or_else(|e| Err(io::Error::other(e))))
}

impl Explorer {
    pub(crate) fn from_workspace(workspace: &mut crate::Workspace) -> io::Result<Option<Self>> {
        let Some(root) = workspace.file_root.take() else {
            return Ok(None);
        };
        let mut explorer = Self::new(root, workspace.file_actions)?;
        explorer.show_tree = !workspace.menu_on_startup;
        explorer.link = workspace.file_link;
        explorer.updates = workspace.file_updates.take();
        Ok(Some(explorer))
    }

    pub(crate) fn new(path: PathBuf, writable: bool) -> io::Result<Self> {
        let root = Dir::open_ambient_dir(&path, cap_std::ambient_authority())?;
        let mut explorer = Self {
            link: None,
            updates: None,
            requested: None,
            root: Arc::new(root),
            name: path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned(),
            tree: TreeModel::new().key("project-tree"),
            folders: BTreeMap::new(),
            notice: None,
            tabs: Vec::new(),
            active: None,
            drag: TabDragState::new(),
            pane: Pane::Conversation,
            show_tree: true,
            tree_anchor: None,
            chat_ratio: 0.5,
            expanded: BTreeSet::new(),
            writable,
            menu: None,
            prompt: None,
        };
        explorer.list("");
        Ok(explorer)
    }

    pub(crate) fn show_conversation(&mut self) {
        self.pane = Pane::Conversation;
    }

    fn refresh(&mut self) {
        self.expanded = (0..self.tree.visible_len())
            .filter_map(|i| self.tree.visible_id(i))
            .filter(|id| self.tree.is_expanded(id))
            .map(str::to_owned)
            .collect();
        self.tree.clear();
        self.folders.clear();
        self.notice = None;
        self.list("");
    }

    fn list(&mut self, id: &str) {
        if self.folders.contains_key(id) || self.tree.has_children(id) {
            return;
        }
        let root = self.root.clone();
        let path = id.to_owned();
        match spawn_reply("list project folder", None, move || {
            list_folder(&root, &path)
        }) {
            Ok(job) => {
                self.notice = None;
                self.folders.insert(id.to_owned(), job);
            }
            Err(e) => self.notice = Some(e.to_string()),
        }
    }

    pub(crate) fn request_link(&mut self, command: &str, argument: &str) -> bool {
        let Some(path) = self.link.and_then(|link| link(command, argument)) else {
            return false;
        };
        if path.chars().any(char::is_control)
            || path.split('/').any(|part| matches!(part, "" | "." | ".."))
            || !std::path::Path::new(&path)
                .components()
                .all(|p| matches!(p, std::path::Component::Normal(_)))
        {
            return false;
        }
        self.requested = Some(path);
        true
    }

    fn poll_host(&mut self, tx: &mut rune::Tx) -> bool {
        let mut changed = false;
        if let Some(paths) = self.updates.as_mut().and_then(|poll| poll()) {
            for tab in &mut self.tabs {
                if paths.is_empty()
                    || paths
                        .iter()
                        .any(|p| std::path::Path::new(&tab.path).starts_with(p))
                {
                    tab.stale = true;
                }
            }
            self.refresh();
            changed = true;
        }
        if let Some(id) = self.requested.take() {
            if let Some(tab) = self.tabs.iter_mut().find(|t| t.path == id) {
                tab.content = load(self.root.clone(), id.clone());
                tab.stale = false;
            }
            self.open_path(&id, tx);
            changed = true;
        }
        changed
    }

    pub(crate) fn poll(&mut self, tx: &mut rune::Tx) -> bool {
        let mut changed = self.poll_action(tx) | self.poll_host(tx);
        let mut reopen = Vec::new();
        self.folders.retain(|id, job| {
            let Some(result) = finish(job) else {
                return true;
            };
            changed = true;
            let parent = (!id.is_empty()).then_some(id.as_str());
            match result {
                Ok(entries) => {
                    if entries.is_empty() {
                        self.tree.set_branch(id, false);
                    }
                    for node in entries {
                        let key = node.path.clone();
                        if node.dir {
                            self.tree.insert_branch(parent, &key, node);
                            if self.expanded.remove(&key) {
                                self.tree.set_expanded(&key, true);
                                reopen.push(key);
                            }
                        } else {
                            self.tree.insert(parent, &key, node);
                            if self.active.as_ref() == Some(&key) {
                                self.tree.reveal(&key, tx);
                            }
                        }
                    }
                }
                Err(e) => {
                    self.tree.set_expanded(id, false);
                    let folder = parent.unwrap_or(&self.name);
                    self.notice = Some(format!("Cannot list {folder}. {e}"));
                }
            }
            false
        });
        for folder in reopen {
            self.list(&folder);
        }
        for tab in &mut self.tabs {
            if let Content::Loading(job) = &mut tab.content
                && let Some(result) = finish(job)
            {
                tab.content = match result {
                    Ok(preview) => Content::Ready(preview),
                    Err(e) => Content::Error(e.to_string()),
                };
                changed = true;
            }
        }
        changed
    }

    fn open(&mut self, id: &str, tx: &mut rune::Tx) {
        if !self.tree.get(id).is_some_and(|node| !node.dir) {
            return;
        }
        self.open_path(id, tx);
    }

    fn open_path(&mut self, id: &str, tx: &mut rune::Tx) {
        if !self.tabs.iter().any(|tab| tab.path == id) {
            self.tabs.push(Tab {
                stale: false,
                path: id.to_owned(),
                content: load(self.root.clone(), id.to_owned()),
                offset: Default::default(),
            });
        }
        self.active = Some(id.to_owned());
        self.pane = Pane::Preview;
        tx.scroll_into_view_in("file-tabs", format!("t-{id}"));
    }

    fn select(&mut self, id: &str, tx: &mut rune::Tx) {
        if self.tabs.iter().any(|tab| tab.path == id) {
            self.active = Some(id.to_owned());
            self.pane = Pane::Preview;
            self.tree.reveal(id, tx);
        }
    }

    fn close(&mut self, id: &str, tx: &mut rune::Tx) {
        let Some(index) = self.tabs.iter().position(|tab| tab.path == id) else {
            return;
        };
        // Dropping the tab drops its reply as well. Late reads cannot reopen it.
        self.tabs.remove(index);
        if self.active.as_deref() != Some(id) {
            return;
        }
        if let Some(tab) = self.tabs.get(index).or_else(|| self.tabs.last()) {
            self.active = Some(tab.path.clone());
            self.tree.reveal(&tab.path, tx);
            tx.scroll_into_view_in("file-tabs", format!("t-{}", tab.path));
        } else {
            self.active = None;
            self.tree.clear_selection();
            if self.show_tree {
                self.pane = Pane::Tree;
                tx.focus_when_shown("project-tree", false);
            } else {
                self.pane = Pane::Conversation;
                tx.focus_when_shown("composer", false);
            }
        }
    }

    fn current(&self) -> Option<&Tab> {
        let id = self.active.as_deref()?;
        self.tabs.iter().find(|tab| tab.path == id)
    }
}

fn list_folder(root: &Dir, parent: &str) -> io::Result<Vec<Node>> {
    let mut entries = Vec::new();
    for entry in root.read_dir(if parent.is_empty() { "." } else { parent })? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if !kind.is_dir() && !kind.is_file() {
            continue;
        }
        // Never build a filesystem path by lossily converting a non-UTF-8 name.
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if entries.len() == MAX_ENTRIES {
            return Err(io::Error::other("More than 10,000 entries in this folder."));
        }
        let path = if parent.is_empty() {
            name.clone()
        } else {
            format!("{parent}/{name}")
        };
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::DirEntryExt;
            Some(entry.ino())
        };
        #[cfg(windows)]
        let identity = {
            use cap_fs_ext::DirEntryExt;
            // A listing alone does not tell it: this opens the file.
            entry.full_metadata().ok().as_ref().map(actions::identity)
        };
        #[cfg(not(any(unix, windows)))]
        let identity = None;
        entries.push(Node {
            path,
            name,
            dir: kind.is_dir(),
            data: if kind.is_file() { identity } else { None },
        });
    }
    entries.sort_by(|a, b| {
        b.dir
            .cmp(&a.dir)
            .then_with(|| natural_cmp(&a.name, &b.name))
    });
    Ok(entries)
}

fn load(root: Arc<Dir>, path: String) -> Content {
    match spawn_reply("read project file", None, move || {
        read_preview(&root, &path)
    }) {
        Ok(job) => Content::Loading(job),
        Err(e) => Content::Error(e.to_string()),
    }
}

fn read_preview(root: &Dir, path: &str) -> io::Result<Preview> {
    let meta = root.symlink_metadata(path)?;
    if !meta.is_file() {
        return Err(io::Error::other("Only regular files can be opened."));
    }
    let too_large =
        || io::Error::other("Previews are limited to 512 KiB of text or 8 MiB per image.");
    if meta.len() > MAX_IMAGE_BYTES {
        return Err(too_large());
    }
    // Open relative to the directory handle even if a parent was replaced after listing.
    let file = root.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("Only regular files can be opened."));
    }
    let mut data = Vec::new();
    file.take(MAX_IMAGE_BYTES + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX_IMAGE_BYTES {
        return Err(too_large());
    }
    let limits = rune::ImageLimits::new().with_max_pixels(16_000_000);
    if let Ok((_, kind)) = rune::probe_raster_with_format(&data, limits) {
        let format = match kind {
            rune::RasterFormat::Png => image::ImageFormat::Png,
            rune::RasterFormat::Jpeg => image::ImageFormat::Jpeg,
            _ => {
                return Err(io::Error::other(
                    "Only PNG and JPEG images can be previewed.",
                ));
            }
        };
        let mut image = crate::image_picker::upright(&data, format)
            .ok_or_else(|| io::Error::other("Could not decode this image."))?;
        let dimensions = format!("{} × {}", image.width(), image.height());
        if image.width().max(image.height()) > 1600 {
            image = image.thumbnail(1600, 1600);
        }
        let pixels =
            rune::Pixels::from_rgba(image.width(), image.height(), image.into_rgba8().into_raw());
        return Ok(Preview::Image(pixels, dimensions));
    }
    if data.len() > MAX_TEXT_BYTES {
        return Err(too_large());
    }
    let unsupported = || {
        io::Error::other(
            "Preview unavailable. Choose UTF-8 text or a PNG or JPEG up to 16 megapixels.",
        )
    };
    if data.contains(&0) {
        return Err(unsupported());
    }
    String::from_utf8(data)
        .map(Preview::Text)
        .map_err(|_| unsupported())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_bounded_text_and_supported_image_contents_can_be_previewed() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let f = Explorer::new(dir.into(), false).unwrap();
        fs::write(dir.join("text.png"), "plain text").unwrap();
        fs::write(dir.join("binary"), b"abc\0def").unwrap();
        fs::write(dir.join("invalid"), [0xFF]).unwrap();
        fs::write(dir.join("large"), vec![b'x'; MAX_TEXT_BYTES + 1]).unwrap();
        fs::create_dir(dir.join("sub")).unwrap();
        assert!(
            matches!(read_preview(&f.root, "text.png"), Ok(Preview::Text(s)) if s == "plain text")
        );
        for file in ["invalid", "binary", "large", "sub", "missing"] {
            assert!(read_preview(&f.root, file).is_err(), "{file}");
        }
        for format in [image::ImageFormat::Png, image::ImageFormat::Jpeg] {
            image::RgbImage::new(7, 5)
                .save_with_format(dir.join("photo.txt"), format)
                .unwrap();
            assert!(
                matches!(read_preview(&f.root, "photo.txt"), Ok(Preview::Image(pixels, _)) if pixels.size() == (7, 5))
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_directory_replaced_after_listing_cannot_escape_the_project() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(temp.path().join("outside"), "private").unwrap();
        symlink("../outside", root.join("link")).unwrap();
        let f = Explorer::new(root.clone(), false).unwrap();
        let entries = list_folder(&f.root, "").unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "sub");
        fs::remove_dir(root.join("sub")).unwrap();
        symlink("..", root.join("sub")).unwrap();
        assert!(list_folder(&f.root, "sub").is_err());
        for path in ["link", "../outside", "sub/outside"] {
            assert!(read_preview(&f.root, path).is_err(), "{path}");
        }
    }
}
