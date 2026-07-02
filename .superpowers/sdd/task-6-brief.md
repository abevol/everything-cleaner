### Task 6: cleaner-ui — egui Application

**Files:**
- Overwrite: `crates/cleaner-ui/src/main.rs`
- Create: `crates/cleaner-ui/src/app.rs`

**Context:** This is the GUI frontend using eframe 0.31 (egui). It needs to display a toolbar, a tree table of scan results, and delete confirmation dialogs.

**Interfaces from other crates:**
- `scanner::VsScanner` — a struct implementing `Cleaner`
- `cleaner_core::Cleaner` — trait with `name()`, `description()`, `scan() -> Vec<ScanResult>`
- `cleaner_core::ScanResult { project_name: String, project_root: PathBuf, items: Vec<GarbageItem> }`
- `cleaner_core::GarbageItem { name: String, path: PathBuf, size: u64, is_dir: bool }`
- `cleaner_core::delete_items(items: &[GarbageItem], method: DeleteMethod) -> Vec<(PathBuf, Result<(), String>)>`
- `cleaner_core::DeleteMethod { RecycleBin, Permanent }`

- [ ] **Step 1: Write app.rs**

```rust
use std::collections::HashSet;
use std::path::PathBuf;
use eframe::egui::{self, CollapsingHeader, Id};
use cleaner_core::{Cleaner, DeleteMethod, GarbageItem, ScanResult, delete_items};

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
                let btn = egui::Button::new("开始扫描");
                if ui.add_enabled(!self.is_scanning, btn).clicked() {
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
            let cnt: usize = self.results.iter().map(|r| r.items.len()).sum();
            ui.horizontal(|ui| {
                ui.label(format!("总大小: {}", fmt(total)));
                ui.separator();
                ui.label(format!("已选择: {}", fmt(sel)));
                ui.separator();
                ui.label(format!("项目: {} / 垃圾项: {}", self.results.len(), cnt));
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
                    ui.label("选择扫描器 → 点击「开始扫描」");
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
                    ui.horizontal(|ui| {
                        let mut c = all_children;
                        if ui.checkbox(&mut c, "").clicked() {
                            self.toggle_project(pi, c);
                        }
                        ui.label(fmt(r.items.iter().map(|i| i.size).sum()));
                        ui.separator();
                        CollapsingHeader::new(format!("{} ({})", r.project_name, r.project_root.display()))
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

        // Delete confirmation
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

- [ ] **Step 2: Write main.rs**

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
Expected: PASS (Everything must be running for runtime scan, but compile should work regardless)

- [ ] **Step 4: Commit**

```bash
git add -A && git commit -m "feat(cleaner-ui): egui desktop GUI with tree table and delete"
```
