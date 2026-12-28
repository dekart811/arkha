#!/usr/bin/env python3
"""chooser-call.py OUT METHOD TITLE [KEY=VALUE ...]: asks Arkha's file chooser
as the desktop portal does, and writes what it answers to the file OUT, as one
line: "0 URI ... [choices] [filter]", or "1" for cancelled.

Keys: folder, file, name, accept, parent; multiple, directory (=1);
filters=Name:*.a,*.b;Other:image/png  filter=Name  files=a|b
choices=id:Label:x/X,y/Y:x|id2:Check me::true
--portal first: through xdg-desktop-portal itself instead.
"""
import sys
from gi.repository import Gio, GLib

args = sys.argv[1:]
portal = args[0] == "--portal"
if portal:
    args = args[1:]
out, method, title = args[:3]
opt = dict(a.split("=", 1) for a in args[3:])
V = GLib.Variant


def path(p):
    return V("ay", p.encode("utf-8", "surrogateescape") + b"\0")


def one_filter(text):
    name, rules = text.split(":", 1)
    return (name, [(1 if "/" in r else 0, r) for r in rules.split(",")])


o = {}
if "folder" in opt: o["current_folder"] = path(opt["folder"])
if "file" in opt: o["current_file"] = path(opt["file"])
if "name" in opt: o["current_name"] = V("s", opt["name"])
if "accept" in opt: o["accept_label"] = V("s", opt["accept"])
for k in ("multiple", "directory"):
    if k in opt: o[k] = V("b", True)
filters = [one_filter(f) for f in opt.get("filters", "").split(";") if f]
if filters: o["filters"] = V("a(sa(us))", filters)
if "filter" in opt: o["current_filter"] = V("(sa(us))", next(f for f in filters if f[0] == opt["filter"]))
if "files" in opt: o["files"] = V("aay", [f.encode() + b"\0" for f in opt["files"].split("|")])
if "choices" in opt:
    cs = []
    for c in opt["choices"].split("|"):
        cid, label, options, default = c.split(":")
        cs.append((cid, label, [tuple(x.split("/")) for x in options.split(",") if x], default))
    o["choices"] = V("a(ssa(ss)s)", cs)

bus = Gio.bus_get_sync(Gio.BusType.SESSION)


def write(response, r):
    line = str(response)
    if response == 0:
        line = " ".join([line] + list(r.get("uris", [])))
        if r.get("choices"): line += " " + ",".join("=".join(c) for c in r["choices"])
        if r.get("current_filter"): line += " [" + r["current_filter"][0] + "]"
    with open(out, "w") as f:
        f.write(line + "\n")


try:
    if portal:
        loop = GLib.MainLoop()
        token = "t%d" % GLib.random_int()
        o["handle_token"] = V("s", token)
        handle = "/org/freedesktop/portal/desktop/request/%s/%s" % (bus.get_unique_name()[1:].replace(".", "_"), token)
        bus.signal_subscribe("org.freedesktop.portal.Desktop", "org.freedesktop.portal.Request", "Response", handle, None, 0,
                             lambda *a: (write(*a[5].unpack()), loop.quit()))
        bus.call_sync("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.FileChooser", method,
                      V("(ssa{sv})", (opt.get("parent", ""), title, o)), None, 0, 60000)
        loop.run()
    else:
        r = bus.call_sync("org.freedesktop.impl.portal.desktop.arkha", "/org/freedesktop/portal/desktop",
                          "org.freedesktop.impl.portal.FileChooser", method,
                          V("(osssa{sv})", (opt.get("handle", "/test/request"), "", opt.get("parent", ""), title, o)), None, 0, 2 ** 31 - 1)
        write(*r.unpack())
except GLib.Error as e:
    with open(out, "w") as f:
        f.write("error %s\n" % e.message)
