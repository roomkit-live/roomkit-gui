//! One footer entry for the configuration commands offered by this host.
use super::*;
use rune_kit::{Menu, MenuItem, Placement};

static SETTINGS: Icon = glyph(
    "roomkit-settings",
    r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"><path d="M10 3h4l.5 2.3 1.8 1.1 2.3-.7 2 3.5-1.8 1.6v2.4l1.8 1.6-2 3.5-2.3-.7-1.8 1.1L14 21h-4l-.5-2.3-1.8-1.1-2.3.7-2-3.5 1.8-1.6v-2.4L3.4 9.2l2-3.5 2.3.7 1.8-1.1z"/><circle cx="12" cy="12" r="3.2"/></g>"#,
);

type Destination = (&'static str, &'static str, &'static Icon);
const GROUPS: &[(&str, &[Destination])] = &[
    (
        "AI setup",
        &[
            ("agents", "Agents", &AGENT),
            ("models", "Models", &MODELS),
            ("providers", "Providers", &CONNECT),
            ("voice", "Voice", &rune_kit::glyphs::MIC),
        ],
    ),
    (
        "Tools & execution",
        &[
            ("mcp", "MCP servers", &SERVERS),
            ("skills", "Skills", &SKILLS),
            ("executors", "Executors", &EXECUTORS),
        ],
    ),
    (
        "Application",
        &[("diagnostics", "Diagnostics", &DIAGNOSTICS)],
    ),
];

pub(super) fn menu(s: &State, snap: &Snapshot, compact: bool, k: &Kit, layer: &mut Vec<El>) -> El {
    let current = GROUPS
        .iter()
        .flat_map(|(_, entries)| *entries)
        .find(|(name, _, _)| host_active(s, name));
    let trigger = item(
        "Settings",
        &SETTINGS,
        compact,
        s.rail.menu_open || current.is_some(),
        k,
        |s, _| {
            if s.rail.menu_open {
                s.rail.close_menu();
            } else {
                s.rail.menu_open = true;
            }
        },
    );
    let mut menu = Menu::new("sidebar-settings")
        .label("Settings")
        .trigger(trigger)
        .placement(Placement::TopStart)
        .min_width(228.)
        .open(s.rail.menu_open)
        .on_close(|s: &mut State| s.rail.close_menu());
    if !s.rail.menu_open {
        return menu.build_trigger(k);
    }
    for &(group, entries) in GROUPS {
        let mut offered = entries
            .iter()
            .filter(|(name, _, _)| snap.commands.iter().any(|cmd| cmd.name == *name))
            .peekable();
        if offered.peek().is_some() || group == "Application" {
            menu = menu.group_label(group);
        }
        for &(name, label, glyph) in offered {
            let room = snap.conversation.clone();
            let mut entry = MenuItem::new(label)
                .key(format!("settings-{name}"))
                .icon(glyph)
                .disabled(s.navigation_locked())
                .on_select(move |s: &mut State| {
                    s.rail.close_menu();
                    open_host_page(s, &room, name);
                });
            if current.is_some_and(|entry| entry.0 == name) {
                entry = entry.badge("Open");
            }
            menu = menu.item(entry);
        }
    }
    let mut menu_kit = k.clone();
    menu_kit.ty.ui_compact = navigation_label();
    menu_kit.ty.small_medium = caption_font();
    menu_kit.c.text_faint = *MUTED;
    let licenses = MenuItem::new("Font licenses")
        .icon(&rune_kit::glyphs::INFO)
        .disabled(s.navigation_locked())
        .on_select_tx(|s: &mut State, tx| {
            s.rail.close_menu();
            if !s.navigation_locked() {
                s.leave_dialog();
                s.page = Page::FontLicenses;
                tx.focus_when_shown("close-font-licenses", false);
            }
        });
    menu.item(layout::menu_item(s))
        .item(licenses)
        .build(&menu_kit, layer)
}
