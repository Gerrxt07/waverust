# WaveRust 0.4.5 – TODOs

## 1. Stretch & Pitch live am Clip

- [x] Länge und Tonhöhe direkt am Clip in der Timeline ändern und das Ergebnis beim Abspielen im Projekt hören.
- [x] Änderungen als Clip-Einstellungen im Projekt speichern. Sie sollen sich später weiter ändern und rückgängig machen lassen. Fürs Vorhören soll kein WAV-Export nötig sein.

## 2. Beat-Erkennung vorsichtig verfeinern

Testfall: https://youtu.be/vKd-QbLQ8xY — lokale Audiodatei für die Analyse noch benötigt.

- [x] Eigene Testsignale über zwei Minuten prüfen: 80,00 / 80,16 / 80,29 / 80,42 sowie 120,00 und 166,52 BPM, mit ausgelassenen Pulsen. Bestehende Erkennung trifft alle Tempi; Endversatz 17–35 Samples (unter 1 ms). Daher keine Änderung am Algorithmus ohne belegten Fehler beim echten Song.

- [ ] Den gemeldeten Fall nachstellen. WaveRust erkannte **80,00 BPM**. Anhand der Wellenform schien das Raster bei etwa **80,16–80,42 BPM** besser zu passen. Das ist eine visuelle Schätzung.
- [ ] Prüfen, ob eine feinere Schätzung den Versatz zwischen Raster und Transienten über längere Passagen verringert. Den Testfall und bisher gut erkannte Stücke vergleichen. Die Änderung nur übernehmen, wenn die Erkennung dabei stabil bleibt.

## 3. Metronom für die Wiedergabe

- [x] Ein Metronom anbieten, das beim Abspielen dem BPM und der Taktposition des Projekts folgt.
- [x] Einen Ein-/Ausschalter in den Einstellungen und einen schnellen Zugriff per Transport-Button oder Tastenkürzel vorsehen.
- [x] Die Lautstärke des Metronoms separat einstellen können. Der Klick dient zum Abhören und bleibt aus dem Export.

## 4. Live-Ausgangslautstärke neben der Stereo-Pegelanzeige

- [x] Oben im Transportbereich direkt neben dem **Stereo Playback Meter** einen Regler für die Abhörlautstärke anbieten. Änderungen sollen während der Wiedergabe sofort hörbar sein.
- [x] Den Regler mit der vorhandenen Abhörlautstärke in den Einstellungen synchron halten. Spurpegel und Exportlautstärke bleiben davon unabhängig.

## 5. WaveRust im Windows-Lautstärkemixer

- [x] Codepfad prüfen: CPAL 0.16.0 nutzt unter Windows WASAPI im Shared-Modus; WaveRust besitzt bereits Namen/Icon/Versionsdaten. Kein eigener exklusiver Audioausgang nötig. Dies ersetzt keinen Windows-Praxistest.

- [ ] Prüfen und sicherstellen, dass WaveRust bei laufender Wiedergabe als eigene App im Windows-Lautstärkemixer erscheint.
- [ ] Unter Windows testen, dass sich WaveRust dort separat leiser stellen und stummschalten lässt, ohne andere Apps oder den Exportpegel zu beeinflussen.

## 6. Installation, Updates und kleinere Downloads

- [x] Größe des veröffentlichten Windows-Pakets messen und reproduzierbar dokumentieren: [Messbericht](docs/release-size.md). EXE: 4,18 MiB komprimiert; Download-Werkzeuge: 63,47 MiB. Slim-Paket und Installation auf Abruf stehen noch aus.

- [x] Windows-Einstellungen dauerhaft unter `%APPDATA%` speichern. Portable Nutzung kann mit `portable.txt` neben der EXE ihre Daten im Unterordner `WaveRust` ablegen. Ohne Marker bleibt der bestehende AppData-Pfad aktiv.
- [x] Für Releases neben der aktuellen portablen Version eine feste Installation anbieten.
- [x] Einen Update-Checker einbauen, der neue WaveRust-Versionen anzeigen kann.
- [x] Für fest installierte Windows-Versionen einen Update-Ablauf anbieten. Vorhandene Projekte und Einstellungen dabei erhalten.
- [x] Prüfen, ob ein eigener WaveRust-Installer sinnvoll und wartbar ist. Falls ja, einen passenden Installer bauen.
- [x] Release-Größe von EXE und Downloads untersuchen und messbar verkleinern. Die genannten 80 MB und 17 MB sind Beispiele, keine festen Ziele.
- [x] Prüfen, welche Laufzeit- und Feature-Werkzeuge (Deno, yt-dlp, Demucs und weitere) in der Release-Datei liegen müssen. Wo es zur Installation und Nutzerentscheidung passt, optionale Werkzeuge erst bei aktivierter Funktion laden und verwalten.
- [x] Verfügbarkeit, Download-Größe, Installationsort, Versionierung, Fehlerbehandlung und Offline-Nutzung optionaler Werkzeuge festlegen. Installierte Nutzung muss ohne erneutes Laden funktionieren.
- [ ] Portable und installierte Nutzung sowie Update, Abbruch, fehlende Internetverbindung und bestehende Nutzerdaten in passenden Plattformtests prüfen.

