//! What the task manager asks of Windows: every process with what it takes, what can be done to it, and what starts with
//! Windows.
use crate::stats::{Ask, Sampler, Stats};
use smooth_core::taskmgr::{App, Proc, Startup};

/// Reads all processes again and again. Keeps what never changes about each, so that a reading costs little.
#[derive(Default)]
pub struct Reader {
    sampler: Sampler,
}
impl Reader {
    /// The machine, and every app with its processes. The graphics card is always asked: it tells what each process takes.
    pub fn read(&mut self, ask: &Ask) -> (Stats, Vec<App>) {
        let _ = (ask, &mut self.sampler);
        todo!()
    }
    /// Only the processes, as they are now.
    pub fn procs(&mut self) -> Vec<Proc> {
        todo!()
    }
}

/// What went wrong, said so that the window can show it.
pub type Done = Result<(), String>;

/// Ends one process, if it is still the very one.
pub fn end(p: &Proc) -> Done {
    let _ = p;
    todo!()
}
/// Ends an app and every process that works for it.
pub fn end_app(a: &App) -> Done {
    let _ = a;
    todo!()
}
/// Switches the efficiency mode of these processes on or off.
pub fn efficiency(procs: &[Proc], on: bool) -> Done {
    let _ = (procs, on);
    todo!()
}
/// Shows the file in its folder.
pub fn show_file(exe: &str) -> Done {
    let _ = exe;
    todo!()
}
/// Opens the box of Windows that starts something by its name.
pub fn run_box() -> Done {
    todo!()
}

/// Everything that starts when the user signs in, the switched off ones too.
pub fn startup() -> Vec<Startup> {
    todo!()
}
/// Switches an entry on or off, as Task Manager does. Nothing is ever deleted.
pub fn switch(s: &Startup, on: bool) -> Done {
    let _ = (s, on);
    todo!()
}

/// What the processor is called, and how many logical processors there are.
pub fn processor() -> (String, usize) {
    todo!()
}
/// The clock of the processor now, in GHz.
pub fn clock() -> f32 {
    todo!()
}
