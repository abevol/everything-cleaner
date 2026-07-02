# Everything Cleaner Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Rust desktop tool that scans Visual Studio solution files via Everything SDK, finds `.vs` and `obj` garbage, displays them in an egui tree table, and deletes them (recycle bin or permanent).

**Architecture:** Workspace with 3 crates — `cleaner-core` (Everything FFI + data models + delete), `scanner` (VsScanner implementing Cleaner trait), `cleaner-ui` (egui/eframe GUI). Extensible via trait for future scanner types.

**Tech Stack:** Rust 1.96+, eframe 0.31 (egui), windows 0.58 crate, Everything64.dll (C FFI)

## Global Constraints

- Everything64.lib linked at compile time via build.rs; Everything64.dll bundled in `assets/` and copied to output
- Cleaner trait in `cleaner-core`; new scanner types only need to implement the trait
- All `extern "system"` FFI declarations in `cleaner-core::everything`
- Size formatting: 2 decimal places with B/KB/MB/GB/TB units
- Delete via `SHFileOperationW` (recycle bin) or `DeleteFileW`/`remove_dir_all` (permanent)
- .sln/.slnx found via Everything search with `*.sln | *.slnx`
- Strict verification: `.vs/` must contain `.suo`; `obj/` must have sibling `.csproj`/`.vcxproj`
- No cleanup of `bin/` directories

---

### Task 1: Workspace Scaffold + SDK Prep

**Files:**
- Create: `Cargo.toml` (workspace root)
- Create: `crates/cleaner-core/Cargo.toml`
- Create: `crates/cleaner-core/build.rs`
- Create: `crates/scanner/Cargo.toml`
- Create: `crates/cleaner-ui/Cargo.toml`
- Copy: `everything-sdk/lib/Everything64.lib` → `crates/cleaner-core/lib/Everything64.lib`
- Copy: `everything-sdk/dll/Everything64.dll` → `assets/Everything64.dll`

- [ ] **Step 1: Create workspace root Cargo.toml**

```toml
[workspace]
resolver = "2"
members = ["crates/cleaner-core", "crates/scanner", "crates/cleaner-ui"]
```

- [ ] **Step 2: Create cleaner-core/Cargo.toml**

```toml
[package]
name = "cleaner-core"
version = "0.1.0"
edition = "2024"

[dependencies]
windows = { version = "0.58", features = [
    "Win32_Storage_FileSystem",
    "Win32_UI_Shell",
    "Win32_Foundation",
    "Win32_System_Com",
]}]

[build-dependencies]
```

- [ ] **Step 3: Create cleaner-core/build.rs** (links Everything64.lib, copies DLL to output)

```rust
use std::{env, path::PathBuf, fs};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let lib_dir = manifest_dir.join("lib");

    println!("cargo:rustc-link-search={}", lib_dir.display());
    println!("cargo:rustc-link-lib=Everything64");

    // Copy Everything64.dll to output directory
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    // Navigate up from OUT_DIR (target/{profile}/build/cleaner-core-{hash}/out) to target/{profile}/
    let target_dir = out_dir.ancestors().nth(4).unwrap();
    let dll_src = manifest_dir.join("../../assets/Everything64.dll");
    let dll_dst = target_dir.join("Everything64.dll");
    if dll_src.exists() {
        fs::copy(&dll_src, &dll_dst).expect("Failed to copy Everything64.dll to output");
    }
}
```

- [ ] **Step 4: Create scanner/Cargo.toml**

```toml
[package]
name = "scanner"
version = "0.1.0"
edition = "2024"

[dependencies]
cleaner-core = { path = "../cleaner-core" }
windows = { version = "0.58", features = ["Win32_Foundation"] }
```

- [ ] **Step 5: Create cleaner-ui/Cargo.toml**

```toml
[package]
name = "cleaner-ui"
version = "0.1.0"
edition = "2024"

[dependencies]
eframe = "0.31"
cleaner-core = { path = "../cleaner-core" }
scanner = { path = "../scanner" }
```

- [ ] **Step 6: Copy SDK files**

Copy `everything-sdk/lib/Everything64.lib` → `crates/cleaner-core/lib/Everything64.lib`
Copy `everything-sdk/dll/Everything64.dll` → `assets/Everything64.dll`

- [ ] **Step 7: Verify workspace builds**

Run: `cargo check -p cleaner-core`
Expected: Build succeeds (no source code yet, but workspace resolves)

