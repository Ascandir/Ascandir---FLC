import sys
from Xlib import X, display
d = display.Display(); proxy = d.intern_atom("XdndProxy"); win = d.intern_atom("WINDOW"); aware = d.intern_atom("XdndAware")
top, child = (int(a, 0) for a in sys.argv[1:3])
for w in (top, child):
    d.create_resource_object("window", w).change_property(proxy, win, 32, [child])
d.create_resource_object("window", top).change_property(aware, d.intern_atom("ATOM"), 32, [5])
d.sync()
