use smooth_core::i18n::tr;
use smooth_platform::util::sha256;
use std::fs::{rename, File, OpenOptions};
use std::io::{Error, Read, Result};
use std::mem::offset_of;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{GENERIC_READ, HANDLE};
use windows::Win32::Storage::FileSystem::{FileRenameInfo, SetFileInformationByHandle, DELETE, FILE_RENAME_INFO, FILE_SHARE_READ};

/// A file that nobody else can write, rename or delete while this is there. It can be read and started.
#[derive(Debug)]
pub struct Held(File);
impl Held {
    fn open(path: &Path) -> Result<Held> {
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
    fn sum(&self) -> Result<String> {
        let mut bytes = vec![];
        (&self.0).read_to_end(&mut bytes)?;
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
    pub fn replace(self, exe: &Path, old: &Path) -> Result<()> {
        // Windows lets a program that is running be renamed, but not overwritten.
        rename(exe, old).and_then(|_| self.rename(exe).inspect_err(|_| drop(rename(old, exe))))
    }
}

/// The only way to a `Held`: what is on the disk has that sum before it is started, and cannot change afterwards.
pub fn tried(new: &Path, sum: &str, starts: impl FnOnce() -> bool) -> std::result::Result<Held, String> {
    let trouble = |e| format!("{} {e}", tr("Smooth cannot change its own file:"));
    let held = Held::open(new).map_err(trouble)?;
    if held.sum().map_err(trouble)? != sum {
        return Err(tr("What arrived is not what was published").into());
    }
    if !starts() {
        return Err(tr("The new version does not start on this computer").into());
    }
    Ok(held)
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
        let held = tried(&new, &sha256(b"new"), || write(&new, "another").is_err()).unwrap();
        assert!(write(&new, "another").is_err() && remove_file(&new).is_err() && rename(&new, dir.join("b.exe")).is_err());
        assert!(OpenOptions::new().write(true).open(&new).is_err());
        held.replace(&exe, &old).unwrap();
        assert_eq!((read_to_string(&exe).unwrap(), read_to_string(&old).unwrap(), new.exists()), ("new".into(), "running".into(), false));
        remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_file_swapped_in_before_it_is_held_never_starts() {
        let dir = folder("changed");
        let new = dir.join("a.new.exe");
        write(&new, "another").unwrap();
        let mut started = false;
        let refused = tried(&new, &sha256(b"new"), || {
            started = true;
            true
        });
        assert!(refused.is_err() && !started);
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
