//! Elevation, best-effort token privileges, and console codepage glue.
//!
//! Elevated cmd.exe defaults to OEM codepage and mangles non-ASCII glyphs;
//! we force UTF-8 (65001) on both input and output streams. The renderer
//! also sanitizes per-cell as a belt-and-suspenders defence.

#[cfg(windows)]
mod win {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_NOT_ALL_ASSIGNED, HANDLE};
    use windows_sys::Win32::Security::{
        AdjustTokenPrivileges, GetTokenInformation, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW,
        SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_ELEVATION, TOKEN_PRIVILEGES,
        TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::System::Console::{SetConsoleCP, SetConsoleOutputCP};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    pub fn enable_utf8_console() {
        unsafe {
            SetConsoleOutputCP(65001);
            SetConsoleCP(65001);
        }
    }

    pub fn is_elevated() -> bool {
        unsafe {
            let mut token: HANDLE = ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elev: TOKEN_ELEVATION = std::mem::zeroed();
            let mut ret: u32 = 0;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                &mut elev as *mut _ as *mut _,
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret,
            );
            CloseHandle(token);
            ok != 0 && elev.TokenIsElevated != 0
        }
    }

    fn enable_named_privilege(privilege: &str) -> Result<(), String> {
        unsafe {
            let mut token: HANDLE = ptr::null_mut();
            if OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
                &mut token,
            ) == 0
            {
                return Err(std::io::Error::last_os_error().to_string());
            }

            let name = wide(privilege);
            let mut luid = std::mem::zeroed();
            if LookupPrivilegeValueW(ptr::null(), name.as_ptr(), &mut luid) == 0 {
                let e = std::io::Error::last_os_error().to_string();
                CloseHandle(token);
                return Err(e);
            }

            let state = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES {
                    Luid: luid,
                    Attributes: SE_PRIVILEGE_ENABLED,
                }],
            };

            if AdjustTokenPrivileges(token, 0, &state, 0, ptr::null_mut(), ptr::null_mut()) == 0 {
                let e = std::io::Error::last_os_error().to_string();
                CloseHandle(token);
                return Err(e);
            }

            let last = std::io::Error::last_os_error();
            CloseHandle(token);

            if last.raw_os_error() == Some(ERROR_NOT_ALL_ASSIGNED as i32) {
                return Err(format!("{privilege} is not assigned to this token"));
            }

            Ok(())
        }
    }

    pub fn enable_maximum_privileges() -> Vec<(&'static str, Result<(), String>)> {
        const PRIVILEGES: &[&str] = &[
            "SeDebugPrivilege",
            "SeTakeOwnershipPrivilege",
            "SeBackupPrivilege",
            "SeRestorePrivilege",
            "SeShutdownPrivilege",
            "SeLoadDriverPrivilege",
            "SeIncreaseQuotaPrivilege",
            "SeAssignPrimaryTokenPrivilege",
            "SeTcbPrivilege",
        ];

        PRIVILEGES
            .iter()
            .map(|name| (*name, enable_named_privilege(name)))
            .collect()
    }

    pub fn relaunch_elevated() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_w = wide(&exe.to_string_lossy());
        let verb_w = wide("runas");
        let r = unsafe {
            ShellExecuteW(
                ptr::null_mut(),
                verb_w.as_ptr(),
                exe_w.as_ptr(),
                ptr::null(),
                ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if (r as isize) <= 32 {
            Err(format!("ShellExecuteW returned {}", r as isize))
        } else {
            Ok(())
        }
    }
}

#[cfg(all(unix, not(windows)))]
mod win {
    use std::process::Command;

    pub fn enable_utf8_console() {}

    pub fn enable_maximum_privileges() -> Vec<(&'static str, Result<(), String>)> {
        Vec::new()
    }

    pub fn is_elevated() -> bool {
        unsafe { libc::geteuid() == 0 }
    }

    pub fn relaunch_elevated() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        Command::new("sudo")
            .arg(exe)
            .args(std::env::args_os().skip(1))
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(not(any(windows, unix)))]
mod win {
    pub fn enable_utf8_console() {}

    pub fn enable_maximum_privileges() -> Vec<(&'static str, Result<(), String>)> {
        Vec::new()
    }

    pub fn is_elevated() -> bool {
        true
    }

    pub fn relaunch_elevated() -> Result<(), String> {
        Ok(())
    }
}

pub use win::{enable_maximum_privileges, enable_utf8_console, is_elevated, relaunch_elevated};
