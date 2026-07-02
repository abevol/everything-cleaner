# Task 4: cleaner-core — Trash/Delete Operations

## Status: ✅ Complete

## Commits
`e46fb32` — `feat(cleaner-core): recycle bin and permanent delete operations`

## Files Changed
- `crates/cleaner-core/src/trash.rs` — new file with `delete_items`, `delete_to_recycle_bin`, `delete_permanently`
- `crates/cleaner-core/src/lib.rs` — added `pub use trash::delete_items;`

## Compile Result
`cargo check -p cleaner-core` — PASS (0 warnings)

## Summary
- **`delete_items`**: takes a slice of `GarbageItem` + `DeleteMethod`, returns per-path results
- **`DeleteMethod::RecycleBin`**: uses `SHFileOperationW` with `FOF_ALLOWUNDO | FOF_NO_UI`
- **`DeleteMethod::Permanent`**: uses `DeleteFileW` for files, `std::fs::remove_dir_all` for directories
