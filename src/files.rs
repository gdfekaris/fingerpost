//! File system edge: finds and reads the Markdown files under a docs root.

use std::fs;
use std::path::Path;

/// One Markdown file: its page ID and its text.
pub type Source = (String, String);

/// Reads every `.md` file under `root`, sorted by page ID.
///
/// `node_modules` and folders whose names start with `.` are always skipped.
/// Each exclude is a path relative to the docs root: a value ending in `/`
/// excludes a folder, any other value excludes one file.
///
/// Errors name the path and say what to do next.
pub fn read_docs(root: &Path, excludes: &[String]) -> Result<Vec<Source>, String> {
    if !root.is_dir() {
        return Err(format!(
            "the docs root `{}` is not a folder. Pass the folder that holds the Markdown pages.",
            root.display()
        ));
    }
    let excludes: Vec<&str> = excludes
        .iter()
        .map(|exclude| exclude.strip_prefix("./").unwrap_or(exclude))
        .collect();
    let mut sources = Vec::new();
    walk(root, "", &excludes, &mut sources)?;
    sources.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(sources)
}

fn walk(
    folder: &Path,
    prefix: &str,
    excludes: &[&str],
    sources: &mut Vec<Source>,
) -> Result<(), String> {
    let entries = fs::read_dir(folder).map_err(|error| {
        format!(
            "cannot list the folder `{}` ({error}). Check its permissions.",
            folder.display()
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!(
                "cannot list the folder `{}` ({error}). Check its permissions.",
                folder.display()
            )
        })?;
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let path = entry.path();
        let id = format!("{prefix}{name}");
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        // A linked file is read like any other. A linked folder is not
        // entered, so a link that loops cannot trap the walk.
        if kind.is_dir() {
            let excluded = excludes
                .iter()
                .any(|exclude| exclude.strip_suffix('/').is_some_and(|folder| folder == id));
            if name == "node_modules" || name.starts_with('.') || excluded {
                continue;
            }
            walk(&path, &format!("{id}/"), excludes, sources)?;
        } else if path.is_file() {
            let is_markdown = path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("md"));
            if !is_markdown || excludes.contains(&id.as_str()) {
                continue;
            }
            let text = fs::read_to_string(&path).map_err(|error| {
                format!(
                    "cannot read `{}` ({error}). Save the file as UTF-8 text, or pass `--exclude {id}`.",
                    path.display()
                )
            })?;
            sources.push((id, text));
        }
    }
    Ok(())
}

/// Whether a path relative to the docs root is on disk.
pub fn exists_under(root: &Path, relative: &str) -> bool {
    root.join(relative).exists()
}
