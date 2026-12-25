//! Native selection is the only source of local paths. Hold files by handle
//! until completion, so reconnecting cannot silently switch the source.
use super::{Direction, Problem, Selection};
use crate::credentials::files::windows::{check_handle, local_path};
use std::{
    fs::{File, OpenOptions},
    io::ErrorKind,
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::Path,
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{GENERIC_READ, GENERIC_WRITE},
    Storage::FileSystem::{
        DELETE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_RENAME_INFO, FILE_SHARE_READ,
        FILE_SHARE_WRITE, FileDispositionInfo, FileRenameInfo, GetDiskFreeSpaceExW,
        SetFileInformationByHandle,
    },
    UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_DONTADDTORECENT,
        OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_NODEREFERENCELINKS,
        OFN_NONETWORKBUTTON, OFN_NOTESTFILECREATE, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    },
};

fn choose(hwnd: isize, direction: Direction) -> Result<String, Problem> {
    if hwnd == 0 {
        return Err(Problem::Invalid);
    }
    let (caption, flags) = match direction {
        Direction::Upload => ("上传文件到远端", OFN_FILEMUSTEXIST),
        // Do not let a hostile remote name provide the extension or path.
        Direction::Download => ("下载为新文件（不覆盖已有文件）", OFN_NOTESTFILECREATE),
    };
    let title: Vec<_> = caption.encode_utf16().chain([0]).collect();
    let mut file = vec![0u16; 32_768];
    let mut options = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd as _,
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        lpstrTitle: title.as_ptr(),
        Flags: flags
            | OFN_PATHMUSTEXIST
            | OFN_DONTADDTORECENT
            | OFN_HIDEREADONLY
            | OFN_NOCHANGEDIR
            | OFN_NODEREFERENCELINKS
            | OFN_NONETWORKBUTTON
            | OFN_EXPLORER,
        ..Default::default()
    };
    // SAFETY: owner and both buffers stay live throughout this modal call.
    let selected = unsafe {
        match direction {
            Direction::Upload => GetOpenFileNameW(&mut options),
            Direction::Download => GetSaveFileNameW(&mut options),
        }
    };
    if selected == 0 {
        // SAFETY: check this thread's error immediately after the dialog.
        return Err(if unsafe { CommDlgExtendedError() } == 0 {
            Problem::Cancelled
        } else {
            Problem::Local
        });
    }
    let end = file.iter().position(|u| *u == 0).ok_or(Problem::Invalid)?;
    String::from_utf16(&file[..end]).map_err(|_| Problem::Invalid)
}

// Keep each directory open without delete sharing during path resolution.
fn parent(path: &Path) -> Result<(&Path, Vec<File>), Problem> {
    let dir = path.parent().ok_or(Problem::Invalid)?;
    Ok((dir, guard_directory(dir)?))
}

pub(super) fn guard_directory(dir: &Path) -> Result<Vec<File>, Problem> {
    let mut guards = Vec::new();
    for item in dir.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let handle = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
            .open(item)?;
        let meta = handle.metadata()?;
        if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(Problem::Invalid);
        }
        guards.push(handle);
    }
    Ok(guards)
}

fn vacant(path: &Path) -> Result<(), Problem> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
        Ok(_) => Err(Problem::Exists),
    }
}

// On process death or cancellation the OS removes the exact partial file,
// never a replacement reached by following the original pathname.
fn discard(file: &File, delete: bool) -> Result<(), Problem> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: delete };
    // SAFETY: live file with DELETE access, correctly sized disposition struct.
    if unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            (&raw const info).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

pub(super) fn select(hwnd: isize, direction: Direction) -> Result<Selection, Problem> {
    open(&choose(hwnd, direction)?, direction)
}

