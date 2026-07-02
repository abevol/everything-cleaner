### Task 4: cleaner-core — Trash/Delete Operations

**Files:**
- Overwrite: `crates/cleaner-core/src/trash.rs`

**Context:** This adds delete operations using Windows API. Two modes:
1. Recycle bin via `SHFileOperationW` (from `windows` crate, `Win32_UI_Shell` feature)
2. Permanent deletion via `DeleteFileW` / `std::fs::remove_dir_all`

The `DeleteMethod` enum is already defined in `models.rs`.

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

- [ ] **Step 2: Update lib.rs to re-export delete_items**

Add `pub use trash::delete_items;` to `crates/cleaner-core/src/lib.rs` (after `pub use everything::EverythingSearch;`).

- [ ] **Step 3: Verify compiles**

Run: `cargo check -p cleaner-core`
Expected: PASS

- [ ] **Step 4: Commit**

```bash
git add -A && git commit -m "feat(cleaner-core): recycle bin and permanent delete operations"
```