---

### Task 2: cleaner-core — Data Models + Cleaner Trait

**Files:**
- Create: `crates/cleaner-core/src/lib.rs`
- Create: `crates/cleaner-core/src/models.rs`

**Interfaces:**
- Produces: `GarbageItem`, `ScanResult`, `Cleaner` trait, `DeleteMethod` enum

- [ ] **Step 1: Write models.rs**

```rust
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct GarbageItem {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub is_dir: bool,
}

#[derive(Clone, Debug)]
pub struct ScanResult {
    pub project_name: String,
    pub project_root: PathBuf,
    pub items: Vec<GarbageItem>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DeleteMethod {
    RecycleBin,
    Permanent,
}

pub trait Cleaner: Send + Sync {
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn scan(&self) -> Vec<ScanResult>;
}
```

- [ ] **Step 2: Write lib.rs**

```rust
pub mod models;
pub mod everything;
pub mod trash;

pub use models::*;
pub use everything::EverythingSearch;
pub use trash::delete_items;
```

- [ ] **Step 3: Verify compiles**

Run: `cargo check -p cleaner-core`
Expected: PASS (just the models, but everything/trash modules declared — they can be stubs temporarily)

---

### Task 3: cleaner-core — Everything FFI

**Files:**
- Create: `crates/cleaner-core/src/everything.rs`

**Interfaces:**
- Produces: `EverythingSearch::new(query) -> Result<Vec<SearchResult>, String>`
- Consumes: `crate::models` (nothing directly, but the module is used by scanner)

- [ ] **Step 1: Write everything.rs with raw FFI declarations**

```rust
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

type BOOL = i32;
type DWORD = u32;
type LPCWSTR = *const u16;
type LPWSTR = *mut u16;

#[repr(C)]
#[derive(Clone, Copy)]
struct LARGE_INTEGER {
    quad_part: i64,
}

extern "system" {
    fn Everything_SetSearchW(lpString: LPCWSTR);
    fn Everything_SetRequestFlags(dwRequestFlags: DWORD);
    fn Everything_SetMatchPath(bEnable: BOOL);
    fn Everything_SetRegex(bEnable: BOOL);
    fn Everything_SetMax(dwMax: DWORD);
    fn Everything_QueryW(bWait: BOOL) -> BOOL;
    fn Everything_GetNumResults() -> DWORD;
    fn Everything_GetResultFullPathNameW(
        dwIndex: DWORD,
        buf: LPWSTR,
        bufsize: DWORD,
    ) -> DWORD;
    fn Everything_GetResultSize(dwIndex: DWORD, lpSize: *mut LARGE_INTEGER) -> BOOL;
    fn Everything_IsFolderResult(dwIndex: DWORD) -> BOOL;
    fn Everything_Reset();
}

const REQUEST_FILE_NAME: DWORD = 0x00000001;
const REQUEST_PATH: DWORD = 0x00000002;
const REQUEST_SIZE: DWORD = 0x00000010;

pub struct SearchResult {
    pub path: PathBuf,
    pub size: u64,
    pub is_folder: bool,
}

pub struct EverythingSearch;

impl EverythingSearch {
    pub fn search(query: &str, max_results: DWORD) -> Result<Vec<SearchResult>, String> {
        let wide: Vec<u16> = query.encode_utf16().chain(std::iter::once(0)).collect();

        unsafe {
            Everything_Reset();
            Everything_SetRequestFlags(REQUEST_FILE_NAME | REQUEST_PATH | REQUEST_SIZE);
            Everything_SetMatchPath(0);
            Everything_SetRegex(0);
            Everything_SetSearchW(wide.as_ptr());
            Everything_SetMax(max_results);

            if Everything_QueryW(1) == 0 {
                return Err("Everything query failed — is Everything running?".into());
            }

            let count = Everything_GetNumResults();
            let mut results = Vec::with_capacity(count as usize);

            for i in 0..count {
                let mut buf = vec![0u16; 4096];
                let len = Everything_GetResultFullPathNameW(i, buf.as_mut_ptr(), 4096);
                buf.truncate(len as usize);

                let mut size = LARGE_INTEGER { quad_part: 0 };
                Everything_GetResultSize(i, &mut size);

                results.push(SearchResult {
                    path: PathBuf::from(OsString::from_wide(&buf)),
                    size: size.quad_part as u64,
                    is_folder: Everything_IsFolderResult(i) != 0,
                });
            }

            Everything_Reset();
            Ok(results)
        }
    }
}
```

