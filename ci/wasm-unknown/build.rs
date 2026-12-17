// lib.rs runs the checks and tables of ruletable2netlist/tests/compile.rs. `include!` does not take
// a file's inner doc comments, so the file is copied to OUT_DIR without them.
fn main() {
  let src = "../../ruletable2netlist/tests/compile.rs";
  println!("cargo:rerun-if-changed={src}");
  let text = std::fs::read_to_string(src).expect(src);
  let body: String = text.lines().filter(|l| !l.starts_with("//!")).map(|l| format!("{l}\n")).collect();
  let out = std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("compile.rs");
  std::fs::write(&out, body).expect("compile.rs in OUT_DIR");
}
