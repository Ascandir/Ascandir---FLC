import gi
gi.require_version("Gdk", "3.0"); gi.require_version("Gtk", "3.0")
from gi.repository import Gdk, Gtk
w = Gtk.Window(title="Kontrolle"); w.set_default_size(900, 600)
w.drag_dest_set(Gtk.DestDefaults.ALL, [], Gdk.DragAction.COPY); w.drag_dest_add_uri_targets()
w.connect("drag-motion", lambda *a: print("CONTROL motion", flush=True) and False)
w.connect("drag-data-received", lambda _w, _c, _x, _y, d, *_: print("CONTROL drop", d.get_uris(), flush=True))
w.show_all(); w.move(300, 100); Gtk.main()
