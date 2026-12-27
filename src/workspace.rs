use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use gpui_kit::{AppContext, Context, Entity, Window};

use crate::editor::markdown_editor::MarkdownEditor;
use crate::i18n::t;
use crate::prefs::{Language, Preferences};

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub depth: usize,
    pub expanded: bool,
}

#[derive(Clone)]
pub struct DocTab {
    pub id: usize,
    pub title: String,
    pub path: Option<PathBuf>,
    pub editor: Entity<MarkdownEditor>,
}

impl DocTab {
    pub fn display_name(&self) -> String {
        if let Some(p) = &self.path {
            p.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| self.title.clone())
        } else {
            self.title.clone()
        }
    }
}

pub fn is_markdown_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("md" | "markdown" | "mdown" | "mkd" | "mdx" | "txt")
    )
}

fn is_ignored_dir(name: &str) -> bool {
    matches!(
        name,
        ".git" | "node_modules" | "target" | ".next" | "dist" | "build" | ".idea" | ".vscode"
    ) || name.starts_with('.')
}

fn dir_has_markdown(dir: &Path, depth: usize) -> bool {
    if depth > 4 {
        return false;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten().take(200) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if !is_ignored_dir(&name) && dir_has_markdown(&path, depth + 1) {
                return true;
            }
        } else if is_markdown_path(&path) {
            return true;
        }
    }
    false
}

pub fn scan_tree(
    root: &Path,
    expanded_dirs: &HashSet<PathBuf>,
    show_all_files: bool,
) -> Vec<FileEntry> {
    let mut out = Vec::new();
    scan_dir_rec(root, 0, expanded_dirs, show_all_files, &mut out);
    out
}

fn scan_dir_rec(
    dir: &Path,
    depth: usize,
    expanded_dirs: &HashSet<PathBuf>,
    show_all_files: bool,
    out: &mut Vec<FileEntry>,
) {
    if depth > 8 || out.len() > 800 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') && !show_all_files {
            continue;
        }
        if path.is_dir() {
            if is_ignored_dir(&name) && !show_all_files {
                continue;
            }
            if show_all_files || dir_has_markdown(&path, 0) {
                dirs.push((name, path));
            }
        } else if show_all_files || is_markdown_path(&path) {
            files.push((name, path));
        }
    }
    dirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

    for (name, path) in dirs {
        let expanded = expanded_dirs.contains(&path);
        out.push(FileEntry {
            path: path.clone(),
            name,
            is_dir: true,
            depth,
            expanded,
        });
        if expanded {
            scan_dir_rec(&path, depth + 1, expanded_dirs, show_all_files, out);
        }
    }
    for (name, path) in files {
        out.push(FileEntry {
            path,
            name,
            is_dir: false,
            depth,
            expanded: false,
        });
    }
}

/// Safe atomic file save: write to `.typorr-tmp` sibling and rename over target
/// (with Windows existing-target handling).
pub fn atomic_write(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "doc.md".to_string());
    let tmp = path.with_file_name(format!(".{file_name}.typorr-tmp"));
    fs::write(&tmp, content.as_bytes())?;
    if let Err(err) = fs::rename(&tmp, path) {
        if cfg!(windows) && path.exists() {
            fs::copy(&tmp, path)?;
            let _ = fs::remove_file(&tmp);
        } else {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
    }
    Ok(())
}

/// Build the initial document(s) from CLI args, or a fresh blank document when launched directly.
pub fn initial_workspace_state<T: 'static>(
    cli_arg: Option<PathBuf>,
    prefs: &Preferences,
    window: &mut Window,
    cx: &mut Context<T>,
) -> (Option<PathBuf>, Vec<DocTab>, usize) {
    if let Some(arg) = cli_arg {
        if arg.is_dir() {
            let folder = arg.canonicalize().unwrap_or(arg);
            let entries = scan_tree(&folder, &HashSet::new(), prefs.show_all_files);
            if let Some(first_file) = entries.iter().find(|e| !e.is_dir) {
                if let Ok(content) = fs::read_to_string(&first_file.path) {
                    let doc_dir = first_file.path.parent().map(Path::to_path_buf);
                    let ed = cx.new(|cx| MarkdownEditor::new(content, prefs.clone(), doc_dir, window, cx));
                    let tab = DocTab {
                        id: 1,
                        title: first_file.name.clone(),
                        path: Some(first_file.path.clone()),
                        editor: ed,
                    };
                    return (Some(folder), vec![tab], 0);
                }
            }
            let (title, body) = new_empty_doc(prefs.language);
            let ed = cx.new(|cx| MarkdownEditor::new(body, prefs.clone(), Some(folder.clone()), window, cx));
            return (
                Some(folder),
                vec![DocTab {
                    id: 1,
                    title,
                    path: None,
                    editor: ed,
                }],
                0,
            );
        } else if arg.is_file() {
            let file_path = arg.canonicalize().unwrap_or(arg);
            let content = fs::read_to_string(&file_path).unwrap_or_default();
            let title = file_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "Untitled.md".to_string());
            let folder = file_path.parent().map(Path::to_path_buf);
            let ed = cx.new(|cx| MarkdownEditor::new(content, prefs.clone(), folder.clone(), window, cx));
            let tab = DocTab {
                id: 1,
                title,
                path: Some(file_path),
                editor: ed,
            };
            return (folder, vec![tab], 0);
        }
    }

    // Launching Typorr directly creates a new blank document.
    let (title, body) = new_empty_doc(prefs.language);
    let ed = cx.new(|cx| MarkdownEditor::new(body, prefs.clone(), None, window, cx));
    let tab = DocTab {
        id: 1,
        title,
        path: None,
        editor: ed,
    };
    (None, vec![tab], 0)
}

pub fn new_empty_doc(lang: Language) -> (String, String) {
    (
        t(lang, "未命名.md", "Untitled.md").to_string(),
        String::new(),
    )
}
