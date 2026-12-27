//! The program itself as a person or Windows starts it, with its windows on a desktop that nobody sees: where they are, what ends them, and what is
//! left behind (ui/spec.html, Fullscreen and screensaver; Starting it). A window is there what it is on a person's desktop, but for the keys and the
//! pointer, which go to none of its windows: they are told it by messages, as Windows tells them.

use std::{
  os::windows::ffi::OsStrExt,
  path::PathBuf,
  ptr::{null, null_mut},
  time::{Duration, Instant},
};

use ghl_ui::{
  keep::{self, Places},
  settings::Settings,
};
use windows_sys::{
  core::BOOL,
  Win32::{
    Foundation::{CloseHandle, GENERIC_ALL, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_OBJECT_0, WPARAM},
    Graphics::Gdi::{ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST},
    System::{
      StationsAndDesktops::{CloseDesktop, CreateDesktopW, EnumDesktopWindows, SetThreadDesktop, HDESK},
      Threading::{CreateProcessW, GetExitCodeProcess, TerminateProcess, WaitForSingleObject, CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION, STARTUPINFOW},
    },
    UI::{
      HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2},
      Input::KeyboardAndMouse::{MapVirtualKeyW, MAPVK_VK_TO_VSC, VIRTUAL_KEY, VK_DELETE, VK_RETURN, VK_SPACE, VK_TAB},
      WindowsAndMessaging::{
        AdjustWindowRect, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumChildWindows, GetClassNameW, GetClientRect, GetWindow, GetWindowLongW, GetWindowRect, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible, IsZoomed, PeekMessageW, PostMessageW, RegisterClassW, SetWindowPos, ShowWindow, GWL_EXSTYLE, GW_OWNER, MSG, PM_REMOVE, SWP_NOACTIVATE, SWP_NOZORDER,
        SW_MINIMIZE, SW_RESTORE, SW_SHOWMAXIMIZED, WM_CLOSE, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WNDCLASSW, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
      },
    },
  },
};

use crate::common::{nobodys, GHL_UI};

fn wide(t: &str) -> Vec<u16> {
  t.encode_utf16().chain([0]).collect()
}

/// A desktop of the test's own, and the folders the program has there in the place of a person's: empty at first.
struct Unseen {
  desk: HDESK,
  name: Vec<u16>,
  mine: PathBuf,
}

/// `test` on a thread of its own, whose windows are on such a desktop.
fn unseen(name: &str, test: impl FnOnce(&Unseen) + Send + 'static) {
  let name = wide(&format!("ghl-ui-tests-{}-{name}", std::process::id()));
  let t = std::thread::spawn(move || {
    // SAFETY: the name ends with a zero; the thread has no window yet, so that it may go to another desktop
    let desk = unsafe { CreateDesktopW(name.as_ptr(), null(), null(), 0, GENERIC_ALL, null()) };
    // SAFETY: as above
    assert!(!desk.is_null() && unsafe { SetThreadDesktop(desk) } != 0, "a desktop of the test's own");
    // (it counts the display's own pixels, as the program does, whatever scale Windows has)
    // SAFETY: it takes one of its own numbers, and is of this thread alone
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let mine = nobodys();
    let _ = std::fs::remove_dir_all(mine.join("ghl"));
    test(&Unseen { desk, name, mine });
    desk as isize
  });
  match t.join() {
    // SAFETY: no thread is on it any more
    Ok(desk) => drop(unsafe { CloseDesktop(desk as HDESK) }),
    Err(e) => std::panic::resume_unwind(e),
  }
}

/// A start of the program there, ended with the test if it does not end before.
struct Started<'a> {
  on: &'a Unseen,
  process: HANDLE,
  id: u32,
}