pub(super) fn open(name: &str, direction: Direction) -> Result<Selection, Problem> {
    let path = local_path(name).map_err(|_| Problem::Invalid)?;
    let (dir, _guards) = parent(path)?;
    let mut options = OpenOptions::new();
    options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    let (file, actual) = match direction {
        Direction::Upload => {
            let meta = path.symlink_metadata()?;
            if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(Problem::Invalid);
            }
            (
                options.read(true).share_mode(FILE_SHARE_READ).open(path)?,
                path.to_owned(),
            )
        }
        Direction::Download => {
            vacant(path)?;
            let part = dir.join(format!(".mistport-{}.part", uuid::Uuid::new_v4()));
            let file = options
                .write(true)
                .create_new(true)
                .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
                .share_mode(0)
                .open(&part)?;
            discard(&file, true)?;
            (file, part)
        }
    };
    check_handle(&file, &actual).map_err(|_| Problem::Invalid)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(Problem::Invalid);
    }
    Ok(Selection {
        file,
        path: path.to_owned(),
        directory: None,
    })
}

// A suspended transfer may outlive the chosen directory. Revalidate it
// under the ancestor locks on each resume and again before renaming.
fn destination(selection: &Selection) -> Result<(&Path, Vec<File>), Problem> {
    let Some(directory) = &selection.directory else {
        return parent(&selection.path);
    };
    let dir = selection.path.parent().ok_or(Problem::Invalid)?;
    Ok((dir, directory.lock(dir).map_err(|_| Problem::Directory)?))
}

pub(super) fn capacity(selection: &Selection, remaining: u64) -> Result<(), Problem> {
    let (dir, _guards) = destination(selection)?;
    let path = &selection.path;
    vacant(path)?;
    let wide: Vec<_> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    // SAFETY: directory is NUL-terminated and output points to a live u64.
    if unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, null_mut(), null_mut()) } == 0 {
        return Err(Problem::Local);
    }
    if remaining > free {
        return Err(Problem::Space);
    }
    Ok(())
}

pub(super) fn publish(selection: &Selection) -> Result<(), Problem> {
    let file = &selection.file;
    let path = &selection.path;
    file.sync_all()?;
    let (_, _guards) = destination(selection)?;
    vacant(path)?;
    let name: Vec<u16> = path.as_os_str().encode_wide().collect();
    let bytes = size_of_val(name.as_slice());
    let size = size_of::<FILE_RENAME_INFO>() + bytes;
    let mut buffer = vec![0usize; size.div_ceil(size_of::<usize>())];
    let info = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    discard(file, false)?;
    // SAFETY: usize alignment covers the handle member. Zeroed storage keeps
    // ReplaceIfExists false. The variable-length name fits after the header.
    let result = unsafe {
        (*info).FileNameLength = bytes as u32;
        std::ptr::copy_nonoverlapping(
            name.as_ptr(),
            (&raw mut (*info).FileName).cast(),
            name.len(),
        );
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileRenameInfo,
            info.cast(),
            size as u32,
        )
    };
    if result == 0 {
        let error = std::io::Error::last_os_error();
        discard(file, true)?;
        return Err(error.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::files::windows::picker_test_dir;
    use std::fs;

    #[test]
    fn native_partial_is_removed_on_cancel_and_published_without_overwrite() {
        let dir = picker_test_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        let dest = dir.join("文件.bin");
        let select = || open(dest.to_str().unwrap(), Direction::Download);
        let pending = select().unwrap();
        assert!(!dest.exists());
        assert!(matches!(capacity(&pending, u64::MAX), Err(Problem::Space)));
        drop(pending);
        assert_eq!(dir.read_dir().unwrap().count(), 0);
        let pending = select().unwrap();
        fs::write(&dest, b"existing").unwrap();
        assert!(matches!(publish(&pending), Err(Problem::Exists)));
        assert!(matches!(select(), Err(Problem::Exists)));
        drop(pending);
        assert_eq!(fs::read(&dest).unwrap(), b"existing");
        fs::remove_file(&dest).unwrap();
        let pending = select().unwrap();
        capacity(&pending, 3).unwrap();
        use std::io::Write;
        (&pending.file).write_all(b"new").unwrap();
        publish(&pending).unwrap();
        drop(pending);
        let locked = open(dest.to_str().unwrap(), Direction::Upload).unwrap();
        assert!(fs::write(&dest, b"no").is_err());
        drop(locked);
        assert_eq!(fs::read(&dest).unwrap(), b"new");
        fs::remove_file(&dest).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
