//! Keep temporary download, test and preview paths inside the checkout.
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn scratch() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tmp")
}

pub fn sources() -> PathBuf {
    scratch().join("sources")
}

/// The owner creates and ignores tmp/. We only create uniquely named children.
pub fn allocate(kind: &str) -> io::Result<PathBuf> {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    fs::create_dir_all(scratch())?;
    let dir = scratch().join(format!("{kind}-{}-{suffix}", std::process::id()));
    fs::create_dir(&dir)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", dir.display())))?;
    Ok(dir)
}

/// Show paths inside the checkout relative to the platform command directory.
pub fn display_path(path: &Path) -> PathBuf {
    match path.strip_prefix(scratch()) {
        Ok(relative) => Path::new("tmp").join(relative),
        Err(_) => path.to_path_buf(),
    }
}
