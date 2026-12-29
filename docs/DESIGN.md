# Gestaltung

**Ziel:** Vom Start bis in die Runde mit einem Klick. Wer die App öffnet, sieht zuerst seine Welt und den Knopf „Beitreten“.

**Richtung:** Ruhig und edel mit der Präzision eines Cockpits. Mattes Milchglas über dem Bild der eigenen Kampagne, feine Linien, ein einziger Akzent. Nicht: Holz, Nieten, Pergament, Leuchteffekte, Symbolreihen ohne Beschriftung.

**Das Besondere:** Das Hintergrundbild ist das der eigenen Foundry-Welt. Es kommt aus dem Dateispeicher und zeigt damit nebenbei, was die App kann.

**Tausch:** Nur ein Server steht groß im Raum, die anderen als Liste daneben. Dafür ist auf den ersten Blick klar, wohin „Beitreten“ führt.

**Bleibt in der Hand des Nutzers:** beitreten, Dateien und Server löschen, Updates laden. Nichts davon passiert von selbst.

## Farben

| Rolle     | Wert                                | Einsatz                                           |
| --------- | ----------------------------------- | ------------------------------------------------- |
| Grund     | `#15171a`                           | Fenster ohne Bild, Eingabefelder                  |
| Fläche    | `#1d2023`                           | Einstellungen, Dialoge                            |
| Erhöht    | `#272b2f`                           | Knöpfe, Hinweise                                  |
| Glas      | `rgb(24 27 30 / .84)` mit Unschärfe | nur über einem Bild: Leiste und Nebenknöpfe       |
| Schrift   | `#eef0f1`, zweitrangig `#b7bdc2`    |                                                   |
| Bernstein | `#e2a84f`                           | Hauptaktion, Rune, Fokus, eingeschaltete Schalter |
| Zustand   | `#86c5a0` online, `#f0988a` Problem | immer zusammen mit Text                           |

Text auf einem Bild steht immer auf Glas oder auf der Abdunklung, die mit dem Text wächst. Geprüft mit einem rein weißen Bild.

## Schrift

- **Alegreya** für den Namen der Welt und Seitentitel: eine Buchschrift, denn hier steht der Titel einer Geschichte.
- **Hanken Grotesk** für alles andere.

## Maße

Radius 8 für Bedienelemente, 12 für Flächen. Hauptaktion 44 px hoch, sonst 36 px. Eine Hauptaktion pro Ansicht.

Bilder zur Kontrolle: `node tests/browser/ui.shots.mjs <Ordner>` (vorher `bun run build`).
