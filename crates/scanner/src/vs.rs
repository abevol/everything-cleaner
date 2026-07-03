use std::path::Path;
use std::sync::mpsc;
use cleaner_core::{Cleaner, EverythingSearch, GarbageItem, ScanResult};

pub struct VsScanner;

impl VsScanner {
    const MAX_RESULTS: u32 = 100_000;

    fn check_vs_folder(path: &Path) -> bool {
        let parent = match path.parent() {
            Some(p) => p,
            None => return false,
        };
        if let Ok(entries) = std::fs::read_dir(parent) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if name.ends_with(".sln")
                    || name.ends_with(".slnx")
                    || name.ends_with(".csproj")
                    || name.ends_with(".vcxproj")
                    || name == "cmakelists.txt"
                {
                    return true;
                }
            }
        }
        path.join("VSWorkspaceState.json").is_file()
    }

    fn is_inside_vs(path: &Path) -> bool {
        path.ancestors().any(|a| a.file_name().map_or(false, |n| n == ".vs"))
    }

    fn check_old_ipch_folder(path: &Path) -> bool {
        let parent = match path.parent() {
            Some(p) => p,
            None => return false,
        };
        let Ok(entries) = std::fs::read_dir(parent) else { return false };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().to_lowercase().ends_with(".sln") {
                return true;
            }
        }
        false
    }

    fn check_vscode_ipch_folder(path: &Path) -> bool {
        let parent = match path.parent() {
            Some(p) => p,
            None => return false,
        };
        let name = match parent.file_name() {
            Some(n) => n.to_string_lossy().to_lowercase(),
            None => return false,
        };
        name == ".vscode" || name == "vscode-cpptools"
    }

    fn check_obj_folder(path: &Path) -> bool {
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

    fn get_size(path: &Path, search_size: u64) -> u64 {
        if search_size == u64::MAX { dir_size(path) } else { search_size }
    }

    fn find_candidates() -> Vec<GarbageItem> {
        let mut items = Vec::new();

        let vs_results = EverythingSearch::search("folder:.vs", Self::MAX_RESULTS).unwrap_or_default();
        for r in &vs_results {
            if r.is_folder
                && r.path.file_name().map_or(false, |n| n == ".vs")
                && Self::check_vs_folder(&r.path)
            {
                items.push(GarbageItem {
                    name: ".vs".into(),
                    path: r.path.clone(),
                    size: Self::get_size(&r.path, r.size),
                    is_dir: true,
                });
            }
        }

        let ipch_results = EverythingSearch::search("folder:ipch", Self::MAX_RESULTS).unwrap_or_default();
        for r in &ipch_results {
            if r.is_folder
                && r.path.file_name().map_or(false, |n| n == "ipch")
                && !Self::is_inside_vs(&r.path)
                && (Self::check_old_ipch_folder(&r.path) || Self::check_vscode_ipch_folder(&r.path))
            {
                items.push(GarbageItem {
                    name: "ipch".into(),
                    path: r.path.clone(),
                    size: Self::get_size(&r.path, r.size),
                    is_dir: true,
                });
            }
        }

        let obj_results = EverythingSearch::search("folder:obj", Self::MAX_RESULTS).unwrap_or_default();
        for r in &obj_results {
            if r.is_folder
                && r.path.file_name().map_or(false, |n| n == "obj")
                && Self::check_obj_folder(&r.path)
            {
                items.push(GarbageItem {
                    name: "obj".into(),
                    path: r.path.clone(),
                    size: Self::get_size(&r.path, r.size),
                    is_dir: true,
                });
            }
        }

        items
    }
}

impl Cleaner for VsScanner {
    fn name(&self) -> &'static str { "Visual Studio 缓存" }
    fn description(&self) -> &'static str { "清理 .vs、ipch 和 obj 中间文件（C++/C#/CMake 项目）" }
    fn scan(&self) -> Vec<ScanResult> { self._scan(None) }
    fn scan_with_progress(&self, tx: mpsc::Sender<String>) -> Vec<ScanResult> { self._scan(Some(tx)) }
}

impl VsScanner {
    fn _scan(&self, progress: Option<mpsc::Sender<String>>) -> Vec<ScanResult> {
        if let Some(ref tx) = progress {
            let _ = tx.send("搜索 .vs、ipch 和 obj 目录...".into());
        }
        let items = Self::find_candidates();
        if items.is_empty() {
            return Vec::new();
        }
        if let Some(ref tx) = progress {
            let _ = tx.send(format!("找到 {} 个垃圾项，计算大小...", items.len()));
        }
        vec![ScanResult {
            project_name: "Visual Studio 缓存".into(),
            project_root: Default::default(),
            items,
        }]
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
