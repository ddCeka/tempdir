use std::env::VarError;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub fn find_most_recent_download(
    dl_dir: PathBuf,
) -> color_eyre::Result<Option<(SystemTime, PathBuf)>> {
    let mut max: Option<(SystemTime, PathBuf)> = None;

    for entry in std::fs::read_dir(dl_dir)? {
        let entry = entry?;
        let path = entry.path();

        if is_ignored_file(&path) {
            continue;
        }

        let Ok(meta) = entry.metadata() else {
            eprintln!("couldn't read file metadata of {path:?}; skipping");
            continue;
        };

        if meta.is_file() {
            let Ok(timestamp) = meta.created().or_else(|_| meta.modified()) else {
                eprintln!("couldn't read timestamp of {path:?}; skipping");
                continue;
            };

            if max.as_ref().is_none_or(|(max_time, _)| timestamp > *max_time) {
                max = Some((timestamp, path));
            }
        }
    }
    Ok(max)
}

fn is_ignored_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| {
            name.starts_with('.')
                || name.ends_with(".crdownload")
                || name.ends_with(".part")
                || name.ends_with(".tmp")
        })
}

pub fn find_downloads_dir(home: PathBuf) -> color_eyre::Result<PathBuf> {
    match std::env::var("XDG_DOWNLOAD_DIR") {
        Ok(xdg) => {
            let trimmed = xdg.trim();
            if !trimmed.is_empty() {
                let expanded = trimmed.replace("$HOME", &home.to_string_lossy());
                return Ok(PathBuf::from(expanded));
            }
        }
        Err(VarError::NotPresent) => {}
        Err(e) => return Err(e.into()),
    }

    let candidates = [
        home.join("Downloads"),
        home.join("storage/downloads"),
        home.join("dl"),
    ];

    Ok(candidates
        .into_iter()
        .find(|p| p.exists())
        .unwrap_or_else(|| home.join("Downloads")))
}
