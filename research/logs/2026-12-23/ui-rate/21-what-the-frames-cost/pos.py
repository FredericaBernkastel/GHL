"""The pointer's place: pos.py FILE keeps it there; pos.py FILE same exits with 0 where it still is within 8 pixels of the place kept, with 1 where somebody moved it."""
import ctypes, sys
class P(ctypes.Structure): _fields_=[("x",ctypes.c_long),("y",ctypes.c_long)]
p=P(); ctypes.windll.user32.GetCursorPos(ctypes.byref(p))
if len(sys.argv)>2:
    x,y=map(int,open(sys.argv[1]).read().split()); sys.exit(0 if abs(p.x-x)<=8 and abs(p.y-y)<=8 else 1)
open(sys.argv[1],"w").write(f"{p.x} {p.y}"); print(p.x,p.y)
