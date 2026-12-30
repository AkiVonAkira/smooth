use smooth_platform::util::sha256;
use std::fs::{rename, File, OpenOptions};
use std::io::{Error, Read, Result, Seek};
use std::mem::offset_of;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{GENERIC_READ, HANDLE};
use windows::Win32::Storage::FileSystem::{FileRenameInfo, SetFileInformationByHandle, DELETE, FILE_RENAME_INFO, FILE_SHARE_READ};

/// A file that nobody else can write, rename or delete while this is there. It can be read and started.
pub struct Held(File);
impl Held {
    pub fn open(path: &Path) -> Result<Held> {
        let since = Instant::now();
        loop {
            match OpenOptions::new().access_mode(GENERIC_READ.0 | DELETE.0).share_mode(FILE_SHARE_READ.0).open(path) {
                Ok(f) => return Ok(Held(f)),
                // Whoever looks for viruses may still be reading what has just been written.
                Err(_) if path.exists() && since.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(100)),
                Err(e) => return Err(e),
            }
        }
    }
    fn sum(&mut self) -> Result<String> {
        let mut bytes = vec![];
        self.0.rewind()?;
        self.0.read_to_end(&mut bytes)?;
        Ok(sha256(&bytes))
    }
    // By its name another file could be taken for this one.
    fn rename(&self, to: &Path) -> Result<()> {
        let name: Vec<u16> = to.as_os_str().encode_wide().collect();
        let size = offset_of!(FILE_RENAME_INFO, FileName) + (name.len() + 1) * size_of::<u16>();
        let mut room = vec![0u64; size.max(size_of::<FILE_RENAME_INFO>()).div_ceil(size_of::<u64>())];
        let info = room.as_mut_ptr() as *mut FILE_RENAME_INFO;
        // SAFETY: room is aligned for the struct, zeroed, and as long as the struct with the whole name and a NUL.
        unsafe {
            (*info).FileNameLength = (name.len() * size_of::<u16>()) as u32;
            std::ptr::copy_nonoverlapping(name.as_ptr(), &raw mut (*info).FileName as *mut u16, name.len());
            SetFileInformationByHandle(HANDLE(self.0.as_raw_handle()), FileRenameInfo, info as _, size as u32).map_err(Error::from)
        }
    }
    /// `None` when this is no longer the file with that sum. Nothing has moved then.
    pub fn replace(mut self, sum: &str, exe: &Path, old: &Path) -> Option<Result<()>> {
        match self.sum() {
            Ok(is) if is == sum => {}
            Ok(_) => return None,
            Err(e) => return Some(Err(e)),
        }
        // Windows lets a program that is running be renamed, but not overwritten.
        Some(rename(exe, old).and_then(|_| self.rename(exe).inspect_err(|_| drop(rename(old, exe)))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{read_to_string, remove_dir_all, remove_file, write};
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("smooth-swap-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn nobody_changes_the_new_program_between_its_trial_and_its_place() {
        let dir = folder("held");
        let (new, exe, old) = (dir.join("a.new.exe"), dir.join("a.exe"), dir.join("a.old.exe"));
        write(&new, "new").unwrap();
        write(&exe, "running").unwrap();
        let held = Held::open(&new).unwrap();
        assert!(write(&new, "another").is_err() && remove_file(&new).is_err() && rename(&new, dir.join("b.exe")).is_err());
        assert!(OpenOptions::new().write(true).open(&new).is_err());
        held.replace(&sha256(b"new"), &exe, &old).unwrap().unwrap();
        assert_eq!((read_to_string(&exe).unwrap(), read_to_string(&old).unwrap(), new.exists()), ("new".into(), "running".into(), false));
        remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_program_that_is_not_the_one_that_was_checked_stays_out() {
        let dir = folder("changed");
        let (new, exe, old) = (dir.join("a.new.exe"), dir.join("a.exe"), dir.join("a.old.exe"));
        write(&new, "another").unwrap();
        write(&exe, "running").unwrap();
        assert!(Held::open(&new).unwrap().replace(&sha256(b"new"), &exe, &old).is_none());
        assert_eq!((read_to_string(&exe).unwrap(), old.exists()), ("running".into(), false));
        remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_held_program_starts() {
        let dir = folder("starts");
        let exe = dir.join("hostname.exe");
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\hostname.exe");
        write(&exe, std::fs::read(system).unwrap()).unwrap();
        let held = Held::open(&exe).unwrap();
        assert!(smooth_platform::ask::output(&exe, &[], Duration::from_secs(20), 1000).is_some_and(|said| !said.is_empty()));
        drop(held);
        remove_dir_all(dir).unwrap();
    }
}
