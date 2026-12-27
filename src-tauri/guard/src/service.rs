//! The two Windows services: the guard, and a counter for a home without a server elsewhere. Services do not end when
//! somebody signs out or closes a window, and only an administrator can stop them. This is also where the installer
//! sets them up and takes them away.

use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::ptr;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT};
use windows::Win32::Security::{
    GetSecurityDescriptorDacl, GetSecurityDescriptorOwner, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
};
use windows::Win32::Storage::FileSystem::CreateDirectoryW;
use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows::Win32::System::RemoteDesktop::WTSQueryUserToken;
use windows::Win32::System::Threading::{CreateProcessAsUserW, CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION, STARTUPINFOW};
use windows_service::service::{
    PowerEventParam, Service, ServiceAccess, ServiceAction, ServiceActionType, ServiceControl, ServiceControlAccept, ServiceErrorControl, ServiceExitCode,
    ServiceFailureActions, ServiceFailureResetPeriod, ServiceInfo, ServiceStartType, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_service::{define_windows_service, service_dispatcher};

use crate::job::Job;
use crate::keeper::{self, Hands, In, Place};
use crate::kept::Store;
use crate::log;

const GUARD: &str = "PCBangGuard";
const COUNTER: &str = "PCBangCounter";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const NO_SUCH_SERVICE: i32 = 1060;

/// Who may do what with the folders, in the language that Windows has for that. SY is Windows itself, BA are
/// administrators, BU is everybody, and LS is the account of the counter.
const FOR_ALL_TO_READ: &str = "O:BAD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";
const FOR_NOBODY: &str = "O:BAD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";
const FOR_THE_COUNTER: &str = "O:BAD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1301bf;;;LS)";

type Done = Result<(), Box<dyn Error>>;

define_windows_service!(ffi_guard, guard_main);
define_windows_service!(ffi_counter, counter_main);

pub fn main(args: &[String]) -> ExitCode {
    let done = match args.first().map(String::as_str) {
        Some("service") => service_dispatcher::start(GUARD, ffi_guard).map_err(Into::into),
        Some("counter") => service_dispatcher::start(COUNTER, ffi_counter).map_err(Into::into),
        Some("install") => install(),
        Some("stop") => stop(),
        Some("remove") => remove(args.iter().any(|arg| arg == "--all")),
        Some("reset") => reset(),
        // The uninstaller asks. A PC that belongs to a counter stays with it until an adult lets it go.
        Some("may-i-go") => return if Store::new(&own()).read().is_some_and(|kept| kept.counter.is_some()) { ExitCode::from(3) } else { ExitCode::SUCCESS },
        _ => Err("pcbang-guard install | stop | remove [--all] | reset | may-i-go".into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            crate::log_to(&top().join("setup.log"));
            log(&format!("{args:?}: {e}"));
            ExitCode::FAILURE
        }
    }
}

/// What everybody may read: the way to the guard, and an administrator's own list of games.
pub fn top() -> PathBuf {
    std::env::var_os("ProgramData").map_or_else(|| r"C:\ProgramData".into(), PathBuf::from).join("PC Bang")
}

fn own() -> PathBuf {
    top().join("guard")
}

fn counters() -> PathBuf {
    top().join("counter")
}

fn next_to_here(file: &str) -> PathBuf {
    std::env::current_exe().unwrap_or_default().with_file_name(file)
}

// ---- the guard ----------------------------------------------------------------------------

fn guard_main(_: Vec<OsString>) {
    crate::log_to(&own().join("guard.log"));
    if let Err(e) = guard() {
        log(&format!("the guard has ended: {e}"));
    }
}

fn guard() -> Done {
    let (tell, inbox) = channel();
    let events = tell.clone();
    let status = service_control_handler::register(GUARD, move |control| {
        let ended = |why| {
            let (done, _) = channel();
            _ = events.send(In::End(why, done));
        };
        match control {
            ServiceControl::Interrogate => {}
            ServiceControl::Stop => ended("stopped"),
            ServiceControl::Preshutdown => ended("off"),
            ServiceControl::PowerEvent(PowerEventParam::Suspend) => {
                // Once this returns, the PC sleeps.
                let (done, wait) = channel();
                _ = events.send(In::Asleep(done));
                let _ = wait.recv_timeout(Duration::from_millis(1500));
            }
            ServiceControl::PowerEvent(PowerEventParam::ResumeAutomatic | PowerEventParam::ResumeSuspend) => _ = events.send(In::Awake),
            ServiceControl::PowerEvent(_) => {}
            _ => return ServiceControlHandlerResult::NotImplemented,
        }
        ServiceControlHandlerResult::NoError
    })?;
    let accepts = ServiceControlAccept::STOP | ServiceControlAccept::PRESHUTDOWN | ServiceControlAccept::POWER_EVENT;
    status.set_service_status(state(ServiceState::Running, accepts, 0))?;
    let place = Place {
        own: own(),
        door: top(),
        games: vec![top().join("games.json"), next_to_here("games.json")],
        setup: counters().join("setup.txt"),
        pages: false,
        pace: 1,
    };
    let done = keeper::run(place, &Windows, &tell, &inbox);
    status.set_service_status(state(ServiceState::Stopped, ServiceControlAccept::empty(), u32::from(done.is_err())))?;
    Ok(done?)
}

fn state(state: ServiceState, accepts: ServiceControlAccept, code: u32) -> ServiceStatus {
    ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: state,
        controls_accepted: accepts,
        exit_code: ServiceExitCode::Win32(code),
        checkpoint: 0,
        wait_hint: Duration::from_secs(10),
        process_id: None,
    }
}

