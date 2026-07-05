#![windows_subsystem = "windows"]

use std::sync::Arc;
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
    eframe::run_native("Everything Cleaner", options, Box::new(|cc| {
        setup_fonts(&cc.egui_ctx);
        Ok(Box::new(CleanerApp::default()))
    }))
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = [
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\msyhbd.ttc",
        "C:\\Windows\\Fonts\\simsun.ttc",
        "C:\\Windows\\Fonts\\simhei.ttf",
    ];
    for path in &candidates {
        if let Ok(data) = std::fs::read(path) {
            fonts.font_data.insert("cjk".into(), Arc::new(egui::FontData::from_owned(data)));
            fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "cjk".into());
            fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "cjk".into());
            break;
        }
    }
    ctx.set_fonts(fonts);
}