- [ ] **Step 2: Verify compiles**

Run: `cargo check -p cleaner-core`
Expected: PASS

---

### Task 4: cleaner-core — Trash/Delete Operations

**Files:**
- Create: `crates/cleaner-core/src/trash.rs`

**Interfaces:**
- Produces: `pub fn delete_items(items: &[GarbageItem], method: DeleteMethod) -> Vec<(PathBuf, Result<(), String>)>`

- [ ] **Step 1: Write trash.rs**

```rust
use std::path::PathBuf;
use std::ptr;
use windows::Win32::UI::Shell::{
    SHFileOperationW, SHFILEOPSTRUCTW, FO_DELETE, FOF_ALLOWUNDO, FOF_NO_UI,
};
use windows::Win32::Storage::FileSystem::DeleteFileW;
use windows::Win32::Foundation::BOOL;

use crate::models::{DeleteMethod, GarbageItem};

pub fn delete_items(
    items: &[GarbageItem],
    method: DeleteMethod,
) -> Vec<(PathBuf, Result<(), String>)> {
    items.iter().map(|item| {
        let r = match method {
            DeleteMethod::RecycleBin => delete_to_recycle_bin(&item.path, item.is_dir),
            DeleteMethod::Permanent => delete_permanently(&item.path, item.is_dir),
        };
        (item.path.clone(), r)
    }).collect()
}

fn delete_to_recycle_bin(path: &PathBuf, is_dir: bool) -> Result<(), String> {
    let wide: Vec<u16> = path.as_os_str().encode_utf16()
        .chain(std::iter::once(0))
        .chain(std::iter::once(0))
        .collect();

    let mut op = SHFILEOPSTRUCTW {
        hwnd: ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: wide.as_ptr(),
        pTo: ptr::null(),
        fFlags: FOF_ALLOWUNDO | FOF_NO_UI,
        fAnyOperationsAborted: BOOL(0),
        hNameMappings: ptr::null_mut(),
        lpszProgressTitle: ptr::null(),
    };

    let result = unsafe { SHFileOperationW(&mut op) };
    if result == 0 {
        Ok(())
    } else {
        Err(format!("SHFileOperationW returned {}", result))
    }
}

fn delete_permanently(path: &PathBuf, is_dir: bool) -> Result<(), String> {
    if is_dir {
        std::fs::remove_dir_all(path).map_err(|e| e.to_string())
    } else {
        let wide: Vec<u16> = path.as_os_str().encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let result = unsafe { DeleteFileW(wide.as_ptr()) };
        if result.as_bool() {
            Ok(())
        } else {
            Err("DeleteFileW failed".into())
        }
    }
}
```

- [ ] **Step 2: Add `trash` module to lib.rs**

Edit `crates/cleaner-core/src/lib.rs` — `pub mod trash;` already there from Task 2.

- [ ] **Step 3: Verify compiles**

Run: `cargo check -p cleaner-core`
Expected: PASS

---

### Task 5: scanner — VsScanner

**Files:**
- Create: `crates/scanner/src/lib.rs`
- Create: `crates/scanner/src/vs.rs`

**Interfaces:**
- Consumes: `cleaner_core::Cleaner`, `cleaner_core::EverythingSearch`, `cleaner_core::ScanResult`, `cleaner_core::GarbageItem`
- Produces: `VsScanner` struct impl `Cleaner`

- [ ] **Step 1: Write vs.rs**

```rust
use std::path::Path;

use cleaner_core::{
    Cleaner, EverythingSearch, GarbageItem, ScanResult,
};

pub struct VsScanner;

impl VsScanner {
    // Everything search syntax: wildcard OR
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
        // .vs/ should contain .suo files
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
        // obj/ is valid if same dir (or parent) has a .csproj or .vcxproj
        let dir = obj_path.parent().unwrap_or(solution_root);
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy();
                if name.ends_with(".csproj") || name.ends_with(".vcxproj") {
                    return true;
                }
            }
        }
        // Also check the solution root for project files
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

        // Check .vs directory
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

        // Find obj directories recursively
        find_obj_dirs(solution_root, solution_root, &mut items);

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
        let dirs = Self::find_solution_dirs();
        let mut results = Vec::new();

        for dir in &dirs {
            let items = Self::find_garbage(dir);
            if items.is_empty() {
                continue;
            }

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
            return; // don't recurse into obj
        }

        if let Ok(entries) = std::fs::read_dir(current) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let name = path.file_name().unwrap_or_default();
                    // Don't recurse into .vs or bin
                    if name != ".vs" && name != "bin" {
                        find_obj_dirs(root, &path, items);
                    }
                }
            }
        }
    }
}
```

