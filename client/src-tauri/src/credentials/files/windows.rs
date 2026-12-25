//! Only a file explicitly chosen in the native dialog can reach the reader.
use super::Error;
use std::{
    fs::{File, OpenOptions},
    io::Read,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Component, Path, Prefix},
};
use windows_sys::Win32::{
    Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
        FILE_TYPE_DISK, GetDriveTypeW, GetFileType, GetFinalPathNameByHandleW,
    },
    System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE},
    UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, OFN_DONTADDTORECENT, OFN_EXPLORER,
        OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_NODEREFERENCELINKS,
        OFN_NONETWORKBUTTON, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    },
};
use zeroize::Zeroizing;

const MAX_UNITS: usize = 32_768;
const MAX_BYTES: usize = 256 * 1024;

pub(crate) fn local_path(name: &str) -> Result<&Path, Error> {
    let path = Path::new(name);
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return Err(Error::Invalid);
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return Err(Error::Invalid);
    };
    if !path.is_absolute()
        || name.contains(['/', '\0'])
        || !name[2..].starts_with('\\')
        || name[3..].split('\\').any(|part| {
            part.is_empty()
                || part.ends_with(['.', ' '])
                || part.contains(':')
                || matches!(
                    part.split('.')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_ascii_uppercase()
                        .as_str(),
                    "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
                )
                || part.get(..3).is_some_and(|prefix| {
                    prefix.eq_ignore_ascii_case("COM") || prefix.eq_ignore_ascii_case("LPT")
                }) && part[3..].starts_with(|c: char| c.is_numeric())
        })
    {
        return Err(Error::Invalid);
    }
    let root = [u16::from(letter), 58, 92, 0];
    // SAFETY: root is a terminated drive root without a caller-provided suffix.
    if !matches!(
        unsafe { GetDriveTypeW(root.as_ptr()) },
        DRIVE_FIXED | DRIVE_REMOVABLE
    ) {
        return Err(Error::Invalid);
    }
    Ok(path)
}

pub(crate) fn check_handle(file: &File, path: &Path) -> Result<(), Error> {
    let handle = file.as_raw_handle();
    let mut name = vec![0u16; MAX_UNITS];
    // SAFETY: the file remains open and the buffer capacity is in UTF-16 units.
    let size = unsafe { GetFinalPathNameByHandleW(handle, name.as_mut_ptr(), MAX_UNITS as u32, 0) }
        as usize;
    if size == 0 || size >= MAX_UNITS {
        return Err(Error::Invalid);
    }
    let actual = String::from_utf16(&name[..size]).map_err(|_| Error::Invalid)?;
    // SAFETY: the borrowed handle remains valid until this function returns.
    if unsafe { GetFileType(handle) } != FILE_TYPE_DISK
        || actual.strip_prefix(r"\\?\").map(Path::new) != Some(path)
    {
        return Err(Error::Invalid);
    }
    Ok(())
}

fn read_selected(name: &str) -> Result<Zeroizing<Vec<u8>>, Error> {
    let path = local_path(name)?;
    // Inspect the parent before asking the filesystem to resolve a child.
    // The open handle below is checked again before reading any file bytes.
    let chain: Vec<_> = path.ancestors().collect();
    for item in chain.into_iter().rev() {
        let meta = item.symlink_metadata().map_err(|_| Error::Unavailable)?;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || (item == path && !meta.is_file())
            || (item != path && !meta.is_dir())
        {
            return Err(Error::Invalid);
        }
    }
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|_| Error::Unavailable)?;
    check_handle(&file, path)?;
    let meta = file.metadata().map_err(|_| Error::Unavailable)?;
    if !meta.is_file()
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || !(1..=MAX_BYTES as u64).contains(&meta.len())
    {
        return Err(Error::Invalid);
    }
    let mut data = Zeroizing::new(vec![0; meta.len() as usize]);
    file.read_exact(&mut data).map_err(|_| Error::Unavailable)?;
    Ok(data)
}

