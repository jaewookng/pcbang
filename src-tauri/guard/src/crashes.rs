//! Blue screens. Windows writes down the number of each one after the restart, and sometimes the driver.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Crash {
    /// When Windows wrote it down, which is right after the restart.
    pub at: i64,
    /// 0 if the PC went off without a blue screen: it froze, or lost power.
    pub code: u32,
    /// Such as `nvlddmkm`, or empty.
    pub driver: String,
}

/// The same crash is written down in up to three places within this time.
const SAME: i64 = 15 * 60;

/// The newest first.
pub fn look() -> Vec<Crash> {
    let numbers = ask("System", "*[System[(Provider[@Name='Microsoft-Windows-WER-SystemErrorReporting'] and EventID=1001) or (Provider[@Name='Microsoft-Windows-Kernel-Power'] and EventID=41)]]");
    let drivers = ask("Application", "*[System[Provider[@Name='Windows Error Reporting'] and EventID=1001]][EventData[Data='BlueScreen']]");
    put_together(numbers.iter().filter_map(|event| number(event)).collect(), &drivers.iter().filter_map(|event| report(event)).collect::<Vec<_>>())
}

/// What Microsoft answers when Windows sends in a crash. That may take a day.
struct Report {
    at: i64,
    driver: String,
    code: String,
}

fn put_together(mut crashes: Vec<Crash>, reports: &[Report]) -> Vec<Crash> {
    // Of the same crash, the one with a number counts.
    crashes.sort_by_key(|c| (c.at, c.code == 0));
    let mut out: Vec<Crash> = Vec::new();
    for crash in crashes {
        match out.last_mut() {
            Some(last) if crash.at - last.at <= SAME && (last.code == crash.code || last.code == 0 || crash.code == 0) => last.code = last.code.max(crash.code),
            _ => out.push(crash),
        }
    }
    for crash in out.iter_mut().filter(|c| c.code != 0) {
        let about = reports.iter().filter(|r| r.code == format!("{:x}", crash.code) && (-SAME..86400).contains(&(r.at - crash.at)));
        crash.driver = about.min_by_key(|r| (r.at - crash.at).abs()).map(|r| r.driver.clone()).unwrap_or_default();
    }
    out.reverse();
    out.truncate(20);
    out
}

/// From an event of either kind that has the number.
fn number(event: &str) -> Option<Crash> {
    let code = match data(event, "BugcheckCode") {
        Some(code) => code.parse().ok()?,
        None => u32::from_str_radix(data(event, "param1")?.trim().strip_prefix("0x")?.split(' ').next()?, 16).ok()?,
    };
    Some(Crash { at: time(event)?, code, driver: String::new() })
}

/// It says where that was, as in `0x133_ISR_nvlddmkm!unknown_function`, and has the number in its sixth part.
fn report(event: &str) -> Option<Report> {
    let parts: Vec<&str> = event.split("<Data").skip(1).filter_map(|d| d.split_once('>')?.1.split('<').next()).collect();
    let driver = parts.first()?.split_once('!')?.0.rsplit(['_', ' ', ':']).next()?.to_lowercase();
    let fine = !driver.is_empty() && driver.len() <= 40 && driver.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'));
    fine.then_some(Report { at: time(event)?, driver, code: parts.get(5)?.to_lowercase() })
}

fn data<'a>(event: &'a str, name: &str) -> Option<&'a str> {
    event.split_once(&format!("<Data Name='{name}'>"))?.1.split('<').next()
}

/// `SystemTime='2026-12-25T21:14:05.1234567Z'`, which is never local time.
fn time(event: &str) -> Option<i64> {
    let text = event.split_once("SystemTime='")?.1.get(..19)?;
    let mut parts = text.split(['-', 'T', ':']).map(|part| part.parse::<i64>().ok());
    let mut next = || parts.next().flatten();
    let (year, month, day, hour, minute, second) = (next()?, next()?, next()?, next()?, next()?, next()?);
    // Days since 1970, counted in years that begin in March, so that a leap day comes last.
    let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + day - 1 - 719_468;
    Some(days * 86400 + hour * 3600 + minute * 60 + second)
}

