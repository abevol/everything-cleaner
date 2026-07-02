### Task 5: scanner — VsScanner

**Files:**
- Create: `crates/scanner/src/vs.rs`
- Modify: `crates/scanner/src/lib.rs`

**Context:** This implements the `Cleaner` trait from `cleaner-core` for Visual Studio projects. It uses `EverythingSearch` to find .sln/.slnx files, then scans each solution directory for `.vs/` and `obj/` directories with strict verification.

**Interfaces from earlier tasks:**
- `cleaner_core::EverythingSearch::search(query: &str, max_results: u32) -> Result<Vec<SearchResult>, String>`
- `cleaner_core::SearchResult { path: PathBuf, size: u64, is_folder: bool }`
- `cleaner_core::Cleaner` trait: `fn name(&self) -> &'static str`, `fn description(&self) -> &'static str`, `fn scan(&self) -> Vec<ScanResult>`
- `cleaner_core::GarbageItem { name: String, path: PathBuf, size: u64, is_dir: bool }`
- `cleaner_core::ScanResult { project_name: String, project_root: PathBuf, items: Vec<GarbageItem> }`

- [ ] **Step 1: Write vs.rs**

```rust
use std::path::Path;
use cleaner_core::{Cleaner, EverythingSearch, GarbageItem, ScanResult};

pub struct VsScanner;

impl VsScanner {
    const QUERY: &'static str = "*.sln | *.slnx";
    const MAX_RESULTS: u32 = 10_000;

    fn find_solution_dirs() -> Vec<std::path::PathBuf> {
        let results = match EverythingSearch::search(Self::QUERY, Self::MAX_RESULTS) {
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
                if entry.path().is_dir() {
                    if let Ok(sub) = std::fs::read_dir(entry.path()) {
                        for sub_entry in sub.flatten() {
                            let sub_name = sub_entry.file_name();
                            if sub_name.to_string_lossy().ends_with(".suo") {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        false
    }

    fn verify_obj_dir(solution_root: &Path, obj_path: &Path) -> bool {
        let dir = obj_path.parent().unwrap_or(solution_root);
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy();
                if name.ends_with(".csproj") || name.ends_with(".vcxproj") {
                    return true;
                }
            }
        }
        if let Ok(entries) = std::fs::read_dir(solution_root) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy();
                if name.ends_with(".csproj") || name.ends_with(".vcxproj") {
                    return true;
                }
            }
        }
        false
    }

    fn find_garbage(solution_root: &Path) -> Vec<GarbageItem> {
        let mut items = Vec::new();
        let vs_dir = solution_root.join(".vs");
        if vs_dir.exists() && vs_dir.is_dir() && Self::verify_vs_dir(&vs_dir) {
            let size = dir_size(&vs_dir);
            items.push(GarbageItem {
                name: ".vs".into(),
                path: vs_dir,
                size,
                is_dir: true,
            });
        }
        find_obj_dirs(solution_root, solution_root, &mut items);
        items
    }
}

impl Cleaner for VsScanner {
    fn name(&self) -> &'static str { "Visual Studio 缓存" }
    fn description(&self) -> &'static str { "清理 .vs 目录和 obj 中间文件（C++/C# 项目）" }
    fn scan(&self) -> Vec<ScanResult> {
        let dirs = Self::find_solution_dirs();
        let mut results = Vec::new();
        for dir in &dirs {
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
                    if name != ".vs" && name != "bin" {
                        find_obj_dirs(root, &path, items);
                    }
                }
            }
        }
    }
}
```

- [ ] **Step 2: Update scanner/src/lib.rs**

```rust
pub mod vs;
pub use vs::VsScanner;
```

- [ ] **Step 3: Verify compiles**

Run: `cargo check -p scanner`
Expected: PASS

- [ ] **Step 4: Commit**

```bash
git add -A && git commit -m "feat(scanner): VsScanner — find VS garbage via Everything SDK"
```
