use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

/// All Lucide icons used across Typorr, embedded directly in the binary.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    AlignCenter,
    AlignLeft,
    AlignRight,
    ArrowLeft,
    ArrowUp,
    Bold,
    Book,
    BulletList,
    CaseSensitive,
    Check,
    ChevronRight,
    Code,
    CodeBlock,
    Copy,
    ExternalLink,
    FileText,
    Folder,
    FolderInput,
    FolderOpen,
    FolderPlus,
    Heading1,
    Heading2,
    Heading3,
    Highlight,
    ImageOff,
    Indent,
    Info,
    Italic,
    Keyboard,
    Lamp,
    Link,
    Maximize,
    Menu,
    Minimize,
    More,
    OrderedList,
    Palette,
    Pencil,
    Plus,
    Quote,
    Regex,
    Reset,
    Restore,
    Rule,
    Search,
    Settings,
    Sidebar,
    Sigma,
    Signature,
    Sliders,
    Sparkles,
    SquarePen,
    Strike,
    Table,
    TaskList,
    TextSelect,
    Trash,
    Underline,
    WholeWord,
    Workflow,
    X,
}

impl Icon {
    pub fn path(self) -> &'static str {
        match self {
            Icon::AlignCenter => "icons/align-center.svg",
            Icon::AlignLeft => "icons/align-left.svg",
            Icon::AlignRight => "icons/align-right.svg",
            Icon::ArrowLeft => "icons/arrow-left.svg",
            Icon::ArrowUp => "icons/arrow-up.svg",
            Icon::Bold => "icons/bold.svg",
            Icon::Book => "icons/book-open.svg",
            Icon::BulletList => "icons/list.svg",
            Icon::CaseSensitive => "icons/case-sensitive.svg",
            Icon::Check => "icons/check.svg",
            Icon::ChevronRight => "icons/chevron-right.svg",
            Icon::Code => "icons/code.svg",
            Icon::CodeBlock => "icons/square-code.svg",
            Icon::Copy => "icons/clipboard-copy.svg",
            Icon::ExternalLink => "icons/external-link.svg",
            Icon::FileText => "icons/file-text.svg",
            Icon::Folder => "icons/folder.svg",
            Icon::FolderInput => "icons/folder-input.svg",
            Icon::FolderOpen => "icons/folder-open.svg",
            Icon::FolderPlus => "icons/folder-plus.svg",
            Icon::Heading1 => "icons/heading-1.svg",
            Icon::Heading2 => "icons/heading-2.svg",
            Icon::Heading3 => "icons/heading-3.svg",
            Icon::Highlight => "icons/highlighter.svg",
            Icon::ImageOff => "icons/image-off.svg",
            Icon::Indent => "icons/indent.svg",
            Icon::Info => "icons/info.svg",
            Icon::Italic => "icons/italic.svg",
            Icon::Keyboard => "icons/keyboard.svg",
            Icon::Lamp => "icons/lamp-desk.svg",
            Icon::Link => "icons/link.svg",
            Icon::Maximize => "icons/square.svg",
            Icon::Menu => "icons/menu.svg",
            Icon::Minimize => "icons/minus.svg",
            Icon::More => "icons/more-horizontal.svg",
            Icon::OrderedList => "icons/list-ordered.svg",
            Icon::Palette => "icons/palette.svg",
            Icon::Pencil => "icons/pencil-line.svg",
            Icon::Plus => "icons/plus.svg",
            Icon::Quote => "icons/quote.svg",
            Icon::Regex => "icons/regex.svg",
            Icon::Reset => "icons/rotate-ccw.svg",
            Icon::Restore => "icons/squares-unite.svg",
            Icon::Rule => "icons/separator-horizontal.svg",
            Icon::Search => "icons/search.svg",
            Icon::Settings => "icons/settings.svg",
            Icon::Sidebar => "icons/sidebar.svg",
            Icon::Sigma => "icons/sigma.svg",
            Icon::Signature => "icons/signature.svg",
            Icon::Sliders => "icons/sliders-horizontal.svg",
            Icon::Sparkles => "icons/sparkles.svg",
            Icon::SquarePen => "icons/square-pen.svg",
            Icon::Strike => "icons/strikethrough.svg",
            Icon::Table => "icons/table.svg",
            Icon::TaskList => "icons/list-todo.svg",
            Icon::TextSelect => "icons/text-select.svg",
            Icon::Trash => "icons/trash.svg",
            Icon::Underline => "icons/underline.svg",
            Icon::WholeWord => "icons/whole-word.svg",
            Icon::Workflow => "icons/workflow.svg",
            Icon::X => "icons/x.svg",
        }
    }

    /// Convert to a GPUI Kit 1.1 `component::Icon` for seamless use in `Button`, `Tab`, etc.
    pub fn kit_icon(self) -> gpui_kit::component::Icon {
        gpui_kit::component::Icon::empty().path(self.path())
    }
}

