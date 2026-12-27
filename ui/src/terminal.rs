//! Where the program's words go (ui/spec.html, frame.no-console). It is a window and has no console, so that started from Explorer
//! its window comes alone. A script that gave it a pipe or a file has its words there; else the terminal it was started from has them,
//! where there is one. What ends the program says why, and where nobody would read that, in a box of Windows' own: there may be no
//! window to say it in, nor a graphics card to draw one.
//!
//! It is attached to a terminal for a line at a time and never for longer: a program that stays attached is ended by Ctrl+C pressed
//! for another one there, and with the terminal as that is closed.

use std::{
  io::Write,
  panic::PanicHookInfo,
  ptr::{null, null_mut},
  sync::{
    atomic::{AtomicBool, Ordering},
    Mutex, OnceLock, PoisonError,
  },
};

use windows_sys::Win32::{
  Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM},
  Storage::FileSystem::{CreateFileW, GetFileType, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_CHAR, FILE_TYPE_DISK, FILE_TYPE_PIPE, OPEN_EXISTING},
  System::Console::{
    AttachConsole, FreeConsole, GetConsoleMode, GetConsoleScreenBufferInfo, GetStdHandle, SetStdHandle, WriteConsoleW, ATTACH_PARENT_PROCESS, CONSOLE_SCREEN_BUFFER_INFO,
    STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
  },
  System::Threading::GetCurrentThreadId,
  UI::WindowsAndMessaging::{EnumThreadWindows, MessageBoxW, ShowWindow, MB_ICONERROR, MB_OK, MB_SETFOREGROUND, SW_HIDE},
};

/// The program's two streams: what it was asked for, and what it says beside that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
  Out,
  Err,
}

/// What a stream was given as the program was started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Given {
  /// a pipe or a file: a script has what is written there
  Read,
  /// a device that takes letters, by its handle's number: a terminal's, or the one that throws them away
  Device(isize),
  Nothing,
}

/// What the two were given, looked at once: Windows puts numbers of its own there as the program is attached to a terminal, and one it
/// has closed since may be a file's by the time it is asked for again.
static GIVEN: OnceLock<[Given; 2]> = OnceLock::new();

fn given(s: Stream) -> Given {
  GIVEN.get_or_init(|| {
    [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE].map(|which| {
      // SAFETY: a number is asked for, and what kind of handle that is; one that is none is said to be none
      let (handle, kind) = unsafe {
        let h = GetStdHandle(which);
        (h, if h.is_null() || h == INVALID_HANDLE_VALUE { 0 } else { GetFileType(h) })
      };
      match kind {
        FILE_TYPE_PIPE | FILE_TYPE_DISK => Given::Read,
        FILE_TYPE_CHAR => Given::Device(handle as isize),
        _ => Given::Nothing,
      }
    })
  })[s as usize]
}

/// The first thing the program does: looks at what its streams were given, and has a panic told as the rest of its words is.
pub fn begin() {
  put_back();
  let theirs = std::panic::take_hook();
  std::panic::set_hook(Box::new(move |p| {
    keep(told(p));
    if given(Stream::Err) == Given::Read {
      theirs(p); // (with the way to it, where that is asked for)
    } else {
      let of = std::thread::current();
      line(Stream::Err, &format!("ghl-ui: the thread {} panicked: {}", of.name().unwrap_or("without a name"), told(p)));
    }
  }));
}

/// The streams' handles as they were given: none where they were given nothing, so that nobody writes to a number that is no longer theirs.
fn put_back() {
  for (which, s) in [(STD_OUTPUT_HANDLE, Stream::Out), (STD_ERROR_HANDLE, Stream::Err)] {
    let handle = match given(s) {
      Given::Read => continue,
      Given::Device(h) => h as HANDLE,
      Given::Nothing => null_mut(),
    };
    // SAFETY: the number the stream was given, or none
    unsafe { SetStdHandle(which, handle) };
  }
}

/// What the last panic of any thread said, but for those that followed from it.
static FAULT: Mutex<Option<String>> = Mutex::new(None);

/// A thread that panics leaves the lock it held poisoned, and each that takes it next panics over that: the first of them is why.
fn keep(fault: String) {
  let mut kept = FAULT.lock().unwrap_or_else(PoisonError::into_inner);
  if kept.is_none() || !fault.contains("PoisonError") {
    *kept = Some(fault);
  }
}

