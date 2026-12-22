use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

struct CachedFile {
    content: String,
    modified: Option<SystemTime>,
    len: u64,
}

#[derive(Default)]
struct State {
    found: HashMap<PathBuf, CachedFile>,
    missing: HashSet<PathBuf>,
}

impl State {
    fn load(&mut self, path: &Path) -> Option<String> {
        if self.missing.contains(path) {
            return None;
        }

        let meta = fs::metadata(path).ok();

        if let (Some(entry), Some(meta)) = (self.found.get(path), meta.as_ref())
            && entry.len == meta.len()
            && entry.modified == meta.modified().ok()
        {
            return Some(entry.content.clone());
        }

        match fs::read_to_string(path) {
            Ok(content) => {
                self.found.insert(
                    path.to_path_buf(),
                    CachedFile {
                        content: content.clone(),
                        modified: meta.as_ref().and_then(|m| m.modified().ok()),
                        len: meta.as_ref().map_or(content.len() as u64, |m| m.len()),
                    },
                );
                Some(content)
            }
            Err(_) => {
                self.found.remove(path);
                self.missing.insert(path.to_path_buf());
                None
            }
        }
    }
}

#[derive(Default)]
pub struct IncludeCache {
    state: Mutex<State>,
}

impl IncludeCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn begin_request(&self) {
        self.lock().missing.clear();
    }

    pub fn resolve(
        &self,
        requested: &str,
        is_relative: bool,
        requesting_source: &str,
        search_dirs: &[PathBuf],
    ) -> Option<(PathBuf, String)> {
        let mut state = self.lock();

        if is_relative && let Some(requesting_dir) = Path::new(requesting_source).parent() {
            let candidate = requesting_dir.join(requested);
            if let Some(content) = state.load(&candidate) {
                return Some((candidate, content));
            }
        }
        for dir in search_dirs {
            let candidate = dir.join(requested);
            if let Some(content) = state.load(&candidate) {
                return Some((candidate, content));
            }
        }
        None
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}
