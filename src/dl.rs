use std::env::VarError;
use std::path::PathBuf;
use std::time::SystemTime;

pub fn find_most_recent_download(
    dl_dir: PathBuf,
) -> color_eyre::Result<Option<(SystemTime, PathBuf)>> {
    let mut max: Option<(SystemTime, PathBuf)> = None;

    for i in std::fs::read_dir(dl_dir)? {
        let i = i?;
        let Ok(meta) = i.metadata() else {
            eprintln!("couldn't read file metadata of {:?}; skipping", i.path());
            continue;
        };

        if meta.is_file() {
            let Ok(created) = meta.created() else {
                eprintln!("couldn't read creation time of {:?}; skipping", i.path());
                continue;
            };

            if let Some(ref mut max) = max {
                if created > max.0 {
                    *max = (created, i.path());
                }
            } else {
                max = Some((created, i.path()));
            }
        }
    }
    Ok(max)
}

pub fn find_downloads_dir(home: PathBuf) -> color_eyre::Result<PathBuf> {
    let mut fallback_dl_dir = home.join("Downloads");
    if !fallback_dl_dir.exists() {
        fallback_dl_dir = home.join("dl");
    }
    let dl_dir = match std::env::var("XDG_DOWNLOAD_DIR") {
        Ok(i) => PathBuf::from(i),
        Err(VarError::NotPresent) => fallback_dl_dir,
        Err(e) => {
            return Err(e.into());
        }
    };
    Ok(dl_dir)
}
