"""Keep the display on and the machine awake for a timing batch, and know when that failed.

    from awake import Keeper
    keeper = Keeper(log="awake.tsv")      # starts at once
    keeper.ensure_on()                    # before every run: True once the display is on and usable
    mark = keeper.mark()
    ...the run...
    bad = keeper.bad_since(mark)          # what went wrong meanwhile, as text; empty if nothing did

    python research/tools/awake.py [SECONDS]     hold for that long (default 60) and print what it saw

The same keeper on every system, each doing what it can:

  Windows   awake_windows.py: power requests, input against screensavers, and the display's state,
            the screensaver and the session's lock watched, so that a run during which the display
            was off is found out and made again (its docstring says why all of it is needed)
  macOS     `caffeinate -d -i -w PID` for the keeper's life: the display and the machine kept awake
  Linux     `systemd-inhibit --what=idle:sleep` for the keeper's life, where systemd runs (the
            desktops honour it for blanking the screen)

Outside Windows nothing is watched: `bad_since` is always empty, so a run during which the display
went off anyway is not found out. KIND says which keeper runs (bench_ui.py's check shows it). Either
way no setting of the machine is changed, and every request ends with the process.
"""
import os
import shutil
import subprocess
import sys
import time

if sys.platform == "win32":
    from awake_windows import Keeper, foreground_title, last_input_ms, screensaver_running, session_locked  # noqa: F401

    KIND = "the display kept on and watched (power requests, input against screensavers)"
else:

    def _inhibitor():
        """The command that holds the display and the machine awake until this process ends."""
        pid = str(os.getpid())
        if sys.platform == "darwin" and shutil.which("caffeinate"):
            return ["caffeinate", "-d", "-i", "-w", pid]
        if shutil.which("systemd-inhibit") and shutil.which("tail"):
            return ["systemd-inhibit", "--what=idle:sleep", "--who=bench-ui", "--why=a timing batch", "--mode=block", "tail", f"--pid={pid}", "-f", "/dev/null"]
        return None

    _CMD = _inhibitor()
    KIND = (f"the display kept on ({_CMD[0]}), not watched" if _CMD else
            "the display neither kept on nor watched: no caffeinate (macOS) or systemd-inhibit (Linux) found")

    class Keeper:
        """awake_windows.Keeper's interface: the inhibitor held while the keeper lives."""

        def __init__(self, log=None, quiet=False):
            self.log_path, self.quiet = log, quiet
            self.display = None
            self.proc = None
            if _CMD:
                try:
                    self.proc = subprocess.Popen(_CMD, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                except OSError:
                    self.proc = None
            self.requests = " ".join(_CMD[:2]) + " held" if self.proc else "nothing held"
            self._note("note", f"keeper started: {self.requests}; the display is not watched on {sys.platform}")

        def mark(self):
            return 0

        def bad_since(self, mark):
            return []

        def state(self):
            return f"display not watched on {sys.platform}"

        def usable(self):
            return True

        def ensure_on(self, timeout=20.0):
            return True

        def wait_usable(self, patience=3600.0):
            return True

        def close(self):
            if self.proc:
                self.proc.kill()
                self.proc.wait()

        def _note(self, kind, text):
            t = time.time()
            if self.log_path:
                with open(self.log_path, "a", encoding="utf-8") as f:
                    f.write(f"{t:.3f}\t{time.strftime('%Y-%m-%d %H:%M:%S', time.localtime(t))}\t{kind}\t{text}\n")
            if not self.quiet:
                print(f"awake: {text}", file=sys.stderr, flush=True)

    def screensaver_running():
        return False

    def session_locked():
        return False

    def foreground_title():
        return ""

    def last_input_ms():
        return None


if __name__ == "__main__":
    secs = float(sys.argv[1]) if len(sys.argv) > 1 else 60.0
    k = Keeper()
    print(KIND)
    print("usable" if k.ensure_on() else "not usable", "-", k.state())
    m = k.mark()
    t0 = time.time()
    while time.time() - t0 < secs:
        time.sleep(1.0)
    print(f"after {secs:.0f} s: {k.state()}; last input {last_input_ms()} ms ago; bad: {k.bad_since(m) or 'nothing'}")
    k.close()
