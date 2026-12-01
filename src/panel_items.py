"""Print where the things in GNOME's top bar are, whenever that changes.

Run by clamoebar. Reads positions and roles from the accessibility tree, never
any text. One line per change: "from-to,from-to,..." in pixels, left to right.
"""
import os
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

BAR_H = int(sys.argv[1])
GAP = 60  # Things closer than this are one item, like the system icons.


def leaves(node, depth=0):
    """Visible extents of the innermost things in the bar."""
    if node is None or depth > 20:
        return []
    try:
        # Hidden things can have visible parents, and the other way around, so
        # this only counts for the innermost ones.
        showing = node.get_state_set().contains(Atspi.StateType.SHOWING)
        e = node.get_extents(Atspi.CoordType.SCREEN)
        in_bar = 0 <= e.y < BAR_H and 0 < e.height <= BAR_H + 2 and e.width > 0
        # Past the first few levels, only the bar. GNOME's tree also holds
        # every window, which is slow to go through.
        if depth >= 3 and not in_bar:
            return []
        # Small labels, like workspace numbers, have a visible background.
        chip = showing and node.get_role_name() == "label" and 4 < e.width <= 40
        inner = []
        if not chip:
            for i in range(node.get_child_count()):
                inner += leaves(node.get_child_at_index(i), depth + 1)
        if inner:
            return inner
        return [(e.x, e.x + e.width)] if in_bar and showing and 4 < e.width < 600 else []
    except Exception:  # It went away while we looked.
        return []


def find_shell():
    # It is first. Stop there: an app that is stuck can take 15 s to answer.
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(i)
        if app and app.get_name() == "gnome-shell":
            return app
    return None


def items(shell):
    found = leaves(shell)
    merged = []
    for a, b in sorted(found):
        if merged and a - merged[-1][1] < GAP:
            merged[-1][1] = max(merged[-1][1], b)
        else:
            merged.append([a, b])
    return merged


Atspi.init()
last = None
shell = None
parent = os.getppid()
# Stop when clamoebar does.
while os.getppid() == parent:
    try:
        shell = shell or find_shell()
        now = items(shell)
    except Exception:
        now = None
    if not now:
        shell = None  # It may have restarted. Look again next time.
    if now and now != last:
        print(",".join(f"{a}-{b}" for a, b in now), flush=True)
        last = now
    time.sleep(60)
