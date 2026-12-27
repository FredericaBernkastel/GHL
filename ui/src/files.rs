//! The disk: the only module that names it (ui/spec.html, The machine under it). Bytes in and
//! out, folders listed, paths completed; what the bytes mean is the caller's.

use std::path::{Path, PathBuf};

/// A file or folder of a listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
  pub path: PathBuf,
  pub name: String,
  pub dir: bool,
  pub size: u64,
  /// seconds since 1970, 0 where the disk does not say
  pub modified: u64,
}

pub fn read(path: &Path) -> Result<Vec<u8>, String> {
  std::fs::read(path).map_err(|e| why(&e))
}

/// Read `path` in parts, telling `progress` the bytes read so far and stopping where `stop`
/// says so.
pub fn read_with(path: &Path, progress: &dyn Fn(u64, u64), stop: &dyn Fn() -> bool) -> Result<Vec<u8>, String> {
  use std::io::Read;
  let mut f = std::fs::File::open(path).map_err(|e| why(&e))?;
  let total = f.metadata().map(|m| m.len()).unwrap_or(0);
  let mut out = Vec::with_capacity(total as usize);
  let mut buf = vec![0u8; 1 << 20];
  loop {
    if stop() {
      return Err("stopped".into());
    }
    let n = f.read(&mut buf).map_err(|e| why(&e))?;
    if n == 0 {
      break;
    }
    out.extend_from_slice(&buf[..n]);
    progress(out.len() as u64, total);
  }
  Ok(out)
}

pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
  if let Some(d) = path.parent() {
    std::fs::create_dir_all(d).map_err(|e| why(&e))?;
  }
  // written beside, then moved over: a crash leaves the old file whole
  let new = beside(path);
  let done = std::fs::write(&new, bytes).and_then(|()| std::fs::rename(&new, path));
  done.map_err(|e| {
    let _ = std::fs::remove_file(&new);
    why(&e)
  })
}

/// A name beside a file that nobody else gives, for one that is to take its place.
fn beside(path: &Path) -> PathBuf {
  let mut name = path.file_name().unwrap_or_default().to_os_string();
  name.push(".ghl-new");
  path.with_file_name(name)
}

/// A folder for a test's files, gone with it.
#[cfg(test)]
pub struct Scratch(PathBuf);

#[cfg(test)]
impl Scratch {
  pub fn new(name: &str) -> Scratch {
    Scratch(std::env::temp_dir().join(format!("ghl-ui-{name}-{}", std::process::id())))
  }
  pub fn at(&self, name: &str) -> PathBuf {
    self.0.join(name)
  }
}

#[cfg(test)]
impl Drop for Scratch {
  fn drop(&mut self) {
    let _ = std::fs::remove_dir_all(&self.0);
  }
}

/// Add `bytes` at the end of a log, making it and its folder where they are not.
pub fn append(path: &Path, bytes: &[u8]) -> Result<(), String> {
  use std::io::Write;
  if let Some(d) = path.parent() {
    std::fs::create_dir_all(d).map_err(|e| why(&e))?;
  }
  std::fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut f| f.write_all(bytes)).map_err(|e| why(&e))
}

pub fn exists(path: &Path) -> bool {
  path.exists()
}

pub fn is_dir(path: &Path) -> bool {
  path.is_dir()
}

fn entry(e: &std::fs::DirEntry) -> Option<Entry> {
  let md = e.metadata().ok()?;
  let modified = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
  Some(Entry { path: e.path(), name: e.file_name().to_string_lossy().into_owned(), dir: md.is_dir(), size: md.len(), modified })
}

/// The entries of a folder, folders first, then by name.
pub fn list(dir: &Path) -> Vec<Entry> {
  let mut v: Vec<Entry> = std::fs::read_dir(dir).map(|rd| rd.filter_map(|e| e.ok()).filter_map(|e| entry(&e)).collect()).unwrap_or_default();
  v.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
  v
}

/// One entry's facts.
pub fn stat(path: &Path) -> Option<Entry> {
  let md = std::fs::metadata(path).ok()?;
  let modified = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
  Some(Entry { path: path.to_path_buf(), name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), dir: md.is_dir(), size: md.len(), modified })
}

/// A path as typed: `~` for the profile, either slash.
pub fn expand(typed: &str) -> PathBuf {
  let t = typed.trim().trim_matches('"');
  let t = t.replace('/', "\\");
  if let Some(rest) = t.strip_prefix('~') {
    if let Some(home) = std::env::var_os("USERPROFILE") {
      return PathBuf::from(home).join(rest.trim_start_matches('\\'));
    }
  }
  PathBuf::from(t)
}

