"""Make the development plan's page from the files beside this one, test it, and take the paper's picture from it.

docs/roadmap.html holds the plan as two blocks of data, which `plan.py` alone writes. All that a person sees around
them is made here:

    page.html                   the skeleton, with a {{place}} for each of the following
    page.css, page.js           the views, the marks, how one moves
    figure.css, figure.js       the figure: the programme as a graph, drawn from the plan's data
    pictures.css, pictures.js   the rule, and the circuits that run under it
    guide.md                    the text of the chapters
    circuits.txt                the circuits, with GHL's word on how they run (circuits.py writes it)
    ghl/src/rule/generated/hutton32b.netlist    the rule, as GHL carries it

The page is then opened in a browser without a window and without a network, and asked three things: whether its rule
gives GHL's states for every circuit in every generation; whether its text points at anything that is not there; and
whether every item, decision, statement and chapter has an address that leads to it, and every link a place. At three
widths it is asked whether each view begins at the top and stays within the window. If one of them fails, nothing is
written. The paper is a README, in which no script runs, so roadmap.svg is a picture of the figure at 1200 pixels,
taken on the same occasion. It shows the plan of that day.

    python logic-synthesis/docs/plan/src/build.py           make the page, test it, take the picture
    python logic-synthesis/docs/plan/src/build.py --page    the page alone; it needs no browser
    python logic-synthesis/docs/plan/src/build.py --check   write nothing, and fail where page or picture is old

Make the page again after a change to one of these files, and the picture after a claim. `plan.py upgrade` is not for
this page: it would put the template of the plan's tool in its place.
"""
import argparse
import html
import importlib.util
import io
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
CRATE = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
PAGE = os.path.join(CRATE, "docs", "roadmap.html")
RULE = os.path.join(os.path.dirname(CRATE), "ghl", "src", "rule", "generated", "hutton32b.netlist")
PLAN = PAGE                     # where the plan's own tool finds it
PICTURE = os.path.join(CRATE, "roadmap.svg")
WIDTH = 1200                    # of the picture
WINDOWS = 1440, 1000, 500       # the narrowest that a browser without a window opens
BROWSERS = ["chrome", "google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "msedge", "microsoft-edge",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe", r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"]


def read(path):
    with io.open(path, encoding="utf-8", newline="") as f:
        return f.read()


def write(path, text):
    with io.open(path, "w", encoding="utf-8", newline="") as f:
        f.write(text)


def part(name):
    return read(os.path.join(HERE, name)).replace("\r\n", "\n").strip("\n")


def joints(reqs):
    """For each quotation of the paper, a digit for each mark of omission in it: 1 where nothing is left out.

    The plan's tool sets " … " between all statements that a requirement quotes, also between neighbours. Its own reader of
    the paper tells here which are neighbours, so that the page can print a passage as it stands."""
    spec = importlib.util.spec_from_file_location("plan_tool", os.path.join(CRATE, "tools", "plan.py"))
    tool = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tool)
    norm = lambda s: tool.norm(s.replace("…", " … "))
    paper = " ".join(norm(u["text"]) for d in tool.Plan(PLAN).documents() for u in d.units)
    out = {}
    for r in reqs:
        parts = [norm(s) for s in re.split(r"(?<!\\text\{) … ", r.get("quote") or "")]
        if len(parts) > 1:
            out[r["id"]] = "".join("01"[a[-60:] + " " + b[:60] in paper] for a, b in zip(parts, parts[1:]))
    return out


def made(was):
    """The page around the two blocks of data of the page that is there, which are taken over as they stand."""
    blocks = {}
    for name in ("plan-data", "plan-derived"):
        m = re.search(r'<script type="application/json" id="%s">.*?</script>' % name, was, re.S)
        if not m:
            sys.exit("%s has no block %s: the plan itself is missing" % (PAGE, name))
        blocks[name] = m.group(0)
    plan = json.loads(re.search(r">(.*)</script>", blocks["plan-data"], re.S).group(1))
    fill = dict(blocks, title=html.escape(plan["meta"]["name"]), lead=html.escape(plan["meta"]["lead"]), joints=json.dumps(joints(plan["reqs"]), separators=(",", ":")))
    for name in re.findall(r"\{\{file:([\w.]+)\}\}", part("page.html")):
        text = part(name) if name != "rule" else "\n".join(l for l in read(RULE).splitlines() if not l.startswith("#"))
        end = "</style" if name.endswith(".css") else "</script"
        assert end not in text.lower(), name + " would end its block"
        fill["file:" + name] = text
    page = re.sub(r"\{\{([\w:.-]+)\}\}", lambda m: fill[m.group(1)].replace("\r\n", "\n"), part("page.html")) + "\n"
    return page.replace("\n", "\r\n") if "\r\n" in was else page


