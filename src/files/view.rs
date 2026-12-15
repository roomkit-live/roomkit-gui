use super::{Action, Content, Explorer, Node, Pane, Preview, Tab, load};
use crate::{
    navigation::{CHAT, MORE},
    state::{Page, State},
    theme::*,
};
use rune::{El, Icon, Key, KeyEvent, ScrollSpec, Tx, col, icon, row, text};
use rune_kit::{
    CodeView, IconButton, IconButtonVariant, Kit, ScrollBar, Tree, TreeItem, file_icon, glyphs,
    shell::{SplitPane, TabItem, TabOrientation, TabOverflow, TabStrip},
};

const CHAT_MIN: f32 = 360.;
const PREVIEW_MIN: f32 = 320.;
const MAX_SOURCE_WIDTH: f32 = 800.;

#[derive(Clone, Copy, Default)]
pub(crate) struct Layout {
    pub tree: f32,
    pub chat: f32,
    pub preview: f32,
}

static REFRESH: Icon = Icon {
    name: "refresh-project",
    view: 24.,
    body: r#"<path d="M20 10a8 8 0 1 0-1 7M20 4v6h-6" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub(super) fn files(s: &mut State) -> &mut Explorer {
    // Attached by the host for the lifetime of this window.
    s.files.as_mut().expect("Files view requires a project")
}

pub(crate) fn toggle(s: &mut State, tx: &mut Tx, show: bool) {
    if s.files.is_none() || s.navigation_locked() {
        return;
    }
    s.leave_dialog();
    s.page = Page::Conversation;
    s.details = Some(false);
    s.image_menu = false;
    let f = files(s);
    // Rune captures the first visible virtual row before unmounting the tree.
    if show {
        if let Some((id, offset)) = f.tree_anchor.take()
            && f.tree.visible_row(&id).is_some()
        {
            tx.scroll_key_to(id, offset);
        }
    } else {
        tx.read_anchor("rows", |s: &mut State, anchor, _| {
            files(s).tree_anchor = anchor
        });
    }
    f.show_tree = show;
    f.pane = if show { Pane::Tree } else { Pane::Conversation };
    tx.focus_when_shown(if show { "project-tree" } else { "composer" }, false);
}

fn back(s: &mut State, tx: &mut Tx) {
    files(s).show_conversation();
    tx.focus_when_shown("composer", false);
}

pub(crate) fn shortcut(s: &mut State, key: &KeyEvent, tx: &mut Tx, layout: Layout) -> bool {
    if s.files
        .as_ref()
        .is_none_or(|f| f.prompt.is_some() || f.menu.is_some())
        || s.modal()
        || s.closing
        || s.image_menu
        || s.camera_window.is_some()
    {
        return false;
    }
    let command = (key.mods.cmd || key.mods.ctrl) && !key.mods.alt;
    let letter = match &key.key {
        Key::Command(k) => k.to_ascii_lowercase(),
        Key::Text(t) if t.len() == 1 => char::from(t.as_bytes()[0]).to_ascii_lowercase(),
        _ => return false,
    };
    if command && key.mods.shift && letter == 'e' {
        if !tx.key_repeat() {
            toggle(s, tx, layout.tree == 0.);
        }
        return true;
    }
    if layout.preview == 0. {
        return false;
    }
    if command && !key.mods.shift && letter == 'w' {
        if !tx.key_repeat()
            && let Some(id) = files(s).active.clone()
        {
            files(s).close(&id, tx);
        }
        return true;
    }
    false
}

