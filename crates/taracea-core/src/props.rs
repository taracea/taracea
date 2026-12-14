//! Semantic properties and layout intent.

/// Four-sided spacing in logical units.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Thickness {
    /// Top edge.
    pub top: f32,
    /// Right edge.
    pub right: f32,
    /// Bottom edge.
    pub bottom: f32,
    /// Left edge.
    pub left: f32,
}

impl Thickness {
    /// No spacing.
    pub const ZERO: Self = Self {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };

    /// The same value on every edge.
    #[must_use]
    pub const fn uniform(value: f32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    /// Horizontal and vertical spacing.
    #[must_use]
    pub const fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    /// Whether every edge is zero.
    #[must_use]
    pub fn is_zero(self) -> bool {
        self == Self::ZERO
    }
}

/// The initial main-axis size of a flex child.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Basis {
    /// Size from the content.
    #[default]
    Auto,
    /// Fixed logical units.
    Units(f32),
}

impl Basis {
    /// Stable name used by diagnostics and goldens.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Units(_) => "units",
        }
    }
}

/// Cross-axis alignment of a container's children.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AxisAlignment {
    /// Pack at the start.
    Start,
    /// Center.
    Center,
    /// Pack at the end.
    End,
    /// Fill the cross axis.
    #[default]
    Stretch,
}

impl AxisAlignment {
    /// Stable name used by diagnostics and goldens.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Center => "center",
            Self::End => "end",
            Self::Stretch => "stretch",
        }
    }
}

/// Main-axis distribution of a container's children.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ContentAlignment {
    /// Pack at the start.
    #[default]
    Start,
    /// Center.
    Center,
    /// Pack at the end.
    End,
    /// Equal space between children.
    SpaceBetween,
    /// Equal space around children.
    SpaceAround,
    /// Equal space between and around children.
    SpaceEvenly,
}

impl ContentAlignment {
    /// Stable name used by diagnostics and goldens.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Center => "center",
            Self::End => "end",
            Self::SpaceBetween => "space-between",
            Self::SpaceAround => "space-around",
            Self::SpaceEvenly => "space-evenly",
        }
    }
}

/// How content that exceeds a box is handled.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Overflow {
    /// Paint outside the box.
    #[default]
    Visible,
    /// Clip at the box.
    Clip,
    /// The host scrolls the content.
    Scroll,
}

impl Overflow {
    /// Stable name used by diagnostics and goldens.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Visible => "visible",
            Self::Clip => "clip",
            Self::Scroll => "scroll",
        }
    }
}

/// Semantic properties of a node.
///
/// Props carry text, intent, layout and accessibility state. They never carry
/// colors, fonts, pixels, borders, margins or platform handles.
#[derive(Clone, PartialEq, Debug)]
pub struct Props {
    /// Text content for `text`, `heading` and `button`.
    pub text: Option<String>,
    /// Current value for `textbox`.
    pub value: Option<String>,
    /// Accessible name; wins over `text` when both are present.
    pub label: Option<String>,
    /// App-defined intent echoed by events.
    pub action: Option<u32>,

    /// Flex grow factor; `0.0` means no grow.
    pub grow: f32,
    /// Flex shrink factor.
    pub shrink: f32,
    /// Initial main-axis size.
    pub basis: Basis,
    /// Inner spacing.
    pub padding: Thickness,
    /// Space between children.
    pub gap: f32,
    /// Cross-axis alignment.
    pub align: AxisAlignment,
    /// Main-axis distribution.
    pub justify: ContentAlignment,
    /// Text wrap or flex wrap.
    pub wrap: bool,
    /// Overflow handling.
    pub overflow: Overflow,

    /// Minimum width.
    pub min_width: Option<f32>,
    /// Minimum height.
    pub min_height: Option<f32>,
    /// Maximum width.
    pub max_width: Option<f32>,
    /// Maximum height.
    pub max_height: Option<f32>,

    /// Disables the node and its descendants.
    pub disabled: bool,
    /// Participates in keyboard focus.
    pub focusable: bool,
    /// Requests focus when first mounted.
    pub autofocus: bool,
}

impl Default for Props {
    fn default() -> Self {
        Self {
            text: None,
            value: None,
            label: None,
            action: None,
            grow: 0.0,
            shrink: 1.0,
            basis: Basis::Auto,
            padding: Thickness::ZERO,
            gap: 0.0,
            align: AxisAlignment::Stretch,
            justify: ContentAlignment::Start,
            wrap: false,
            overflow: Overflow::Visible,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            disabled: false,
            focusable: false,
            autofocus: false,
        }
    }
}

impl Props {
    /// Whether every field is at its default.
    #[must_use]
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_contract() {
        let props = Props::default();
        assert_eq!(props.grow, 0.0);
        assert_eq!(props.shrink, 1.0);
        assert_eq!(props.basis, Basis::Auto);
        assert_eq!(props.align, AxisAlignment::Stretch);
        assert_eq!(props.justify, ContentAlignment::Start);
        assert_eq!(props.overflow, Overflow::Visible);
        assert!(props.is_default());
    }

    #[test]
    fn thickness_helpers() {
        assert_eq!(Thickness::uniform(4.0).top, 4.0);
        assert_eq!(Thickness::symmetric(2.0, 4.0).left, 2.0);
        assert!(Thickness::ZERO.is_zero());
    }

    #[test]
    fn alignment_names_are_stable() {
        assert_eq!(ContentAlignment::SpaceEvenly.as_str(), "space-evenly");
        assert_eq!(AxisAlignment::Stretch.as_str(), "stretch");
    }
}
