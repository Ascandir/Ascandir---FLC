# Ascandir FLC

Ein schlanker Client für Foundry VTT, der sich merkt, was er schon geladen hat. Karten, Tokens, Musik und Module kommen ab dem zweiten Mal von der eigenen Festplatte statt vom Server.

Basiert auf dem [Foundry Lightweight Client (FLC)](https://github.com/phenomen/flc) von phenomen (MIT-Lizenz). Fehler in dieser Fassung bitte hier melden, nicht beim Original.

![Startansicht mit dem Bild der eigenen Welt](docs/server.png)

## Installation

Alle Dateien liegen unter [Releases](https://github.com/Ascandir/Ascandir---Foundry-Browser/releases/latest).

**CachyOS / Arch:** `Ascandir-FLC-CachyOS-x86_64.pkg.tar.zst` herunterladen und im Download-Ordner ausführen:

```bash
sudo pacman -U Ascandir-FLC-CachyOS-x86_64.pkg.tar.zst
```

Entfernen: `sudo pacman -R ascandir-flc`

**Windows:** `Ascandir-FLC-Windows-Setup.exe` starten und den Ordner aussuchen. Einstellungen, Anmeldungen und gespeicherte Dateien liegen dort im Unterordner `data`, nicht in AppData. Das Setup ist nicht signiert, deshalb kann Windows beim ersten Start warnen.

**Andere Linux-Systeme:** `.deb` oder `.AppImage`.

## Updates

Die App sucht beim Start und danach alle 6 Stunden nach einer neuen Version. Gibt es eine, steht „Update“ neben „Einstellungen“. „Jetzt aktualisieren“ lädt sie, installiert sie und startet die App neu. Server, Einstellungen, Anmeldungen und gespeicherte Dateien bleiben.

Unter CachyOS installiert pacman das Paket, deshalb fragt das System nach deinem Passwort. Die `.deb`- und `.AppImage`-Fassung führen stattdessen zur Download-Seite.

## Was gespeichert wird

- Alles, was Foundry vom Server lädt: Bilder, Karten, Videos, Musik, Schriften, Module, Systeme.
- Mit „Ganze Welt im Hintergrund laden“ auch alles, worauf Szenen, Akteure, Items, Journale und Playlists verweisen. Kompendien werden dabei nicht durchsucht; ihre Bilder werden gespeichert, sobald du sie siehst.

Nicht gespeichert wird die Welt selbst (Werte, Chat, Positionen). Die ändert sich ständig und kommt immer frisch vom Server. Dateien von fremden Adressen speichert der Browser wie gewohnt.

**Bleibt es aktuell?** Skripte, Stile und Übersetzungen werden nach jedem Anmelden nur dann vom PC genommen, wenn der Server bestätigt hat, dass sie unverändert sind. Bilder und Sounds kommen sofort vom PC und werden im Hintergrund geprüft. Hat sich etwas geändert, meldet FLC das im Spiel. Strg+F5 lädt immer alles neu.

Unter CachyOS liegen die Dateien in `~/.cache/com.ascandir.flc/foundry-files`. Unter „Einstellungen“ siehst du die Größe und kannst sie begrenzen oder löschen.

## Server hinter Cloudflare Access

Läuft Foundry hinter einem Cloudflare-Tunnel mit Anmeldung (etwa über Discord), nutzt die Anzeige von Online-Status und Spielerzahl deine Anmeldung aus dem Foundry-Fenster. Ist sie abgelaufen, steht dort „Anmeldung nötig“. Ob der Server läuft, verrät Cloudflare ohne Anmeldung nicht.

## Sicherheit

- Foundry-Seiten können keine Programmbefehle aufrufen, keine Dateien lesen und keine Einträge im Speicher ändern. Ein Test prüft das bei jedem Bau an der fertigen App.
- Gespeicherte Dateien gelten nur für den Server, von dem sie kommen.
- Keine Statistik, keine Konten. Das Programm fragt nur bei GitHub, ob es eine neue Version gibt.
- Updates kommen nur von diesem GitHub-Projekt, über eine verschlüsselte Verbindung und nur mit passender Prüfsumme. Installiert wird nie ohne deinen Klick. Der Teil, der unter CachyOS mit Administratorrechten läuft (`packaging/install-update`), prüft die Datei selbst noch einmal und nimmt keine älteren Versionen an. Eine eigene Signatur haben die Pakete nicht: Wer das GitHub-Konto übernimmt, könnte auch Updates veröffentlichen.
- Passwörter in der Serverliste liegen wie im Original unverschlüsselt auf dem PC.
- Unter Linux ist Chromium eingebaut. Sicherheitsupdates dafür kommen nur mit einer neuen Version dieses Programms, also Update-Hinweise bitte ernst nehmen. Unter Windows aktualisiert sich die Engine (WebView2) selbst.

## Entwicklung

```bash
bun install
bun run tauri dev
```

Der Speicher steckt in `src-tauri/cache-core` (ohne Tauri testbar), die Anbindung in `src-tauri/src/cache`. Tests:

```bash
(cd src-tauri/cache-core && cargo test && cargo build --example bridge)
node tests/browser/cache.test.mjs
```

Neue Version: Nummer in `src-tauri/tauri.conf.json` und `src-tauri/Cargo.toml` erhöhen, Abschnitt in `CHANGELOG.md` ergänzen, auf `main` pushen.