impl Explorer {
    pub(crate) fn layout(&self, width: f32, menu_width: f32) -> Layout {
        // The left slot holds either navigation or the tree. An icon rail expands
        // to the regular sidebar width when it needs to display paths.
        let tree_width = if menu_width >= 200. {
            menu_width
        } else {
            crate::navigation::rail_width(false, 0.)
        };
        let pair = CHAT_MIN + PREVIEW_MIN + 1.;
        let wide = width >= tree_width + pair;
        let preview = self.active.is_some()
            && (wide
                || self.pane == Pane::Preview
                || (!self.show_tree && width >= menu_width + pair));
        let tree = if !self.show_tree || (preview && !wide) {
            0.
        } else if width >= tree_width + CHAT_MIN {
            tree_width
        } else if self.pane == Pane::Tree {
            width
        } else {
            0.
        };
        let available = width - if tree > 0. { tree } else { menu_width };
        let mut layout = Layout {
            tree,
            chat: available,
            preview: 0.,
        };
        if preview {
            if available >= pair {
                let span = available - 1.;
                layout.chat = (span * self.chat_ratio).clamp(CHAT_MIN, span - PREVIEW_MIN);
                layout.preview = span - layout.chat;
            } else {
                layout.preview = available;
                layout.chat = 0.;
            }
        }
        layout
    }

    pub(crate) fn panels(
        &self,
        s: &State,
        layout: Layout,
        conversation: El,
        layer: &mut Vec<El>,
    ) -> El {
        let mut page = row().key("project-workspace").w_full().h_full();
        if layout.preview > 0.
            && let Some(tab) = self.current()
        {
            let viewer = self.viewer(&s.kit, layout, tab);
            let content = if layout.chat > 0. {
                let ratio = layout.chat / (layout.chat + layout.preview);
                SplitPane::horizontal(ratio, conversation, viewer)
                    .key("conversation-files")
                    .handle_key("file-divider")
                    .label("Resize conversation and files")
                    .min_sizes(CHAT_MIN, PREVIEW_MIN)
                    .divider_color(*LINE)
                    .active_color(*LIGHT)
                    .on_change(|s: &mut State, ratio| files(s).chat_ratio = ratio)
                    .on_double_press(|s: &mut State| files(s).chat_ratio = 0.5)
                    .build(&s.kit)
                    .grow(1.)
            } else {
                viewer
            };
            page = page.child(content);
        } else if layout.chat > 0. {
            page = page.child(conversation);
        }
        self.overlay(&s.kit, layer);
        page
    }

    fn viewer(&self, k: &Kit, layout: Layout, tab: &Tab) -> El {
        let mut bar = row()
            .key("file-toolbar")
            .w_full()
            .h(46.)
            .center_y()
            .px(8.)
            .gap(6.)
            .fill(*RAIL)
            .border_sides([0., 0., 1., 0.], *LINE);
        let mut available = layout.preview - 18.;
        if layout.chat == 0. {
            bar = bar.child(
                action(&CHAT, "Back to conversation")
                    .on_press(back)
                    .build(k),
            );
            available -= 40.;
        }
        col()
            .key("open-files")
            .w_full()
            .min_w(0.)
            .h_full()
            .child(bar.child(self.strip(k, available)))
            .child(tab.view(k))
    }

