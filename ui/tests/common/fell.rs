//! Where a test program fell: an access violation ends the program with nothing said, not even which
//! test it was in. A handler of its own writes the address, the module it is in and the way there to
//! the program's own error stream (the harness keeps a test's prints, and loses them with it).

use std::{ffi::c_void, io::Write};

#[repr(C)]
struct Record {
  code: u32,
  flags: u32,
  next: *mut Record,
  address: *mut c_void,
  count: u32,
  info: [usize; 15],
}

#[repr(C)]
struct Pointers {
  record: *mut Record,
  context: *mut c_void,
}

#[link(name = "kernel32")]
extern "system" {
  fn AddVectoredExceptionHandler(first: u32, handler: unsafe extern "system" fn(*mut Pointers) -> i32) -> *mut c_void;
  fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
  fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
}

const ACCESS_VIOLATION: u32 = 0xC000_0005;
/// By an address inside it, its count of users left as it is.
const FROM_ADDRESS: u32 = 4 | 2;

/// The module an address is in, and how far into it.
fn place(at: *const c_void) -> String {
  let mut m = std::ptr::null_mut();
  let mut name = [0u16; 512];
  // SAFETY: the module's handle and its name are written to variables of this function, the name in
  // no more than the room given; an address in no module is answered with 0.
  let n = unsafe {
    if GetModuleHandleExW(FROM_ADDRESS, at, &mut m) == 0 {
      return format!("{at:?}, in no module");
    }
    GetModuleFileNameW(m, name.as_mut_ptr(), name.len() as u32)
  };
  let name = String::from_utf16_lossy(&name[..n as usize]);
  format!("{}+{:#x}", name.rsplit('\\').next().unwrap_or_default(), at as usize - m as usize)
}

unsafe extern "system" fn handler(p: *mut Pointers) -> i32 {
  // SAFETY: the system hands the handler valid pointers for the time of the call.
  let r = unsafe { &*(*p).record };
  if r.code == ACCESS_VIOLATION {
    let how = match r.info[0] {
      0 => "read",
      1 => "written",
      _ => "run",
    };
    let thread = std::thread::current();
    let trace = std::backtrace::Backtrace::force_capture().to_string();
    // (the frames after the system's own dispatch of the exception, their names alone)
    let ours: Vec<&str> = trace.lines().map(str::trim).filter(|l| l.split_once(": ").is_some_and(|(n, _)| n.parse::<u32>().is_ok())).take(60).collect();
    let _ = writeln!(std::io::stderr(), "\naccess violation at {}: {:#x} {how}, in the test {:?}\n{}", place(r.address), r.info[1], thread.name().unwrap_or("?"), ours.join("\n"));
  }
  // (the search goes on: the program ends as it would)
  0
}

/// Say where the program falls, should it.
pub fn say() {
  // SAFETY: the handler has the system's signature, and is a function of the program: it is there as
  // long as the program is.
  unsafe {
    AddVectoredExceptionHandler(1, handler);
  }
}