/// The completions of a path being typed: the entries of its folder whose names begin with
/// what follows the last slash, folders with a slash after them.
pub fn complete(typed: &str) -> Vec<Completed> {
  let t = typed.replace('/', "\\");
  let (dir, stem) = match t.rfind('\\') {
    Some(i) => (&t[..=i], &t[i + 1..]),
    None => ("", t.as_str()),
  };
  let base = if dir.is_empty() { PathBuf::from(".") } else { expand(dir) };
  let stem_l = stem.to_lowercase();
  let of = |e: Entry| {
    let name = format!("{}{}", e.name, if e.dir { "\\" } else { "" });
    Completed { path: format!("{dir}{name}"), name, dir: e.dir, size: e.size }
  };
  list(&base).into_iter().filter(|e| e.name.to_lowercase().starts_with(&stem_l)).map(of).collect()
}

/// A path that begins with what was typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completed {
  /// as it is typed on: what was typed of its folder kept as it is; a folder's ends with a \\
  pub path: String,
  /// its last part
  pub name: String,
  pub dir: bool,
  pub size: u64,
}

/// Where the program keeps what is a person's (`crate::keep`): `%APPDATA%\ghl`.
pub fn data_folder() -> PathBuf {
  std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("ghl")
}

/// Where the program is copied to as Windows' screensaver: `%LOCALAPPDATA%\ghl\GHL.scr`.
pub fn screensaver() -> PathBuf {
  std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("ghl").join("GHL.scr")
}

/// What has Windows take the file `scr` for its screensaver and open its own settings of them at it: the program that does, and the words after its
/// name, as they are written. (The path has no quotes, whatever is in it: all that follows the first word is the path, and quotes would be part of
/// it. It is what Windows' own command "Install" of such a file does.)
pub fn installs(scr: &Path) -> (PathBuf, String) {
  let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
  (windows.join("System32").join("rundll32.exe"), format!("desk.cpl,InstallScreenSaver {}", scr.display()))
}

/// The file `from` copied to `to`, whose folder is made where there is none: whether it had to be. One there already that is as long and was written
/// at the same time is the same, and stays: it may be running.
pub fn copy(from: &Path, to: &Path) -> Result<bool, String> {
  let of = |p: &Path| std::fs::metadata(p).ok().and_then(|m| Some((m.len(), m.modified().ok()?)));
  if of(from).is_some_and(|f| of(to) == Some(f)) {
    return Ok(false);
  }
  if let Some(d) = to.parent() {
    std::fs::create_dir_all(d).map_err(|e| why(&e))?;
  }
  let new = beside(to);
  let done = std::fs::copy(from, &new).and_then(|_| std::fs::rename(&new, to));
  done.map(|()| true).map_err(|e| {
    let _ = std::fs::remove_file(&new);
    why(&e)
  })
}

/// A path as a person reads it: the folder of their programs' data as Windows names it, their own as `~`.
pub fn shown(path: &Path) -> String {
  let data = std::env::var_os("APPDATA").map(PathBuf::from).and_then(|d| Some(path.strip_prefix(d).ok()?.display().to_string()));
  data.map_or_else(|| from_home(path), |rest| format!("%APPDATA%\\{rest}"))
}

/// A path as it can be typed ([`expand`]): one in a person's own folder from `~`.
pub fn from_home(path: &Path) -> String {
  match path.strip_prefix(home()) {
    Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
    Ok(rest) => format!("~\\{}", rest.display()),
    Err(_) => path.display().to_string(),
  }
}

/// A file that cannot be read, put aside under a name beside it that nothing has yet: `settings-unread.toml`, then `settings-unread-2.toml`.
pub fn set_aside(path: &Path) -> Result<PathBuf, String> {
  let (stem, ext) = (path.file_stem().unwrap_or_default().to_string_lossy(), path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
  let to = (1..).map(|n| path.with_file_name(if n == 1 { format!("{stem}-unread{ext}") } else { format!("{stem}-unread-{n}{ext}") })).find(|p| !p.exists()).expect("a name that is free");
  std::fs::rename(path, &to).map_err(|e| why(&e))?;
  Ok(to)
}

/// The repository the program was built in: its patterns and rules are the library's first
/// folders.
pub fn repo() -> PathBuf {
  let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
  let p = p.canonicalize().unwrap_or(p);
  // Windows' verbatim prefix, which a person never types, off
  match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
    Some(s) => PathBuf::from(s),
    None => p,
  }
}

