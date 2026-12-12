"""Build run.exe variants of the asked marks from HEAD, one after another.

Each variant patches ghl/src/cpu/hl.rs, builds the run example, copies the exe to the
scratchpad as run-<name>.exe, and restores the file from git.
"""
import shutil
import subprocess
import sys

REPO = "C:/git/rust/hutton32-gpu"
HL = REPO + "/ghl/src/cpu/hl.rs"
SP = "C:/Users/bernkastel/AppData/Local/Temp/claude/s/221601372409/scratchpad"

ASK_NINE = """        self.ask(l - 1, nine[i]);
"""
ASK_NODE = """        self.ask(l - 1, node);
"""
ASK_F = """        self.ask(l - 1, f[i]);
"""
STEPPED = """    self.asked.stepped();
  }
"""
ASK_FN = """  fn ask(&mut self, l: usize, id: u32) {
    self.asked.mark(l, id);
  }"""


def sub(src, old, new, count=1):
    n = src.count(old)
    if n != count:
        sys.exit(f"expected {count} of {old!r}, found {n}")
    return src.replace(old, new)


def noask(s):
    return sub(s, ASK_FN, """  fn ask(&mut self, _l: usize, _id: u32) {
  }""")


def corners(s):
    s = sub(s, ASK_NINE, """        if i & 1 == 1 || i == 4 {
          self.ask(l - 1, nine[i]);
        }
""")
    return sub(s, STEPPED, """    self.asked.stepped();
    self.asked.mark(level, id);
  }
""")


def began(s):
    s = sub(s, "      let nine = self.nine(l, id);\n      let mut r = [0u32; 9];\n      for i in 0..9 {\n        // (what a computation asks for",
            "      self.ask(l, id);\n      let nine = self.nine(l, id);\n      let mut r = [0u32; 9];\n      for i in 0..9 {\n        // (what a computation asks for")
    s = sub(s, "      let f = self.four_centres(l, id);\n      let mut s = [0u32; 4];\n      for i in 0..4 {\n        self.ask(l - 1, f[i]);",
            "      self.ask(l, id);\n      let f = self.four_centres(l, id);\n      let mut s = [0u32; 4];\n      for i in 0..4 {\n        self.ask(l - 1, f[i]);")
    s = sub(s, ASK_NINE, "")
    s = sub(s, ASK_NODE, "")
    s = sub(s, ASK_F, "")
    return s


def fresh(s):
    s = corners(s)
    s = sub(s, """pub(crate) struct Asked {
  halves: [AskedHalf; 2],
  steps: u32,
}""", """pub(crate) struct Asked {
  halves: [AskedHalf; 2],
  steps: u32,
  fresh_from: Vec<u32>,
}""")
    s = sub(s, """  pub(crate) fn stepped(&mut self) {
    self.steps += 1;
    if self.steps >= ASKED_STEPS {
      self.steps = 0;
      self.halves.swap(0, 1);
      self.halves[0].clear();
    }
  }""", """  pub(crate) fn stepped(&mut self, lens: impl Iterator<Item = usize>) {
    self.steps += 1;
    if self.steps >= ASKED_STEPS {
      self.steps = 0;
      self.halves.swap(0, 1);
      self.halves[0].clear();
      self.fresh_from.clear();
      self.fresh_from.extend(lens.map(|n| n as u32));
    }
  }""")
    s = sub(s, """  pub(crate) fn mark(&mut self, l: usize, id: u32) {
    let h = &mut self.halves[0];""", """  pub(crate) fn mark(&mut self, l: usize, id: u32) {
    if id >= self.fresh_from.get(l).copied().unwrap_or(0) {
      return;
    }
    let h = &mut self.halves[0];""")
    s = sub(s, """    self.asked.stepped();
    self.asked.mark(level, id);""", """    self.asked.stepped(self.levels.iter().map(|lv| lv.nodes.len()));
    self.asked.mark(level, id);""")
    return s


VARIANTS = {"base": lambda s: s, "noask": noask, "corners": corners, "began": began, "fresh": fresh}


def main():
    names = sys.argv[1:] or list(VARIANTS)
    orig = open(HL, encoding="utf-8").read()
    try:
        for name in names:
            src = VARIANTS[name](orig)
            with open(HL, "w", encoding="utf-8", newline="") as f:
                f.write(src)
            r = subprocess.run(["cargo", "build", "--release", "-p", "ghl", "--example", "run"], cwd=REPO, capture_output=True, text=True)
            if r.returncode != 0:
                print(r.stderr[-4000:])
                sys.exit(f"build of {name} failed")
            shutil.copy(REPO + "/target/release/examples/run.exe", f"{SP}/run-{name}.exe")
            print(f"built run-{name}.exe", flush=True)
    finally:
        with open(HL, "w", encoding="utf-8", newline="") as f:
            f.write(orig)
        subprocess.run(["git", "checkout", "--", "ghl/src/cpu/hl.rs"], cwd=REPO)


main()
