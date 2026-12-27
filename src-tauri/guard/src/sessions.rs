//! Who is signed in to Windows, and who of them sits in front of the screen.

pub use platform::sessions;

#[cfg(windows)]
mod platform {
    use std::ptr;

    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        CheckTokenMembership, CreateWellKnownSid, DuplicateToken, GetTokenInformation, SecurityIdentification, TokenElevationType, TokenElevationTypeDefault,
        WinBuiltinAdministratorsSid, PSID, SECURITY_MAX_SID_SIZE, TOKEN_ELEVATION_TYPE,
    };
    use windows::Win32::System::RemoteDesktop::{
        WTSActive, WTSEnumerateSessionsW, WTSFreeMemory, WTSQuerySessionInformationW, WTSQueryUserToken, WTSSessionInfoEx, WTSUserName, WTSINFOEXW, WTS_INFO_CLASS,
        WTS_SESSIONSTATE_LOCK, WTS_SESSION_INFOW,
    };

    use crate::brain::Session;

    /// Everybody who is signed in. Session 0 is Windows itself.
    pub fn sessions() -> Vec<Session> {
        let (mut list, mut count) = (ptr::null_mut::<WTS_SESSION_INFOW>(), 0);
        // SAFETY: Windows says how many there are, and the memory is given back once, after the last look at it.
        unsafe {
            if WTSEnumerateSessionsW(None, 0, 1, &mut list, &mut count).is_err() || list.is_null() {
                return Vec::new();
            }
            let all = std::slice::from_raw_parts(list, count as usize);
            let out = all.iter().filter(|s| s.SessionId != 0 && has_user(s.SessionId)).map(|s| {
                let locked = is_locked(s.SessionId);
                Session { id: s.SessionId, here: s.State == WTSActive && !locked, locked, admin: is_admin(s.SessionId) }
            });
            let out = out.collect();
            WTSFreeMemory(list.cast());
            out
        }
    }

    /// Lets `look` see what Windows says about a session.
    fn ask<T>(session: u32, what: WTS_INFO_CLASS, look: impl FnOnce(PWSTR, usize) -> T) -> Option<T> {
        let (mut text, mut bytes) = (PWSTR::null(), 0);
        // SAFETY: the memory is given back once, after the look at it.
        unsafe {
            WTSQuerySessionInformationW(None, session, what, &mut text, &mut bytes).ok()?;
            if text.is_null() {
                return None;
            }
            let out = look(text, bytes as usize);
            WTSFreeMemory(text.0.cast());
            Some(out)
        }
    }

    fn has_user(session: u32) -> bool {
        // SAFETY: a text is at least one letter long, and that one is 0 if it is empty.
        ask(session, WTSUserName, |text, bytes| bytes > 2 && unsafe { *text.0 } != 0).unwrap_or(false)
    }

    fn is_locked(session: u32) -> bool {
        let flags = ask(session, WTSSessionInfoEx, |text, bytes| {
            if bytes < size_of::<WTSINFOEXW>() {
                return None;
            }
            // SAFETY: the memory is large enough, Windows aligns it, and level 1 is the only one there is.
            let info = unsafe { &*text.0.cast::<WTSINFOEXW>() };
            (info.Level == 1).then(|| unsafe { info.Data.WTSInfoExLevel1.SessionFlags })
        });
        flags.flatten() == Some(WTS_SESSIONSTATE_LOCK as i32)
    }

    /// Whether they could take the guard away. With the question that Windows asks before, their usual rights are the
    /// lower half of a pair.
    fn is_admin(session: u32) -> bool {
        // SAFETY: the buffers outlive the calls and have the sizes that are given, and each handle is closed once.
        unsafe {
            let mut token = HANDLE::default();
            if WTSQueryUserToken(session, &mut token).is_err() {
                return false;
            }
            let mut kind = TOKEN_ELEVATION_TYPE::default();
            let mut length = 0;
            let known = GetTokenInformation(token, TokenElevationType, Some((&raw mut kind).cast()), size_of_val(&kind) as u32, &mut length).is_ok();
            let mut admin = known && kind != TokenElevationTypeDefault;
            if !admin {
                let mut sid = [0_u8; SECURITY_MAX_SID_SIZE as usize];
                let mut size = sid.len() as u32;
                let who = PSID(sid.as_mut_ptr().cast());
                let mut copy = HANDLE::default();
                if CreateWellKnownSid(WinBuiltinAdministratorsSid, None, Some(who), &mut size).is_ok() && DuplicateToken(token, SecurityIdentification, &mut copy).is_ok() {
                    let mut member = false.into();
                    admin = CheckTokenMembership(Some(copy), who, &mut member).is_ok() && member.as_bool();
                    let _ = CloseHandle(copy);
                }
            }
            let _ = CloseHandle(token);
            admin
        }
    }
}

/// While developing on a Mac or Linux machine, there is one person. A file called `locked` next to the stand-ins for
/// games locks the screen.
#[cfg(not(windows))]
mod platform {
    use crate::brain::Session;

    pub fn sessions() -> Vec<Session> {
        let locked = std::env::var_os("PCBANG_GAMES").is_some_and(|folder| std::path::Path::new(&folder).join("locked").exists());
        vec![Session { id: 1, here: !locked, locked, admin: false }]
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn whoever_runs_the_tests_is_signed_in() {
        // On a build machine that may be a service, and then there is nobody.
        let all = super::sessions();
        assert!(all.iter().all(|s| s.id != 0 && !(s.here && s.locked)), "{all:?}");
    }
}