/// A person's own folder.
pub fn home() -> PathBuf {
  std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

/// Where what is on screen is saved: `Pictures\GHL`.
pub fn shots_folder() -> PathBuf {
  std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Pictures").join("GHL")
}

/// A picture of `w × h` pixels in standard range, eight bits of sRGB a channel, as a PNG.
pub fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
  if let Some(dir) = path.parent() {
    std::fs::create_dir_all(dir).map_err(|e| why(&e))?;
  }
  let f = std::fs::File::create(path).map_err(|e| why(&e))?;
  let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
  enc.set_color(png::ColorType::Rgba);
  enc.set_depth(png::BitDepth::Eight);
  enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
  let mut wr = enc.write_header().map_err(|e| e.to_string())?;
  wr.write_image_data(rgba).map_err(|e| e.to_string())
}

/// A picture of `w × h` pixels in the display's range, linear light in nits divided by 80 (as
/// scRGB has it), as a Radiance HDR file (RGBE, unencoded rows).
pub fn write_hdr(path: &Path, w: u32, h: u32, rgb: &[[f32; 3]]) -> Result<(), String> {
  let mut out = format!("#?RADIANCE\n# linear light, 1.0 = 80 nits (scRGB)\nFORMAT=32-bit_rle_rgbe\n\n-Y {h} +X {w}\n").into_bytes();
  out.reserve(rgb.len() * 4);
  for c in rgb {
    let m = c[0].max(c[1]).max(c[2]);
    if m < 1e-32 {
      out.extend_from_slice(&[0, 0, 0, 0]);
      continue;
    }
    // the mantissa and the shared exponent: m = f × 2^e with f in [0.5, 1)
    let e = m.log2().floor() as i32 + 1;
    let s = 256.0 / (2f32).powi(e);
    out.extend_from_slice(&[(c[0] * s).min(255.0) as u8, (c[1] * s).min(255.0) as u8, (c[2] * s).min(255.0) as u8, (e + 128).clamp(0, 255) as u8]);
  }
  write(path, &out)
}

/// Windows' own fonts folder.
pub fn windows_font(name: &str) -> Option<Vec<u8>> {
  let dir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
  std::fs::read(dir.join("Fonts").join(name)).ok()
}

fn why(e: &std::io::Error) -> String {
  match e.kind() {
    std::io::ErrorKind::NotFound => "no such file".into(),
    std::io::ErrorKind::PermissionDenied => "access is denied".into(),
    _ => e.to_string(),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_file_is_copied_once_and_again_only_where_it_is_another() {
    let dir = Scratch::new("copied");
    let (from, to) = (dir.at("ghl-ui.exe"), dir.at("a folder/GHL.scr"));
    write(&from, b"one").unwrap();
    assert_eq!(copy(&from, &to), Ok(true));
    assert_eq!(std::fs::read(&to).unwrap(), b"one");
    assert_eq!(copy(&from, &to), Ok(false), "the same, and it may be running");
    write(&from, b"another").unwrap();
    assert_eq!(copy(&from, &to), Ok(true));
    assert_eq!(std::fs::read(&to).unwrap(), b"another");
    let left: Vec<String> = list(to.parent().unwrap()).into_iter().map(|e| e.name).collect();
    assert_eq!(left, ["GHL.scr"], "nothing is left beside it");
    // one that is held is not copied over, and stays whole
    use std::os::windows::fs::OpenOptionsExt;
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&to).unwrap();
    write(&from, b"one more").unwrap();
    assert!(copy(&from, &to).is_err());
    drop(held);
    assert_eq!(std::fs::read(&to).unwrap(), b"another");
    assert_eq!(list(to.parent().unwrap()).len(), 1);
    assert_eq!(copy(&dir.at("none.exe"), &to), Err("no such file".into()));
  }

  #[test]
  fn windows_is_told_of_a_screensaver_by_its_path_as_it_is() {
    let (program, words) = installs(Path::new("C:\\Users\\Some One\\ghl\\GHL.scr"));
    assert!(program.ends_with("System32\\rundll32.exe") && program.is_absolute(), "{}", program.display());
    assert_eq!(words, "desk.cpl,InstallScreenSaver C:\\Users\\Some One\\ghl\\GHL.scr");
    assert!(screensaver().ends_with("ghl\\GHL.scr"));
  }
}