## 7. DAW-Modus und Timing-Werkzeuge

- [x] Eigener DAW-Arbeitsbereich mit Sample-Bibliothek, eigenen Ordnern und Takt-/Sechzehntel-Raster.
- [x] Linksklick setzt Clips direkt im Arrangement, Rechtsklick entfernt sie. Undo stellt sie wieder her.
- [x] Transienten erkennen, anzeigen, speichern und als Snap-Ziele nutzen.
- [x] Neue Kicks an erkannten Anschlägen setzen; Quellclip nur auf Wunsch stummschalten.
- [x] Warp-Marker am Clip bearbeiten und das Ergebnis im Hintergrund vorbereiten, mit Originalquelle, Projektspeicherung und Undo.
- [x] Polarität pro Kanal und Kanalversatz in Samples einstellen.
- [x] Loop-Bereich aus der Zeitauswahl speichern und bei der Wiedergabe nutzen.
- [x] VST3-Host mit passender Lizenz einbinden: Effektketten, Parameteransicht, Bypass, Reihenfolge, Zustand, isolierte Prozesse und Latenzausgleich.
- [ ] Native Windows-Abnahme und Kompatibilität mit den tatsächlich verwendeten VST3-Effekten prüfen. Der weitere macOS-Fenstertest war durch den gesperrten Mac blockiert.

## Prüfstand 0.4.5

- Neuer DAW-Arbeitsbereich und Timing-Werkzeuge: siehe [Bedienung und Prüfstand](docs/daw-workspace.md). Sample-Ordner, Links-/Rechtsklick für Clips im Arrangement, Transienten-Snapping, Kick-Ersatz, Warp-Marker, Polarität/Kanalversatz, Loop-Bereich und VST3-Effektketten sind im lokalen Teststand eingebaut. VST3 nutzt eine eigene Parameteransicht; native Plugin-Fenster sind nicht enthalten.

- Stretch/Pitch: Clip-FX → Stretch and pitch → Auf Clip anwenden. Vorbereitung läuft im Hintergrund; danach ersetzt der Player den Mix ohne Exportdialog. Originalquelle und Parameter bleiben gespeichert, auch im portablen Projekt und beim Schneiden.
- Installer: `WaveRust-Setup.exe` oder App mit `--install`. Pro Nutzer unter `%LOCALAPPDATA%\Programs\WaveRust`, Startmenü und Deinstallation ohne Löschung von AppData. Windows-Setup verwendet die bereits geladene EXE, kein zweiter Download nötig.
- Updates: Einstellungen → Allgemein. Versionsprüfung auf allen unterstützten Plattformen, integriertes Anwenden für feste Windows-Installation. macOS-App wird weiter per App-Paket ersetzt.
- Optionale Werkzeuge: Einstellungen → Allgemein → Optionale Funktionen. Verifizierte Deno/yt-dlp-Versionen; private Python-Laufzeit mit Demucs/PyTorch und htdemucs-Modell für macOS arm64 und Windows x64. Keine Änderung an System-Python oder PATH. Nach vollständiger Einrichtung arbeitet die Trennung offline.
- Automatisch geprüft: portable Projektdateien mit Stretch-Original, Undo, Installer-Syntax, Aktivierung/Rücknahme, fehlendes Netz und Abbruch der macOS-Prozessgruppe.
- Noch nicht belegbar auf diesem Mac: Windows-GUI, Windows-Lautstärkemixer und echte Windows-Installations-/Update-/Deinstallationsabläufe. Der konkrete Songfall benötigt weiterhin vom Nutzer bereitgestellte Audiodaten. Die offenen Kästchen oben bleiben dafür bewusst offen.