impl Unseen {
  fn start(&self, words: &str) -> Started<'_> {
    let (mut line, mut desk) = (wide(&format!("\"{GHL_UI}\" {words}")), self.name.clone());
    let mut env: Vec<u16> = Vec::new();
    for (name, value) in std::env::vars_os() {
      // (its own cache of compiled kernels as well: what it keeps of a run is not the test's to add to a person's)
      let value = if ["APPDATA", "LOCALAPPDATA"].iter().any(|n| name.eq_ignore_ascii_case(n)) { self.mine.clone().into() } else { value };
      env.extend(name.encode_wide().chain([u16::from(b'=')]).chain(value.encode_wide()).chain([0]));
    }
    env.push(0);
    // SAFETY: two structs of numbers and pointers, for which zero is nothing
    let (mut how, mut is): (STARTUPINFOW, PROCESS_INFORMATION) = unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
    (how.cb, how.lpDesktop) = (size_of::<STARTUPINFOW>() as u32, desk.as_mut_ptr());
    // SAFETY: the texts end with a zero, the environment with two, and all of them live through the call
    let made = unsafe { CreateProcessW(null(), line.as_mut_ptr(), null(), null(), 0, CREATE_UNICODE_ENVIRONMENT, env.as_ptr().cast(), null(), &how, &mut is) };
    assert!(made != 0, "the program starts: {}", std::io::Error::last_os_error());
    // SAFETY: a handle this has no use for
    unsafe { CloseHandle(is.hThread) };
    Started { on: self, process: is.hProcess, id: is.dwProcessId }
  }

  /// What the program has written of a person's.
  fn kept(&self) -> Vec<String> {
    let of = |d: std::fs::ReadDir| d.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).filter(|f| f.ends_with(".toml")).collect();
    std::fs::read_dir(self.mine.join("ghl")).map(of).unwrap_or_default()
  }

  /// A window of the test's with so large an inside, in the middle of the display: what Windows' settings are to the program.
  fn stand_in(&self, w: i32, h: i32) -> HWND {
    unsafe extern "system" fn answers(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
      // SAFETY: what Windows gave, handed on to Windows
      unsafe { DefWindowProcW(h, m, a, b) }
    }
    let class = wide("ghl-ui-tests stand-in");
    let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
    // SAFETY: the texts end with a zero and live through the calls; the class is this program's, and making it twice is refused with no harm
    let made = unsafe {
      RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(answers), lpszClassName: class.as_ptr(), ..std::mem::zeroed() });
      AdjustWindowRect(&mut r, WS_OVERLAPPEDWINDOW, 0);
      CreateWindowExW(0, class.as_ptr(), class.as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, r.right - r.left, r.bottom - r.top, null_mut(), null_mut(), null_mut(), null())
    };
    assert!(!made.is_null(), "a window of the test's own");
    let (d, s) = (display(made), rect(made));
    place(made, ((d.0 + d.2 / 2) - s.2 / 2, (d.1 + d.3 / 2) - s.3 / 2, s.2, s.3));
    made
  }
}

impl Started<'_> {
  /// For so long the test's own windows go on answering: the code the program ended with in that time.
  fn over_in(&self, limit: Duration) -> Option<u32> {
    let t = Instant::now();
    loop {
      // SAFETY: a message for a window of this thread, given to it; a process this started, watched and asked
      unsafe {
        let mut m: MSG = std::mem::zeroed();
        while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
          DispatchMessageW(&m);
        }
        if WaitForSingleObject(self.process, 5) == WAIT_OBJECT_0 {
          let mut code = 0;
          GetExitCodeProcess(self.process, &mut code);
          return Some(code);
        }
      }
      if t.elapsed() > limit {
        return None;
      }
    }
  }

  fn goes_on(&self, ms: u64, what: &str) {
    assert_eq!(self.over_in(Duration::from_millis(ms)), None, "{what}");
  }

  fn ends(&self, what: &str) {
    assert_eq!(self.over_in(Duration::from_secs(20)), Some(0), "{what}");
  }

  /// What is found of it, once it is there.
  fn once<T>(&self, what: &str, find: impl Fn() -> Option<T>) -> T {
    let t = Instant::now();
    loop {
      if let Some(x) = find() {
        return x;
      }
      assert_eq!(self.over_in(Duration::from_millis(10)), None, "it ended, and there was never {what}");
      assert!(t.elapsed() < Duration::from_secs(60), "there never was {what}");
    }
  }

  /// Its windows that are to be seen, but for winit's own of 16 pixels, with nothing in it.
  fn windows(&self) -> Vec<HWND> {
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: `each` puts the windows into the list, which lives through the call
    unsafe { EnumDesktopWindows(self.on.desk, Some(each), &raw mut all as LPARAM) };
    all.retain(|&h| {
      let mut of = 0;
      // SAFETY: both are asked of a window; the number is filled by the call
      let seen = unsafe { GetWindowThreadProcessId(h, &mut of) != 0 && IsWindowVisible(h) != 0 };
      seen && of == self.id && said(h, GetClassNameW) != "Winit Thread Event Target"
    });
    all
  }

  fn window(&self, title: &str) -> HWND {
    self.once(&format!("a window {title:?}"), || self.windows().into_iter().find(|&h| said(h, GetWindowTextW) == title))
  }
}

impl Drop for Started<'_> {
  fn drop(&mut self) {
    // SAFETY: a process this started; one that is over is not ended again
    unsafe {
      TerminateProcess(self.process, 99);
      CloseHandle(self.process);
    }
  }
}