pub(super) fn choose(hwnd: isize, caption: &str) -> Result<Zeroizing<Vec<u8>>, Error> {
    if hwnd == 0 {
        return Err(Error::Invalid);
    }
    let title: Vec<_> = caption.encode_utf16().chain([0]).collect();
    let mut file = Zeroizing::new(vec![0u16; MAX_UNITS]);
    let mut options = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd as _,
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: MAX_UNITS as u32,
        lpstrTitle: title.as_ptr(),
        Flags: OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_DONTADDTORECENT
            | OFN_HIDEREADONLY
            | OFN_NOCHANGEDIR
            | OFN_NODEREFERENCELINKS
            | OFN_NONETWORKBUTTON
            | OFN_EXPLORER,
        ..Default::default()
    };
    // SAFETY: the owner is the caller's main window. Both UTF-16 buffers
    // and the options remain live for the synchronous modal call.
    if unsafe { GetOpenFileNameW(&mut options) } == 0 {
        // SAFETY: read this thread's dialog status immediately after failure.
        return Err(if unsafe { CommDlgExtendedError() } == 0 {
            Error::Cancelled
        } else {
            Error::Unavailable
        });
    }
    let end = file.iter().position(|u| *u == 0).ok_or(Error::Invalid)?;
    let name = Zeroizing::new(String::from_utf16(&file[..end]).map_err(|_| Error::Invalid)?);
    read_selected(&name)
}

// A Windows TEMP value can use a short name or different casing. Supply
// fixtures in the same long-path form as a native file selection. Never
// resolve aliases on paths received from the user.
#[cfg(test)]
pub(crate) fn picker_test_dir() -> std::path::PathBuf {
    let root = std::env::temp_dir().canonicalize().unwrap();
    let name = root.to_str().unwrap();
    local_path(name.strip_prefix(r"\\?\").unwrap_or(name))
        .expect("tests require a local temporary directory")
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_network_devices_streams_and_ambiguous_paths_before_open() {
        for bad in [
            r"\\server\share\key",
            r"\\?\C:\key",
            r"\\.\pipe\name",
            r"C:relative",
            r"C:\folder\..\key",
            r"C:\key:data",
            r"C:\folder\NUL.txt",
            r"C:\com1",
            r"C:\key.",
        ] {
            assert!(local_path(bad).is_err());
        }
    }

    #[test]
    fn rejects_a_different_spelling_of_the_open_file() {
        let root = picker_test_dir();
        let id = uuid::Uuid::new_v4();
        let path = root.join(format!("mistport-{id}.tmp"));
        let alias = root.join(format!("MISTPORT-{id}.tmp"));
        let handle = File::create_new(&path).unwrap();
        let valid = check_handle(&handle, &path);
        let mismatch = check_handle(&handle, &alias);
        drop(handle);
        std::fs::remove_file(path).unwrap();
        assert_eq!(valid, Ok(()));
        assert_eq!(mismatch, Err(Error::Invalid));
    }

    #[test]
    fn bounds_selected_files_and_rejects_directories() {
        let root = picker_test_dir().join(format!("mistport-key-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("数据");
        let file = path.to_str().unwrap();
        assert!(read_selected(root.to_str().unwrap()).is_err());
        std::fs::write(&path, []).unwrap();
        assert!(read_selected(file).is_err());
        std::fs::write(&path, b"example").unwrap();
        assert_eq!(read_selected(file).unwrap().as_slice(), b"example");
        // A regular file cannot be a parent. Refuse the prefix before trying
        // to query the nonexistent child (which would return Unavailable).
        assert!(matches!(
            read_selected(path.join("child").to_str().unwrap()),
            Err(Error::Invalid)
        ));
        std::fs::write(&path, vec![0; MAX_BYTES + 1]).unwrap();
        assert!(read_selected(file).is_err());
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&root).unwrap();
    }
}
