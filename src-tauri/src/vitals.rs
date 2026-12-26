//! How the PC is doing, and whether somebody uses it. Not what they do: Windows tells when mouse or keyboard were
//! last touched, and nothing here asks for more than that.

use std::time::{Duration, Instant};

/// How often to look for a touch, so that a pulse can say how busy they were.
pub const SAMPLE: Duration = Duration::from_millis(200);

#[derive(Debug, Default, PartialEq)]
pub struct Reading {
    /// Seconds since somebody touched anything.
    pub idle: u64,
    /// 0 to 10, for the time since the last reading.
    pub level: u64,
    pub cpu: Option<u8>,
    pub memory: Option<u8>,
    /// Without a battery there is neither.
    pub battery: Option<u8>,
    pub plugged: Option<bool>,
}

pub struct Vitals {
    system: platform::System,
    samples: u64,
    touched: u64,
    last_input: u32,
    last_touch: Instant,
    cpu: Option<(u64, u64)>,
}

impl Vitals {
    pub fn new() -> Self {
        Self { system: platform::System::new(), samples: 0, touched: 0, last_input: 0, last_touch: Instant::now(), cpu: None }
    }

    /// Every fifth of a second.
    pub fn sample(&mut self) {
        let input = self.system.last_input();
        let pads = self.system.pads_moved();
        self.samples += 1;
        if pads || input != self.last_input {
            self.last_input = input;
            self.last_touch = Instant::now();
            self.touched += 1;
        }
    }

    /// Every two seconds.
    pub fn read(&mut self) -> Reading {
        let level = if self.samples == 0 { 0 } else { (self.touched * 10).div_ceil(self.samples) };
        (self.samples, self.touched) = (0, 0);
        let now = self.system.cpu();
        let cpu = self.cpu.and_then(|before| busy(before, now?));
        self.cpu = now;
        let (battery, plugged) = self.system.battery();
        Reading { idle: self.last_touch.elapsed().as_secs(), level, cpu, memory: self.system.memory(), battery, plugged }
    }
}

/// Percent, from the time that the processor had nothing to do and all time.
fn busy(before: (u64, u64), now: (u64, u64)) -> Option<u8> {
    let (idle, all) = (now.0.checked_sub(before.0)?, now.1.checked_sub(before.1)?);
    (all > 0).then(|| 100 - (idle.min(all) * 100 / all) as u8)
}

pub use platform::up;

#[cfg(windows)]
mod platform {
    use windows::core::{s, w};
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows::Win32::System::SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::Win32::System::Threading::GetSystemTimes;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows::Win32::UI::Input::XboxController::XINPUT_STATE;

    type PadState = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;

    /// Since when the PC is on.
    pub fn up() -> u64 {
        // SAFETY: a plain call.
        unsafe { GetTickCount64() / 1000 }
    }

    pub struct System {
        /// Windows does not count a gamepad as input, so those are asked themselves, if Windows has the means.
        pad_state: Option<PadState>,
        pads: [Option<XINPUT_STATE>; 4],
        rounds: usize,
    }

