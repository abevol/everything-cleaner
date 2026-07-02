use std::path::PathBuf;
use std::sync::mpsc;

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

    fn scan_with_progress(&self, tx: mpsc::Sender<String>) -> Vec<ScanResult> {
        let _ = tx;
        self.scan()
    }
}