/// The newest events that fit, as XML.
#[cfg(windows)]
fn ask(log: &str, query: &str) -> Vec<String> {
    use windows::core::HSTRING;
    use windows::Win32::System::EventLog::{EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath, EvtQueryReverseDirection, EvtRender, EvtRenderEventXml, EVT_HANDLE};

    let mut out = Vec::new();
    // SAFETY: every handle is closed once, and the buffers outlive the calls that fill them.
    unsafe {
        let Ok(found) = EvtQuery(None, &HSTRING::from(log), &HSTRING::from(query), EvtQueryChannelPath.0 | EvtQueryReverseDirection.0) else { return out };
        let mut events = [0; 10];
        let mut count = 0;
        while out.len() < 50 && EvtNext(found, &mut events, 2000, 0, &mut count).is_ok() {
            for event in events[..count as usize].iter().map(|e| EVT_HANDLE(*e)) {
                let (mut used, mut properties) = (0, 0);
                let mut text = vec![0u16; 16 * 1024];
                let size = size_of_val(text.as_slice()) as u32;
                if EvtRender(None, event, EvtRenderEventXml.0, size, Some(text.as_mut_ptr().cast()), &mut used, &mut properties).is_ok() {
                    out.push(String::from_utf16_lossy(&text[..used as usize / 2]).trim_end_matches('\0').to_owned());
                }
                let _ = EvtClose(event);
            }
        }
        let _ = EvtClose(found);
    }
    out
}

#[cfg(not(windows))]
fn ask(_: &str, _: &str) -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORTED: &str = "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><Provider Name='Microsoft-Windows-WER-SystemErrorReporting' Guid='{abce23e7-de45-4366-8631-84fa6c525952}' EventSourceName='BugCheck'/><EventID Qualifiers='16384'>1001</EventID><TimeCreated SystemTime='2026-12-25T21:14:05.1234567Z'/></System><EventData><Data Name='param1'>0x00000133 (0x0000000000000001, 0x0000000000001e00, 0xfffff80123456789, 0x0000000000000000)</Data><Data Name='param2'>C:\\WINDOWS\\MEMORY.DMP</Data></EventData></Event>";
    const POWER: &str = "<Event><System><Provider Name='Microsoft-Windows-Kernel-Power'/><EventID>41</EventID><TimeCreated SystemTime='2026-12-25T21:13:40.5000000Z'/></System><EventData><Data Name='BugcheckCode'>307</Data><Data Name='BugcheckParameter1'>0x1</Data><Data Name='PowerButtonTimestamp'>0</Data></EventData></Event>";
    const REPORT: &str = "<Event><System><Provider Name='Windows Error Reporting'/><EventID>1001</EventID><TimeCreated SystemTime='2026-12-25T21:20:00.0Z'/></System><EventData><Data>0x133_ISR_nvlddmkm!unknown_function</Data><Data>0</Data><Data>BlueScreen</Data><Data>Not available</Data><Data>0</Data><Data>133</Data><Data>1</Data></EventData></Event>";

    #[test]
    fn times() {
        let at = |text: &str| time(&format!("SystemTime='{text}Z'"));
        assert_eq!(at("1970-01-01T00:00:00.0"), Some(0));
        assert_eq!(at("2024-02-29T12:30:15.9999999"), Some(1_709_209_815));
        assert_eq!(at("2026-12-25T21:14:05.1234567"), Some(1_798_233_245));
        assert_eq!(at("2000-03-01T00:00:00"), Some(951_868_800));
        assert_eq!((at("2026-12"), at("yesterday, around noon")), (None, None));
    }

    #[test]
    fn a_blue_screen_is_told_once() {
        let crashes = put_together(vec![number(REPORTED).unwrap(), number(POWER).unwrap()], &[report(REPORT).unwrap()]);
        assert_eq!(crashes, [Crash { at: 1_798_233_220, code: 0x133, driver: "nvlddmkm".into() }]);
    }

    #[test]
    fn power_loss_and_others() {
        let crash = |at, code| Crash { at, code, driver: String::new() };
        let all = put_together(vec![crash(5000, 0), crash(5010, 0x50), crash(9000, 0), crash(90_000, 0x133), crash(90_400, 0x1A)], &[Report { at: 95_000, driver: "x".into(), code: "1a".into() }]);
        assert_eq!(all.iter().map(|c| (c.at, c.code, c.driver.as_str())).collect::<Vec<_>>(), [(90_400, 0x1A, "x"), (90_000, 0x133, ""), (9000, 0, ""), (5000, 0x50, "")]);
    }

    #[test]
    fn a_report_whose_parts_have_names() {
        let named = report(&REPORT.replace("<Data>", "<Data Name='P1'>")).unwrap();
        assert_eq!((named.driver.as_str(), named.code.as_str()), ("nvlddmkm", "133"));
    }

    #[test]
    fn events_without_a_driver_or_a_number() {
        assert!(report(&REPORT.replace("0x133_ISR_nvlddmkm!unknown_function", "")).is_none());
        assert!(report(&REPORT.replace("nvlddmkm!", "&lt;b&gt;!")).is_none());
        assert_eq!(number(&POWER.replace("307", "")), None);
        assert_eq!(number(REPORT), None);
    }

    #[test]
    fn asking_windows_works() {
        assert!(look().iter().all(|c| c.at > 0));
        assert!(!cfg!(windows) || !ask("System", "*[System[EventID=6005 or EventID=12 or EventID=13]]").is_empty(), "every PC has started before");
    }
}
