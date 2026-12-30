//! Asking another program something: start it without a window, talk to it line by line, and be sure that it and everything it started
//! is gone afterwards.
use std::io::{BufRead, BufReader, Error, Read, Result, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::Threading::{OpenThread, ResumeThread, WaitForSingleObject, CREATE_NO_WINDOW, CREATE_SUSPENDED, THREAD_SUSPEND_RESUME};

/// More than any answer worth waiting for.
const MOST: u64 = 8 << 20;

/// What to do about a line the program printed.
pub enum Next {
    Listen,
    Say(String),
    /// That was all.
    End,
}

/// Programs that end together. Windows ends them when the last handle is closed, so also if this program dies.
struct Job(HANDLE);
impl Job {
    fn new() -> windows::core::Result<Job> {
        unsafe {
            let j = Job(CreateJobObjectW(None, PCWSTR::null())?);
            let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(j.0, JobObjectExtendedLimitInformation, &i as *const _ as _, size_of_val(&i) as u32)?;
            Ok(j)
        }
    }
    /// What the program starts from now on belongs to it as well.
    fn take(&self, p: &Child) -> windows::core::Result<()> {
        unsafe { AssignProcessToJobObject(self.0, HANDLE(p.as_raw_handle())) }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Lets a program run that was started with `CREATE_SUSPENDED`. The standard library keeps the handle of its thread to itself.
fn resume(p: &Child) -> windows::core::Result<()> {
    unsafe {
        let list = Job(CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)?);
        let mut t = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut woken = false;
        let mut more = Thread32First(list.0, &mut t);
        while more.is_ok() {
            if t.th32OwnerProcessID == p.id() {
                let thread = Job(OpenThread(THREAD_SUSPEND_RESUME, false, t.th32ThreadID)?);
                woken |= ResumeThread(thread.0) == 1;
            }
            more = Thread32Next(list.0, &mut t);
        }
        woken.then_some(()).ok_or_else(windows::core::Error::from_thread)
    }
}

fn start(exe: &Path, args: &[&str], dir: &Path, input: bool) -> Result<(Job, Child)> {
    start_after(exe, args, dir, input, || {})
}
fn start_after(exe: &Path, args: &[&str], dir: &Path, input: bool, gap: impl FnOnce()) -> Result<(Job, Child)> {
    let job = Job::new().map_err(Error::other)?;
    let mut c = Command::new(exe);
    c.args(args).current_dir(dir).stdin(if input { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::null());
    // What it started before it belonged to the job would outlive it.
    let mut p = c.creation_flags(CREATE_NO_WINDOW.0 | CREATE_SUSPENDED.0).spawn()?;
    gap();
    if let Err(e) = job.take(&p).and_then(|_| resume(&p)) {
        let _ = p.kill();
        let _ = p.wait();
        return Err(Error::other(e));
    }
    Ok((job, p))
}

/// What a program prints until it ends well. `None` after that time, also when something it started keeps its output open.
pub fn output(exe: &Path, args: &[&str], time: Duration, cap: u64) -> Option<Vec<u8>> {
    let until = Instant::now() + time;
    let left = || until.saturating_duration_since(Instant::now());
    let (job, mut p) = start(exe, args, exe.parent()?, false).ok()?;
    let out = p.stdout.take()?;
    let (tx, rx) = channel();
    crate::util::thread("answer", move || {
        let mut bytes = vec![];
        if out.take(cap + 1).read_to_end(&mut bytes).is_ok_and(|n| n as u64 <= cap) {
            let _ = tx.send(bytes);
        }
    });
    let bytes = rx.recv_timeout(left()).ok();
    let ended = bytes.is_some() && unsafe { WaitForSingleObject(HANDLE(p.as_raw_handle()), left().as_millis() as u32) }.0 == 0;
    drop(job);
    let status = p.wait().ok()?;
    bytes.filter(|_| ended && status.success())
}

/// Run a program with exactly these arguments, no shell in between, for no longer than `time`. `first` is said to it at once; without it there
/// is nothing for it to read. `true` if it said all it had to.
pub fn talk(exe: &Path, args: &[&str], dir: &Path, time: Duration, first: Option<&str>, hear: impl FnMut(&str) -> Next) -> Result<bool> {
    talk_while(exe, args, dir, time, first, hear, || true)
}
/// The same for as long as somebody `wants` the answer: it is asked ten times a second.
pub fn talk_while(exe: &Path, args: &[&str], dir: &Path, time: Duration, first: Option<&str>, mut hear: impl FnMut(&str) -> Next, wants: impl Fn() -> bool) -> Result<bool> {
    const LOOK: Duration = Duration::from_millis(100);
    let until = Instant::now() + time;
    let left = || until.saturating_duration_since(Instant::now());
    let (job, mut p) = start(exe, args, dir, first.is_some())?;
    let (tx, rx) = channel::<Vec<u8>>();
    if let Some(out) = p.stdout.take() {
        crate::util::thread("answer", move || {
            let mut out = BufReader::new(out.take(MOST));
            let mut line = vec![];
            // Ends with the last of the programs that could write here.
            while matches!(out.read_until(b'\n', &mut line), Ok(1..)) && tx.send(std::mem::take(&mut line)).is_ok() {}
        });
    }
    // Some programs end as soon as nobody can say anything more, so this stays open to the end.
    let mut mouth = p.stdin.take();
    let mut say = |t: &str| mouth.as_mut().is_some_and(|m| m.write_all(format!("{t}\n").as_bytes()).is_ok());
    let mut fine = first.is_none_or(&mut say);
    while fine {
        if !wants() {
            fine = false;
            break;
        }
        match rx.recv_timeout(left().min(LOOK)) {
            Ok(line) => match hear(String::from_utf8_lossy(&line).trim()) {
                Next::Listen => {}
                Next::Say(t) => fine = say(&t),
                Next::End => break,
            },
            Err(RecvTimeoutError::Disconnected) => {
                let ended = || unsafe { WaitForSingleObject(HANDLE(p.as_raw_handle()), left().min(LOOK).as_millis() as u32) }.0 == 0;
                fine = loop {
                    if ended() {
                        break true;
                    }
                    if left().is_zero() || !wants() {
                        break false;
                    }
                };
                break;
            }
            Err(RecvTimeoutError::Timeout) => fine = !left().is_zero(),
        }
    }
    drop(job);
    let _ = p.wait();
    Ok(fine)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system(name: &str) -> std::path::PathBuf {
        Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32").join(name)
    }
    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("smooth-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    #[test]
    fn output_requires_success_within_the_cap() {
        let run = |cmd, cap| output(&system("cmd.exe"), &["/d", "/c", cmd], Duration::from_secs(5), cap);
        assert_eq!(run("echo yes", 5).unwrap(), b"yes\r\n");
        assert_eq!(run("echo yes", 4), None);
        assert_eq!(run("exit 1", 5), None);
    }
    #[test]
    fn what_a_program_starts_at_once_ends_with_it() {
        let dir = folder("at-once");
        let (script, held, ran) = (dir.join("at-once.cmd"), dir.join("held"), dir.join("ran"));
        std::fs::write(&script, "@start /b ping -n 60 127.0.0.1 >held\r\n@echo yes>ran\r\n").unwrap();
        let gap = || {
            std::thread::sleep(Duration::from_secs(1));
            assert!(!ran.exists(), "it ran before it belonged to the job");
        };
        let (job, mut p) = start_after(&script, &[], &dir, false, gap).unwrap();
        let since = Instant::now();
        while !ran.exists() && since.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(ran.exists() && std::fs::remove_file(&held).is_err(), "ping has to be there, writing");
        drop(job);
        let _ = p.wait();
        while std::fs::remove_dir_all(&dir).is_err() && since.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!dir.exists());
    }
    #[test]
    fn output_does_not_wait_for_what_a_program_leaves_behind() {
        let since = Instant::now();
        let left = output(&system("cmd.exe"), &["/d", "/c", "echo yes& start /b ping -n 60 127.0.0.1"], Duration::from_secs(2), 1 << 20);
        assert_eq!(left, None);
        assert!(since.elapsed() < Duration::from_secs(20));
    }
    #[test]
    fn reads_an_answer() {
        let mut heard = vec![];
        let done = talk(&system("cmd.exe"), &["/d", "/c", "echo yes& echo no"], &std::env::temp_dir(), Duration::from_secs(20), None, |l| {
            heard.push(l.to_string());
            Next::Listen
        });
        assert!(done.unwrap());
        assert_eq!(heard, ["yes", "no"]);
        assert!(talk(Path::new(r"C:\there is\no such.exe"), &[], &std::env::temp_dir(), Duration::from_secs(1), None, |_| Next::Listen).is_err());
    }
    #[test]
    fn a_talk_goes_back_and_forth() {
        let dir = folder("talks");
        let script = dir.join("talks.cmd");
        std::fs::write(&script, "@set /p a=\r\n@echo %a% two\r\n@set /p b=\r\n@echo %b% four\r\n@ping -n 300 127.0.0.1 >nul\r\n").unwrap();
        let mut heard = vec![];
        let done = talk(&script, &[], &dir, Duration::from_secs(20), Some("one"), |l| {
            heard.push(l.to_string());
            if heard.len() == 1 {
                Next::Say("three".into())
            } else {
                Next::End
            }
        });
        assert!(done.unwrap());
        assert_eq!(heard, ["one two", "three four"]);
        let _ = std::fs::remove_dir_all(dir);
    }
    /// The program starts another one and waits for it. Both have to go, and what was said until then is kept.
    #[test]
    fn whoever_hangs_is_ended_with_everything_it_started() {
        let dir = folder("hangs");
        // Windows does not let go of the file of a program that still runs.
        let other = dir.join("other.exe");
        std::fs::copy(system("ping.exe"), &other).unwrap();
        let script = dir.join("hangs.cmd");
        std::fs::write(&script, "@echo started\r\n@\"%~dp0other.exe\" -n 300 127.0.0.1 >nul\r\n").unwrap();
        let since = Instant::now();
        let mut heard = String::new();
        let done = talk(&script, &[], &dir, Duration::from_secs(3), None, |l| {
            heard += l;
            Next::Listen
        });
        assert!(!done.unwrap() && heard == "started", "{heard}");
        assert!((3..10).contains(&since.elapsed().as_secs()), "{:?}", since.elapsed());
        // It needs a moment to clear away the one we do not wait for.
        let gone = (0..50).any(|_| {
            std::fs::remove_file(&other).is_ok() || {
                std::thread::sleep(Duration::from_millis(100));
                false
            }
        });
        assert!(gone, "the other one still runs");
        let _ = std::fs::remove_dir_all(dir);
    }
}
