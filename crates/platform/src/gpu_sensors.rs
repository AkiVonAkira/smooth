//! What a graphics card says about itself, by the library its own driver brings. Only reads, and only while somebody looks,
//! because asking can wake a card that sleeps.
use std::ffi::{c_char, c_int, c_void};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::CoTaskMemAlloc;
use windows::Win32::System::LibraryLoader::*;

/// `None` for what the driver does not tell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sensors {
    /// Degrees Celsius.
    pub hottest: Option<u32>,
    pub memory_heat: Option<u32>,
    /// MHz.
    pub clock: Option<u32>,
    pub memory_clock: Option<u32>,
    /// Watts, and how many it may take.
    pub power: Option<u32>,
    pub power_limit: Option<u32>,
    /// Turns a minute, and percent.
    pub fan: Option<u32>,
    pub fan_part: Option<u32>,
    pub millivolts: Option<u32>,
}

pub enum Reader {
    Amd(Adl),
    Nvidia(Nvml),
    Silent,
}
impl Reader {
    pub fn new(vendor: u32, name: &str) -> Reader {
        match vendor {
            0x1002 => Adl::new(name).map(Reader::Amd),
            0x10DE => Nvml::new(name).map(Reader::Nvidia),
            _ => None,
        }
        .unwrap_or(Reader::Silent)
    }
    pub fn read(&self) -> Sensors {
        let mut s = Sensors::default();
        match self {
            Reader::Amd(d) => d.read(&mut s),
            Reader::Nvidia(d) => d.read(&mut s),
            Reader::Silent => {}
        }
        s
    }
}

