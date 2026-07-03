use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use eframe::egui;
use egui_extras::{TableBuilder, Column};
use cleaner_core::{Cleaner, DeleteMethod, GarbageItem, delete_items};
use scanner::{SearchConfig, SearchScope, SearchScanner};

pub struct CleanerApp {
    scanners: Vec<Arc<dyn Cleaner>>,
    selected_scanner: usize,
    items: Vec<GarbageItem>,
    has_scanned: bool,
    is_scanning: bool,
    scan_rx: Option<mpsc::Receiver<Vec<GarbageItem>>>,
    selected: HashSet<usize>,
    delete_method: DeleteMethod,
    
    // 扫描计时
    scan_start_time: Option<std::time::Instant>,
    scan_duration: Option<std::time::Duration>,

    // 删除状态与计时
    is_deleting: bool,
    has_deleted: bool,
    delete_rx: Option<mpsc::Receiver<Vec<(PathBuf, Result<(), String>)>>>,
    delete_start_time: Option<std::time::Instant>,
    delete_duration: Option<std::time::Duration>,
    delete_results: Vec<(PathBuf, Result<(), String>)>,

    // 搜索扫描器状态
    search_query: String,
    search_match_path: bool,
    search_use_regex: bool,
    search_exact_match: bool,
    search_scope: SearchScope,
    search_config: Arc<Mutex<SearchConfig>>,
}

impl Default for CleanerApp {
    fn default() -> Self {
        let (search_scanner, search_config) = SearchScanner::new_shared();
        Self {
            scanners: vec![Arc::new(scanner::VsScanner), Arc::new(search_scanner)],
            selected_scanner: 0,
            items: Vec::new(),
            has_scanned: false,
            is_scanning: false,
            scan_rx: None,
            selected: HashSet::new(),
            delete_method: DeleteMethod::RecycleBin,

            scan_start_time: None,
            scan_duration: None,

            is_deleting: false,
            has_deleted: false,
            delete_rx: None,
            delete_start_time: None,
            delete_duration: None,
            delete_results: Vec::new(),

            search_query: String::new(),
            search_match_path: false,
            search_use_regex: false,
            search_exact_match: true,
            search_scope: SearchScope::All,
            search_config,
        }
    }
}

impl CleanerApp {
    fn scan_current(&mut self) {
        self.items.clear();
        self.selected.clear();
        self.has_scanned = false;
        self.scan_duration = None;
        self.has_deleted = false;
        self.delete_duration = None;
        self.delete_results.clear();
        self.selected_scanner = self.selected_scanner.min(self.scanners.len().saturating_sub(1));

        if self.selected_scanner == 1 {
            let mut cfg = self.search_config.lock().unwrap();
            cfg.query = self.search_query.clone();
            cfg.match_path = self.search_match_path;
            cfg.use_regex = self.search_use_regex;
            cfg.exact_match = self.search_exact_match;
            cfg.scope = self.search_scope.clone();
        }

        let scanner = self.scanners[self.selected_scanner].clone();
        let (tx, rx) = mpsc::channel();
        self.scan_rx = Some(rx);
        self.is_scanning = true;
        self.scan_start_time = Some(std::time::Instant::now());
        std::thread::spawn(move || {
            let results = scanner.scan();
            let flat: Vec<GarbageItem> = results.into_iter()
                .flat_map(|r| r.items)
                .collect();
            tx.send(flat).ok();
        });
    }

    fn delete_current(&mut self) {
        let sel_items: Vec<GarbageItem> = self.selected.iter()
            .filter_map(|&i| self.items.get(i).cloned())
            .collect();
        if sel_items.is_empty() {
            return;
        }
        self.is_deleting = true;
        self.has_deleted = false;
        self.delete_duration = None;
        self.delete_results.clear();
        self.delete_start_time = Some(std::time::Instant::now());
        let method = self.delete_method;
        
        let (tx, rx) = mpsc::channel();
        self.delete_rx = Some(rx);
        
        std::thread::spawn(move || {
            let results = delete_items(&sel_items, method);
            tx.send(results).ok();
        });
    }
}

