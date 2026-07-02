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
