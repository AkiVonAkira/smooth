//! How the bar is there right after signing in. Windows starts the programs of the registry key `Run` one after
//! another, and waits in between: with a dozen of them the bar came two minutes late. A task has no queue.

const COMMAND: [&str; 2] = ["<Command>", "</Command>"];
const SIGNS: [(&str, &str); 5] = [("&", "&amp;"), ("<", "&lt;"), (">", "&gt;"), ("\"", "&quot;"), ("'", "&apos;")];

fn plain(s: &str) -> String {
    SIGNS.iter().fold(s.to_string(), |s, (a, b)| s.replace(a, b))
}
/// The task that starts `exe` when `user` signs in, as Windows writes it down.
pub fn task(user: &str, exe: &str) -> String {
    let (user, exe, [open, close]) = (plain(user), plain(exe), COMMAND);
    // Without a priority it would be 7: slower than other programs, also at reading from the disk.
    format!(
        r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Starts Smooth right after signing in. The switch is in its settings.</Description></RegistrationInfo>
<Triggers><LogonTrigger><UserId>{user}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>4</Priority></Settings>
<Actions Context="Author"><Exec>{open}{exe}{close}</Exec></Actions>
</Task>"#
    )
}
/// The program a task starts.
pub fn command(task: &str) -> Option<String> {
    let text = task.split_once(COMMAND[0])?.1.split_once(COMMAND[1])?.0.trim().trim_matches('"');
    Some(SIGNS.iter().rev().fold(text.to_string(), |s, (a, b)| s.replace(b, a)))
}

/// A program that is to start with Windows, and whether it is still there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry<'a> {
    pub exe: &'a str,
    pub there: bool,
}
/// What has to change so that one thing starts the bar, and it is a task.
#[derive(Debug, PartialEq)]
pub enum Mend {
    Nothing,
    /// Have a task start this one, and take the entry in `Run` away: a second start would open the settings.
    Task(String),
    /// Switched off in the Task Manager and pointing nowhere. It stays off, but with the right path.
    Run,
}
/// `run`: the entry in `Run`, and whether the Task Manager leaves it on. `own`: this copy. Another one that is still
/// there was chosen, and stays.
pub fn mend(task: Option<Entry>, run: Option<(Entry, bool)>, own: &str) -> Mend {
    let alive = |e: Entry| if e.there { e.exe.to_string() } else { own.to_string() };
    match (task, run) {
        (Some(t), None) if t.there => Mend::Nothing,
        (Some(t), _) => Mend::Task(alive(t)),
        (None, Some((r, true))) => Mend::Task(alive(r)),
        (None, Some((r, false))) if !r.there => Mend::Run,
        (None, _) => Mend::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OWN: &str = r"C:\New\smooth.exe";
    fn at(exe: &str, there: bool) -> Entry<'_> {
        Entry { exe, there }
    }

    #[test]
    fn a_task_says_which_program_it_starts() {
        for exe in [OWN, r"C:\Users\O'Neil & <Co>\smooth.exe", r"C:\a &amp; b\smooth.exe"] {
            assert_eq!(command(&task(r"PC\Ann & Bob", exe)).as_deref(), Some(exe));
        }
        assert!(task(r"PC\Ann & Bob", OWN).matches(r"<UserId>PC\Ann &amp; Bob</UserId>").count() == 2);
        assert_eq!(command(r#"<Exec><Command>"C:\x.exe"</Command></Exec>"#).as_deref(), Some(r"C:\x.exe"));
        assert_eq!(command("<Task></Task>"), None);
    }
    #[test]
    fn one_task_takes_over_from_the_queue_of_windows() {
        let old = r"C:\Old\smooth.exe";
        assert_eq!(mend(None, Some((at(old, true), true)), OWN), Mend::Task(old.into()), "the copy that was chosen");
        assert_eq!(mend(None, Some((at(old, false), true)), OWN), Mend::Task(OWN.into()));
        assert_eq!(mend(Some(at(old, true)), Some((at(old, true), true)), OWN), Mend::Task(old.into()), "never both");
        assert_eq!(mend(Some(at(old, false)), None, OWN), Mend::Task(OWN.into()));
        assert_eq!(mend(Some(at(old, true)), None, OWN), Mend::Nothing);
    }
    #[test]
    fn what_was_switched_off_stays_off() {
        assert_eq!(mend(None, None, OWN), Mend::Nothing);
        assert_eq!(mend(None, Some((at(OWN, true), false)), OWN), Mend::Nothing);
        assert_eq!(mend(None, Some((at(OWN, false), false)), OWN), Mend::Run);
    }
}
