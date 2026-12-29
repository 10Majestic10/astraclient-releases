# Performance (Phase 10, Vorabversionen 0.10.0 und 0.10.1)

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

## 0.10.1: weniger FPS im Spiel seit 0.10.0 – Ursache und Behebung

**Nicht die Ursache:** der Code aus 0.10.0 (Icons verkleinern, Mod-Hashes merken). Er läuft nur in
Launcher-Ansichten. Während Minecraft läuft, wartet der Launcher nur auf den Prozess
(`child.wait()`): kein Frame-Abo, kein Timer, kein Polling (gemessen 0,00–0,03 % CPU im Leerlauf).

**Die Ursache:** Was eine *neu angelegte* Instanz seit 0.9.0/0.10.0 über „Astra Mods“ bekommt:

1. **Generational ZGC** (`-XX:+UseZGC -XX:+ZGenerational`, 26.x: `-XX:+UseZGC`) aus dem
   FPS-Boost-Profil. Gemessen hatte ich ZGC in 0.7.1 nur mit Vanilla + FPS Boost. ZGC arbeitet
   nebenläufig mit Lese-Barrieren: Das kostet dauerhaft CPU-Zeit im Spiel-Thread. Mit 161 Mods
   und nur 4 GB Heap bleibt dem Sammler wenig Luft (Gefahr von „allocation stalls“). Mojangs
   Launcher und die JVM nehmen standardmäßig G1.
2. **Cape Provider mit allen Standard-Quellen**: Neben Astra fragt er für jeden Spieler auch
   MinecraftCapes ab (zusätzliche Downloads und Texturen auf vollen PvP-Servern). In deinem Pack
   meldet er zusätzlich einen Konflikt mit der Mod CICADA.

**Behebung (0.10.1):**

- Astra FPS Boost setzt keine GC-Flags mehr; die JVM nutzt wieder G1.
- Instanzen, in denen Astra die ZGC-Flags selbst eingetragen hat, werden beim nächsten Start
  bereinigt – nur wenn die JVM-Argumente noch genau so sind, wie Astra sie geschrieben hat.
  Eigene Einstellungen bleiben unangetastet.
- Cape Provider fragt in Astra-Instanzen nur noch den Astra-Cape-Dienst ab (Minecraft-Capes
  zeigt er weiterhin). Bestehende Instanzen werden nur umgestellt, solange die Liste noch Cape
  Providers unveränderte Erstauswahl ist.

**Nicht gemessen:** Spiel-FPS vorher/nachher. Messläufe mit einer Kopie des Modpacks
(`fps_benchmark_instance`) waren ohne Fensterfokus nicht aussagekräftig (Minecraft bzw.
`dynamic-fps` drosseln auf 10–15 FPS) und wurden auf Wunsch nicht im Vordergrund wiederholt.
Zum Nachmessen:
`ASTRA_BENCH_NAME=x ASTRA_BENCH_FROM=<instanz> ASTRA_BENCH_WORLD_NAME=<welt> ASTRA_BENCH_REMOVE=dynamic-fps ASTRA_BENCH_JVM=<flags> cargo test --release -p astra-core fps_benchmark_instance -- --ignored --nocapture`
(Spielfenster muss im Vordergrund bleiben).

