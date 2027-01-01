use crate::{domain::Snapshot, isolation::DatabaseGuard};
use std::os::windows::ffi::OsStrExt;
use std::{ffi::c_void, marker::PhantomData, path::Path, ptr::NonNull, rc::Rc};

#[link(name = "winsqlite3")]
extern "C" {
    fn sqlite3_open16(path: *const u16, database: *mut *mut c_void) -> i32;
    fn sqlite3_close(database: *mut c_void) -> i32;
    fn sqlite3_prepare16_v2(
        database: *mut c_void,
        sql: *const u16,
        bytes: i32,
        statement: *mut *mut c_void,
        tail: *mut *const u16,
    ) -> i32;
    fn sqlite3_bind_text16(
        statement: *mut c_void,
        index: i32,
        value: *const u16,
        bytes: i32,
        destructor: Option<unsafe extern "C" fn(*mut c_void)>,
    ) -> i32;
    fn sqlite3_step(statement: *mut c_void) -> i32;
    fn sqlite3_column_text16(statement: *mut c_void, column: i32) -> *const u16;
    fn sqlite3_column_bytes16(statement: *mut c_void, column: i32) -> i32;
    fn sqlite3_finalize(statement: *mut c_void) -> i32;
    fn sqlite3_errmsg16(database: *mut c_void) -> *const u16;
    fn sqlite3_file_control(
        database: *mut c_void,
        name: *const u8,
        operation: i32,
        argument: *mut c_void,
    ) -> i32;
}

pub struct Store {
    handle: NonNull<c_void>,
    thread_bound: PhantomData<Rc<()>>,
    isolation: Option<DatabaseGuard>,
}

struct Statement<'store> {
    handle: NonNull<c_void>,
    store: &'store Store,
    bound_text: Vec<u16>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, String> {
        Self::open_with_guard(path, None)
    }

    pub fn open_isolated(path: &Path) -> Result<Self, String> {
        let guard = DatabaseGuard::acquire(path)?;
        let actual = guard.path().to_path_buf();
        Self::open_with_guard(&actual, Some(guard))
    }

    fn open_with_guard(path: &Path, isolation: Option<DatabaseGuard>) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        if wide.contains(&0) {
            return Err("数据库路径含 NUL".into());
        }
        wide.push(0);
        let mut raw = std::ptr::null_mut();
        let code = unsafe { sqlite3_open16(wide.as_ptr(), &mut raw) };
        let handle = NonNull::new(raw).ok_or_else(|| format!("SQLite open {code}"))?;
        let store = Self {
            handle,
            thread_bound: PhantomData,
            isolation,
        };
        store.check(code)?;
        store.validate_isolation()?;
        store.execute("PRAGMA busy_timeout=1500", None)?;
        store.execute(
            "CREATE TABLE IF NOT EXISTS rust_state(id INTEGER PRIMARY KEY, snapshot TEXT NOT NULL)",
            None,
        )?;
        Ok(store)
    }

    fn validate_isolation(&self) -> Result<(), String> {
        if let Some(guard) = &self.isolation {
            let mut handle = windows::Win32::Foundation::HANDLE::default();
            self.check(unsafe {
                sqlite3_file_control(
                    self.handle.as_ptr(),
                    std::ptr::null(),
                    29,
                    &mut handle as *mut _ as _,
                )
            })?;
            guard.validate_sqlite_handle(handle)?;
        }
        Ok(())
    }

    fn check(&self, code: i32) -> Result<(), String> {
        if code == 0 {
            return Ok(());
        }
        let message = unsafe {
            let pointer = sqlite3_errmsg16(self.handle.as_ptr());
            if pointer.is_null() {
                String::new()
            } else {
                let mut length = 0;
                while *pointer.add(length) != 0 {
                    length += 1;
                }
                String::from_utf16_lossy(std::slice::from_raw_parts(pointer, length))
            }
        };
        Err(format!("SQLite {code}: {message}"))
    }

    fn execute(&self, sql: &str, data: Option<&str>) -> Result<Option<String>, String> {
        self.validate_isolation()?;
        let wide: Vec<u16> = sql.encode_utf16().chain(Some(0)).collect();
        let mut raw = std::ptr::null_mut();
        let code = unsafe {
            sqlite3_prepare16_v2(
                self.handle.as_ptr(),
                wide.as_ptr(),
                -1,
                &mut raw,
                std::ptr::null_mut(),
            )
        };
        let handle = match NonNull::new(raw) {
            Some(handle) => handle,
            None => {
                self.check(code)?;
                return Err("SQLite 返回空 statement".into());
            }
        };
        let mut statement = Statement {
            handle,
            store: self,
            bound_text: Vec::new(),
        };
        self.check(code)?;
        if let Some(text) = data {
            statement.bound_text = text.encode_utf16().collect();
            let bytes = statement
                .bound_text
                .len()
                .checked_mul(2)
                .and_then(|length| i32::try_from(length).ok())
                .ok_or("数据过长")?;
            self.check(unsafe {
                sqlite3_bind_text16(
                    handle.as_ptr(),
                    1,
                    statement.bound_text.as_ptr(),
                    bytes,
                    None,
                )
            })?;
        }
        match unsafe { sqlite3_step(handle.as_ptr()) } {
            100 => {
                let length = unsafe { sqlite3_column_bytes16(handle.as_ptr(), 0) };
                let pointer = unsafe { sqlite3_column_text16(handle.as_ptr(), 0) };
                if pointer.is_null() || length < 0 || length % 2 != 0 {
                    return Err("SQLite 无效 UTF-16 数据".into());
                }
                let units = unsafe { std::slice::from_raw_parts(pointer, length as usize / 2) };
                Ok(Some(
                    String::from_utf16(units).map_err(|error| error.to_string())?,
                ))
            }
            101 => Ok(None),
            code => {
                self.check(code)?;
                unreachable!()
            }
        }
    }

    pub fn load(&self) -> Result<Snapshot, String> {
        let snapshot: Snapshot =
            match self.execute("SELECT snapshot FROM rust_state WHERE id=1", None)? {
                Some(json) => serde_json::from_str(&json).map_err(|error| error.to_string())?,
                None => Snapshot::default(),
            };
        snapshot.validate()?;
        Ok(snapshot)
    }

    pub fn save(&self, snapshot: &Snapshot) -> Result<(), String> {
        snapshot.validate()?;
        let json = serde_json::to_string(snapshot).map_err(|error| error.to_string())?;
        self.execute(
            "INSERT OR REPLACE INTO rust_state VALUES(1, ?)",
            Some(&json),
        )?;
        Ok(())
    }

    pub(super) fn smoke_exclusive(&self, locked: bool) -> Result<(), String> {
        self.execute(
            if locked {
                "BEGIN EXCLUSIVE"
            } else {
                "ROLLBACK"
            },
            None,
        )?;
        Ok(())
    }
}

