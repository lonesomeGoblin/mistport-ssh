//! Native folder selection and per-file confirmation on a blocking worker.
use super::Problem;
use std::path::Path;
use windows::{
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND},
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize,
        },
        UI::Shell::{
            FOS_DONTADDTORECENT, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_NODEREFERENCELINKS,
            FOS_NOTESTFILECREATE, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog,
            FileSaveDialog, IFileDialog, IShellItem, SHCreateItemFromParsingName,
            SIGDN_FILESYSPATH,
        },
    },
    core::{HRESULT, HSTRING, Result as WinResult, w},
};

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: Only constructed after successful initialization on this thread.
        unsafe { CoUninitialize() }
    }
}

pub(super) fn show(hwnd: isize, directory: Option<&Path>) -> Result<String, Problem> {
    if hwnd == 0 {
        return Err(Problem::Invalid);
    }
    dialog(HWND(hwnd as _), directory).map_err(|error| {
        if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
            Problem::Cancelled
        } else {
            Problem::Directory
        }
    })
}

fn dialog(owner: HWND, directory: Option<&Path>) -> WinResult<String> {
    // SAFETY: The apartment guard outlives all interfaces. All strings are
    // owned for the call, and only a validated local path can seed the dialog.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _apartment = Apartment;
        let kind = if directory.is_some() {
            &FileSaveDialog
        } else {
            &FileOpenDialog
        };
        let picker: IFileDialog = CoCreateInstance(kind, None, CLSCTX_INPROC_SERVER)?;
        let common = FOS_DONTADDTORECENT
            | FOS_FORCEFILESYSTEM
            | FOS_NOCHANGEDIR
            | FOS_NODEREFERENCELINKS
            | FOS_PATHMUSTEXIST;
        if let Some(path) = directory {
            picker.SetOptions(common | FOS_NOTESTFILECREATE)?;
            picker.SetTitle(w!("下载到选定目录（仅限新文件）"))?;
            let item: IShellItem =
                SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
            picker.SetFolder(&item)?;
        } else {
            picker.SetOptions(common | FOS_PICKFOLDERS)?;
            picker.SetTitle(w!("选择本机下载目录（仅当前窗口）"))?;
        }
        picker.Show(Some(owner))?;
        let name = picker.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let text = name.to_string();
        CoTaskMemFree(Some(name.0.cast()));
        Ok(text?)
    }
}
