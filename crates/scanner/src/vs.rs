use std::path::Path;
use std::sync::mpsc;
use cleaner_core::{Cleaner, EverythingSearch, GarbageItem, ScanResult};

pub struct VsScanner;

impl VsScanner {
    const MAX_RESULTS: u32 = 100_000;

    fn check_vs_parent(path: &Path) -> bool {
        let parent = match path.parent() {
            Some(p) => p,
            None => return false,
        };
        let Ok(entries) = std::fs::read_dir(parent) else { return false };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.ends_with(".sln")
                || name.ends_with(".slnx")
                || name.ends_with(".csproj")
                || name.ends_with(".vcxproj")
            {
                return true;
            }
        }
        false
    }

    fn check_obj_parent(path: &Path) -> bool {
        let parent = match path.parent() {
            Some(p) => p,
            None => return false,
        };
        let Ok(entries) = std::fs::read_dir(parent) else { return false };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.ends_with(".csproj") || name.ends_with(".vcxproj") {
                return true;
            }
        }
        false
    }

    fn find_candidates() -> Vec<GarbageItem> {
        let mut items = Vec::new();

        let vs_results = EverythingSearch::search("folder:.vs", Self::MAX_RESULTS).unwrap_or_default();
        for r in &vs_results {
            if r.is_folder
                && r.path.file_name().map_or(false, |n| n == ".vs")
                && Self::check_vs_parent(&r.path)
            {
                items.push(GarbageItem {
                    name: ".vs".into(),
                    path: r.path.clone(),
                    size: dir_size(&r.path),
                    is_dir: true,
                });
            }
        }

        let obj_results = EverythingSearch::search("folder:obj", Self::MAX_RESULTS).unwrap_or_default();
        for r in &obj_results {
            if r.is_folder
                && r.path.file_name().map_or(false, |n| n == "obj")
                && Self::check_obj_parent(&r.path)
            {
                items.push(GarbageItem {
                    name: "obj".into(),
                    path: r.path.clone(),
                    size: dir_size(&r.path),
                    is_dir: true,
                });
            }
        }

        items
    }
}

impl Cleaner for VsScanner {
    fn name(&self) -> &'static str {
        "Visual Studio 缓存"
    }
    fn description(&self) -> &'static str {
        "清理 .vs 目录和 obj 中间文件（C++/C# 项目）"
    }
    fn scan(&self) -> Vec<ScanResult> {
        self._scan(None)
    }
    fn scan_with_progress(&self, tx: mpsc::Sender<String>) -> Vec<ScanResult> {
        self._scan(Some(tx))
    }
}

impl VsScanner {
    fn _scan(&self, progress: Option<mpsc::Sender<String>>) -> Vec<ScanResult> {
        if let Some(ref tx) = progress {
            let _ = tx.send("搜索 .vs 目录...".into());
        }
        let mut items = Self::find_candidates();

        if let Some(ref tx) = progress {
            let _ = tx.send("按目录分组...".into());
        }

        // Group by parent directory
        let mut groups: std::collections::BTreeMap<std::path::PathBuf, Vec<GarbageItem>> =
            std::collections::BTreeMap::new();
        for item in items.drain(..) {
            let parent = item
                .path
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| item.path.clone());
            groups.entry(parent).or_default().push(item);
        }

        let total = groups.len();
        let mut results = Vec::new();
        for (i, (dir, mut dir_items)) in groups.into_iter().enumerate() {
            if let Some(ref tx) = progress {
                let name = dir.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
                let _ = tx.send(format!("[{}/{}] {}", i + 1, total, name));
            }
            dir_items.sort_by(|a, b| a.name.cmp(&b.name));
            let project_name = dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| dir.to_string_lossy().to_string());
            results.push(ScanResult {
                project_name,
                project_root: dir,
                items: dir_items,
            });
        }
        results
    }
}

fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else { return 0 };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            total += dir_size(&path);
        } else if let Ok(meta) = entry.metadata() {
            total += meta.len();
        }
    }
    total
}
