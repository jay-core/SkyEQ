//! The registry, as SkyEQ's set-up needs it (card R-17). Windows refuses
//! even an administrator's ordinary writes to an output's effect settings,
//! so keys are opened for writing with the backup and restore rights.
#![allow(unsafe_code, reason = "calls Windows' registry functions")]

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, GetLastError,
};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS, KEY_READ, REG_DWORD, REG_MULTI_SZ,
    REG_OPTION_BACKUP_RESTORE, REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW,
    RegDeleteValueW, RegEnumKeyExW, RegEnumValueW, RegOpenKeyExW, RegSetValueExW,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::plan::{Value, Values};

/// Room for a value's or a key's name.
const NAME: usize = 16_384;

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn done(code: u32) -> Result<(), u32> {
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(code)
    }
}

/// Gives this process the right to write protected keys.
///
/// # Errors
/// Windows' error number, when it refuses.
pub fn permit() -> Result<(), u32> {
    let mut token = core::ptr::null_mut();
    let asked = TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY;
    if unsafe { OpenProcessToken(GetCurrentProcess(), asked, &raw mut token) } == 0 {
        return Err(unsafe { GetLastError() });
    }
    let mut outcome = Ok(());
    for right in ["SeBackupPrivilege", "SeRestorePrivilege"] {
        let mut rights = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Attributes: SE_PRIVILEGE_ENABLED,
                ..Default::default()
            }],
        };
        let [first] = &mut rights.Privileges;
        let code = unsafe {
            if LookupPrivilegeValueW(core::ptr::null(), wide(right).as_ptr(), &raw mut first.Luid)
                != 0
            {
                AdjustTokenPrivileges(
                    token,
                    0,
                    &raw const rights,
                    0,
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                );
            }
            GetLastError()
        };
        outcome = outcome.and(done(code));
    }
    unsafe { CloseHandle(token) };
    outcome
}

fn value_of(kind: u32, data: &[u8]) -> Value {
    let units = || -> Vec<u16> {
        data.as_chunks()
            .0
            .iter()
            .map(|b| u16::from_le_bytes(*b))
            .collect()
    };
    let strings = || -> Vec<String> {
        units()
            .split(|&u| u == 0)
            .filter(|s| !s.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    };
    match (kind, <[u8; 4]>::try_from(data)) {
        (REG_DWORD, Ok(bytes)) => Value::Number(u32::from_le_bytes(bytes)),
        (REG_SZ, _) => Value::Text(strings().into_iter().next().unwrap_or_default()),
        (REG_MULTI_SZ, _) => Value::List(strings()),
        _ => Value::Raw(kind, data.to_vec()),
    }
}

fn bytes_of(value: &Value) -> (u32, Vec<u8>) {
    let bytes = |units: Vec<u16>| units.into_iter().flat_map(u16::to_le_bytes).collect();
    match value {
        Value::Text(t) => (REG_SZ, bytes(wide(t))),
        Value::List(list) => {
            let mut units: Vec<u16> = list.iter().flat_map(|t| wide(t)).collect();
            units.push(0);
            (REG_MULTI_SZ, bytes(units))
        }
        Value::Number(n) => (REG_DWORD, n.to_le_bytes().to_vec()),
        Value::Raw(kind, data) => (*kind, data.clone()),
    }
}

/// An open key under `HKEY_LOCAL_MACHINE`, closed when dropped.
pub(crate) struct Key(HKEY);

impl Key {
    /// Opens `path` to read.
    ///
    /// # Errors
    /// Windows' error number.
    pub(crate) fn read(path: &str) -> Result<Self, u32> {
        let mut key: HKEY = core::ptr::null_mut();
        let code = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                wide(path).as_ptr(),
                0,
                KEY_READ,
                &raw mut key,
            )
        };
        done(code).map(|()| Self(key))
    }

    /// Opens `path` to write, making it if it is missing.
    ///
    /// # Errors
    /// Windows' error number.
    pub(crate) fn write(path: &str) -> Result<Self, u32> {
        let mut key: HKEY = core::ptr::null_mut();
        let code = unsafe {
            RegCreateKeyExW(
                HKEY_LOCAL_MACHINE,
                wide(path).as_ptr(),
                0,
                core::ptr::null(),
                REG_OPTION_BACKUP_RESTORE,
                KEY_ALL_ACCESS,
                core::ptr::null(),
                &raw mut key,
                core::ptr::null_mut(),
            )
        };
        done(code).map(|()| Self(key))
    }

    /// The names of the keys in it.
    ///
    /// # Errors
    /// Windows' error number.
    pub(crate) fn keys(&self) -> Result<Vec<String>, u32> {
        let mut names = Vec::new();
        let mut name = vec![0_u16; NAME];
        for at in 0.. {
            let mut length = 256;
            let code = unsafe {
                RegEnumKeyExW(
                    self.0,
                    at,
                    name.as_mut_ptr(),
                    &raw mut length,
                    core::ptr::null(),
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                )
            };
            if code == ERROR_NO_MORE_ITEMS {
                break;
            }
            done(code)?;
            let end = usize::try_from(length).unwrap_or(0);
            names.push(String::from_utf16_lossy(
                name.get(..end).unwrap_or_default(),
            ));
        }
        Ok(names)
    }

    /// Every value in it.
    ///
    /// # Errors
    /// Windows' error number.
    pub(crate) fn values(&self) -> Result<Values, u32> {
        let mut values = Values::new();
        let mut name = vec![0_u16; NAME];
        let mut data = vec![0_u8; 1 << 16];
        for at in 0.. {
            let mut length = u32::try_from(NAME).unwrap_or(0);
            let mut size = u32::try_from(data.len()).unwrap_or(0);
            let mut kind = 0;
            let code = unsafe {
                RegEnumValueW(
                    self.0,
                    at,
                    name.as_mut_ptr(),
                    &raw mut length,
                    core::ptr::null(),
                    &raw mut kind,
                    data.as_mut_ptr(),
                    &raw mut size,
                )
            };
            if code == ERROR_NO_MORE_ITEMS {
                break;
            }
            done(code)?;
            let end = usize::try_from(length).unwrap_or(0);
            let used = usize::try_from(size).unwrap_or(0);
            let name = String::from_utf16_lossy(name.get(..end).unwrap_or_default());
            let value = value_of(kind, data.get(..used).unwrap_or_default());
            values.insert(name.to_ascii_lowercase(), value);
        }
        Ok(values)
    }

    /// Writes `value` as `name`; an empty name is the key's default value.
    ///
    /// # Errors
    /// Windows' error number.
    pub(crate) fn set(&self, name: &str, value: &Value) -> Result<(), u32> {
        let (kind, data) = bytes_of(value);
        let size = u32::try_from(data.len()).unwrap_or(0);
        done(unsafe { RegSetValueExW(self.0, wide(name).as_ptr(), 0, kind, data.as_ptr(), size) })
    }

    /// Deletes the value `name`; a missing one is fine.
    ///
    /// # Errors
    /// Windows' error number.
    pub(crate) fn delete(&self, name: &str) -> Result<(), u32> {
        match unsafe { RegDeleteValueW(self.0, wide(name).as_ptr()) } {
            ERROR_FILE_NOT_FOUND => Ok(()),
            code => done(code),
        }
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

/// Deletes the key `path` and everything in it; a missing one is fine.
///
/// # Errors
/// Windows' error number.
pub(crate) fn delete_key(path: &str) -> Result<(), u32> {
    match unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, wide(path).as_ptr()) } {
        ERROR_FILE_NOT_FOUND => Ok(()),
        code => done(code),
    }
}
