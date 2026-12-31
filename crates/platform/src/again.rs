//! Starting a program again the way it was started: with its own words and in its own folder. There may be keys among the words, so
//! they stay in here, nobody can print them, and they are wiped once they were used or are not needed.
use crate::programs::{command, level, open, ours, Open};
use smooth_core::programs::{arguments, helper};
use smooth_core::stats::Instance;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

pub struct Again {
    exe: String,
    words: Wiped,
    folder: Wiped,
}
struct Wiped(Vec<u16>);
impl Drop for Wiped {
    fn drop(&mut self) {
        self.0.fill(0);
        std::hint::black_box(&self.0);
    }
}

/// Whether this program would not give any of them more rights than it has. An app from the Store gets its own from Windows.
pub fn allowed(all: &[Instance]) -> bool {
    let own = level(unsafe { GetCurrentProcess() });
    let one = |i: &Instance| {
        let p = open(i, PROCESS_ACCESS_RIGHTS(0))?;
        let same = ours(p.0) && level(p.0).zip(own).is_some_and(|(its, own)| its >= own);
        Some(same || crate::wins::process_aumid(i.pid).is_some())
    };
    all.iter().all(|i| one(i).unwrap_or(false))
}
pub enum Way {
    Same(Again),
    /// Only Windows or the program it belongs to can start it.
    App,
}
/// How each of them was started, to be read before they end. `None`: Windows does not tell, so it would start differently.
pub fn read(all: &[Instance]) -> Option<Vec<Way>> {
    all.iter().map(one).collect()
}
fn one(i: &Instance) -> Option<Way> {
    let p = open(i, PROCESS_VM_READ).or_else(|| open(i, PROCESS_ACCESS_RIGHTS(0))).filter(|p| ours(p.0))?;
    let exe = crate::util::process_path(i.pid)?;
    if crate::wins::process_aumid(i.pid).is_some() || exe.to_lowercase().contains("\\windowsapps\\") {
        return Some(Way::App);
    }
    let [_, block, _, _, _, parent] = basics(&p)?;
    let above = Instance { pid: parent as u32, started: crate::programs::started(parent as u32).unwrap_or(u64::MAX) };
    // The number of a parent that is gone may belong to a newer one.
    if above.started <= i.started && crate::util::process_path(above.pid).is_some_and(|up| helper(&exe, &up)) {
        return Some(Way::App);
    }
    let words = Wiped(command(&p, |line| arguments(line, &exe))??);
    let folder = folder(&p, block).filter(|f| Path::new(&String::from_utf16_lossy(&f.0)).is_dir());
    let folder = folder.unwrap_or_else(|| Wiped(Path::new(&exe).parent().map(|d| d.to_string_lossy().encode_utf16().collect()).unwrap_or_default()));
    Some(Way::Same(Again { exe, words, folder }))
}
/// What Windows tells of every process: where its own notes are in its memory is the second, the parent the last.
fn basics(p: &Open) -> Option<[u64; 6]> {
    windows_core::link!("ntdll.dll" "system" fn NtQueryInformationProcess(process: HANDLE, what: i32, out: *mut u64, len: u32, needed: *mut u32) -> NTSTATUS);
    let (mut b, mut n) = ([0u64; 6], 0);
    let r = unsafe { NtQueryInformationProcess(p.0, 0, b.as_mut_ptr(), size_of_val(&b) as u32, &mut n) };
    (r == STATUS_SUCCESS).then_some(b)
}
/// The folder it works in, from the notes in its memory (64 bits).
fn folder(p: &Open, block: u64) -> Option<Wiped> {
    windows_core::link!("kernel32.dll" "system" fn ReadProcessMemory(process: HANDLE, from: u64, to: *mut u16, len: usize, read: *mut usize) -> BOOL);
    let read = |from: u64, to: &mut [u16]| {
        let mut n = 0;
        unsafe { ReadProcessMemory(p.0, from, to.as_mut_ptr(), size_of_val(to), &mut n) }.as_bool() && n == size_of_val(to)
    };
    let number = |b: &[u16]| b.iter().rev().fold(0, |all, c| all << 16 | *c as u64);
    let mut b = [0u16; 8];
    if block == 0 || !read(block + 0x20, &mut b[..4]) || !read(number(&b[..4]) + 0x38, &mut b) {
        return None;
    }
    let mut text = Wiped(vec![0; b[0] as usize / 2]);
    (!text.0.is_empty() && read(number(&b[4..]), &mut text.0)).then_some(text)
}
impl Way {
    /// `None`: the bar has to start it as it starts any app. `false` if Windows did not start it.
    pub fn start(self) -> Option<bool> {
        match self {
            Way::Same(a) => Some(a.start()),
            Way::App => None,
        }
    }
}
impl Again {
    /// `false` if Windows did not start it. It never asks for an administrator here.
    fn start(self) -> bool {
        let quoted = format!("\"{}\"", self.exe);
        let mut line = Wiped(Vec::with_capacity(quoted.len() + self.words.0.len() + 1));
        line.0.extend(quoted.encode_utf16());
        line.0.extend_from_slice(&self.words.0);
        line.0.push(0);
        let mut folder = Wiped(Vec::with_capacity(self.folder.0.len() + 1));
        folder.0.extend_from_slice(&self.folder.0);
        folder.0.push(0);
        let start = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
        let mut new = PROCESS_INFORMATION::default();
        let place = if folder.0.len() > 1 { PCWSTR(folder.0.as_ptr()) } else { PCWSTR::null() };
        let made = unsafe { CreateProcessW(&HSTRING::from(&self.exe), Some(PWSTR(line.0.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, place, &start, &mut new) };
        if made.is_err() {
            return false;
        }
        drop((Open(new.hProcess), Open(new.hThread)));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::process::CommandExt;
    #[test]
    fn it_starts_again_with_its_own_words_and_in_its_own_folder() {
        let dir = std::env::temp_dir().join(format!("smooth again {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // It writes one line into the folder it is in, and waits.
        let cmd = crate::util::system("cmd.exe");
        let mut c = std::process::Command::new(&cmd).raw_arg("/d /c echo one>>was.txt&ping -n 30 127.0.0.1>nul&rem --hidden").current_dir(&dir).spawn().unwrap();
        let lines = || std::fs::read_to_string(dir.join("was.txt")).unwrap_or_default().lines().count();
        let wait = |n| {
            (0..200).any(|_| {
                lines() == n || {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    false
                }
            })
        };
        assert!(wait(1));
        let i = Instance { pid: c.id(), started: crate::programs::started(c.id()).unwrap() };
        assert!(allowed(&[i]) && !allowed(&[Instance { started: i.started + 1, ..i }]));
        let Some(Way::Same(again)) = one(&i) else { panic!("it can be read") };
        assert!(Path::new(&String::from_utf16_lossy(&again.folder.0)).canonicalize().unwrap() == dir.canonicalize().unwrap());
        assert!(!String::from_utf16_lossy(&again.words.0).contains("--hidden"));
        c.kill().unwrap();
        c.wait().unwrap();
        assert!(again.start() && wait(2), "the second one writes into the same file");
    }
}