def asked(page):
    """The picture that the page hands out, after the page has passed its tests."""
    browser = next((b for b in (shutil.which(x) or x for x in BROWSERS) if os.path.isfile(b)), None)
    if not browser:
        sys.exit("no Chrome, Chromium or Edge was found to open the page with")

    def opened(width):
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
            copy = os.path.join(folder, "page.html")
            write(copy, page)
            r = subprocess.run([browser, "--headless=new", "--disable-gpu", "--no-first-run", "--user-data-dir=" + os.path.join(folder, "profile"),
                                "--window-size=%d,900" % width, "--host-resolver-rules=MAP * ~NOTFOUND", "--virtual-time-budget=3000", "--dump-dom",
                                "%s?figure=%d" % (pathlib.Path(copy).as_uri(), WIDTH)], capture_output=True, timeout=90)
        dom, said = r.stdout.decode("utf-8", "replace"), {}
        for name in ("roadmap-export", "page-check"):
            m = re.search(r'<textarea id="%s">(.*?)</textarea>' % name, dom, re.S)
            if not m:
                sys.exit("the page did not come to its %s:\n%s" % (name, r.stderr.decode("utf-8", "replace")[-2000:]))
            said[name] = html.unescape(m.group(1))
        return said["roadmap-export"], json.loads(said["page-check"])

    with ThreadPoolExecutor(len(WINDOWS)) as pool:
        answers = list(pool.map(opened, WINDOWS))
    picture, test = answers[0]
    amiss = ["%d wide: %s" % (t["width"], a) for _, t in answers for a in t["amiss"]]
    if amiss:
        sys.exit("the page does not fit its window:\n  " + "\n  ".join(amiss[:20]))
    other = [c for c, same in test["asGhl"].items() if not same]
    if other or not test["asGhl"]:
        sys.exit("the rule in the page does not go as GHL goes: %s" % (", ".join(other) or "no circuit was run"))
    for what, names in (("the guide points at what is not there", test["wrong"]), ("these addresses lead nowhere", test["dead"])):
        if names:
            sys.exit("%s: %s" % (what, ", ".join(sorted(set(names))[:40])))
    print("the page: %(chapters)d chapters, %(pictures)d pictures that run, %(addresses)d addresses and %(links)d links, none dead" % test)
    print("its %d views begin at the top and keep within windows %s wide" % (test["views"], ", ".join(str(t["width"]) for _, t in answers)))
    print("its rule, %d gates: as GHL in every state of %d generations of %d circuits" % (test["gates"], test["generations"], len(test["asGhl"])))
    return re.sub(r">(?=<(?!/))", ">\n", picture) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--page", action="store_true", help="make the page, and neither test it nor take the picture")
    ap.add_argument("--check", action="store_true", help="write nothing; exit 1 where the page or the picture is old")
    args = ap.parse_args()
    was = read(PAGE)
    page = made(was)
    svg = None if args.page else asked(page)
    old = [os.path.relpath(p, CRATE).replace("\\", "/") for p, now, new in ((PAGE, was, page), (PICTURE, read(PICTURE) if os.path.exists(PICTURE) else "", svg))
           if new is not None and now.replace("\r\n", "\n") != new.replace("\r\n", "\n")]
    if args.check:
        if old:
            sys.exit("out of date: %s (run python logic-synthesis/docs/plan/src/build.py)" % ", ".join(old))
        print("page and picture are what the plan and these files give")
        return
    if page != was:
        write(PAGE, page)
    if svg is not None:
        write(PICTURE, svg)
    print("written: %s" % (", ".join(old) or "nothing, all of it was as it should be"))


if __name__ == "__main__":
    main()