unsafe extern "system" fn each(h: HWND, to: LPARAM) -> BOOL {
  // SAFETY: `to` is the list that who asks for the windows gave, and it lives as long as they are told
  unsafe { (*(to as *mut Vec<HWND>)).push(h) };
  1
}

/// The words `ask` gives of a window.
fn said(h: HWND, ask: unsafe extern "system" fn(HWND, *mut u16, i32) -> i32) -> String {
  let mut b = [0u16; 128];
  // SAFETY: it fills the room it is given, whose length it is told
  let n = unsafe { ask(h, b.as_mut_ptr(), b.len() as i32) };
  String::from_utf16_lossy(&b[..n as usize])
}

/// Where a window is, and how large: x, y, wide, high.
fn rect(h: HWND) -> (i32, i32, i32, i32) {
  let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
  // SAFETY: it fills the rectangle it is given
  unsafe { GetWindowRect(h, &mut r) };
  (r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// The same of the inside of one.
fn inside(h: HWND) -> (i32, i32, i32, i32) {
  let (mut r, mut p) = (RECT { left: 0, top: 0, right: 0, bottom: 0 }, POINT { x: 0, y: 0 });
  // SAFETY: each fills what it is given
  unsafe {
    GetClientRect(h, &mut r);
    ClientToScreen(h, &mut p);
  }
  (p.x, p.y, r.right, r.bottom)
}

/// The same of the display a window is on.
fn display(h: HWND) -> (i32, i32, i32, i32) {
  // SAFETY: a struct of numbers, which says its size and is filled by the call
  let r = unsafe {
    let mut m: MONITORINFO = std::mem::zeroed();
    m.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
    m.rcMonitor
  };
  (r.left, r.top, r.right - r.left, r.bottom - r.top)
}

fn place(h: HWND, (x, y, w, hh): (i32, i32, i32, i32)) {
  // SAFETY: a window is asked to be there
  unsafe { SetWindowPos(h, null_mut(), x, y, w, hh, SWP_NOZORDER | SWP_NOACTIVATE) };
}

fn show(h: HWND, how: i32) {
  // SAFETY: a window is asked to be so
  unsafe { ShowWindow(h, how) };
}

fn zoomed(h: HWND) -> bool {
  // SAFETY: a window is asked
  unsafe { IsZoomed(h) != 0 }
}

/// A message to a window, as Windows would give it.
fn tell(h: HWND, m: u32, a: usize, b: u32) {
  // SAFETY: two numbers, for a window that may be gone
  unsafe { PostMessageW(h, m, a, b as i32 as LPARAM) };
}

fn key(h: HWND, k: VIRTUAL_KEY, down: bool) {
  // SAFETY: a number for a number
  let scan = unsafe { MapVirtualKeyW(k.into(), MAPVK_VK_TO_VSC) };
  // (once; its place on the keyboard; one of the keys that came later; and that it was down before and is let go of)
  let of = 1 | scan << 16 | u32::from(k == VK_DELETE) << 24 | if down { 0 } else { 0b11 << 30 };
  tell(h, if down { WM_KEYDOWN } else { WM_KEYUP }, k.into(), of);
}

fn pointer(h: HWND, m: u32, x: u32, y: u32) {
  tell(h, m, usize::from(m == WM_LBUTTONDOWN), y << 16 | x);
}

/// spec: full.scr
#[test]
fn started_by_windows_it_covers_the_display_until_the_first_input() {
  unseen("runs", |on| {
    for how in ["a key", "the pointer"] {
      let p = on.start("/s");
      let h = p.window("GHL");
      p.goes_on(2000, "it plays, on a desktop to which no keys go as well: that is where one that asks for a password plays");
      assert_eq!(rect(h), display(h));
      // SAFETY: a window is asked for its style
      assert!(unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST != 0, "over all others");
      assert_eq!(p.windows(), [h], "and nothing over it, nor a mark of how words are typed");
      key(h, VK_SPACE, false);
      pointer(h, WM_LBUTTONUP, 400, 300);
      pointer(h, WM_MOUSEMOVE, 400, 300);
      pointer(h, WM_MOUSEMOVE, 403, 302);
      p.goes_on(700, "what started it is let go of, and a table shakes");
      match how {
        "a key" => key(h, VK_SPACE, true),
        _ => pointer(h, WM_MOUSEMOVE, 440, 320),
      }
      p.ends(how);
    }
    assert!(on.kept().is_empty(), "{:?}", on.kept());
  });
}

/// spec: full.scr
#[test]
fn in_the_little_window_of_windows_settings_it_is_a_picture_and_goes_with_it() {
  unseen("preview", |on| {
    let little = on.stand_in(152, 112);
    let p = on.start(&format!("/p {}", little as usize));
    let h = p.once("a window in the little one", || {
      let mut all: Vec<HWND> = Vec::new();
      // SAFETY: `each` puts the windows into the list, which lives through the call
      unsafe { EnumChildWindows(little, Some(each), &raw mut all as LPARAM) };
      // SAFETY: a window is asked
      all.into_iter().find(|&h| unsafe { IsWindowVisible(h) } != 0)
    });
    p.goes_on(1500, "it plays");
    assert_eq!(rect(h), inside(little), "all of it");
    assert!(p.windows().is_empty(), "and none is of its own on the desktop");
    key(h, VK_SPACE, true);
    pointer(h, WM_LBUTTONDOWN, 20, 20);
    pointer(h, WM_MOUSEMOVE, 90, 90);
    p.goes_on(700, "it hears nothing");
    // SAFETY: a window of this thread's
    unsafe { DestroyWindow(little) };
    p.ends("the little window went");
    assert!(on.kept().is_empty(), "{:?}", on.kept());
  });
}

/// spec: full.scr
#[test]
fn asked_for_its_settings_it_stands_over_the_window_that_asks_and_ok_keeps_the_playlist_alone() {
  unseen("settings", |on| {
    let asks = on.stand_in(640, 420);
    let p = on.start(&format!("/c:{}", asks as usize));
    let h = p.window("GHL screensaver");
    p.goes_on(700, "it waits");
    let middle = |(x, y, w, hh): (i32, i32, i32, i32)| (x + w / 2, y + hh / 2);
    let ((x, y), (x0, y0)) = (middle(rect(h)), middle(rect(asks)));
    assert!((x - x0).abs() <= 1 && (y - y0).abs() <= 1, "in the middle of the one that asks: {:?} over {:?}", rect(h), rect(asks));
    // SAFETY: a window is asked for the one in front of which it stays
    assert_eq!(unsafe { GetWindow(h, GW_OWNER) }, asks);
    // the first entry taken out, and to OK
    for (k, what) in [(VK_DELETE, "Delete"), (VK_TAB, "Tab"), (VK_TAB, "Tab")] {
      key(h, k, true);
      key(h, k, false);
      p.goes_on(300, what);
    }
    key(h, VK_RETURN, true);
    p.ends("OK");
    let s = keep::read(&Places::within(&on.mine.join("ghl"))).settings;
    let shipped = Settings::default();
    assert_eq!(s.screen.playlist, shipped.screen.entries()[1..], "the list without its first");
    assert_eq!(Settings { screen: shipped.screen.clone(), ..s }, shipped, "and nothing else of the settings");
    // SAFETY: a window of this thread's
    unsafe { DestroyWindow(asks) };
  });
}

/// spec: own.resume
#[test]
fn the_window_is_where_it_was_left_and_as_large() {
  unseen("place", |on| {
    let left = |p: &Started, h: HWND| {
      p.goes_on(500, "it is there");
      tell(h, WM_CLOSE, 0, 0);
      p.ends("closed");
    };
    let p = on.start("");
    let h = p.window("GHL");
    assert!(zoomed(h), "as large as the display at the first start");
    let d = display(h);
    let at = (d.0 + d.2 / 10, d.1 + d.3 / 9, d.2 * 6 / 10, d.3 * 6 / 10);
    show(h, SW_RESTORE);
    place(h, at);
    left(&p, h);
    // put there; then as large as the display; then of the size before, and away in the taskbar as it is closed
    let p = on.start("");
    let h = p.window("GHL");
    assert_eq!((rect(h), zoomed(h)), (at, false));
    show(h, SW_SHOWMAXIMIZED);
    left(&p, h);
    let p = on.start("");
    let h = p.window("GHL");
    assert!(zoomed(h));
    show(h, SW_RESTORE);
    p.goes_on(300, "it is there");
    assert_eq!(rect(h), at, "it goes back to the size it had");
    show(h, SW_MINIMIZE);
    left(&p, h);
    let p = on.start("");
    let h = p.window("GHL");
    assert_eq!((rect(h), zoomed(h)), (at, false), "not the place of its icon");
    left(&p, h);
    // what the command line says of it is of that run alone
    let p = on.start("--size 900x600");
    let h = p.window("GHL");
    assert_eq!((rect(h).2, rect(h).3), (900, 600));
    left(&p, h);
    let p = on.start("");
    let h = p.window("GHL");
    assert_eq!(rect(h), at);
    left(&p, h);
  });
}