struct Windows;

impl Hands for Windows {
    fn wake(&self, session: u32, hidden: bool) {
        let app = next_to_here("pcbang.exe");
        if let Err(e) = start_for(session, &app, if hidden { "--hidden" } else { "--news" }) {
            log(&format!("could not open the window: {e}"));
        }
    }

    fn home(&self) {
        let run = || -> windows_service::Result<()> {
            let service = open(COUNTER, ServiceAccess::QUERY_STATUS | ServiceAccess::START | ServiceAccess::CHANGE_CONFIG)?;
            service.change_config(&counter_info(ServiceStartType::AutoStart))?;
            if service.query_status()?.current_state == ServiceState::Stopped {
                service.start::<&OsStr>(&[])?;
            }
            Ok(())
        };
        if let Err(e) = run() {
            log(&format!("could not start the counter: {e}"));
        }
    }
}

/// Starts a program in the session of somebody who is signed in, with their rights and not with those of a service.
fn start_for(session: u32, program: &Path, arg: &str) -> windows::core::Result<()> {
    let mut line: Vec<u16> = format!("\"{}\" {arg}\0", program.display()).encode_utf16().collect();
    let mut desktop: Vec<u16> = "winsta0\\default\0".encode_utf16().collect();
    let info = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(desktop.as_mut_ptr()), ..Default::default() };
    let mut process = PROCESS_INFORMATION::default();
    let (mut token, mut variables) = (HANDLE::default(), ptr::null_mut());
    // SAFETY: the texts end with 0 and outlive the call, and everything that Windows hands out is given back once.
    unsafe {
        WTSQueryUserToken(session, &mut token)?;
        let known = CreateEnvironmentBlock(&mut variables, Some(token), false).is_ok();
        let started = CreateProcessAsUserW(
            Some(token),
            &HSTRING::from(program),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_UNICODE_ENVIRONMENT,
            known.then_some(variables.cast_const()),
            &HSTRING::from(program.parent().unwrap_or(program)),
            &info,
            &mut process,
        );
        if known {
            let _ = DestroyEnvironmentBlock(variables);
        }
        let _ = CloseHandle(token);
        started?;
        let _ = CloseHandle(process.hThread);
        let _ = CloseHandle(process.hProcess);
    }
    Ok(())
}