- [ ] **Step 2: Write scanner/src/lib.rs**

```rust
pub mod vs;

pub use vs::VsScanner;
```

- [ ] **Step 3: Verify compiles**

Run: `cargo check -p scanner`
Expected: PASS

---

### Task 6: cleaner-ui — egui Application

**Files:**
- Create: `crates/cleaner-ui/src/main.rs`
- Create: `crates/cleaner-ui/src/app.rs`

- [ ] **Step 1: Write ui.rs**

```rust
use std::path::PathBuf;
use eframe::egui::{self, CollapsingHeader, Id};

use cleaner_core::{
    Cleaner, DeleteMethod, GarbageItem, ScanResult,
    delete_items,
};

pub struct CleanerApp {
    // Available scanners
    scanners: Vec<Box<dyn Cleaner>>,
    selected_scanner: usize,

    // Scan results
    results: Vec<ScanResult>,
    has_scanned: bool,
    is_scanning: bool,

    // Selection state: (project_idx, item_idx) -> selected
    selected: std::collections::HashSet<(usize, Option<usize>)>,

    // Delete state
    delete_method: DeleteMethod,
    show_delete_confirm: bool,
    delete_messages: Vec<String>,
}

impl Default for CleanerApp {
    fn default() -> Self {
        Self {
            scanners: vec![Box::new(scanner::VsScanner)],
            selected_scanner: 0,
            results: Vec::new(),
            has_scanned: false,
            is_scanning: false,
            selected: std::collections::HashSet::new(),
            delete_method: DeleteMethod::RecycleBin,
            show_delete_confirm: false,
            delete_messages: Vec::new(),
        }
    }
}

impl eframe::App for CleanerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_label("扫描器")
                    .selected_text(self.scanners[self.selected_scanner].name())
                    .show_ui(ui, |ui| {
                        for (i, s) in self.scanners.iter().enumerate() {
                            ui.selectable_value(&mut self.selected_scanner, i, s.name());
                        }
                    });

                ui.separator();

                let scan_btn = egui::Button::new("开始扫描");
                if ui.add_enabled(!self.is_scanning, scan_btn).clicked() {
                    self.results.clear();
                    self.selected.clear();
                    self.is_scanning = true;
                    let scanner_idx = self.selected_scanner;
                    // Use a channel or just block briefly — for v1, block (scan is fast via Everything)
                    let scanner = &self.scanners[scanner_idx];
                    self.results = scanner.scan();
                    self.has_scanned = true;
                    self.is_scanning = false;
                }

                if self.is_scanning {
                    ui.spinner();
                }

                ui.separator();

                let has_selection = !self.selected.is_empty();
                let del_btn = egui::Button::new("清除选中");
                if ui.add_enabled(has_selection, del_btn).clicked() {
                    self.show_delete_confirm = true;
                }

                if ui.button("全选/取消").clicked() {
                    self.toggle_select_all();
                }

                ui.separator();

                egui::ComboBox::from_label("删除方式")
                    .selected_text(match self.delete_method {
                        DeleteMethod::RecycleBin => "回收站",
                        DeleteMethod::Permanent => "永久删除",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.delete_method, DeleteMethod::RecycleBin, "回收站");
                        ui.selectable_value(&mut self.delete_method, DeleteMethod::Permanent, "永久删除");
                    });
            });
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            let total_size: u64 = self.results.iter()
                .flat_map(|r| r.items.iter())
                .map(|i| i.size)
                .sum();
            let selected_size: u64 = self.selected.iter()
                .filter_map(|(pi, item_opt)| {
                    self.results.get(*pi).and_then(|r| {
                        match item_opt {
                            None => Some(r.items.iter().map(|i| i.size).sum()),
                            Some(ii) => r.items.get(*ii).map(|i| i.size),
                        }
                    })
                })
                .sum();

            ui.horizontal(|ui| {
                ui.label(format!("总大小: {}", format_size(total_size)));
                ui.separator();
                ui.label(format!("已选择: {}", format_size(selected_size)));
                ui.separator();
                ui.label(format!("项目: {} / 垃圾项: {}",
                    self.results.len(),
                    self.results.iter().map(|r| r.items.len()).sum::<usize>()));
                if self.is_scanning {
                    ui.label("扫描中...");
                } else if !self.has_scanned {
                    ui.label("就绪");
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if self.results.is_empty() && self.has_scanned {
                ui.heading("没有发现垃圾文件");
                return;
            }

            if !self.has_scanned {
                ui.vertical_centered(|ui| {
                    ui.add_space(100.0);
                    ui.heading("Everything Cleaner");
                    ui.label("选择扫描器并点击「开始扫描」");
                });
                return;
            }

            // Table header
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 0.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.checkbox(&mut false, "");
                            ui.label(egui::RichText::new("名称").strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new("大小").strong());
                                ui.separator();
                                ui.label(egui::RichText::new("路径").strong());
                            });
                        },
                    );
                });
            });

            // Scrollable tree
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (proj_idx, result) in self.results.iter().enumerate() {
                    let proj_id = Id::new("proj").with(proj_idx);
                    let proj_selected = self.selected.contains(&(proj_idx, None));
                    let all_children = (0..result.items.len())
                        .all(|i| self.selected.contains(&(proj_idx, Some(i))));

                    let resp = ui.horizontal(|ui| {
                        let mut checked = proj_selected || all_children;
                        if ui.checkbox(&mut checked, "").clicked() {
                            self.toggle_project(proj_idx, checked);
                        }
                        ui.label(format_size(result.items.iter().map(|i| i.size).sum()));
                        ui.separator();
                        CollapsingHeader::new(format!("{} ({})",
                            result.project_name,
                            result.project_root.display()))
                            .id_salt(proj_id)
                            .show(ui, |ui| {
                                for (item_idx, item) in result.items.iter().enumerate() {
                                    let mut item_checked = self.selected.contains(&(proj_idx, Some(item_idx)));
                                    ui.horizontal(|ui| {
                                        ui.add_space(24.0);
                                        if ui.checkbox(&mut item_checked, "").clicked() {
                                            self.toggle_item(proj_idx, item_idx, item_checked);
                                        }
                                        ui.label(&item.name);
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(format_size(item.size));
                                            ui.separator();
                                            ui.label(item.path.to_string_lossy().to_string());
                                        });
                                    });
                                }
                            });
                    });
                }
            });
        });

        // Delete confirmation dialog
        if self.show_delete_confirm {
            let selected_items: Vec<(usize, GarbageItem)> = self.selected.iter()
                .filter_map(|(pi, item_opt)| {
                    self.results.get(*pi).and_then(|r| {
                        item_opt.and_then(|ii| r.items.get(ii).map(|i| (*pi, i.clone())))
                    })
                })
                .collect();

            egui::Window::new("确认删除")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(format!("将删除 {} 个文件/文件夹", selected_items.len()));
                    let total_del_size: u64 = selected_items.iter().map(|(_, i)| i.size).sum();
                    ui.label(format!("总计: {}", format_size(total_del_size)));
                    ui.label(format!("方式: {}", match self.delete_method {
                        DeleteMethod::RecycleBin => "回收站",
                        DeleteMethod::Permanent => "永久删除",
                    }));

                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("确认删除").clicked() {
                            let items: Vec<GarbageItem> = selected_items.iter().map(|(_, i)| i.clone()).collect();
                            let results = delete_items(&items, self.delete_method);
                            self.delete_messages = results.iter().map(|(p, r)| {
                                match r {
                                    Ok(_) => format!("✓ {}", p.display()),
                                    Err(e) => format!("✗ {}: {}", p.display(), e),
                                }
                            }).collect();
                            self.show_delete_confirm = false;
                            // Remove deleted items from results
                            let deleted: std::collections::HashSet<PathBuf> = results.iter()
                                .filter_map(|(p, r)| r.ok().map(|_| p.clone()))
                                .collect();
                            for r in &mut self.results {
                                r.items.retain(|i| !deleted.contains(&i.path));
                            }
                            self.results.retain(|r| !r.items.is_empty());
                            self.selected.clear();
                        }
                        if ui.button("取消").clicked() {
                            self.show_delete_confirm = false;
                        }
                    });
                });
        }

        // Delete results messages
        if !self.delete_messages.is_empty() {
            egui::Window::new("删除结果")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        for msg in &self.delete_messages {
                            ui.label(msg);
                        }
                    });
                    if ui.button("关闭").clicked() {
                        self.delete_messages.clear();
                    }
                });
        }
    }
}

impl CleanerApp {
    fn toggle_project(&mut self, proj_idx: usize, checked: bool) {
        if checked {
            self.selected.insert((proj_idx, None));
            let count = self.results[proj_idx].items.len();
            for i in 0..count {
                self.selected.insert((proj_idx, Some(i)));
            }
        } else {
            self.selected.remove(&(proj_idx, None));
            let count = self.results[proj_idx].items.len();
            for i in 0..count {
                self.selected.remove(&(proj_idx, Some(i)));
            }
        }
    }

    fn toggle_item(&mut self, proj_idx: usize, item_idx: usize, checked: bool) {
        if checked {
            self.selected.insert((proj_idx, Some(item_idx)));
        } else {
            self.selected.remove(&(proj_idx, Some(item_idx)));
        }
    }

    fn toggle_select_all(&mut self) {
        if self.selected.is_empty() {
            // Select all
            for (pi, r) in self.results.iter().enumerate() {
                self.selected.insert((pi, None));
                for ii in 0..r.items.len() {
                    self.selected.insert((pi, Some(ii)));
                }
            }
        } else {
            self.selected.clear();
        }
    }
}

fn format_size(size: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut s = size as f64;
    let mut unit_idx = 0;
    while s >= 1024.0 && unit_idx < UNITS.len() - 1 {
        s /= 1024.0;
        unit_idx += 1;
    }
    format!("{:.2} {}", s, UNITS[unit_idx])
}
```

