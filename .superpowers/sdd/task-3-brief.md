### Task 3: cleaner-core — Everything FFI

**Files:**
- Overwrite: `crates/cleaner-core/src/everything.rs`

**Context:** This adds FFI bindings to Everything64.dll. The DLL is already linked via build.rs, and the import lib is at `crates/cleaner-core/lib/Everything64.lib`. Everything must be running on the system for the search to work at runtime.

**Key details:**
- Everything uses `__stdcall` calling convention → `extern "system"` in Rust
- Everything64.dll is already linked at compile time via build.rs
- `Everything_SetSearchW` accepts a wide-string search query
- Everything query syntax: `*.sln | *.slnx` for wildcard OR search
- `Everything_GetResultSize` returns data via `LARGE_INTEGER` (i64 on x64)

- [ ] **Step 1: Write everything.rs**

```rust
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

type BOOL = i32;
type DWORD = u32;
type LPCWSTR = *const u16;
type LPWSTR = *mut u16;

#[repr(C)]
#[derive(Clone, Copy)]
struct LARGE_INTEGER {
    quad_part: i64,
}

extern "system" {
    fn Everything_SetSearchW(lpString: LPCWSTR);
    fn Everything_SetRequestFlags(dwRequestFlags: DWORD);
    fn Everything_SetMatchPath(bEnable: BOOL);
    fn Everything_SetRegex(bEnable: BOOL);
    fn Everything_SetMax(dwMax: DWORD);
    fn Everything_QueryW(bWait: BOOL) -> BOOL;
    fn Everything_GetNumResults() -> DWORD;
    fn Everything_GetResultFullPathNameW(
        dwIndex: DWORD,
        buf: LPWSTR,
        bufsize: DWORD,
    ) -> DWORD;
    fn Everything_GetResultSize(dwIndex: DWORD, lpSize: *mut LARGE_INTEGER) -> BOOL;
    fn Everything_IsFolderResult(dwIndex: DWORD) -> BOOL;
    fn Everything_Reset();
}

const REQUEST_FILE_NAME: DWORD = 0x00000001;
const REQUEST_PATH: DWORD = 0x00000002;
const REQUEST_SIZE: DWORD = 0x00000010;

#[derive(Clone, Debug)]
pub struct SearchResult {
    pub path: PathBuf,
    pub size: u64,
    pub is_folder: bool,
}

pub struct EverythingSearch;

impl EverythingSearch {
    pub fn search(query: &str, max_results: DWORD) -> Result<Vec<SearchResult>, String> {
        let wide: Vec<u16> = query.encode_utf16().chain(std::iter::once(0)).collect();

        unsafe {
            Everything_Reset();
            Everything_SetRequestFlags(REQUEST_FILE_NAME | REQUEST_PATH | REQUEST_SIZE);
            Everything_SetMatchPath(0);
            Everything_SetRegex(0);
            Everything_SetSearchW(wide.as_ptr());
            Everything_SetMax(max_results);

            if Everything_QueryW(1) == 0 {
                return Err("Everything query failed — is Everything running?".into());
            }

            let count = Everything_GetNumResults();
            let mut results = Vec::with_capacity(count as usize);

            for i in 0..count {
                let mut buf = vec![0u16; 4096];
                let len = Everything_GetResultFullPathNameW(i, buf.as_mut_ptr(), 4096);
                buf.truncate(len as usize);

                let mut size = LARGE_INTEGER { quad_part: 0 };
                Everything_GetResultSize(i, &mut size);

                results.push(SearchResult {
                    path: PathBuf::from(OsString::from_wide(&buf)),
                    size: size.quad_part as u64,
                    is_folder: Everything_IsFolderResult(i) != 0,
                });
            }

            Everything_Reset();
            Ok(results)
        }
    }
}
```

- [ ] **Step 2: Verify compiles**

Run: `cargo check -p cleaner-core`
Expected: PASS

- [ ] **Step 3: Commit**

```bash
git add crates/cleaner-core/src/everything.rs
git commit -m "feat(cleaner-core): Everything64.dll FFI with safe search wrapper"
```