impl Drop for Statement<'_> {
    fn drop(&mut self) {
        let code = unsafe { sqlite3_finalize(self.handle.as_ptr()) };
        if code != 0 {
            eprintln!("SQLite finalize: {:?}", self.store.check(code));
        }
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let code = unsafe { sqlite3_close(self.handle.as_ptr()) };
        if code != 0 {
            eprintln!("SQLite close: {code}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_native_handle_validation_and_hardlink_rejection() {
        let token = unsafe { windows::Win32::System::Com::CoCreateGuid().unwrap() };
        let root =
            std::env::temp_dir().join(format!("TodoRust-Prototype-{:032x}", token.to_u128()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("todo.db");
        {
            let store = Store::open_isolated(&path).unwrap();
            store.save(&Snapshot::default()).unwrap();
        }
        {
            let store = Store::open_isolated(&path).unwrap();
            assert_eq!(store.load().unwrap(), Snapshot::default());
        }
        let target = root.join("target.db");
        std::fs::rename(&path, &target).unwrap();
        let original = std::fs::read(&target).unwrap();
        std::fs::hard_link(&target, &path).unwrap();
        assert!(Store::open_isolated(&path).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), original);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn unicode_restart_corruption_and_lock() {
        let token = unsafe { windows::Win32::System::Com::CoCreateGuid().unwrap() };
        let root =
            std::env::temp_dir().join(format!("TodoRust-unit-{:032x}-中文𠮷", token.to_u128()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("test.db");
        let mut expected = Snapshot::default();
        expected.cards[0].submit("任务");
        expected.cards[0].draft = "草稿\0𠮷🙂".repeat(2000);
        expected.cards[0].items[0].star = true;
        expected.cards[0].items[0].sent = true;
        expected.cards[0].items[0].due_seconds = Some(300);
        expected.cards[0].items[0].minutes = Some(5);
        {
            let store = Store::open(&path).unwrap();
            store.save(&expected).unwrap();
            let locked = Store::open(&path).unwrap();
            locked.execute("BEGIN EXCLUSIVE", None).unwrap();
            assert!(store.save(&expected).is_err());
            locked.execute("ROLLBACK", None).unwrap();
            store.save(&expected).unwrap();
        }
        {
            let store = Store::open(&path).unwrap();
            assert_eq!(store.load().unwrap(), expected);
            let mut restored = store.load().unwrap();
            let mut services = crate::domain::FakeServices::default();
            services.tick(&mut restored.cards, 400);
            assert!(services.notifications.is_empty());
            store
                .execute("UPDATE rust_state SET snapshot='broken'", None)
                .unwrap();
            assert!(store.load().is_err());
        }
        assert!(Store::open(&root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