    pub(crate) fn sidebar(&self, s: &State, layout: Layout, titlebar_inset: f32) -> El {
        let k = &s.kit;
        let mut title = row()
            .w_full()
            .center_y()
            .gap(6.)
            .px(8.)
            .h(40.)
            .child(icon(&glyphs::FOLDER_OPEN, 16.).color(*LIGHT))
            .child(
                text(&self.name)
                    .font(k.ty.ui_medium)
                    .color(*INK)
                    .min_w(0.)
                    .grow(1.)
                    .truncate_middle()
                    .help(&self.name),
            );
        if self.writable {
            title = title.child(
                action(&glyphs::PLUS, "New file")
                    .on_press(|s: &mut State, tx: &mut Tx| {
                        files(s).ask(Action::Create(String::new()), tx)
                    })
                    .build(k),
            );
        }
        title = title.child(
            action(&REFRESH, "Refresh file tree")
                .on_press(|s: &mut State| files(s).refresh())
                .build(k),
        );
        if layout.preview == 0. && self.active.is_some() {
            title = title.child(
                action(&glyphs::FILE_CODE, "Show open files")
                    .on_press(|s: &mut State| files(s).pane = Pane::Preview)
                    .build(k),
            );
        }
        if layout.chat == 0. {
            title = title.child(
                action(&CHAT, "Back to conversation")
                    .on_press(back)
                    .build(k),
            );
        }
        let mut pane = col()
            .key("file-explorer")
            .w_full()
            .min_h(0.)
            .grow(1.)
            .px(8.)
            .pb(8.)
            .gap(6.)
            .child(title);
        if let Some(notice) = &self.notice {
            pane = pane.child(caption(notice).color(k.c.danger.fg).px(8.));
        } else if self.tree.is_empty() {
            pane = pane.child(
                caption(if self.folders.is_empty() {
                    "No files in this folder."
                } else {
                    "Loading files…"
                })
                .px(8.),
            );
        }
        let mut tree = Tree::new(
            |s: &State| &s.files.as_ref().unwrap().tree,
            |s: &mut State| &mut files(s).tree,
            Node::label,
        )
        .name("Project files")
        .scroll_bar(true)
        .on_toggle(|s, id, open, _| {
            if open {
                files(s).list(id);
            }
        })
        .on_select(|s, id, tx| {
            // Arrow keys move the cursor. Enter opens the file under it.
            if tx.press_point().is_some() {
                files(s).open(id, tx);
            }
        })
        .on_open(|s, id, tx| files(s).open(id, tx));
        if self.writable {
            let kit = k.clone();
            tree = tree
                .row(move |node, row| {
                    let id = node.path.clone();
                    let more = action(&MORE, "File actions")
                        .label(format!("Actions for {}", node.name))
                        .size_px(22., 22.)
                        .on_press(move |s: &mut State, _: &mut Tx| {
                            files(s).menu = Some((id.clone(), None));
                        })
                        .build(&kit)
                        .key(format!("file-menu-{}-trigger", node.path));
                    let rest = if row.selected { 1. } else { 0.45 };
                    TreeItem::file(node, row).trailing(
                        rune::row()
                            .hover_group()
                            .child(more.group_opacity(rest, 1.)),
                    )
                })
                .on_menu(|s, id, point, _| files(s).menu = Some((id.to_owned(), Some(point))));
        } else {
            tree = tree.row(TreeItem::file);
        }
        let tree = tree.build(s, k).grow(1.).min_h(0.);
        col()
            .key("navigation-rail")
            .w(layout.tree)
            .min_w(layout.tree)
            .h_full()
            .fill(*RAIL)
            .border_sides([0., 1., 0., 0.], *LINE)
            .child(crate::navigation::sidebar_switch(s, true, false, titlebar_inset, None).px(12.))
            .child(pane.child(tree))
    }

    fn strip(&self, k: &Kit, width: f32) -> El {
        let mut counts = std::collections::HashMap::new();
        for tab in &self.tabs {
            *counts.entry(tab.name()).or_insert(0) += 1;
        }
        let items = self.tabs.iter().map(|tab| {
            let name = tab.name();
            let title = if counts[name] > 1 {
                tab.path.as_str()
            } else {
                name
            };
            let title = if tab.stale {
                format!("● {title}")
            } else {
                title.to_owned()
            };
            TabItem::new(tab.path.as_str(), title)
                .icon(file_icon(name))
                .help(&tab.path)
        });
        TabStrip::new("file-tabs", TabOrientation::Horizontal)
            .label("Open files")
            .tabs(items)
            .active(self.active.as_deref())
            .viewport_width(Some(width.max(0.)))
            .overflow(TabOverflow::ShrinkThenScroll {
                min_width: 96.,
                max_width: 224.,
                pinned_width: 36.,
                fade_width: 12.,
            })
            .intrinsic_widths(true)
            .fill(*RAIL)
            .drag_state(&self.drag, |s: &mut State| &mut files(s).drag)
            .on_select(|s, id, tx| files(s).select(id, tx))
            .on_close(|s, id, tx| files(s).close(id, tx))
            .on_reorder(|s, change, _| {
                let tabs = &mut files(s).tabs;
                if change.to < tabs.len()
                    && tabs.get(change.from).is_some_and(|t| t.path == change.id)
                {
                    let tab = tabs.remove(change.from);
                    tabs.insert(change.to, tab);
                }
            })
            .build(k)
            .chain_on_layout_tx(|s: &mut State, _, tx| {
                // Resizing the split can push the selected file out of view.
                if let Some(id) = &files(s).active {
                    tx.scroll_into_view_in("file-tabs", format!("t-{id}"));
                }
                tx.live_only();
            })
    }
}

