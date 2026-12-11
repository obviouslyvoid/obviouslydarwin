#!/usr/bin/env python3
"""The abstract stubs our plug-in's classes inherit and do not override.

Metal's base classes (_MTLCommandBuffer, _MTLDevice, ...) declare methods whose
whole body is `mov x2, x1; b T`, T a trampoline that sends
doesNotRecognizeSelector: -- respondsToSelector: says yes, and a call aborts
naming OUR class (iOS 27's -setResponsibleTaskIDs:count: on the S25 FE).

Then check which of them anything outside Metal and IOGPU references:
  ipsw dyld objc sel CACHE -i /System/Library/Frameworks/QuartzCore.framework/QuartzCore
(selector names are uniqued into libobjc in an iOS 27 cache, so an image's own
strings do not have them; its selector references do). 24B156, 2026-12-11: the
window server referenced -setResponsibleTaskIDs:count: and nothing else here.

  C=out/s25-fe-ios27/cache/dyld_shared_cache_arm64e
  ipsw dyld disass $C --image Metal > Metal.disass.txt
  ipsw dyld macho $C /System/Library/Frameworks/Metal.framework/Metal --objc > Metal.objc.txt
  abstracts.py Metal.disass.txt Metal.objc.txt userland/metal-amd/plugin/redwoodmetal.m
      (prints the candidate trampolines; check one with `ipsw dyld disass $C --vaddr T -c 3`)
  abstracts.py Metal.disass.txt Metal.objc.txt userland/metal-amd/plugin/redwoodmetal.m 0x1a800e5e0

usage: abstracts.py METAL_DISASS METAL_OBJC REDWOODMETAL_M TRAMPOLINES...
  METAL_DISASS   `ipsw dyld disass CACHE --image Metal` (with symbols)
  METAL_OBJC     `ipsw dyld macho CACHE .../Metal --objc`
  TRAMPOLINES    hex addresses known to send doesNotRecognizeSelector:
"""
import re
import sys

disass, objc, src = sys.argv[1:4]
tramps = {int(t, 16) for t in sys.argv[4:]}

# methods whose body forwards to a trampoline, by class
abstract = {}
targets = {}
cur, body = None, []


def finish():
    if cur is None:
        return
    m = re.match(r"^[-+]\[(\S+) (\S+)\]$", cur)
    if not m:
        return
    ins = [b for b in body if b][:4]
    for line in ins:
        bm = re.search(r"\sb\t(0x[0-9a-f]+)$", line)
        if bm:
            t = int(bm.group(1), 16)
            if len(ins) <= 3 and any("mov\tx2, x1" in x for x in ins):
                targets.setdefault(t, 0)
                targets[t] += 1
                if t in tramps:
                    abstract.setdefault(m.group(1), set()).add(m.group(2))
            break
        if "doesNotRecognizeSelector" in line:
            abstract.setdefault(m.group(1), set()).add(m.group(2))
            break


for line in open(disass, errors="replace"):
    line = line.rstrip("\n")
    if line.endswith(":") and not line.startswith("0x"):
        finish()
        cur, body = line[:-1], []
    elif cur is not None and line.startswith("0x"):
        body.append(line)
finish()

if not tramps:
    # first pass: print the candidate trampolines to check
    for t, n in sorted(targets.items(), key=lambda x: -x[1])[:20]:
        print(f"{t:#x} {n}")
    sys.exit(0)

# Metal's class chain
supers = {}
for line in open(objc, errors="replace"):
    m = re.match(r"^@interface (\S+) : (\S+)", line)
    if m:
        supers[m.group(1)] = m.group(2)
declared = {}
for line in open(objc, errors="replace"):
    m = re.match(r"^[-+]\[(\S+) (\S+)\];", line)
    if m:
        declared.setdefault(m.group(1), set()).add(m.group(2))

# our classes, their supers, and the selectors each implements
text = open(src, errors="replace").read()
ours_super = dict(re.findall(r"@interface ((?:RedwoodMetal|OneiOSRadeonMetal)\w+)\s*:\s*(\w+)", text))
impl = {}
for m in re.finditer(r"@implementation ((?:RedwoodMetal|OneiOSRadeonMetal)\w+)(.*?)\n@end", text, re.S):
    sels = set()
    for d in re.finditer(r"^[-+]\s*\([^)]*\)\s*([^{;]*?)\s*[{;]", m.group(2), re.M):
        decl = d.group(1)
        parts = re.findall(r"(\w+)\s*:", decl)
        sels.add("".join(p + ":" for p in parts) if parts else decl.split()[0])
    impl.setdefault(m.group(1), set()).update(sels)


def our_chain(cls):
    """our class and its RedwoodMetal ancestors, then the first Apple class"""
    mine = [cls]
    s = ours_super.get(cls)
    while s in ours_super:
        mine.append(s)
        s = ours_super.get(s)
    return mine, s


for cls in sorted(impl):
    mine, base = our_chain(cls)
    have = set().union(*(impl.get(c, set()) for c in mine))
    owed, seen, c = [], set(), base
    while c and c != "NSObject":
        for sel in sorted(declared.get(c, ())):
            if sel in seen:
                continue
            seen.add(sel)
            if sel in abstract.get(c, ()) and sel not in have:
                owed.append((c, sel))
        c = supers.get(c)
    if owed:
        print(f"{cls} : {base} -- {len(owed)} abstract, not overridden")
        for c, sel in owed:
            print(f"    -[{c} {sel}]")