// ---- the counter --------------------------------------------------------------------------

fn counter_main(_: Vec<OsString>) {
    crate::log_to(&counters().join("counter.log"));
    if let Err(e) = counter() {
        log(&format!("the counter has ended: {e}"));
    }
}

/// Python does not know how to be a service, so this is one on its behalf.
fn counter() -> Done {
    let (end, ended) = channel::<()>();
    let status = service_control_handler::register(COUNTER, move |control| match control {
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = end.send(());
            ServiceControlHandlerResult::NoError
        }
        _ => ServiceControlHandlerResult::NotImplemented,
    })?;
    status.set_service_status(state(ServiceState::Running, ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN, 0))?;
    let done = keep_python_running(&ended);
    status.set_service_status(state(ServiceState::Stopped, ServiceControlAccept::empty(), 0))?;
    done
}

fn keep_python_running(ended: &Receiver<()>) -> Done {
    let folder = counters();
    let job = Job::new().ok_or("no job")?; // Python ends with it, however this program ends
    loop {
        let output = OpenOptions::new().create(true).append(true).open(folder.join("counter.log"))?;
        let mut python = Command::new(next_to_here("server").join("python.exe"))
            .args(["-m", "pcbang", "--home", "--setup"])
            .arg(folder.join("setup.txt"))
            .arg("--data")
            .arg(folder.join("pcbang.db"))
            .current_dir(&folder)
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(output)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        job.adopt(&python);
        while python.try_wait()?.is_none() {
            if !matches!(ended.recv_timeout(Duration::from_millis(500)), Err(RecvTimeoutError::Timeout)) {
                let _ = python.kill();
                let _ = python.wait();
                return Ok(());
            }
        }
        log("the counter has ended by itself and starts again");
        if !matches!(ended.recv_timeout(Duration::from_secs(5)), Err(RecvTimeoutError::Timeout)) {
            return Ok(());
        }
    }
}

// ---- for the installer --------------------------------------------------------------------

fn open(name: &str, access: ServiceAccess) -> windows_service::Result<Service> {
    ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?.open_service(name, access)
}

fn info(name: &str, shown: &str, start: ServiceStartType, arg: &str, account: Option<&str>) -> ServiceInfo {
    ServiceInfo {
        name: name.into(),
        display_name: shown.into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: start,
        error_control: ServiceErrorControl::Normal,
        executable_path: std::env::current_exe().unwrap_or_default(),
        launch_arguments: vec![arg.into()],
        dependencies: Vec::new(),
        account_name: account.map(Into::into),
        account_password: None,
    }
}

fn counter_info(start: ServiceStartType) -> ServiceInfo {
    info(COUNTER, "PC Bang counter", start, "counter", Some(r"NT AUTHORITY\LocalService"))
}

fn install() -> Done {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE)?;
    let known = manager.open_service(GUARD, ServiceAccess::QUERY_CONFIG).is_ok();
    if fs::symlink_metadata(top()).is_ok_and(|m| m.file_type().is_symlink()) {
        fs::remove_dir(top())?; // somebody wants all of this to be elsewhere
    }
    if !known && own().exists() {
        fs::remove_dir_all(own())?; // anybody could have put it there
    }
    make_folder(&top(), FOR_ALL_TO_READ)?;
    make_folder(&own(), FOR_NOBODY)?;
    make_folder(&counters(), FOR_THE_COUNTER)?;

    let access = ServiceAccess::QUERY_STATUS | ServiceAccess::QUERY_CONFIG | ServiceAccess::CHANGE_CONFIG | ServiceAccess::START;
    let set = |name: &str, info: &ServiceInfo, about: &str| -> windows_service::Result<Service> {
        let service = match manager.open_service(name, access) {
            Ok(service) => {
                service.change_config(info)?;
                service
            }
            Err(_) => manager.create_service(info, access)?,
        };
        service.set_description(about)?;
        let again = |seconds| ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(seconds) };
        service.update_failure_actions(ServiceFailureActions {
            reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(3600)),
            reboot_msg: None,
            command: None,
            actions: Some(vec![again(1), again(5), again(30)]),
        })?;
        service.set_failure_actions_on_non_crash_failures(true)?;
        Ok(service)
    };
    let at_home = manager.open_service(COUNTER, ServiceAccess::QUERY_CONFIG).and_then(|s| s.query_config()).is_ok_and(|c| c.start_type == ServiceStartType::AutoStart);
    let start = if at_home { ServiceStartType::AutoStart } else { ServiceStartType::OnDemand };
    let counter = set(COUNTER, &counter_info(start), "The counter of PC Bang, for a home without a server elsewhere.")?;
    let guard = info(GUARD, "PC Bang", ServiceStartType::AutoStart, "service", None);
    let guard = set(GUARD, &guard, "Keeps to the time for games that an adult has set at PC Bang's counter. Other programs are none of its business.")?;
    if at_home {
        counter.start::<&OsStr>(&[])?;
    }
    guard.start::<&OsStr>(&[])?;
    Ok(())
}

