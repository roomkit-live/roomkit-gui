//! Shared page layout for the desktop configuration screens.
pub(crate) mod pages;
use crate::{
    navigation::{AGENT, CONNECT, MODELS},
    theme::*,
    view::heading,
};
use rune::{El, Icon, ScrollSpec, TextStyle, col, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit};

pub(crate) fn glyph(command: &str) -> Option<&'static Icon> {
    match command {
        "agents" => Some(&AGENT),
        "providers" => Some(&CONNECT),
        "models" => Some(&MODELS),
        "voice" => Some(&rune_kit::glyphs::MIC),
        "mcp" => Some(&crate::navigation::SERVERS),
        "executors" => Some(&crate::navigation::EXECUTORS),
        "skills" => Some(&crate::navigation::SKILLS),
        "processes" => Some(&crate::navigation::COMMAND),
        "diagnostics" => Some(&crate::navigation::DIAGNOSTICS),
        _ => None,
    }
}

pub(crate) fn close_button(k: &Kit) -> IconButton {
    IconButton::new(k.glyph.close)
        .variant(IconButtonVariant::GhostMuted)
        .label("Close")
        .help("Close")
}

pub(crate) fn close(command: &str, arg: Option<&str>, generation: u64, k: &Kit) -> El {
    close_button(k)
        .on_press(crate::cards::close_action(command, arg, generation))
        .build(k)
}

pub(crate) struct Header<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    pub glyph: &'static Icon,
}

impl<'a> Header<'a> {
    /// Settings commands may supply a scope or description after the title.
    pub(crate) fn from_title(title: &'a str, glyph: &'static Icon) -> Self {
        let (title, subtitle) = title.split_once(" · ").unwrap_or((title, ""));
        Self {
            title,
            subtitle,
            glyph,
        }
    }
}

pub(crate) fn page(
    identity: Header<'_>,
    actions: El,
    toolbar: Option<El>,
    content: El,
    key: String,
    k: &Kit,
) -> El {
    let Header {
        title,
        subtitle,
        glyph,
    } = identity;
    let mut name = col()
        .min_w(0.)
        .grow(1.)
        .gap(2.)
        .child(heading(title).role("heading").wrap_anywhere().max_lines(2));
    if !subtitle.is_empty() {
        name = name.child(caption(subtitle).wrap_anywhere());
    }
    let mut header = col()
        .w_full()
        .gap(12.)
        .px(18.)
        .py(14.)
        .border_sides([0., 0., 1., 0.], *LINE)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.)
                .child(tile(glyph).shrink_by(0.))
                .child(name)
                .child(actions.shrink_by(0.)),
        );
    if let Some(toolbar) = toolbar {
        header = header.child(toolbar);
    }
    let scroll = col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .key(key)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(content);
    col()
        .w_full()
        .min_w(0.)
        .grow(1.)
        .min_h(0.)
        .child(header)
        .child(k.scroll_bar(scroll))
}

pub(crate) fn font_licenses(k: &Kit) -> El {
    use crate::state::{Page, State};
    let close = |s: &mut State, tx: &mut rune::Tx| {
        if s.page == Page::FontLicenses && !s.modal() && !s.closing {
            s.page = Page::Conversation;
            tx.focus_when_shown("composer", false);
        }
    };
    page(
        Header::from_title("Font licenses", &rune_kit::glyphs::INFO),
        close_button(k)
            .on_press(close)
            .build(k)
            .key("close-font-licenses"),
        None,
        crate::view::body(crate::FONT_LICENSES)
            .w_full()
            .wrap_anywhere()
            .padding(16.),
        "font-licenses".into(),
        k,
    )
    .on_escape(close)
}

pub(crate) fn group(title: &str, content: El) -> El {
    let surface = col()
        .w_full()
        .min_w(0.0)
        .gap(14.0)
        .padding(16.0)
        .radius(10.0)
        .fill(*RAIL)
        .border(1.0, *LINE);
    let surface = if title.is_empty() {
        surface
    } else {
        surface.child(
            text(title)
                .color(*INK)
                .font(FontRole::Emphasis.or(TextStyle::new(16.0, 600.0))),
        )
    };
    surface.child(content)
}
