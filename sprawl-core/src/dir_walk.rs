use jwalk::{DirEntry, WalkDir};
use std::path::{Path, PathBuf};



pub fn files(dir: impl AsRef<Path>) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in WalkDir::new(dir)
        .process_read_dir(|_, _, _, children| {
            children.retain(|child| {
                match child {
                    Ok(entry) => {
                        entry.path()
                            .file_name()
                            .map_or(true, |name| name != "SprawlIndexes")
                    }
                    Err(_) => true,
                }
            });
        }) {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue, // access denied or similar — skip, don't crash
        };
        if entry.file_type().is_file() {
            files.push(entry.path());
        }
    }
    files
}

pub fn get_folders(dir: impl AsRef<Path>) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in WalkDir::new(dir)
        .process_read_dir(|_, _, _, children| {
            children.retain(|child| {
                match child {
                    Ok(entry) => {
                        entry.path()
                            .file_name()
                            .map_or(true, |name| name != "SprawlIndexes")
                    }
                    Err(_) => true,
                }
            });
        }) {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue, // access denied or similar — skip, don't crash
        };
        if entry.file_type().is_dir() {
            files.push(entry.path());
        }
    }
    files
}