fn told(p: &PanicHookInfo) -> String {
  let what = p.payload_as_str().unwrap_or("it did not say why");
  p.location().map_or_else(|| what.to_string(), |l| format!("{what} ({}:{})", l.file(), l.line()))
}

/// Why the program panicked, and where.
pub fn fault() -> Option<String> {
  FAULT.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// A line of `words` on a stream. Whether whoever started the program has it.
pub fn line(to: Stream, words: &str) -> bool {
  let device = match given(to) {
    Given::Read => {
      // (a script that has gone and closed its end does not end the program)
      let _ = match to {
        Stream::Out => writeln!(std::io::stdout(), "{words}"),
        Stream::Err => writeln!(std::io::stderr(), "{words}"),
      };
      return true;
    }
    Given::Device(h) => Some(h),
    Given::Nothing => None,
  };
  static ONE: Mutex<()> = Mutex::new(());
  let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
  // SAFETY: what is pointed to lives through each call, and what a call hands back is used only where it says that it is something
  unsafe {
    if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
      // (no terminal: a device that was given is the one that throws words away, by whoever chose it)
      return device.is_some();
    }
    // (and so is one that is not the terminal's)
    let thrown_away = device.is_some_and(|h| GetConsoleMode(h as HANDLE, &mut 0) == 0);
    if !thrown_away {
      let name: Vec<u16> = "CONOUT$\0".encode_utf16().collect();
      let out = CreateFileW(name.as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
      if out != INVALID_HANDLE_VALUE {
        // (the shell has not waited for a window: its prompt stands there, and the line begins under that)
        let mut at: CONSOLE_SCREEN_BUFFER_INFO = std::mem::zeroed();
        let begun = GetConsoleScreenBufferInfo(out, &mut at) != 0 && at.dwCursorPosition.X > 0;
        let text: Vec<u16> = format!("{}{words}\r\n", if begun { "\r\n" } else { "" }).encode_utf16().collect();
        WriteConsoleW(out, text.as_ptr(), text.len() as u32, null_mut(), null());
        CloseHandle(out);
      }
    }
    FreeConsole();
  }
  put_back();
  true
}

/// Nobody sits before the program: Windows started it as its screensaver, or for a picture of that in its settings.
static UNSEEN: AtomicBool = AtomicBool::new(false);

/// No box of the program's from now on: it would wait on a screen that nobody is at.
pub fn unseen() {
  UNSEEN.store(true, Ordering::Relaxed);
}

/// What ends the program: `words` on standard error; and where nobody has them, `why` in a box, for whoever sees the window go or never
/// come, with the fault that `of` the program itself it was, if it was one. The box waits to be closed. (On the thread the windows are of.)
pub fn ends(words: &str, why: &str, of: Option<String>) {
  if line(Stream::Err, &format!("ghl-ui: {words}")) || UNSEEN.load(Ordering::Relaxed) {
    return;
  }
  let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
  let text = wide(&of.map_or_else(|| why.to_string(), |f| format!("{why}\n\n{f}")));
  // SAFETY: both texts end with a zero and live through the call; the windows are this thread's
  unsafe {
    // (one that no longer changes is not left standing beside it)
    EnumThreadWindows(GetCurrentThreadId(), Some(hide), 0);
    MessageBoxW(null_mut(), text.as_ptr(), wide("GHL").as_ptr(), MB_OK | MB_ICONERROR | MB_SETFOREGROUND);
  }
}

unsafe extern "system" fn hide(window: HWND, _: LPARAM) -> windows_sys::core::BOOL {
  // SAFETY: a window Windows has just named
  unsafe { ShowWindow(window, SW_HIDE) };
  1
}

/// A line on standard error, as `eprintln!` writes one.
macro_rules! say {
  ($($t:tt)*) => {{
    $crate::terminal::line($crate::terminal::Stream::Err, &format!($($t)*));
  }};
}

/// A line of what the program was asked for, on standard output.
macro_rules! answer {
  ($($t:tt)*) => {{
    $crate::terminal::line($crate::terminal::Stream::Out, &format!($($t)*));
  }};
}
