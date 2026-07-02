use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::Storage::FileSystem::DeleteFileW;
use windows::Win32::UI::Shell::{
    SHFileOperationW, SHFILEOPSTRUCTW, FO_DELETE, FOF_ALLOWUNDO, FOF_NO_UI,
};

use crate::models::{DeleteMethod, GarbageItem};

pub fn delete_items(
    items: &[GarbageItem],
    method: DeleteMethod,
) -> Vec<(PathBuf, Result<(), String>)> {
    items
        .iter()
        .map(|item| {
            let r = match method {
                DeleteMethod::RecycleBin => delete_to_recycle_bin(&item.path, item.is_dir),
                DeleteMethod::Permanent => delete_permanently(&item.path, item.is_dir),
            };
            (item.path.clone(), r)
        })
        .collect()
}

fn delete_to_recycle_bin(path: &PathBuf, _is_dir: bool) -> Result<(), String> {
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .chain(std::iter::once(0))
        .collect();

    let mut op = SHFILEOPSTRUCTW {
        hwnd: HWND(ptr::null_mut()),
        wFunc: FO_DELETE,
        pFrom: PCWSTR(wide.as_ptr()),
        pTo: PCWSTR(ptr::null()),
        fFlags: (FOF_ALLOWUNDO | FOF_NO_UI).0 as u16,
        fAnyOperationsAborted: BOOL(0),
        hNameMappings: ptr::null_mut(),
        lpszProgressTitle: PCWSTR(ptr::null()),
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
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe { DeleteFileW(PCWSTR(wide.as_ptr())) }.map_err(|e| e.to_string())
    }
}
