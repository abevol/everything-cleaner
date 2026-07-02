### Task 2: cleaner-core — Data Models + Cleaner Trait

**Files:**
- Create: `crates/cleaner-core/src/models.rs`
- Modify: `crates/cleaner-core/src/lib.rs`

**Context:** This is the first code task after scaffold. We're building a 3-crate workspace for a VS garbage cleaner.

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

- [ ] **Step 2: Write lib.rs** (overwrite stub)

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
Expected: PASS (everything and trash modules declared but empty — that's OK for now)

- [ ] **Step 4: Commit**

```bash
git add crates/cleaner-core/src/models.rs crates/cleaner-core/src/lib.rs
git commit -m "feat(cleaner-core): add data models and Cleaner trait"
```