- [ ] **Step 2: Write main.rs**

```rust
use eframe::egui;
use cleaner_ui::CleanerApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(egui::vec2(960.0, 640.0))
            .with_title("Everything Cleaner"),
        ..Default::default()
    };
    eframe::run_native("Everything Cleaner", options, Box::new(|_cc| Ok(Box::new(CleanerApp::default()))))
}
```

Wait — need to adjust so `CleanerApp` is accessible from `main.rs`. Actually, since `main.rs` is the binary and `ui.rs` is a module of the same crate, we need to either:
- Put `CleanerApp` in `main.rs`, or
- Use `mod ui;` and reference as `ui::CleanerApp`

Let me go with: main.rs has the app struct directly, and ui module has helper functions. But actually the egui pattern is simpler if all in main.rs. For cleanliness, let me put everything in main.rs.

Actually, the writing-plans skill says each step should be concrete. Let me revise:

- `main.rs` contains the eframe app struct + update logic + format_size helper
- No separate `ui.rs` — for v1 simplicity, everything in one file. If it grows, split later.

Revise Step 1: Merge ui.rs content into main.rs.

- [ ] **Step 1 (revised): Write main.rs** (the complete CleanerApp + format_size)

```rust
use std::collections::HashSet;
use std::path::PathBuf;
use eframe::egui::{self, CollapsingHeader, Id};

use cleaner_core::{
    Cleaner, DeleteMethod, GarbageItem, ScanResult,
    delete_items,
};

pub struct CleanerApp {
    scanners: Vec<Box<dyn Cleaner>>,
    selected_scanner: usize,
    results: Vec<ScanResult>,
    has_scanned: bool,
    is_scanning: bool,
    selected: HashSet<(usize, Option<usize>)>,
    delete_method: DeleteMethod,
    show_delete_confirm: bool,
    delete_messages: Vec<String>,
}

impl Default for CleanerApp {
    fn default() -> Self {
        Self {
            scanners: vec![Box::new(scanner::VsScanner)],
            selected_scanner: 0,
            results: Vec::new(),
            has_scanned: false,
            is_scanning: false,
            selected: HashSet::new(),
            delete_method: DeleteMethod::RecycleBin,
            show_delete_confirm: false,
            delete_messages: Vec::new(),
        }
    }
}

impl CleanerApp {
    fn scan_current(&mut self) {
        self.results.clear();
        self.selected.clear();
        self.is_scanning = true;
        let s = &self.scanners[self.selected_scanner];
        self.results = s.scan();
        self.has_scanned = true;
        self.is_scanning = false;
    }

    fn toggle_project(&mut self, proj_idx: usize, checked: bool) {
        if checked {
            self.selected.insert((proj_idx, None));
            for i in 0..self.results[proj_idx].items.len() {
                self.selected.insert((proj_idx, Some(i)));
            }
        } else {
            self.selected.remove(&(proj_idx, None));
            for i in 0..self.results[proj_idx].items.len() {
                self.selected.remove(&(proj_idx, Some(i)));
            }
        }
    }

    fn toggle_item(&mut self, proj_idx: usize, item_idx: usize, checked: bool) {
        if checked {
            self.selected.insert((proj_idx, Some(item_idx)));
        } else {
            self.selected.remove(&(proj_idx, Some(item_idx)));
        }
    }

    fn toggle_select_all(&mut self) {
        if self.selected.is_empty() {
            for (pi, r) in self.results.iter().enumerate() {
                self.selected.insert((pi, None));
                for ii in 0..r.items.len() {
                    self.selected.insert((pi, Some(ii)));
                }
            }
        } else {
            self.selected.clear();
        }
    }
}

impl eframe::App for CleanerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Toolbar
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_label("扫描器")
                    .selected_text(self.scanners[self.selected_scanner].name())
                    .show_ui(ui, |ui| {
                        for (i, s) in self.scanners.iter().enumerate() {
                            ui.selectable_value(&mut self.selected_scanner, i, s.name());
                        }
                    });
                ui.separator();
                if ui.add_enabled(!self.is_scanning, egui::Button::new("开始扫描")).clicked() {
                    self.scan_current();
                }
                if self.is_scanning { ui.spinner(); }
                ui.separator();
                let has_sel = !self.selected.is_empty();
                if ui.add_enabled(has_sel, egui::Button::new("清除选中")).clicked() {
                    self.show_delete_confirm = true;
                }
                if ui.button("全选/取消").clicked() {
                    self.toggle_select_all();
                }
                ui.separator();
                egui::ComboBox::from_label("删除方式")
                    .selected_text(match self.delete_method {
                        DeleteMethod::RecycleBin => "回收站",
                        DeleteMethod::Permanent => "永久删除",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.delete_method, DeleteMethod::RecycleBin, "回收站");
                        ui.selectable_value(&mut self.delete_method, DeleteMethod::Permanent, "永久删除");
                    });
            });
        });

        // Status bar
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            let total: u64 = self.results.iter().flat_map(|r| r.items.iter()).map(|i| i.size).sum();
            let sel: u64 = self.selected.iter()
                .filter_map(|(pi, io)| {
                    self.results.get(*pi).and_then(|r| match io {
                        None => Some(r.items.iter().map(|i| i.size).sum()),
                        Some(ii) => r.items.get(*ii).map(|i| i.size),
                    })
                })
                .sum();
            let item_cnt: usize = self.results.iter().map(|r| r.items.len()).sum();
            ui.horizontal(|ui| {
                ui.label(format!("总大小: {}", fmt( total)));
                ui.separator();
                ui.label(format!("已选择: {}", fmt(sel)));
                ui.separator();
                ui.label(format!("项目: {} / 垃圾: {}", self.results.len(), item_cnt));
                if self.is_scanning { ui.label("扫描中..."); }
                else if !self.has_scanned { ui.label("就绪"); }
            });
        });

        // Main content
        egui::CentralPanel::default().show(ctx, |ui| {
            if !self.has_scanned {
                ui.vertical_centered(|ui| {
                    ui.add_space(120.0);
                    ui.heading("Everything Cleaner");
                    ui.label("选择扫描器 > 开始扫描");
                });
                return;
            }
            if self.results.is_empty() {
                ui.heading("未发现垃圾文件");
                return;
            }

            // Header row
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut false, "");
                    ui.label(egui::RichText::new("名称").strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("大小").strong());
                        ui.separator();
                        ui.label(egui::RichText::new("路径").strong());
                    });
                });
            });

            egui::ScrollArea::vertical().show(ui, |ui| {
                for (pi, r) in self.results.iter().enumerate() {
                    let all_children = (0..r.items.len())
                        .all(|i| self.selected.contains(&(pi, Some(i))));
                    let proj_checked = all_children;

                    ui.horizontal(|ui| {
                        let mut c = proj_checked;
                        if ui.checkbox(&mut c, "").clicked() {
                            self.toggle_project(pi, c);
                        }
                        ui.label(fmt(r.items.iter().map(|i| i.size).sum()));
                        ui.separator();
                        CollapsingHeader::new(format!("{} [{}]", r.project_name, r.project_root.display()))
                            .id_salt(Id::new(pi))
                            .show(ui, |ui| {
                                for (ii, item) in r.items.iter().enumerate() {
                                    let mut ic = self.selected.contains(&(pi, Some(ii)));
                                    ui.horizontal(|ui| {
                                        ui.add_space(24.0);
                                        if ui.checkbox(&mut ic, "").clicked() {
                                            self.toggle_item(pi, ii, ic);
                                        }
                                        ui.label(&item.name);
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(fmt(item.size));
                                            ui.separator();
                                            ui.label(item.path.to_string_lossy().to_string());
                                        });
                                    });
                                }
                            });
                    });
                }
            });
        });

        // Delete confirmation dialog
        if self.show_delete_confirm {
            let sel_items: Vec<GarbageItem> = self.selected.iter()
                .filter_map(|(pi, io)| {
                    let r = self.results.get(*pi)?;
                    io.and_then(|ii| r.items.get(ii).cloned())
                })
                .collect();
            let del_size: u64 = sel_items.iter().map(|i| i.size).sum();

            egui::Window::new("确认删除")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(format!("将删除 {} 项（{}）", sel_items.len(), fmt(del_size)));
                    ui.label(match self.delete_method {
                        DeleteMethod::RecycleBin => "方式：回收站（可恢复）",
                        DeleteMethod::Permanent => "方式：永久删除（不可恢复）",
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("确认").clicked() {
                            let results = delete_items(&sel_items, self.delete_method);
                            self.delete_messages = results.iter().map(|(p, r)| match r {
                                Ok(_) => format!("✓ {}", p.display()),
                                Err(e) => format!("✗ {}: {}", p.display(), e),
                            }).collect();
                            self.show_delete_confirm = false;
                            let deleted: HashSet<PathBuf> = results.iter()
                                .filter_map(|(p, r)| r.ok().map(|_| p.clone()))
                                .collect();
                            for r in &mut self.results {
                                r.items.retain(|i| !deleted.contains(&i.path));
                            }
                            self.results.retain(|r| !r.items.is_empty());
                            self.selected.clear();
                        }
                        if ui.button("取消").clicked() {
                            self.show_delete_confirm = false;
                        }
                    });
                });
        }

        // Delete result window
        if !self.delete_messages.is_empty() {
            egui::Window::new("删除结果")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        for m in &self.delete_messages { ui.label(m); }
                    });
                    if ui.button("关闭").clicked() { self.delete_messages.clear(); }
                });
        }
    }
}

fn fmt(size: u64) -> String {
    const U: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut s = size as f64;
    let mut i = 0;
    while s >= 1024.0 && i < U.len() - 1 { s /= 1024.0; i += 1; }
    format!("{:.2} {}", s, U[i])
}
```

