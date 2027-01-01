use std::{
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};
use windows::{
    core::PCWSTR,
    Win32::{Foundation::*, Storage::FileSystem::*},
};

struct FileHandle(HANDLE);
impl Drop for FileHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub struct DatabaseGuard {
    database: FileHandle,
    directories: Vec<FileHandle>,
    path: PathBuf,
}

impl DatabaseGuard {
    pub fn acquire(path: &Path) -> Result<Self, String> {
        let root = path.parent().ok_or("隔离数据库缺少根目录")?;
        let name = root
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or("无效隔离目录")?;
        let token = name
            .strip_prefix("TodoRust-Prototype-")
            .ok_or("拒绝非隔离目录")?;
        if token.len() != 32
            || !token.bytes().all(|byte| byte.is_ascii_hexdigit())
            || path.file_name().is_none_or(|name| name != "todo.db")
        {
            return Err("拒绝非隔离数据库路径".into());
        }
        let temporary =
            std::fs::canonicalize(std::env::temp_dir()).map_err(|error| error.to_string())?;
        let requested_parent = std::fs::canonicalize(root.parent().ok_or("缺少临时目录")?)
            .map_err(|error| error.to_string())?;
        if !same_path(&temporary, &requested_parent) {
            return Err("隔离根目录不在临时目录下".into());
        }
        let expected_root = temporary.join(name);
        match std::fs::create_dir(&expected_root) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.to_string()),
        }
        let mut directories = Vec::new();
        for directory in expected_root.ancestors() {
            let handle = open(directory, true, false)?;
            validate(handle.0, directory, true)?;
            directories.push(handle);
        }
        let path = expected_root.join("todo.db");
        reject_sidecars(&path)?;
        let database = open(&path, false, true)?;
        validate(database.0, &path, false)?;
        Ok(Self {
            database,
            directories,
            path,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn validate_sqlite_handle(&self, sqlite_handle: HANDLE) -> Result<(), String> {
        self.validate()?;
        validate(sqlite_handle, &self.path, false)?;
        let expected = information(self.database.0)?;
        let actual = information(sqlite_handle)?;
        if (
            expected.dwVolumeSerialNumber,
            expected.nFileIndexHigh,
            expected.nFileIndexLow,
        ) != (
            actual.dwVolumeSerialNumber,
            actual.nFileIndexHigh,
            actual.nFileIndexLow,
        ) {
            return Err("SQLite 实际文件 ID 与隔离句柄不一致".into());
        }
        Ok(())
    }

    fn validate(&self) -> Result<(), String> {
        validate(self.database.0, &self.path, false)?;
        for (handle, path) in self
            .directories
            .iter()
            .zip(self.path.parent().unwrap().ancestors())
        {
            validate(handle.0, path, true)?;
        }
        Ok(())
    }
}

fn reject_sidecars(path: &Path) -> Result<(), String> {
    for suffix in ["-journal", "-wal", "-shm"] {
        let mut sidecar = path.as_os_str().to_os_string();
        sidecar.push(suffix);
        match std::fs::symlink_metadata(sidecar) {
            Ok(_) => return Err("隔离打开拒绝已有 SQLite sidecar，需先人工检查临时副本".into()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(())
}

fn open(path: &Path, directory: bool, create: bool) -> Result<FileHandle, String> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let flags = FILE_FLAG_OPEN_REPARSE_POINT
        | if directory {
            FILE_FLAG_BACKUP_SEMANTICS
        } else {
            FILE_FLAGS_AND_ATTRIBUTES::default()
        };
    unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            if create { OPEN_ALWAYS } else { OPEN_EXISTING },
            flags,
            None,
        )
        .map(FileHandle)
        .map_err(|error| error.to_string())
    }
}

fn information(handle: HANDLE) -> Result<BY_HANDLE_FILE_INFORMATION, String> {
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    unsafe {
        GetFileInformationByHandle(handle, &mut information).map_err(|error| error.to_string())?;
    }
    Ok(information)
}

fn validate(handle: HANDLE, expected: &Path, directory: bool) -> Result<(), String> {
    let info = information(handle)?;
    if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err("拒绝隔离路径重解析点".into());
    }
    if (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0) != directory {
        return Err("隔离对象类型错误".into());
    }
    if !directory && info.nNumberOfLinks != 1 {
        return Err("拒绝隔离数据库硬链接".into());
    }
    let mut buffer = vec![0_u16; 32768];
    let length = unsafe {
        GetFinalPathNameByHandleW(
            handle,
            &mut buffer,
            GETFINALPATHNAMEBYHANDLE_FLAGS(FILE_NAME_NORMALIZED.0 | VOLUME_NAME_DOS.0),
        )
    } as usize;
    if length == 0 || length >= buffer.len() {
        return Err("无法取得隔离对象实际路径".into());
    }
    let actual = PathBuf::from(OsString::from_wide(&buffer[..length]));
    if !same_path(&actual, expected) {
        return Err("隔离对象最终路径不符".into());
    }
    Ok(())
}

fn same_path(first: &Path, second: &Path) -> bool {
    first
        .as_os_str()
        .to_string_lossy()
        .eq_ignore_ascii_case(&second.as_os_str().to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn root() -> PathBuf {
        let token = unsafe { windows::Win32::System::Com::CoCreateGuid().unwrap() };
        let root =
            std::env::temp_dir().join(format!("TodoRust-Prototype-{:032x}", token.to_u128()));
        std::fs::create_dir(&root).unwrap();
        root
    }
    #[test]
    fn reject_hardlink_without_mutating_target_and_pin_paths() {
        let root = root();
        let outside = root.join("outside");
        std::fs::create_dir(&outside).unwrap();
        let target = outside.join("other.db");
        std::fs::write(&target, b"outside sentinel").unwrap();
        let database = root.join("todo.db");
        std::fs::hard_link(&target, &database).unwrap();
        assert!(DatabaseGuard::acquire(&database).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"outside sentinel");
        std::fs::remove_file(&database).unwrap();
        {
            let guard = DatabaseGuard::acquire(&database).unwrap();
            assert!(std::fs::rename(&database, root.join("moved.db")).is_err());
            assert!(std::fs::rename(&root, root.with_extension("moved")).is_err());
            let outside_handle = open(&target, false, false).unwrap();
            assert!(guard.validate_sqlite_handle(outside_handle.0).is_err());
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
