# Astra Client 1.3.0 veröffentlichen (Astra Clips)

**Vorher müssen 1.2.0 und 1.2.1 veröffentlicht sein** (Anleitungen `Astra-1.2.0-veroeffentlichen.md`
und `Astra-1.2.1-veroeffentlichen.md`). Schritt 3 der 1.2.1-Anleitung („Code sichern“) kannst du
überspringen, wenn du 1.3.0 direkt danach veröffentlichst – der Commit unten sichert alles zusammen.
Das fertige Paket liegt in `C:\Users\mika1\Downloads\Astra-1.3.0-Release\`.
Jeden Befehl einzeln in PowerShell ausführen.

## Was 1.3.0 bringt

**Astra Clips** speichert besondere Momente rückwirkend als Video:

- Im Launcher die neue Seite **Clips** öffnen und Clips einschalten (standardmäßig aus).
- Beim Spielen hält Astra die letzten Sekunden im Arbeitsspeicher bereit (5–120 Sekunden,
  Standard 30). Ein Druck auf die Clip-Taste (Standard **F8**) speichert sie als MP4 mit Spielsound.
  Das Spiel läuft dabei einfach weiter.
- Die Taste wirkt nur, solange das Spiel im Vordergrund ist. Ist sie im Spiel schon belegt, warnt
  die Clips-Seite.
- Aufgenommen wird nur das Minecraft-Fenster (ohne Titelleiste) und nur der Ton von Minecraft –
  kein Mikrofon, kein Discord, keine anderen Programme. Nichts wird hochgeladen.
- Die Grafikkarte kodiert das Video (NVIDIA, AMD, Intel); ohne passende Grafikkarte übernimmt der
  Prozessor.
- Clips landen in `Videos\Astra Client\Clips\Jahr\Monat\AstraClip_2026-12-11_21-42-15.mp4`
  (Ordner änderbar). Die Clips-Seite zeigt sie mit Vorschaubild, Länge, Datum und Instanz – mit
  Suche, Sortierung, Filter, Abspielen, Umbenennen, im Explorer zeigen und Löschen (Papierkorb).
- Mit Astra Visuals erscheint im Spiel oben rechts „Clip wird gespeichert …“ und dann
  „Clip gespeichert · 30 Sekunden · 18:42“. Ohne Astra Visuals bestätigt ein Windows-Ton.
- Einstellungen auf der Clips-Seite gelten ab dem nächsten Start einer Instanz.

## 1. Launcher 1.3.0 veröffentlichen

```powershell
cd C:\Users\mika1\Downloads\Astra-1.3.0-Release
```

```powershell
gh release create v1.3.0 AstraClient-1.3.0-windows-x64.zip SHA256SUMS.txt -R 10Majestic10/astraclient-releases -t "Astra Client 1.3.0" -F RELEASE_NOTES.md
```

(Oder im Browser wie bei 1.2.0, mit Tag `v1.3.0`.)

## 2. Code sichern (1.2.0, 1.2.1 und 1.3.0 zusammen)

```powershell
cd C:\Users\mika1\astraclient
```

```powershell
git add -A
```

```powershell
git commit -m "1.2.0 bis 1.3.0: Cape-Sammlung, Astra-Spieler im Nametag, Astra Clips"
```

```powershell
git push
```

## 3. Kurz testen

1. Den Launcher 1.3.0 starten: unten links steht **Vollversion 1.3.0**, in der Seitenleiste gibt es
   **Clips**.
2. **Clips** öffnen, Clips einschalten.
3. Eine Instanz starten, eine Welt betreten, etwas spielen und **F8** drücken. Oben rechts erscheint
   „Clip gespeichert“ (mit Astra Visuals).
4. Zurück im Launcher unter **Clips**: der Clip erscheint nach wenigen Sekunden. Auf das Bild
   klicken – er läuft im normalen Videoplayer, mit Ton.

## Wenn etwas schiefgeht

- **F8 tut nichts:** Ist Clips eingeschaltet, *bevor* die Instanz gestartet wurde? Ist das Spiel
  im Vordergrund? Nach ein paar Sekunden Spielen erneut versuchen.
- **Kein Ton im Clip:** Auf der Clips-Seite „Spielsound aufnehmen“ prüfen. Ältere Windows-Versionen
  (vor Windows 10 2004) können den Ton eines einzelnen Programms nicht aufnehmen – der Clip wird
  dann ohne Ton gespeichert.
- **„Nicht genug Speicherplatz“:** Auf dem Laufwerk des Clip-Ordners Platz schaffen oder auf der
  Clips-Seite einen anderen Ordner wählen.
- **Details zu Fehlern** stehen im Launcher-Log: `%LOCALAPPDATA%\AstraClient\logs`.
