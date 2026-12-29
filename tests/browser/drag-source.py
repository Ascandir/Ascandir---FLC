"""A small window to drag a file out of, like a file manager: `drag-source.py <file>`."""
import sys
from pathlib import Path

import gi

gi.require_version("Gdk", "3.0")
gi.require_version("Gtk", "3.0")
from gi.repository import Gdk, Gtk

window = Gtk.Window(type=Gtk.WindowType.POPUP)
box = Gtk.EventBox()
box.add(Gtk.Label(label="Datei"))
box.set_size_request(120, 60)
box.drag_source_set(Gdk.ModifierType.BUTTON1_MASK, [], Gdk.DragAction.COPY)
box.drag_source_add_uri_targets()
box.connect(
    "drag-data-get",
    lambda _box, _context, data, _info, _time: data.set_uris([Path(sys.argv[1]).resolve().as_uri()]),
)
window.add(box)
window.move(0, 0)
window.show_all()
Gtk.main()
