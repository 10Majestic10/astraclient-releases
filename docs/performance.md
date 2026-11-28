# Performance (Phase 10, Vorabversion 0.10.0)

Budgets aus dem Plan: **Start < 800 ms · RAM im Leerlauf < 150 MB · CPU im Leerlauf ≈ 0 %**.

## So wird gemessen

```powershell
cargo build --release
.\tools\perf.ps1
```

Das Skript startet den Release-Build nacheinander auf jeder Seite (`ASTRA_PREVIEW=real@<seite>`),
misst die Zeit bis zum Fenster, wartet 8 s (Laden, Intro, Netzwerk) und misst dann 10 s Leerlauf:
Working Set, privater Speicher und CPU-Zeit.

Großes Modpack: `ASTRA_BENCH_JARS=<ordner mit jars> cargo test --release -p astra-core bench_big_modpack -- --ignored --nocapture`
(kopiert die Jars 4×, misst Inhalts-Scan und Hashing).

## Ergebnis (Windows 11, Release, 1280 × 800)

| Seite | bis Fenster | RAM (Working Set) | CPU im Leerlauf |
|---|---|---|---|
| Start | 659 ms (kalt) | 138 MB | 0,03 % |
| Profile | 451 ms | 127 MB | 0,01 % |
| Mods | 508 ms | 141 MB | 0,01 % |
| Skins | 464 ms | 132 MB | 0,00 % |
| Capes | 452 ms | 133 MB | 0,00 % |

Alle Budgets erfüllt. Im Leerlauf zeichnet die App nichts (keine Frame-Subscription ohne Animation,
3D nur bei Eingabe oder Nachlaufen).

## Optimierungen in 0.10.0 (vorher → nachher)

| Was | Vorher | Nachher | Wie |
|---|---|---|---|
| Installierte Mods erkennen, 156 Jars / 227 MB | 446 ms | 190 ms | Nur Dateipfade lesen (`content::paths`) statt jede Jar zu öffnen, Metadaten und Icons zu lesen |
| … dasselbe erneut (Dialog „Zu welcher Instanz…“, Instanzansicht, Updates) | 447 ms | 4 ms | SHA-1 pro Datei gemerkt (Pfad + Größe + Änderungszeit) |
| Mod-Icons, 40 Treffer der Mods-Seite | 7,1 MB dekodiert | ≈ 2 MB (berechnet) | Icons beim Laden auf höchstens 112 px (Instanz-Browser 96 px, Mod-Liste 80 px) verkleinert, außerhalb des UI-Threads |

Der Dialog „Zu welcher Instanz hinzufügen?“ prüft jede Instanz zweimal (installiert, Updates):
bei einem großen Modpack pro Instanz vorher ≈ 0,9 s, jetzt ≈ 0,2 s beim ersten und ≈ 0 s bei jedem
weiteren Öffnen.

## Bewusst nicht gemacht

- Überwachung in CI: GitHub-Runner haben keine GPU/kein Fenster; die Messung bleibt ein Skript.
- Virtuelle Listen: Ergebnisse kommen seitenweise („Mehr laden“, 20 pro Seite), Raster sind 2D.