    impl System {
        pub fn new() -> Self {
            // SAFETY: the library stays loaded, and the type of the function is the documented one.
            let pad_state = unsafe {
                LoadLibraryExW(w!("xinput1_4.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok().and_then(|library| GetProcAddress(library, s!("XInputGetState")))
            };
            Self { pad_state: pad_state.map(|f| unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, PadState>(f) }), pads: [None; 4], rounds: 0 }
        }

        /// Changes with every touch of mouse and keyboard.
        pub fn last_input(&self) -> u32 {
            let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
            // SAFETY: the structure has its size filled in and outlives the call.
            unsafe { _ = GetLastInputInfo(&mut info) };
            info.dwTime
        }

        pub fn pads_moved(&mut self) -> bool {
            let Some(pad_state) = self.pad_state else { return false };
            self.rounds += 1;
            let mut moved = false;
            for (n, before) in self.pads.iter_mut().enumerate() {
                // Asking for one that is not there takes long, so that happens every few seconds.
                if before.is_none() && self.rounds % 20 != n * 5 {
                    continue;
                }
                let mut now = XINPUT_STATE::default();
                // SAFETY: the structure outlives the call.
                let there = unsafe { pad_state(n as u32, &mut now) } == 0;
                moved |= there && before.is_some_and(|b| moves(&b, &now));
                *before = there.then_some(now);
            }
            moved
        }

        pub fn cpu(&self) -> Option<(u64, u64)> {
            let [mut idle, mut kernel, mut user] = [FILETIME::default(); 3];
            // SAFETY: the times outlive the call.
            unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
            let ticks = |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
            Some((ticks(idle), ticks(kernel) + ticks(user))) // the kernel's time has the idle time in it
        }

        pub fn memory(&self) -> Option<u8> {
            let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            // SAFETY: the structure has its size filled in and outlives the call.
            unsafe { GlobalMemoryStatusEx(&mut memory) }.ok()?;
            Some(memory.dwMemoryLoad.min(100) as u8)
        }

        pub fn battery(&self) -> (Option<u8>, Option<bool>) {
            let mut power = SYSTEM_POWER_STATUS::default();
            // SAFETY: the structure outlives the call.
            if unsafe { GetSystemPowerStatus(&mut power) }.is_err() || power.BatteryFlag & 128 != 0 || power.BatteryLifePercent > 100 {
                return (None, None);
            }
            (Some(power.BatteryLifePercent), Some(power.ACLineStatus == 1))
        }
    }

    /// The sticks of a pad that lies on the table tremble a little.
    fn moves(before: &XINPUT_STATE, now: &XINPUT_STATE) -> bool {
        let (a, b) = (&before.Gamepad, &now.Gamepad);
        let sticks = [(a.sThumbLX, b.sThumbLX), (a.sThumbLY, b.sThumbLY), (a.sThumbRX, b.sThumbRX), (a.sThumbRY, b.sThumbRY)];
        a.wButtons != b.wButtons || a.bLeftTrigger != b.bLeftTrigger || a.bRightTrigger != b.bRightTrigger || sticks.iter().any(|(a, b)| a.abs_diff(*b) > 2500)
    }
}

/// While developing on a Mac or Linux machine, somebody taps a key now and then.
#[cfg(not(windows))]
mod platform {
    pub fn up() -> u64 {
        3600
    }

    pub struct System;

    impl System {
        pub fn new() -> Self {
            Self
        }

        pub fn last_input(&self) -> u32 {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| (t.as_secs() / 3) as u32)
        }

        pub fn pads_moved(&mut self) -> bool {
            false
        }

        pub fn cpu(&self) -> Option<(u64, u64)> {
            None
        }

        pub fn memory(&self) -> Option<u8> {
            None
        }

        pub fn battery(&self) -> (Option<u8>, Option<bool>) {
            (None, None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_of_the_processor() {
        assert_eq!(busy((100, 200), (150, 300)), Some(50));
        assert_eq!(busy((100, 200), (200, 300)), Some(0));
        assert_eq!(busy((100, 200), (100, 300)), Some(100));
        assert_eq!(busy((100, 200), (100, 200)), None);
        assert_eq!(busy((100, 200), (90, 300)), None);
    }

    #[test]
    fn a_reading_makes_sense_on_any_pc() {
        let mut vitals = Vitals::new();
        vitals.read();
        for _ in 0..5 {
            vitals.sample();
            std::thread::sleep(Duration::from_millis(50));
        }
        let reading = vitals.read();
        assert!(reading.level <= 10 && reading.idle <= 1, "{reading:?}");
        assert!([reading.cpu, reading.memory, reading.battery].iter().flatten().all(|p| *p <= 100), "{reading:?}");
        assert!(!cfg!(windows) || (reading.cpu.is_some() && reading.memory.is_some_and(|m| m > 0) && up() > 0), "{reading:?}");
    }
}
