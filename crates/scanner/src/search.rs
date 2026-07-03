use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use cleaner_core::{Cleaner, EverythingSearch, GarbageItem, ScanResult};

#[derive(Clone, Debug, PartialEq)]
pub enum SearchScope {
    All,
    Files,
    Folders,
}

impl SearchScope {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Files => "文件",
            Self::Folders => "文件夹",
        }
    }
}

#[derive(Clone, Debug)]
pub struct SearchConfig {
    pub query: String,
    pub match_path: bool,
    pub use_regex: bool,
    pub exact_match: bool,
    pub scope: SearchScope,
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            query: String::new(),
            match_path: false,
            use_regex: false,
            exact_match: true,
            scope: SearchScope::All,
        }
    }
}

pub struct SearchScanner {
    pub config: Arc<Mutex<SearchConfig>>,
}

impl SearchScanner {
    pub fn new() -> Self {
        Self {
            config: Arc::new(Mutex::new(SearchConfig::default())),
        }
    }

    pub fn new_shared() -> (Self, Arc<Mutex<SearchConfig>>) {
        let cfg = Arc::new(Mutex::new(SearchConfig::default()));
        (Self { config: cfg.clone() }, cfg)
    }
}

impl Cleaner for SearchScanner {
    fn name(&self) -> &'static str {
        "搜索..."
    }

    fn description(&self) -> &'static str {
        "使用 Everything 引擎搜索文件"
    }

    fn scan(&self) -> Vec<ScanResult> {
        const MAX_RESULTS: u32 = 100_000;
        let cfg = self.config.lock().unwrap();

        let query = if cfg.query.is_empty() {
            String::new()
        } else {
            let mut q = String::new();

            if !cfg.use_regex {
                match cfg.scope {
                    SearchScope::Files => q.push_str("file:"),
                    SearchScope::Folders => q.push_str("folder:"),
                    SearchScope::All => {}
                }

                if cfg.exact_match {
                    q.push_str("case:wholeword:\"");
                    q.push_str(&cfg.query);
                    q.push('"');
                } else {
                    q.push_str(&cfg.query);
                }
            } else {
                q.push_str(&cfg.query);
            }

            q
        };

        if query.is_empty() {
            return Vec::new();
        }

        let results = EverythingSearch::search_with_flags(&query, MAX_RESULTS, cfg.match_path, cfg.use_regex)
            .unwrap_or_default();

        let items: Vec<GarbageItem> = results
            .into_iter()
            .filter(|r| {
                if cfg.use_regex {
                    match cfg.scope {
                        SearchScope::Files => !r.is_folder,
                        SearchScope::Folders => r.is_folder,
                        SearchScope::All => true,
                    }
                } else {
                    true
                }
            })
            .map(|r| GarbageItem {
                name: r
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                path: r.path,
                size: if r.size == u64::MAX { 0 } else { r.size },
                is_dir: r.is_folder,
            })
            .collect();

        if items.is_empty() {
            return Vec::new();
        }

        vec![ScanResult {
            project_name: format!("搜索结果: {}", cfg.query),
            project_root: PathBuf::new(),
            items,
        }]
    }
}
