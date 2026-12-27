//! Explicit, foreground-only clipboard reads. No clipboard watcher, text or URL import.
use crate::state::{Host, confirm};
use dropkit_engine::{Code, Problem, Result};
use std::path::PathBuf;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

enum Item {
    Files(Vec<PathBuf>),
    Bitmap { bytes: Vec<u8>, png: bool },
}

#[cfg(windows)]
fn read() -> Result<Item> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr::null_mut};
    use windows_sys::Win32::{
        System::{DataExchange::*, Memory::*},
        UI::Shell::DragQueryFileW,
    };
    const FILES: u32 = 15; // CF_HDROP
    const BITMAP: u32 = 8; // CF_DIB
    struct Open;
    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: this guard exists only after opening the clipboard on this thread.
            unsafe {
                CloseClipboard();
            }
        }
    }
    // SAFETY: SDK clipboard handles belong to the system and remain valid while
    // Open is alive. No pointers are retained after unlocking or closing.
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return Err(Problem::new(Code::Busy, "clipboard busy"));
        }
        let _guard = Open;
        if IsClipboardFormatAvailable(FILES) != 0 {
            let handle = GetClipboardData(FILES);
            if handle.is_null() {
                return Err(Problem::invalid("clipboard files"));
            }
            let count = DragQueryFileW(handle, u32::MAX, null_mut(), 0);
            if count == 0 || count > 5000 {
                return Err(Problem::limit("clipboard file count"));
            }
            let mut files = Vec::new();
            let mut total = 0;
            for i in 0..count {
                let len = DragQueryFileW(handle, i, null_mut(), 0);
                if !(1..=32000).contains(&len) {
                    return Err(Problem::invalid("clipboard path length"));
                }
                total += len;
                if total > 4_000_000 {
                    return Err(Problem::limit("clipboard paths"));
                }
                let mut buf = vec![0u16; len as usize + 1];
                if DragQueryFileW(handle, i, buf.as_mut_ptr(), len + 1) != len {
                    return Err(Problem::invalid("clipboard path"));
                }
                files.push(PathBuf::from(OsString::from_wide(&buf[..len as usize])));
            }
            return Ok(Item::Files(files));
        }
        let png_format = RegisterClipboardFormatW(windows_sys::core::w!("PNG"));
        let png = png_format != 0 && IsClipboardFormatAvailable(png_format) != 0;
        let format = if png { png_format } else { BITMAP };
        if IsClipboardFormatAvailable(format) == 0 {
            return Err(Problem::new(
                Code::ClipboardFormat,
                "CF_HDROP / PNG / CF_DIB",
            ));
        }
        let handle = GetClipboardData(format);
        if handle.is_null() {
            return Err(Problem::invalid("clipboard image"));
        }
        let len = GlobalSize(handle);
        if len == 0 || len > 128 * 1024 * 1024 {
            return Err(Problem::limit("clipboard bitmap"));
        }
        let src = GlobalLock(handle);
        if src.is_null() {
            return Err(Problem::invalid("clipboard lock"));
        }
        let bytes = std::slice::from_raw_parts(src.cast::<u8>(), len).to_vec();
        GlobalUnlock(handle);
        Ok(Item::Bitmap { bytes, png })
    }
}
#[cfg(not(windows))]
fn read() -> Result<Item> {
    Err(Problem::new(Code::ClipboardFormat, "Windows only"))
}

#[tauri::command]
pub async fn paste(
    app: AppHandle,
    host: State<'_, Host>,
    window: tauri::WebviewWindow,
) -> Result<Vec<PathBuf>> {
    if !window.is_focused().unwrap_or(false) {
        return Err(Problem::new(
            Code::Unauthorized,
            "foreground window required",
        ));
    }
    let zh = host.zh();
    let _permit = host
        .preview
        .clone()
        .try_acquire_owned()
        .map_err(|_| Problem::new(Code::Busy, "preview"))?;
    let files=crate::commands::blocking(move|| {
        match read()? {
            Item::Files(files)=>{
                let count=files.len();
                let msg=if zh{format!("从剪贴板添加 {count} 个文件或文件夹？\n{}",files[0].display())}
                else{format!("Add {count} files or folders from the clipboard?\n{}",files[0].display())};
                Ok(if confirm(&app,msg) {files} else {vec![]})
            }
            Item::Bitmap{bytes,png}=>{
                if !png && !confirm(&app,if zh{"剪贴板只有位图。另存为 PNG 时可能缺少原始透明度、色彩配置和元数据。是否继续？"}else{"Only a bitmap is available. The PNG copy may lack original transparency, color profiles and metadata. Continue?"}.into()){
                    return Ok(vec![]);
                }
                let title=if zh{"另存剪贴板图像并添加到工作区"}else{"Save clipboard image and add it to the workspace"};
                let Some(dest)=app.dialog().file().set_title(title).set_file_name("Clipboard.png").add_filter("PNG",&["png"]).blocking_save_file() else {
                    return Ok(vec![])
                };
                let dest=dest.into_path().map_err(|_|Problem::invalid("local file required"))?;
                dropkit_engine::images::save_pasted(&bytes,png,&dest)?;
                Ok(vec![dest])
            }
        }
    }).await?;
    host.grant(files)
}
