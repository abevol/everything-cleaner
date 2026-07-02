use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use eframe::egui;
use egui_extras::{TableBuilder, Column};
use cleaner_core::{Cleaner, DeleteMethod, GarbageItem, delete_items};

pub struct CleanerApp {
    scanners: Vec<Arc<dyn Cleaner>>,
    selected_scanner: usize,
    items: Vec<GarbageItem>,
    has_scanned: bool,
    is_scanning: bool,
    scan_rx: Option<mpsc::Receiver<Vec<GarbageItem>>>,
    scan_status_rx: Option<mpsc::Receiver<String>>,
    scan_status: String,
    selected: HashSet<usize>,
    delete_method: DeleteMethod,
    show_delete_confirm: bool,
    delete_messages: Vec<String>,
}

impl Default for CleanerApp {
    fn default() -> Self {
        Self {
            scanners: vec![Arc::new(scanner::VsScanner)],
            selected_scanner: 0,
            items: Vec::new(),
            has_scanned: false,
            is_scanning: false,
            scan_rx: None,
            scan_status_rx: None,
            scan_status: String::new(),
            selected: HashSet::new(),
            delete_method: DeleteMethod::RecycleBin,
            show_delete_confirm: false,
            delete_messages: Vec::new(),
        }
    }
}

impl CleanerApp {
    fn scan_current(&mut self) {
        self.items.clear();
        self.selected.clear();
        self.selected_scanner = self.selected_scanner.min(self.scanners.len().saturating_sub(1));
        let scanner = self.scanners[self.selected_scanner].clone();
        let (tx, rx) = mpsc::channel();
        let (tx_status, rx_status) = mpsc::channel();
        self.scan_rx = Some(rx);
        self.scan_status_rx = Some(rx_status);
        self.scan_status = "启动扫描...".into();
        self.is_scanning = true;
        std::thread::spawn(move || {
            let results = scanner.scan_with_progress(tx_status);
            // Flatten ScanResult into flat GarbageItem list
            let flat: Vec<GarbageItem> = results.into_iter()
                .flat_map(|r| r.items)
                .collect();
            tx.send(flat).ok();
        });
    }

    fn toggle_select_all(&mut self) {
        if self.selected.len() == self.items.len() {
            self.selected.clear();
        } else {
            self.selected = (0..self.items.len()).collect();
        }
    }
}

impl eframe::App for CleanerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Check for scan results
        let scan_done = self.scan_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(items) = scan_done {
            self.items = items;
            self.selected = (0..self.items.len()).collect();
            self.has_scanned = true;
            self.is_scanning = false;
            self.scan_rx = None;
            self.scan_status_rx = None;
        }
        if self.is_scanning {
            if let Some(rx_status) = &self.scan_status_rx {
                while let Ok(status) = rx_status.try_recv() {
                    self.scan_status = status;
                }
            }
            ctx.request_repaint();
        }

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
            let total: u64 = self.items.iter().map(|i| i.size).sum();
            let sel: u64 = self.selected.iter().filter_map(|&i| self.items.get(i)).map(|i| i.size).sum();
            ui.horizontal(|ui| {
                ui.label(format!("总大小: {}", fmt(total)));
                ui.separator();
                ui.label(format!("已选择: {}", fmt(sel)));
                ui.separator();
                ui.label(format!("垃圾项: {}", self.items.len()));
                if self.is_scanning { ui.label("扫描中..."); }
                else if !self.has_scanned { ui.label("就绪"); }
            });
        });

        // Main content
        egui::CentralPanel::default().show(ctx, |ui| {
            if !self.has_scanned {
                ui.vertical_centered(|ui| {
                    ui.add_space(120.0);
                    if self.is_scanning {
                        ui.heading("正在扫描...");
                        ui.add_space(8.0);
                        if let Some((progress, dir)) = self.scan_status.split_once(' ') {
                            ui.label(egui::RichText::new(progress).size(14.0));
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(dir).size(14.0).color(egui::Color32::LIGHT_GRAY));
                        } else {
                            ui.label(&self.scan_status);
                        }
                    } else {
                        ui.heading("Everything Cleaner");
                        ui.label("选择扫描器 → 点击「开始扫描」");
                    }
                });
                return;
            }
            if self.items.is_empty() {
                ui.heading("未发现垃圾文件");
                return;
            }

            TableBuilder::new(ui)
                .striped(true)
                .resizable(false)
                .column(Column::auto().at_most(24.0))
                .column(Column::auto().at_least(60.0))
                .column(Column::remainder())
                .header(20.0, |mut header| {
                    header.col(|ui| { ui.strong(""); });
                    header.col(|ui| { ui.strong("大小"); });
                    header.col(|ui| { ui.strong("路径"); });
                })
                .body(|body| {
                    body.rows(22.0, self.items.len(), |mut row| {
                        let ri = row.index();
                        row.col(|ui| {
                            let mut c = self.selected.contains(&ri);
                            if ui.checkbox(&mut c, "").clicked() {
                                if c { self.selected.insert(ri); }
                                else { self.selected.remove(&ri); }
                            }
                        });
                        row.col(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(fmt(self.items[ri].size));
                            });
                        });
                        row.col(|ui| {
                            ui.label(self.items[ri].path.to_string_lossy().to_string());
                        });
                    });
                });

        });

        // Delete confirmation
        if self.show_delete_confirm {
            let sel_items: Vec<GarbageItem> = self.selected.iter()
                .filter_map(|&i| self.items.get(i).cloned())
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
                                .filter_map(|(p, r)| r.as_ref().ok().map(|_| p.clone()))
                                .collect();
                            self.items.retain(|i| !deleted.contains(&i.path));
                            self.selected.retain(|&i| i < self.items.len());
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
