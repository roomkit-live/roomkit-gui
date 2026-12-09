//! Semantic text styles shared by host views and the desktop workspace.
use rune::TextStyle;
use rune_kit::Kit;

/// Text styles for one desktop window, in logical points.
#[derive(Clone, Copy, Debug)]
pub struct Typography {
    /// Page and dialog headings.
    pub title: TextStyle,
    /// Conversation text, including the multiline editor.
    pub body: TextStyle,
    /// Navigation, buttons and single-line inputs.
    pub label: TextStyle,
    /// Named items such as conversation titles and card labels.
    pub emphasis: TextStyle,
    /// Secondary descriptions, dates and status messages.
    pub caption: TextStyle,
}

impl Typography {
    pub(crate) fn apply(self, kit: &mut Kit) {
        let ty = &mut kit.ty;
        ty.ui = self.label;
        ty.ui_medium = self.emphasis;
        ty.ui_compact = self.label;
        ty.small = self.caption;
        ty.small_medium = self.caption;
        ty.body = self.body;
        ty.body_medium = TextStyle {
            weight: self.emphasis.weight,
            ..self.body
        };
        ty.text_small = self.label;
        ty.text_small_medium = self.emphasis;
        ty.text_xsmall = self.caption;
        ty.text_xsmall_medium = self.caption;
    }
}

pub(crate) enum FontRole {
    Title,
    Body,
    Label,
    Emphasis,
    Caption,
}

impl FontRole {
    /// Workspaces without a host scale keep their original component styling.
    pub(crate) fn or(self, original: TextStyle) -> TextStyle {
        crate::theme::typography().map_or(original, |t| match self {
            Self::Title => t.title,
            Self::Body => t.body,
            Self::Label => t.label,
            Self::Emphasis => t.emphasis,
            Self::Caption => t.caption,
        })
    }
}