- [ ] **Step 2: Write main.rs entry point**

```rust
use eframe::egui;

mod app;
use app::CleanerApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 640.0])
            .with_title("Everything Cleaner"),
        ..Default::default()
    };
    eframe::run_native("Everything Cleaner", options, Box::new(|_cc| Ok(Box::new(CleanerApp::default()))))
}
```

- [ ] **Step 3: Verify compiles**

Run: `cargo check -p cleaner-ui`
Expected: PASS (note: Everything must be running for scan to work at runtime, but compile should succeed)

---

### Task 7: Build Everything & Verify End-to-End

- [ ] **Step 1: Build release binary**

Run: `cargo build --release`
Expected: Build succeeds

- [ ] **Step 2: Copy Everything64.dll to output**

Copy `assets/Everything64.dll` → `target/release/Everything64.dll`

Run: `copy /Y assets\Everything64.dll target\release\Everything64.dll`

- [ ] **Step 3: Run the application**

Run: `target\release\cleaner-ui.exe`
Expected: Window appears with "Everything Cleaner" title, scanner selector, start scan button

- [ ] **Step 4: Verify scan works**

- Click "开始扫描"
- Expected: Results populate in tree table showing VS projects with .vs and obj entries
- Verify sizes are formatted correctly
- Verify checkboxes work (parent-child linkage)

- [ ] **Step 5: Verify delete**

- Select items, click "清除选中"
- Expected: Confirmation dialog shows count and size
- Click "确认"
- Expected: Files go to recycle bin (or permanent delete based on selection)
- Results window shows success/failure per file
- UI refreshes removing deleted items
