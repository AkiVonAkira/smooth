//! The task that starts the bar when its user signs in. See [`smooth_core::signin`].
use smooth_core::signin::{command, task};
use std::path::Path;
use std::time::Duration;
use windows::core::{Result, BSTR, HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::JobObjects::IsProcessInJob;
use windows::Win32::System::TaskScheduler::{ITaskFolder, ITaskService, TaskScheduler, TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN};
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};

/// All users of the computer share one list, so each has a task of their own.
fn name() -> BSTR {
    format!("Smooth sign-in ({})", std::env::var("USERNAME").unwrap_or_default()).into()
}
fn list() -> Result<ITaskFolder> {
    let no = VARIANT::default();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        service.Connect(&no, &no, &no, &no)?;
        service.GetFolder(&BSTR::from("\\"))
    }
}
/// The program that starts when this user signs in.
pub fn starts() -> Option<String> {
    let t = unsafe { list().ok()?.GetTask(&name()).ok()? };
    let on = unsafe { t.Enabled() }.is_ok_and(|on| on.as_bool());
    on.then(|| unsafe { t.Xml() }.ok()).flatten().and_then(|x| command(&x.to_string()))
}
pub fn set(exe: &Path) -> Result<()> {
    let no = VARIANT::default();
    let text = task(&crate::util::own_sid().unwrap_or_default(), &exe.to_string_lossy());
    unsafe { list()?.RegisterTask(&name(), &text.into(), TASK_CREATE_OR_UPDATE.0, &no, &no, TASK_LOGON_INTERACTIVE_TOKEN, &no) }.map(|_| ())
}
pub fn clear() -> Result<()> {
    match unsafe { list()?.DeleteTask(&name(), 0) } {
        Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(()),
        r => r,
    }
}

/// Start `exe` once more as a child of Explorer, if this one is held in a job and Explorer is not. What a task starts
/// is in a job for good, and so are all programs opened from there: some cannot update themselves then.
pub fn out_of_job(exe: &Path) -> bool {
    let held = |p| {
        let mut held = Default::default();
        unsafe { IsProcessInJob(p, None, &mut held) }.is_ok() && held.as_bool()
    };
    if !held(unsafe { GetCurrentProcess() }) {
        return false;
    }
    let mut pid = 0;
    // So early Explorer may not have its desktop yet.
    for _ in 0..50 {
        if unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid)) } != 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let Ok(shell) = (unsafe { OpenProcess(PROCESS_CREATE_PROCESS | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { return false };
    let done = !held(shell) && unsafe { child_of(shell, exe) }.is_ok();
    let _ = unsafe { CloseHandle(shell) };
    done
}
unsafe fn child_of(parent: windows::Win32::Foundation::HANDLE, exe: &Path) -> Result<()> {
    let mut size = 0;
    let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size);
    let mut room = vec![0usize; size.div_ceil(size_of::<usize>())];
    let list = LPPROC_THREAD_ATTRIBUTE_LIST(room.as_mut_ptr().cast());
    InitializeProcThreadAttributeList(Some(list), 1, None, &mut size)?;
    let set = UpdateProcThreadAttribute(list, 0, PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize, Some((&raw const parent).cast()), size_of_val(&parent), None, None);
    let mut start = STARTUPINFOEXW { lpAttributeList: list, ..Default::default() };
    start.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    let mut line: Vec<u16> = format!("\"{}\"\0", exe.display()).encode_utf16().collect();
    let mut new = PROCESS_INFORMATION::default();
    let made = set.and_then(|_| CreateProcessW(&HSTRING::from(exe), Some(PWSTR(line.as_mut_ptr())), None, None, false, EXTENDED_STARTUPINFO_PRESENT, None, None, &start.StartupInfo, &mut new));
    DeleteProcThreadAttributeList(list);
    made?;
    let _ = (CloseHandle(new.hProcess), CloseHandle(new.hThread));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_task_is_made_read_and_taken_away() {
        // Never the one of this user.
        std::env::set_var("USERNAME", format!("test {}", std::process::id()));
        assert_eq!(starts(), None);
        clear().unwrap();
        set(Path::new(r"C:\a & b\smooth.exe")).unwrap();
        assert_eq!(starts().as_deref(), Some(r"C:\a & b\smooth.exe"));
        clear().unwrap();
        assert_eq!(starts(), None);
    }
}
