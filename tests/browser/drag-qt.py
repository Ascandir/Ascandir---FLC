import sys
from pathlib import Path
from PyQt6.QtCore import Qt, QMimeData, QUrl
from PyQt6.QtGui import QDrag
from PyQt6.QtWidgets import QApplication, QLabel
class Source(QLabel):
    def mouseMoveEvent(self, event):
        drag = QDrag(self); data = QMimeData()
        data.setUrls([QUrl.fromLocalFile(str(Path(sys.argv[1]).resolve()))])
        drag.setMimeData(data); drag.exec(Qt.DropAction.CopyAction)
app = QApplication(sys.argv)
label = Source("Datei"); label.setWindowFlags(Qt.WindowType.X11BypassWindowManagerHint)
label.setGeometry(0, 0, 120, 60); label.show(); app.exec()
