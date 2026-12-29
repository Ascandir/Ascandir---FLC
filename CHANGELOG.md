# Änderungen

## 0.1.1

- **CachyOS/Linux:** Offene Fenster zeigen das Ascandir-Symbol in der Taskleiste, und die App lässt sich dort anheften.

## 0.1.0

Erste Fassung, auf Basis von [FLC 9.0.11](https://github.com/phenomen/flc) von phenomen.

- **Dateispeicher:** Karten, Tokens, Musik und Module werden auf dem PC gespeichert und beim nächsten Mal von dort geladen. Auf Wunsch lädt FLC die ganze Welt im Hintergrund vor.
- **Immer aktuell:** Module werden bei jedem Anmelden mit dem Server verglichen. Geänderte Dateien kommen sofort neu.
- **Eigene Oberfläche** auf Deutsch: Das Hintergrundbild eurer Foundry-Welt füllt das Fenster, „Beitreten“ steht groß davor, die übrigen Server in einer Leiste daneben.
- Fensterknöpfe und Titelleiste gehören zur Oberfläche.
- Bilder lassen sich aus dem Dateimanager ins Foundry-Fenster ziehen, etwa in den Tokenizer. Hochgeladene Bilder erscheinen sofort, auch unter altem Namen.
- **Unter Linux behoben:** Hineinziehen von Dateien, Ziehen innerhalb von Foundry (etwa Akteure auf die Karte), Tastatur und Zwischenablage.
- **Installer** für CachyOS/Arch und Windows. Unter Windows liegen alle Daten im gewählten Installationsordner.
- **Sicherheit:** Foundry-Seiten haben keinen Zugriff auf das Programm. Zertifikatsfehler und http-Inhalte in https-Seiten werden strenger behandelt als im Original.
- Die Serverliste des originalen FLC wird beim ersten Start übernommen.
- `--join <Name oder Adresse>` öffnet einen Server direkt, zum Beispiel für eine Verknüpfung.
