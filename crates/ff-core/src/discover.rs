use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const DATA_EXTENSION: &str = "ff";

/// Finds `.ff` files under every directory, sorted by path.
/// Directory symlinks are not followed.
pub fn find_data_files(dirs: &[PathBuf]) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for dir in dirs {
        collect(dir, &mut files)?;
    }
    files.sort();
    Ok(files)
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    let with_path =
        |error: io::Error| io::Error::new(error.kind(), format!("{}: {error}", dir.display()));
    for entry in fs::read_dir(dir).map_err(with_path)? {
        let entry = entry.map_err(with_path)?;
        let path = entry.path();
        if entry.file_type().map_err(with_path)?.is_dir() {
            collect(&path, files)?;
        } else if path.extension().is_some_and(|ext| ext == DATA_EXTENSION) {
            files.push(path);
        }
    }
    Ok(())
}
