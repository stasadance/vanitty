//! Small line icons for the window's own buttons. Each draws in the color of
//! the text around it.

use gpui::Styled as _;
use gpui::px;
use gpui_kit::component::Icon;

macro_rules! icons {
    ($( $name:ident = $size:literal, $svg:literal; )*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Glyph {
            $( $name, )*
        }

        impl Glyph {
            fn source(self) -> (f32, &'static str) {
                match self {
                    $( Self::$name => ($size, concat!(
                        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 "##,
                        $size, " ", $size,
                        r##"" fill="none" stroke="#000" stroke-width="1">"##,
                        $svg,
                        "</svg>",
                    )), )*
                }
            }
        }
    };
}

icons! {
    Hamburger = 10., r#"<path d="M0 1.5h10M0 5h10M0 8.5h10"/>"#;
    Minimize = 10., r#"<path d="M0 5h10"/>"#;
    Maximize = 10., r#"<path d="M.5.5h9v9h-9z"/>"#;
    Restore = 10., r#"<path d="M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2"/>"#;
    Close = 10., r#"<path d="M.5.5l9 9M9.5.5l-9 9"/>"#;
    Plus = 10., r#"<path stroke-width="1.3" d="M5 .5v9M.5 5h9"/>"#;
    ChevronDown = 10., r#"<path stroke-width="1.3" d="M1.5 3.5L5 7l3.5-3.5"/>"#;
    Pencil = 12., r#"<path stroke-width="1.1" d="M8 1.5L10.5 4 4 10.5H1.5V8z"/>"#;
    Trash = 12., r#"<path stroke-width="1.1" d="M1.5 3h9M4.5 3V1.5h3V3M2.5 3l.6 7.5h5.8L9.5 3"/>"#;
}

/// Draws `glyph` at its natural size.
pub fn icon(glyph: Glyph) -> Icon {
    let (size, svg) = glyph.source();
    Icon::empty().data(svg.as_bytes()).size(px(size))
}

/// The close cross at the size tabs and toasts use.
pub fn small_close() -> Icon {
    icon(Glyph::Close).size(px(8.))
}