impl eframe::App for CleanerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(rx) = &self.scan_rx {
            if let Ok(items) = rx.try_recv() {
                self.items = items;
                self.selected = (0..self.items.len()).collect();
                self.has_scanned = true;
                self.is_scanning = false;
                self.scan_rx = None;
                if let Some(start) = self.scan_start_time {
                    self.scan_duration = Some(start.elapsed());
                    self.scan_start_time = None;
                }
            } else {
                ctx.request_repaint();
            }
        }

        if let Some(rx) = &self.delete_rx {
            if let Ok(results) = rx.try_recv() {
                self.delete_results = results;
                self.has_deleted = true;
                self.is_deleting = false;
                self.delete_rx = None;
                if let Some(start) = self.delete_start_time {
                    self.delete_duration = Some(start.elapsed());
                    self.delete_start_time = None;
                }

                let deleted: HashSet<PathBuf> = self.delete_results.iter()
                    .filter_map(|(p, r)| r.as_ref().ok().map(|_| p.clone()))
                    .collect();
                let selected_paths: HashSet<PathBuf> = self.selected.iter()
                    .filter_map(|&i| self.items.get(i))
                    .filter(|i| !deleted.contains(&i.path))
                    .map(|i| i.path.clone())
                    .collect();
                self.items.retain(|i| !deleted.contains(&i.path));
                self.selected = self.items.iter()
                    .enumerate()
                    .filter(|(_, i)| selected_paths.contains(&i.path))
                    .map(|(idx, _)| idx)
                    .collect();
            } else {
                ctx.request_repaint();
            }
        }

        // Toolbar
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.add_enabled_ui(!self.is_scanning && !self.is_deleting, |ui| {
                ui.horizontal(|ui| {
                    // Left: Scanner config
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("扫描器").size(11.0));
                        egui::ComboBox::from_id_salt("scanner_select")
                            .selected_text(self.scanners[self.selected_scanner].name())
                            .show_ui(ui, |ui| {
                                for (i, s) in self.scanners.iter().enumerate() {
                                    ui.selectable_value(&mut self.selected_scanner, i, s.name());
                                }
                            });
                    });

                    // Search scanner controls
                    if self.selected_scanner == 1 {
                        ui.add(egui::TextEdit::singleline(&mut self.search_query)
                            .desired_width(140.0)
                            .hint_text("输入搜索内容..."));
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut self.search_use_regex, "正则匹配");
                                ui.checkbox(&mut self.search_match_path, "匹配路径");
                            });
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut self.search_exact_match, "精准匹配");
                                egui::ComboBox::from_id_salt("search_scope")
                                    .selected_text(self.search_scope.as_str())
                                    .width(70.0)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut self.search_scope, SearchScope::All, "全部");
                                        ui.selectable_value(&mut self.search_scope, SearchScope::Files, "文件");
                                        ui.selectable_value(&mut self.search_scope, SearchScope::Folders, "文件夹");
                                    });
                            });
                        });
                    }

                    // Right of scanner: Start scan button (double height to match label + combo box)
                    let btn_size = egui::vec2(80.0, 38.0);
                    if ui.add(egui::Button::new("开始扫描").min_size(btn_size)).clicked() {
                        self.scan_current();
                    }
                    if self.is_scanning {
                        ui.spinner();
                    }

                    ui.separator();

                    // Delete config
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("删除方式").size(11.0));
                        egui::ComboBox::from_id_salt("delete_method_select")
                            .selected_text(match self.delete_method {
                                DeleteMethod::RecycleBin => "回收站",
                                DeleteMethod::Permanent => "永久删除",
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.delete_method, DeleteMethod::RecycleBin, "回收站");
                                ui.selectable_value(&mut self.delete_method, DeleteMethod::Permanent, "永久删除");
                            });
                    });

                    // Delete file button (double height to match label + combo box)
                    let has_sel = !self.selected.is_empty();
                    if ui.add_enabled(has_sel, egui::Button::new("删除文件").min_size(btn_size)).clicked() {
                        self.delete_current();
                    }
                });
            });
        });

        // Status bar
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            let total: u64 = self.items.iter().map(|i| i.size).fold(0u64, |a, b| a.saturating_add(b));
            let sel: u64 = self.selected.iter().filter_map(|&i| self.items.get(i)).map(|i| i.size).fold(0u64, |a, b| a.saturating_add(b));
            ui.horizontal(|ui| {
                ui.label(format!("总大小: {}", fmt(total)));
                ui.separator();
                ui.label(format!("已选择: {}", fmt(sel)));
                ui.separator();
                ui.label(format!("垃圾项: {}", self.items.len()));
                ui.separator();
                
                if self.is_scanning {
                    ui.label("正在扫描...");
                } else if self.is_deleting {
                    ui.label("正在删除...");
                } else if self.has_deleted {
                    ui.label("删除完成");
                } else if self.has_scanned {
                    ui.label("扫描完成");
                } else {
                    ui.label("就绪");
                }

                if let Some(dur) = self.scan_duration {
                    ui.separator();
                    ui.label(format!("扫描用时: {:.2}秒", dur.as_secs_f64()));
                }
                if let Some(dur) = self.delete_duration {
                    ui.separator();
                    ui.label(format!("删除用时: {:.2}秒", dur.as_secs_f64()));
                }
            });
        });

        // Main content
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.is_scanning {
                ui.vertical_centered(|ui| {
                    ui.add_space(120.0);
                    ui.heading("正在扫描...");
                    if let Some(start) = self.scan_start_time {
                        ui.label(format!("已用时: {:.1}秒", start.elapsed().as_secs_f64()));
                    }
                });
                return;
            }

            if self.is_deleting {
                ui.vertical_centered(|ui| {
                    ui.add_space(120.0);
                    ui.heading("正在删除文件...");
                    if let Some(start) = self.delete_start_time {
                        ui.label(format!("已用时: {:.1}秒", start.elapsed().as_secs_f64()));
                    }
                });
                return;
            }

            if self.has_deleted {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.heading("删除结果");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("返回文件列表").clicked() {
                                self.has_deleted = false;
                            }
                        });
                    });
                    ui.add_space(10.0);

                    let success_count = self.delete_results.iter().filter(|(_, r)| r.is_ok()).count();
                    let fail_count = self.delete_results.len() - success_count;
                    ui.label(format!("成功删除 {} 个文件，失败 {} 个文件", success_count, fail_count));
                    ui.add_space(10.0);

                    TableBuilder::new(ui)
                        .striped(true)
                        .resizable(false)
                        .column(Column::auto().at_least(60.0))
                        .column(Column::remainder())
                        .header(20.0, |mut header| {
                            header.col(|ui| { ui.strong("状态"); });
                            header.col(|ui| { ui.strong("路径"); });
                        })
                        .body(|body| {
                            body.rows(22.0, self.delete_results.len(), |mut row| {
                                let ri = row.index();
                                let (path, res) = &self.delete_results[ri];
                                row.col(|ui| {
                                    match res {
                                        Ok(_) => {
                                            ui.colored_label(egui::Color32::from_rgb(46, 125, 50), "成功");
                                        }
                                        Err(_) => {
                                            ui.colored_label(egui::Color32::from_rgb(198, 40, 40), "失败");
                                        }
                                    }
                                });
                                row.col(|ui| {
                                    if let Err(e) = res {
                                        ui.label(format!("{} (错误: {})", path.display(), e));
                                    } else {
                                        ui.label(path.display().to_string());
                                    }
                                });
                            });
                        });
                });
                return;
            }

            if !self.has_scanned {
                ui.vertical_centered(|ui| {
                    ui.add_space(120.0);
                    ui.heading("Everything Cleaner");
                    ui.label("选择扫描器 → 点击「开始扫描」");
                });
                return;
            }

            if self.items.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(120.0);
                    ui.heading("未发现垃圾文件");
                });
                return;
            }

            TableBuilder::new(ui)
                .striped(true)
                .resizable(false)
                .column(Column::auto().at_most(24.0))
                .column(Column::auto().at_least(60.0))
                .column(Column::remainder())
                .header(20.0, |mut header| {
                    header.col(|ui| {
                        let mut all = self.selected.len() == self.items.len();
                        if ui.checkbox(&mut all, "").clicked() {
                            if all { self.selected = (0..self.items.len()).collect(); }
                            else { self.selected.clear(); }
                        }
                    });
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
    }
}

fn fmt(size: u64) -> String {
    const U: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut s = size as f64;
    let mut i = 0;
    while s >= 1024.0 && i < U.len() - 1 { s /= 1024.0; i += 1; }
    format!("{:.2} {}", s, U[i])
}