macro_rules! icon_table {
    ($( $path:literal ),* $(,)?) => {
        pub fn get_icon_bytes(path: &str) -> Option<&'static [u8]> {
            match path {
                $( $path => Some(include_bytes!(concat!("../assets/", $path))), )*
                _ => None,
            }
        }
        pub fn all_icon_paths() -> &'static [&'static str] {
            &[ $( $path ),* ]
        }
    };
}

icon_table!(
    "icons/align-center.svg",
    "icons/align-left.svg",
    "icons/align-right.svg",
    "icons/arrow-left.svg",
    "icons/arrow-up.svg",
    "icons/bold.svg",
    "icons/book-open.svg",
    "icons/case-sensitive.svg",
    "icons/check.svg",
    "icons/chevron-right.svg",
    "icons/clipboard-copy.svg",
    "icons/code.svg",
    "icons/external-link.svg",
    "icons/file-text.svg",
    "icons/folder-input.svg",
    "icons/folder-open.svg",
    "icons/folder-plus.svg",
    "icons/folder.svg",
    "icons/heading-1.svg",
    "icons/heading-2.svg",
    "icons/heading-3.svg",
    "icons/highlighter.svg",
    "icons/image-off.svg",
    "icons/indent.svg",
    "icons/info.svg",
    "icons/italic.svg",
    "icons/keyboard.svg",
    "icons/lamp-desk.svg",
    "icons/link.svg",
    "icons/list-ordered.svg",
    "icons/list-todo.svg",
    "icons/list.svg",
    "icons/menu.svg",
    "icons/minus.svg",
    "icons/more-horizontal.svg",
    "icons/palette.svg",
    "icons/pencil-line.svg",
    "icons/plus.svg",
    "icons/quote.svg",
    "icons/regex.svg",
    "icons/rotate-ccw.svg",
    "icons/search.svg",
    "icons/separator-horizontal.svg",
    "icons/settings.svg",
    "icons/sidebar.svg",
    "icons/sigma.svg",
    "icons/signature.svg",
    "icons/sliders-horizontal.svg",
    "icons/sparkles.svg",
    "icons/square-code.svg",
    "icons/square-pen.svg",
    "icons/square.svg",
    "icons/squares-unite.svg",
    "icons/strikethrough.svg",
    "icons/table.svg",
    "icons/text-select.svg",
    "icons/trash.svg",
    "icons/underline.svg",
    "icons/whole-word.svg",
    "icons/workflow.svg",
    "icons/x.svg",
);

/// Composite AssetSource combining Typorr's app icon, 61 Lucide SVGs, and GPUI Kit 1.1's bundled component assets.
pub struct CompositeAssets;

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/Typorr-512.png");

impl AssetSource for CompositeAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == "app-icon.png" {
            return Ok(Some(Cow::Borrowed(APP_ICON_PNG)));
        }
        if let Some(bytes) = get_icon_bytes(path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items: Vec<SharedString> = all_icon_paths()
            .iter()
            .filter(|p| p.starts_with(path))
            .map(|p| SharedString::from(*p))
            .collect();
        if let Ok(kit_items) = gpui_kit::assets::Assets.list(path) {
            items.extend(kit_items);
        }
        Ok(items)
    }
}