/// A library that a driver has put into the folder of Windows; from nowhere else.
struct Library(HMODULE);
impl Library {
    fn new(name: PCWSTR) -> Option<Library> {
        unsafe { LoadLibraryExW(name, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok().map(Library)
    }
    /// `F` has to be what the function really is.
    unsafe fn get<F: Copy>(&self, name: PCSTR) -> Option<F> {
        const { assert!(size_of::<F>() == size_of::<FARPROC>()) };
        unsafe { GetProcAddress(self.0, name).map(|f| std::mem::transmute_copy(&f)) }
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        unsafe {
            let _ = FreeLibrary(self.0);
        }
    }
}

// AMD: the names and numbers are those of `adl_defines.h` and `adl_structures.h`.
const MOST: usize = 256;
#[repr(C)]
struct Log {
    size: c_int,
    all: [[c_int; 2]; MOST],
}
#[repr(C)]
struct AdapterInfo {
    size: c_int,
    index: c_int,
    udid: [c_char; 256],
    bus: c_int,
    device: c_int,
    function: c_int,
    vendor: c_int,
    name: [c_char; 256],
    display: [c_char; 256],
    present: c_int,
    exist: c_int,
    driver: [c_char; 256],
    driver_ext: [c_char; 256],
    pnp: [c_char; 256],
    os_index: c_int,
}
type AdlQuery = unsafe extern "C" fn(*mut c_void, c_int, *mut Log) -> c_int;
type AdlDestroy = unsafe extern "C" fn(*mut c_void) -> c_int;
pub struct Adl {
    context: *mut c_void,
    adapter: c_int,
    query: AdlQuery,
    destroy: AdlDestroy,
    // Last, so that it goes after all that came from it.
    _lib: Library,
}
unsafe extern "system" fn give(size: c_int) -> *mut c_void {
    unsafe { CoTaskMemAlloc(size.max(0) as usize) }
}
impl Adl {
    fn new(name: &str) -> Option<Adl> {
        type Create = unsafe extern "C" fn(unsafe extern "system" fn(c_int) -> *mut c_void, c_int, *mut *mut c_void) -> c_int;
        type Count = unsafe extern "C" fn(*mut c_void, *mut c_int) -> c_int;
        type Info = unsafe extern "C" fn(*mut c_void, *mut AdapterInfo, c_int) -> c_int;
        let lib = Library::new(w!("atiadlxx.dll"))?;
        unsafe {
            let create: Create = lib.get(s!("ADL2_Main_Control_Create"))?;
            let count: Count = lib.get(s!("ADL2_Adapter_NumberOfAdapters_Get"))?;
            let info: Info = lib.get(s!("ADL2_Adapter_AdapterInfo_Get"))?;
            let query: AdlQuery = lib.get(s!("ADL2_New_QueryPMLogData_Get"))?;
            let destroy: AdlDestroy = lib.get(s!("ADL2_Main_Control_Destroy"))?;
            let mut context = std::ptr::null_mut();
            if create(give, 1, &mut context) != 0 {
                return None;
            }
            let mut a = Adl { context, adapter: -1, query, destroy, _lib: lib };
            let mut n = 0;
            if count(context, &mut n) != 0 || !(1..=1024).contains(&n) {
                return None;
            }
            let mut all: Vec<AdapterInfo> = (0..n).map(|_| std::mem::zeroed()).collect();
            if info(context, all.as_mut_ptr(), size_of::<AdapterInfo>() as c_int * n) != 0 {
                return None;
            }
            // Every output of a card is an adapter here, and any of them speaks for it.
            let here: Vec<_> = all.iter().filter(|i| i.present != 0).collect();
            let named = here.iter().find(|i| plain(&text(&i.name)) == name);
            a.adapter = named.or(here.first().filter(|_| here.iter().all(|i| text(&i.name) == text(&here[0].name))))?.index;
            a.sensors()?;
            Some(a)
        }
    }
    fn sensors(&self) -> Option<Box<Log>> {
        let mut s = Box::new(Log { size: size_of::<Log>() as c_int, all: [[0; 2]; MOST] });
        (unsafe { (self.query)(self.context, self.adapter, &mut *s) } == 0).then_some(s)
    }
    fn read(&self, c: &mut Sensors) {
        let Some(s) = self.sensors() else { return };
        let of = |n: usize| (s.all[n][0] != 0).then_some(s.all[n][1]).and_then(|v| u32::try_from(v).ok());
        // Nothing real has none of these.
        let some = |n| of(n).filter(|v| *v > 0);
        (c.clock, c.memory_clock) = (some(1), some(2));
        (c.memory_heat, c.hottest) = (some(9), some(27));
        // A fan that stands still is worth knowing.
        (c.fan, c.fan_part) = (of(14), of(15));
        c.millivolts = some(21);
        // All of the card if it can tell, or else its chip.
        c.power = some(73).or(some(23));
    }
}
impl Drop for Adl {
    fn drop(&mut self) {
        unsafe {
            (self.destroy)(self.context);
        }
    }
}
fn text(s: &[c_char]) -> String {
    let b: Vec<u8> = s.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
    String::from_utf8_lossy(&b).trim().to_string()
}

// NVIDIA: as in `nvml.h`. Everything returns 0 when it went well.
type Device = *mut c_void;
type NvOne = unsafe extern "C" fn(Device, *mut u32) -> c_int;
type NvOf = unsafe extern "C" fn(Device, c_int, *mut u32) -> c_int;
pub struct Nvml {
    device: Device,
    clock: Option<NvOf>,
    power: Option<NvOne>,
    limit: Option<NvOne>,
    fan: Option<NvOne>,
    shutdown: unsafe extern "C" fn() -> c_int,
    _lib: Library,
}
impl Nvml {
    fn new(name: &str) -> Option<Nvml> {
        let lib = Library::new(w!("nvml.dll"))?;
        unsafe {
            let init: unsafe extern "C" fn() -> c_int = lib.get(s!("nvmlInit_v2"))?;
            let shutdown = lib.get(s!("nvmlShutdown"))?;
            let count: unsafe extern "C" fn(*mut u32) -> c_int = lib.get(s!("nvmlDeviceGetCount_v2"))?;
            let handle: unsafe extern "C" fn(u32, *mut Device) -> c_int = lib.get(s!("nvmlDeviceGetHandleByIndex_v2"))?;
            let called: unsafe extern "C" fn(Device, *mut c_char, u32) -> c_int = lib.get(s!("nvmlDeviceGetName"))?;
            if init() != 0 {
                return None;
            }
            let mut v = Nvml {
                device: std::ptr::null_mut(),
                clock: lib.get(s!("nvmlDeviceGetClockInfo")),
                power: lib.get(s!("nvmlDeviceGetPowerUsage")),
                limit: lib.get(s!("nvmlDeviceGetEnforcedPowerLimit")),
                fan: lib.get(s!("nvmlDeviceGetFanSpeed")),
                shutdown,
                _lib: lib,
            };
            let mut n = 0;
            if count(&mut n) != 0 {
                return None;
            }
            let mut all = vec![];
            for i in 0..n.min(64) {
                let (mut d, mut s) = (std::ptr::null_mut(), [0; 96]);
                if handle(i, &mut d) == 0 && called(d, s.as_mut_ptr(), s.len() as u32) == 0 {
                    all.push((d, text(&s)));
                }
            }
            v.device = all.iter().find(|x| plain(&x.1) == name).or(all.first().filter(|_| all.len() == 1))?.0;
            Some(v)
        }
    }
    fn read(&self, c: &mut Sensors) {
        let one = |f: Option<NvOne>| {
            let mut v = 0;
            f.filter(|f| unsafe { f(self.device, &mut v) } == 0).map(|_| v)
        };
        let of = |f: Option<NvOf>, what: c_int| {
            let mut v = 0;
            f.filter(|f| unsafe { f(self.device, what, &mut v) } == 0).map(|_| v)
        };
        (c.clock, c.memory_clock) = (of(self.clock, 0), of(self.clock, 2));
        // It counts in thousandths.
        (c.power, c.power_limit) = (one(self.power).map(|v| (v + 500) / 1000), one(self.limit).map(|v| (v + 500) / 1000));
        c.fan_part = one(self.fan);
    }
}
impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe {
            (self.shutdown)();
        }
    }
}

/// As the panel names the card.
pub fn plain(name: &str) -> String {
    name.replace("(R)", "").replace("(TM)", "").trim().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_shapes_are_those_of_the_drivers() {
        assert_eq!(size_of::<Log>(), 4 + 256 * 8);
        assert_eq!(size_of::<AdapterInfo>(), 9 * 4 + 6 * 256);
        assert_eq!(text(&[b'A' as c_char, b'b' as c_char, b' ' as c_char, 0, 7]), "Ab");
        assert_eq!(plain("NVIDIA(R) Card(TM) "), "NVIDIA Card");
    }
}
