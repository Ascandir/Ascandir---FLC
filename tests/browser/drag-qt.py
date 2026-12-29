"""Like `drag-source.py`, but the way Dolphin and other Qt programs do it."""
import sys
from pathlib import Path

from PyQt6.QtCore import QMimeData, Qt, QUrl
from PyQt6.QtGui import QDrag
from PyQt6.QtWidgets import QApplication, QLabel


class Source(QLabel):
    def mouseMoveEvent(self, _event):
        data = QMimeData()
        data.setUrls([QUrl.fromLocalFile(str(Path(sys.argv[1]).resolve()))])
        drag = QDrag(self)
        drag.setMimeData(data)
        drag.exec(Qt.DropAction.CopyAction)


app = QApplication(sys.argv)
label = Source("Datei")
label.setWindowFlags(Qt.WindowType.X11BypassWindowManagerHint)
label.setGeometry(0, 0, 120, 60)
label.show()
app.exec()
