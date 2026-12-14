//! Maps semantic nodes to flexbox styles.

use taffy::geometry::{Rect as TaffyRect, Size as TaffySize};
use taffy::style::{
    AlignContent, AlignItems, Dimension, FlexDirection, FlexWrap, LengthPercentage,
    LengthPercentageAuto, Style,
};

use taracea_core::{AxisAlignment, Basis, ContentAlignment, Kind, Node, Size};

pub(crate) fn style_for(node: &Node, viewport: Size, is_root: bool) -> Style {
    let props = &node.props;
    let padding = TaffyRect {
        left: LengthPercentage::length(props.padding.left.max(0.0)),
        right: LengthPercentage::length(props.padding.right.max(0.0)),
        top: LengthPercentage::length(props.padding.top.max(0.0)),
        bottom: LengthPercentage::length(props.padding.bottom.max(0.0)),
    };
    let gap = LengthPercentage::length(props.gap.max(0.0));

    Style {
        display: taffy::style::Display::Flex,
        flex_direction: direction(node.kind),
        flex_wrap: if props.wrap && matches!(node.kind, Kind::Row | Kind::Column) {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        },
        align_items: align_items(props.align),
        justify_content: justify_content(props.justify),
        gap: TaffySize {
            width: gap,
            height: gap,
        },
        padding,
        size: TaffySize {
            width: if is_root {
                Dimension::length(viewport.width.max(0.0))
            } else {
                Dimension::auto()
            },
            height: if is_root {
                Dimension::length(viewport.height.max(0.0))
            } else {
                Dimension::auto()
            },
        },
        min_size: TaffySize {
            width: if is_root {
                LengthPercentageAuto::auto()
            } else {
                optional_length(props.min_width)
            },
            height: if is_root {
                LengthPercentageAuto::auto()
            } else {
                optional_length(props.min_height)
            },
        },
        max_size: TaffySize {
            width: if is_root {
                LengthPercentageAuto::auto()
            } else {
                optional_length(props.max_width)
            },
            height: if is_root {
                LengthPercentageAuto::auto()
            } else {
                optional_length(props.max_height)
            },
        },
        flex_grow: props.grow.max(0.0),
        flex_shrink: props.shrink.max(0.0),
        flex_basis: match props.basis {
            Basis::Auto => Dimension::auto(),
            Basis::Units(units) => Dimension::length(units.max(0.0)),
        },
        ..Style::default()
    }
}

fn direction(kind: Kind) -> FlexDirection {
    match kind {
        Kind::Row | Kind::TabList => FlexDirection::Row,
        Kind::Container | Kind::Column | Kind::Table => FlexDirection::Column,
        Kind::Spacer | Kind::Text | Kind::Heading | Kind::Button | Kind::TextBox => {
            FlexDirection::Row
        }
    }
}

fn align_items(align: AxisAlignment) -> AlignItems {
    match align {
        AxisAlignment::Start => AlignItems::START,
        AxisAlignment::Center => AlignItems::CENTER,
        AxisAlignment::End => AlignItems::END,
        AxisAlignment::Stretch => AlignItems::STRETCH,
    }
}

fn justify_content(justify: ContentAlignment) -> AlignContent {
    match justify {
        ContentAlignment::Start => AlignContent::START,
        ContentAlignment::Center => AlignContent::CENTER,
        ContentAlignment::End => AlignContent::END,
        ContentAlignment::SpaceBetween => AlignContent::SPACE_BETWEEN,
        ContentAlignment::SpaceAround => AlignContent::SPACE_AROUND,
        ContentAlignment::SpaceEvenly => AlignContent::SPACE_EVENLY,
    }
}

fn optional_length(value: Option<f32>) -> LengthPercentageAuto {
    match value {
        Some(value) => LengthPercentageAuto::length(value.max(0.0)),
        None => LengthPercentageAuto::auto(),
    }
}