fn action(glyph: &'static Icon, label: &'static str) -> IconButton {
    IconButton::new(glyph)
        .variant(IconButtonVariant::GhostMuted)
        .label(label)
        .help(label)
}

impl Tab {
    fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    fn view(&self, k: &Kit) -> El {
        let path = self.path.clone();
        let header = row()
            .key("file-path")
            .w_full()
            .px(12.)
            .h(38.)
            .gap(8.)
            .center_y()
            .border_sides([0., 0., 1., 0.], *LINE)
            .child(
                text(if self.stale {
                    format!("Changed on disk · {path}")
                } else {
                    path.clone()
                })
                .color(if self.stale { k.c.warning.fg } else { *MUTED })
                .font(caption_font())
                .grow(1.)
                .min_w(0.)
                .truncate_middle()
                .help(&path),
            )
            .child(icon(&glyphs::LOCK, 13.).color(*MUTED).help("Read only"))
            .child(
                action(&REFRESH, "Reload file")
                    .on_press(move |s: &mut State| {
                        let f = files(s);
                        if let Some(tab) = f.tabs.iter_mut().find(|t| t.path == path) {
                            tab.stale = false;
                            tab.content = load(f.root.clone(), path.clone());
                        }
                    })
                    .build(k),
            );
        let content = match &self.content {
            Content::Loading(_) => caption("Loading file…").padding(16.),
            Content::Error(message) => caption(message).padding(16.),
            Content::Ready(Preview::Image(pixels, dimensions)) => col()
                .key("file-image")
                .w_full()
                .grow(1.)
                .min_h(0.)
                .padding(16.)
                .gap(12.)
                .items_center()
                .child(
                    rune::el()
                        .w_full()
                        .grow(1.)
                        .min_h(0.)
                        .pixels_fit(pixels, rune::SurfaceFit::Fit)
                        .role("img")
                        .label(&self.path),
                )
                .child(caption(dimensions)),
            Content::Ready(Preview::Text(source)) => {
                let key = format!("source-{}", self.path);
                let offset = self.offset.clone();
                let y = offset.get();
                col()
                    .key(&key)
                    .w_full()
                    .min_h(0.)
                    .grow(1.)
                    .items_center()
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .on_mount(move |_: &mut State, tx| {
                        tx.scroll_to_instant(&key, 0., y);
                        tx.live_only();
                    })
                    .on_scroll_offset(move |pos| offset.set(pos.offset[1]))
                    .child(
                        CodeView::new(source)
                            .language_opt(
                                rune_kit::syntax::lang_for_path(&self.path).map(str::to_owned),
                            )
                            .label(&self.path)
                            .plain()
                            .wrap_anywhere(true)
                            .by_line(true)
                            .internal_scroll(false)
                            .build(k)
                            .min_w(0.)
                            .max_w(MAX_SOURCE_WIDTH),
                    )
                    .scroll_bar(k)
            }
        };
        col()
            .key("file-preview")
            .w_full()
            .min_h(0.)
            .grow(1.)
            .child(header)
            .child(content)
    }
}
