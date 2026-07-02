use std::path::Path;
use std::sync::mpsc;
use cleaner_core::{Cleaner, EverythingSearch, GarbageItem, ScanResult};

pub struct VsScanner;

impl VsScanner {
    const MAX_RESULTS: u32 = 10_000;

    fn search_query() -> String {
        if cfg!(debug_assertions) {
            if let Some(docs) = Self::documents_dir() {
                format!("*.sln | *.slnx path:\"{}\"", docs.display())
            } else {
                "*.sln | *.slnx".to_string()
            }
        } else {
            "*.sln | *.slnx".to_string()
        }
    }

    fn documents_dir() -> Option<std::path::PathBuf> {
        let home = std::env::var("USERPROFILE").ok()?;
        let docs = std::path::PathBuf::from(home).join("Documents");
        if docs.exists() { Some(docs) } else { None }
    }

    fn find_solution_dirs() -> Vec<std::path::PathBuf> {
        let results = match EverythingSearch::search(&Self::search_query(), Self::MAX_RESULTS) {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        };
        let mut dirs: Vec<std::path::PathBuf> = results
            .into_iter()
            .filter_map(|r| r.path.parent().map(|p| p.to_path_buf()))
            .collect();
        dirs.sort();
        dirs.dedup();
        dirs
    }

    fn verify_vs_dir(path: &Path) -> bool {
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str.ends_with(".suo") || name_str.contains(".suo.") {
                    return true;
                }
                if entry.path().is_dir() && Self::verify_vs_dir(&entry.path()) {
                    return true;
                }
            }
        }
        false
    }

    fn verify_obj_dir(solution_root: &Path, obj_path: &Path) -> bool {
        let dir = obj_path.parent().unwrap_or(solution_root);
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.ends_with(".csproj") || name.ends_with(".vcxproj") {
                    return true;
                }
            }
        }
        if let Ok(entries) = std::fs::read_dir(solution_root) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.ends_with(".csproj") || name.ends_with(".vcxproj") {
                    return true;
                }
            }
        }
        false
    }

    fn find_garbage(solution_root: &Path) -> Vec<GarbageItem> {
        let mut items = Vec::new();
        find_vs_dirs(solution_root, solution_root, &mut items);
        find_obj_dirs(solution_root, solution_root, &mut items);
        items
    }
}

impl Cleaner for VsScanner {
    fn name(&self) -> &'static str { "Visual Studio 缓存" }
    fn description(&self) -> &'static str { "清理 .vs 目录和 obj 中间文件（C++/C# 项目）" }
    fn scan(&self) -> Vec<ScanResult> {
        self._scan(None)
    }
    fn scan_with_progress(&self, tx: mpsc::Sender<String>) -> Vec<ScanResult> {
        self._scan(Some(tx))
    }
}

impl VsScanner {
    fn _scan(&self, progress: Option<mpsc::Sender<String>>) -> Vec<ScanResult> {
        if let Some(ref tx) = progress { let _ = tx.send("搜索解决方案文件...".into()); }
        let dirs = Self::find_solution_dirs();
        let mut results = Vec::new();
        let total = dirs.len();
        for (i, dir) in dirs.iter().enumerate() {
            if let Some(ref tx) = progress {
                let name = dir.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
                let _ = tx.send(format!("[{}/{}] {}", i + 1, total, name));
            }
            let items = Self::find_garbage(dir);
            if items.is_empty() { continue; }
            let project_name = dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| dir.to_string_lossy().to_string());
            results.push(ScanResult {
                project_name,
                project_root: dir.clone(),
                items,
            });
        }
        results
    }
}

fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                total += dir_size(&path);
            } else if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
    }
    total
}

fn find_vs_dirs(root: &Path, current: &Path, items: &mut Vec<GarbageItem>) {
    if let Ok(entries) = std::fs::read_dir(current) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name() == Some(std::ffi::OsStr::new(".vs"))
                    && VsScanner::verify_vs_dir(&path)
                {
                    let size = dir_size(&path);
                    let name = if path.parent() == Some(root) {
                        ".vs".into()
                    } else {
                        format!(".vs ({})", path.strip_prefix(root).unwrap_or(&path).display())
                    };
                    items.push(GarbageItem {
                        name,
                        path,
                        size,
                        is_dir: true,
                    });
                } else {
                    let name = path.file_name().unwrap_or_default();
                    if name != "bin" && name != "obj" {
                        find_vs_dirs(root, &path, items);
                    }
                }
            }
        }
    }
}

fn find_obj_dirs(root: &Path, current: &Path, items: &mut Vec<GarbageItem>) {
    if current.is_dir() {
        if current.file_name().map_or(false, |n| n == "obj")
            && current.parent().map_or(false, |p| p != root)
            && VsScanner::verify_obj_dir(root, current)
        {
            let size = dir_size(current);
            items.push(GarbageItem {
                name: format!("obj ({})", current.strip_prefix(root).unwrap_or(current).display()),
                path: current.to_path_buf(),
                size,
                is_dir: true,
            });
            return;
        }
        if let Ok(entries) = std::fs::read_dir(current) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let name = path.file_name().unwrap_or_default();
                    if name != "bin" && name != "obj" {
                        find_obj_dirs(root, &path, items);
                    }
                }
            }
        }
    }
}