/// Before the files are replaced.
fn stop() -> Done {
    for name in [GUARD, COUNTER] {
        match open(name, ServiceAccess::QUERY_STATUS | ServiceAccess::STOP) {
            Ok(service) => end(&service)?,
            Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(NO_SUCH_SERVICE) => {}
            Err(e) => return Err(e.into()), // no right to
        }
    }
    Ok(())
}

fn end(service: &Service) -> Done {
    let since = Instant::now();
    if service.query_status()?.current_state == ServiceState::Stopped {
        return Ok(());
    }
    let _ = service.stop();
    while service.query_status()?.current_state != ServiceState::Stopped {
        if since.elapsed() > Duration::from_secs(20) {
            return Err("it does not end".into());
        }
        thread::sleep(Duration::from_millis(200));
    }
    thread::sleep(Duration::from_millis(300)); // until its file is free
    Ok(())
}

/// `all`: also what the counter knows about the family.
fn remove(all: bool) -> Done {
    stop()?;
    for name in [GUARD, COUNTER] {
        if let Ok(service) = open(name, ServiceAccess::DELETE) {
            service.delete()?;
        }
    }
    fs::remove_dir_all(own())?;
    let _ = fs::remove_file(top().join("door.json"));
    let _ = fs::remove_file(top().join("setup.log"));
    if all {
        fs::remove_dir_all(counters())?;
    }
    for folder in [counters(), top()] {
        let _ = fs::remove_dir(folder); // if there is nothing left in it
    }
    Ok(())
}

/// For an administrator who has lost the counter and the code: this PC is nobody's again.
fn reset() -> Done {
    let service = open(GUARD, ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::START)?;
    end(&service)?;
    Store::new(&own()).delete();
    service.start::<&OsStr>(&[])?;
    Ok(())
}

/// With exactly these rights, whether it is there already or not. What is in it gets them too.
fn make_folder(folder: &Path, rights: &str) -> windows::core::Result<()> {
    let name = HSTRING::from(folder);
    let mut all = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the parts point into the whole, which is given back at the end, and once.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(rights), SDDL_REVISION_1, &mut all, None)?;
        let for_a_new_one = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: all.0, bInheritHandle: false.into() };
        let mut done = CreateDirectoryW(&name, Some(&for_a_new_one));
        if done.is_err() {
            let (mut list, mut owner, mut there, mut usual) = (ptr::null_mut(), PSID::default(), false.into(), false.into());
            GetSecurityDescriptorDacl(all, &mut there, &mut list, &mut usual)?;
            GetSecurityDescriptorOwner(all, &mut owner, &mut usual)?;
            let what = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION;
            done = SetNamedSecurityInfoW(&name, SE_FILE_OBJECT, what, Some(owner), None, Some(list), None).ok();
        }
        LocalFree(Some(HLOCAL(all.0)));
        done
    }
}
