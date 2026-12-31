# Änderungen

## 0.2.3

- **Keine falsche Meldung mehr:** „Auf dem Server wurden Bilder oder Sounds geändert“ erscheint nur noch, wenn sich wirklich ein Bild oder Sound geändert hat.
- **Viel weniger Datenverkehr:** Beim Vergleichen mit dem Server wurden unveränderte Dateien jedes Mal komplett neu geladen. Jetzt reicht dafür eine kurze Rückfrage. Das entlastet Leitung und Server.

## 0.2.2

- Das Fenster hat runde Ecken. Maximiert füllt es weiterhin den ganzen Bildschirm.

## 0.2.1

- **Richtige Welt:** Titel und Bild gehören jetzt zu der Welt, die gerade auf dem Server läuft, nicht mehr zu der, die du zuletzt gespielt hast. Eine neue Welt lernt die App kennen, sobald du ihre Anmeldeseite öffnest.
- Läuft auf dem Server gerade keine Welt, steht das dort.
- Der Zustand der Server wird auch geprüft, sobald du ins Fenster zurückkommst.

## 0.2.0

- **Updates in der App:** Gibt es eine neue Version, steht bei „Einstellungen“ ein Hinweis. „Jetzt aktualisieren“ lädt und installiert sie und startet die App neu. Unter CachyOS fragt dabei das System nach deinem Passwort.
- Unter „Einstellungen“, ganz unten, lässt sich jederzeit nach Updates suchen.
- Vor dem Installieren wird geprüft, ob die Datei genau die ist, die auf GitHub veröffentlicht wurde.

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
