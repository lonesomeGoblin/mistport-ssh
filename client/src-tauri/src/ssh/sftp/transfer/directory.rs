//! A window-scoped destination preference. The renderer never supplies a
//! directory, and each new file still requires a native Save As confirmation.
use super::{Direction, Problem, Selection, folder_dialog, local};
use crate::credentials::files::windows::{check_handle, local_path};
use std::{
    fs::{File, OpenOptions},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ADD_FILE, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_INFO,
    FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, FileIdInfo,
    GetFileInformationByHandleEx,
};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Directory {
    path: PathBuf,
    volume: u64,
    id: [u8; 16],
}

impl Directory {
    pub(super) fn choose(hwnd: isize) -> Result<Self, Problem> {
        Self::validate(&folder_dialog::show(hwnd, None)?)
    }

    fn validate(name: &str) -> Result<Self, Problem> {
        let path = local_path(name).map_err(|_| Problem::Invalid)?;
        let _guards = local::guard_directory(path)?;
        Self::identity(path)
    }

    fn identity(path: &Path) -> Result<Self, Problem> {
        let file = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES | FILE_ADD_FILE)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)?;
        check_handle(&file, path).map_err(|_| Problem::Invalid)?;
        let mut info = FILE_ID_INFO::default();
        // SAFETY: file is a live directory handle. The destination is the
        // exact writable structure required by FileIdInfo.
        if unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileIdInfo,
                (&raw mut info).cast(),
                size_of::<FILE_ID_INFO>() as u32,
            )
        } == 0
            || info.FileId.Identifier == [0; 16]
        {
            return Err(Problem::Local);
        }
        let directory = Self {
            path: path.to_owned(),
            volume: info.VolumeSerialNumber,
            id: info.FileId.Identifier,
        };
        directory.label()?;
        Ok(directory)
    }

    pub(super) fn label(&self) -> Result<&str, Problem> {
        self.path
            .file_name()
            .and_then(|part| part.to_str())
            .filter(|text| {
                !text.trim().is_empty()
                    && text.encode_utf16().count() <= 255
                    && !text.chars().any(|ch| {
                        ch.is_control()
                            || matches!(ch, '\u{061c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' |
                              '\u{2028}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
                    })
            })
            .ok_or(Problem::Invalid)
    }

    pub(super) fn lock(&self, dir: &Path) -> Result<Vec<File>, Problem> {
        if dir != self.path {
            return Err(Problem::Directory);
        }
        let guards = local::guard_directory(&self.path)?;
        if Self::identity(&self.path)? != *self {
            return Err(Problem::Invalid);
        }
        Ok(guards)
    }

    pub(super) fn save(&self, hwnd: isize) -> Result<Selection, Problem> {
        let _guards = self.lock(&self.path).map_err(|_| Problem::Directory)?;
        let name = folder_dialog::show(hwnd, Some(&self.path))?;
        self.open(&name)
    }

    fn open(&self, name: &str) -> Result<Selection, Problem> {
        if Path::new(name).parent() != Some(self.path.as_path()) {
            return Err(Problem::Directory);
        }
        let mut selection = local::open(name, Direction::Download)?;
        selection.directory = Some(self.clone());
        Ok(selection)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::files::windows::picker_test_dir;
    use std::fs;

    #[test]
    fn invisible_or_misleading_directory_labels_are_rejected() {
        for name in [
            "\u{feff}",
            " \u{200b}",
            "test\u{200f}",
            "\u{2066}dir",
            "x\u{202e}",
        ] {
            let directory = Directory {
                path: PathBuf::from(name),
                volume: 1,
                id: [1; 16],
            };
            assert!(matches!(directory.label(), Err(Problem::Invalid)));
        }
    }

    #[test]
    fn a_changed_directory_identity_blocks_publication() {
        let path = picker_test_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&path).unwrap();
        let mut directory = Directory::validate(path.to_str().unwrap()).unwrap();
        // The directory may not be movable while Windows holds a partial
        // file. Simulate a different original file ID at the publication gate.
        directory.id[0] ^= 1;
        let target = path.join("result.txt");
        let pending = directory.open(target.to_str().unwrap()).unwrap();
        assert!(matches!(
            local::capacity(&pending, 0),
            Err(Problem::Directory)
        ));
        assert!(matches!(local::publish(&pending), Err(Problem::Directory)));
        drop(pending);
        assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
        fs::remove_dir(path).unwrap();
    }

    #[test]
    fn directory_is_bound_to_the_original_folder_and_never_picks_a_filename() {
        let root = picker_test_dir().join(uuid::Uuid::new_v4().to_string());
        let path = root.join("测试目录");
        fs::create_dir_all(&path).unwrap();
        let directory = Directory::validate(path.to_str().unwrap()).unwrap();
        assert_eq!(directory.label().unwrap(), "测试目录");
        assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
        let outside = root.join("outside.txt");
        assert!(matches!(
            directory.open(outside.to_str().unwrap()),
            Err(Problem::Directory)
        ));
        assert!(!outside.exists());
        let target = path.join("新建.txt");
        let pending = directory.open(target.to_str().unwrap()).unwrap();
        drop(pending);
        assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
        fs::write(&target, b"keep").unwrap();
        assert!(Directory::validate(target.to_str().unwrap()).is_err());
        assert!(matches!(
            directory.open(target.to_str().unwrap()),
            Err(Problem::Exists)
        ));
        let moved = root.join("moved");
        fs::rename(&path, &moved).unwrap();
        assert!(directory.lock(&path).is_err());
        fs::create_dir(&path).unwrap();
        assert!(directory.lock(&path).is_err());
        assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
        assert_eq!(fs::read(moved.join("新建.txt")).unwrap(), b"keep");
        fs::remove_file(moved.join("新建.txt")).unwrap();
        fs::remove_dir(moved).unwrap();
        fs::remove_dir(path).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
