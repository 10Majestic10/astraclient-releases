# Astra Client – Task List

Plan: [`tasks/plan.md`](plan.md). Reihenfolge = Priorität. Jede Aufgabe lässt das Projekt in lauffähigem Zustand.
Standard-Verifikation (gilt für jede Code-Aufgabe zusätzlich): `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`.

---

## Phase 0 – Vorbereitung & Spikes

### [x] T01: Azure-App registrieren und Minecraft-API-Zugang beantragen *(Nutzer, extern)* — ✅ Antrag abgeschickt, Freigabe ausstehend
**Description:** App-Registrierung in Microsoft Entra (öffentlicher Client, Redirect `http://127.0.0.1`), danach Mojang-Formular für Minecraft-API-Zugriff.
**Acceptance criteria:**
- [ ] Client-ID notiert (nicht geheim, kommt später in Config)
- [ ] Antrag bei Mojang abgeschickt
**Verification:** Bestätigungsmail vorhanden
**Dependencies:** None · **Scope:** XS

### [x] T02: Spike iced + shader-Widget — ✅ bestanden, siehe `spikes/iced-shader/NOTES.md` (Drag-Test durch Nutzer offen)
**Description:** Wegwerf-Projekt: iced-Fenster mit eingebettetem wgpu-Viewport, texturierter Würfel, Drag-Rotation, Repaint nur bei Eingabe.
**Acceptance criteria:**
- [ ] Würfel mit Nearest-Textur dreht sich per Maus
- [ ] Ohne Eingabe ~0 % CPU/GPU (Task-Manager)
- [ ] Gewählte iced-Version + Erkenntnisse in `spikes/iced-shader/NOTES.md`
**Verification:** `cargo run -p spike-iced-shader`, Task-Manager prüfen
**Dependencies:** None · **Files:** `spikes/iced-shader/*` · **Scope:** S

### [–] T03: Spike Velopack — **entfernt** (2026-11-22: kein Auto-Update-System). Code bleibt in der Git-Historie (Commit `860d3f2`).

### Checkpoint Phase 0
- [x] Framework iced bestätigt

---

## Phase 1 – Workspace-Grundlage

### [x] T04: Cargo Workspace anlegen — ✅ build/clippy/test/deny grün. **Abweichung:** nur `astra-core` + `astra-app` angelegt; `astra-render`, `astra-mc` entstehen mit ihrer Phase (keine leeren Crates). `astra-updater`, `xtask`, `astra-protocol` entfallen mit dem Auto-Update-System; `astra-server` nur bei News-Option B.
**Description:** Workspace mit `astra-app`, `astra-render`, `astra-mc`, `astra-core`, `astra-protocol`, `astra-server`, `xtask` (+ `astra-updater` nur falls T03 es verlangt). Toolchain gepinnt, Workspace-Lints, Release-Profil, `deny.toml`.
**Acceptance criteria:**
- [ ] `cargo build --workspace` grün
- [ ] `cargo deny check` grün
- [ ] Jede Crate hat eine `lib.rs`/`main.rs` mit Doc-Kommentar zu ihrer Verantwortung
**Verification:** Standard + `cargo deny check`
**Dependencies:** T02, T03 · **Files:** `Cargo.toml`, `rust-toolchain.toml`, `deny.toml`, `crates/*/Cargo.toml` · **Scope:** M

### [~] T05: CI-Pipeline — Workflow + `deny.toml` geschrieben, lokal alle Schritte grün. **Offen:** noch kein Git-Repo/Push, CI auf GitHub also nicht gelaufen. Server-Build-Check folgt mit `astra-server` (T25).
**Description:** GitHub Actions: fmt, clippy, test, cargo-deny auf Windows; Build-Check `astra-server` für aarch64-linux.
**Acceptance criteria:**
- [ ] Pipeline grün auf Push
- [ ] Fehlschlag bei Clippy-Warnung
**Verification:** Absichtliche Warnung → CI rot
**Dependencies:** T04 · **Files:** `.github/workflows/ci.yml` · **Scope:** S

### [x] T06: Pfade, Config, Logging (`astra-core`) — ✅ 7 Tests. Config merkt Fenstergröße. Panics landen im Log. **Verschoben:** `Secret<T>` → T19 (erst dort gibt es Secrets).
**Description:** `paths` (`%LOCALAPPDATA%\AstraClient\…`), `config` (TOML, atomarer Write), `logging` (tracing, rotierende Datei), `Secret<T>`.
**Acceptance criteria:**
- [ ] Config übersteht Abbruch beim Schreiben (atomarer Write, Test)
- [ ] `Secret<T>` erscheint in Debug/Log als `***` (Test)
- [ ] Logdatei wird angelegt
**Verification:** Standard
**Dependencies:** T04 · **Files:** `crates/astra-core/src/{paths,config,logging,secret}.rs` · **Scope:** M

### Checkpoint Phase 1
- [ ] CI grün (lokal ✅, GitHub offen) · [x] Graphify-Graph erzeugt (`graphify-out/`) · [ ] Review mit Nutzer

---

## Phase 2–4 – Shell, Design-System, Navigation

### [x] T07: Launcher-Shell mit Router — ✅ Fenster sichtbar nach ~400 ms, 117 MB RAM, 0 % CPU idle, Navigation per Test + Klick (Mods) geprüft, Schließen speichert Config.
**Description:** iced-App mit Tokio, `Route { Profile, Mods, Skins, Capes, Settings }`, Layout-Gerüst (Sidebar | Topbar + Hauptbereich + News-Spalte), Platzhalter-Inhalte.
**Acceptance criteria:**
- [ ] Alle Routen erreichbar
- [ ] Kein blockierender I/O-Aufruf in `update`/`view` (Code-Review)
- [ ] Kaltstart bis erster Frame < 800 ms (Release-Build)
**Verification:** Standard + manueller Start mit Zeitmessung im Log
**Dependencies:** T06 · **Files:** `crates/astra-app/src/{main,app,route}.rs` · **Scope:** M

### [~] T08: Design-Tokens und Basis-Widgets — ✅ `theme.rs` (Farben, Abstände, Radien, Schriftgrößen, Layout-Maße, Stile), DM Sans + OFL in `assets/fonts/`, lila Verlauf, Card, Nav-Item, `coming_soon()`; keine Farbe außerhalb `theme.rs` (grep); 3 WCAG-Kontrast-Tests. **Offen:** visuelle Abnahme durch Nutzer. **Abweichungen:** DM Sans statt Inter (UI/UX Pro Max „Premium Sans“); Pixel-Schrift → Phase 5 (Nametag); Primär-Button → Phase 8 („Spielen“); Chip → Phase 8 (Instanzen); Hover-Animationen ausgelassen (iced-Buttons wechseln sofort).
**Description:** Modul `theme` (Farben, Spacing, Radien, Schriften Inter + Pixel-Schrift), lila Hintergrund-Gradient, Basis-Widgets: Button, Card, Chip, SidebarItem; `ComingSoonView`.
**Acceptance criteria:**
- [ ] Keine Farbe außerhalb von `theme` hart kodiert (grep)
- [ ] Schrift-Lizenzen (OFL) im Repo abgelegt
- [ ] Visuelle Abnahme durch Nutzer (Screenshot)
**Verification:** Standard + Screenshot
**Dependencies:** T07 · **Files:** `crates/astra-app/src/theme/*`, `crates/astra-app/src/widgets/*`, `assets/fonts/*` · **Scope:** M

### Phase 3 v2 – Premium-Fundament (nach Freigabe von `docs/design/DESIGN.md`)
Jede Aufgabe: Screenshot-Vergleich mit dem Mockup, Kontrast-Tests grün, 0 % CPU im Leerlauf bleibt.

- [x] **T08a Tokens v2** – Ebenen, Radien, Glas, Motion, Schriften; **Fund:** iced mischt Transparenz linear → alle Overlay-Tokens umgerechnet + Test `linear_overlay_tokens_match_their_css_intent`; Kontrast-Test als Nutzungs-Tabelle (gedämpfter Text nie direkt auf dem Bühnenlicht).
- [x] **T08b Titelleiste** – DWM Dark-Mode, Caption-, Rahmen- und Textfarbe (`platform.rs`, `windows-sys` 0.61 – bereits im Baum). *Offen:* visuelle Prüfung durch Nutzer (Titelleiste ist per PrintWindow nicht abfotografierbar).
- [x] **T08c Bühne** – Hintergrund wird beim Start in ~10 ms generiert (kein Asset nötig, Dither gegen Banding), Glas-News-Panel. RAM 121 MB (+ ~0 ggü. vorher im Leerlauf gemessen).
- [x] **T08d Icons & Logo** – 17 Lucide-Icons (1,75 px, ISC-Lizenz abgelegt), Stern-Logo, Nav mit Icon + Label + Indikator.
- [x] **T08e Motion** – Seiten-Einblendung (6 px, 260 ms), Indikator wächst, Skeleton-Puls, Toast gleitet ein; Windows-Einstellung „Animationen anzeigen“ wird respektiert; Frames nur während Bewegung (Tests). *Nicht umgesetzt:* weiche Hover-Farbübergänge (iced-Buttons wechseln sofort) und Einstellung in der App (Einstellungsseite existiert noch nicht).
- [x] **T08f Komponenten** – `widget.rs`: primary/secondary/icon-Button, Tag, Skeleton, EmptyState, StateCard, Tooltip, News-Art, Fortschrittsring; Pill/Chip/Menu/Toast in den Views.
- [~] **T08g View-Aufteilung** – `view/` sidebar · topbar · stage · news + `model.rs`. **Kriterium verfehlt:** `App` hat 19 statt < 8 Kanten, weil Toast/Menü/Animation dort liegen (echter App-Zustand). Auslagern nur für die Kennzahl wäre Abstraktion ohne Nutzen → erneut prüfen, wenn News/Account echte Daten laden.
- [x] **T08h Gestaltete Zustände** – echter Zustand (abgemeldet, keine Instanzen, keine News) + Vorschau `ASTRA_PREVIEW=signed|loading|error` mit gekennzeichneten Beispieldaten; nicht gebaute Aktionen zeigen „Noch nicht verfügbar“-Toast statt nichts zu tun.

Messwerte: Fenster sichtbar ~450–540 ms · RAM 121 MB · CPU idle 0 ms / 10 s · Exe 13,2 MB · 23 Tests.

### [x] Navigation v2 (Version 0.3.2)
- [x] Route `Start` (Standard) vor Profile; Sidebar: Start · Profile · Mods · Skins · Capes · Einstellungen; Haus-Icon
- [x] `view/start.rs` (aus `stage.rs` verschoben: Skin, Spielen) – kein Erstellen, ohne Instanz „Zu den Instanzen“ → Profile
- [x] `view/profile.rs` neu: Seitenkopf „In Entwicklung“, Instanzliste, Auswahl, einziges „Neue Instanz erstellen“ (beim Laden deaktiviert)
- [x] Topbar ohne Instanzen; News nur auf Start (`Route::shows_news`)
- [x] Toter Code entfernt (Icon-Button, Tooltip, Glas-Quadrat, Ellipsis-Icon)
- [x] Version 0.3.2 (Workspace) → Sidebar „Version 0.3.2 / Vorabversion“, Log, Mockup, DESIGN.md
- [x] Vorschau erweitert: `ASTRA_PREVIEW=<zustand>@<seite>`, z. B. `signed@profile`
- [x] Tests: Startseite, Sidebar-Reihenfolge, News nur Start, „jede Funktion hat genau ein Zuhause“ (Quelltext-Wächter)

### Checkpoint Phase 3 v2
- [x] Screenshot der App neben dem Mockup · [ ] Review mit Nutzer

### [x] T09: Sidebar und Navigation — ✅ abgeschlossen in Version 0.5.0
- [x] Logo, Einträge Start · Profile · Mods · Skins · Capes, Einstellungen unten, Lucide-Icons
- [x] Aktiver Eintrag (Fläche, Akzentbalken, Gewicht, Animation), Hover
- [x] **Tastatur:** Strg+1…6 öffnet die Seiten in Sidebar-Reihenfolge, Strg+Tab / Strg+Umschalt+Tab blättert (mit Umlauf), Esc schließt Menü/Meldung (`shortcuts.rs`, 4 Tests). iced-0.14-Buttons sind nicht per Tab fokussierbar, deshalb globale Kürzel.

### Checkpoint Phase 2–4
- [x] Shell wie abgestimmt · [ ] Durchklicken durch Nutzer

---

## Phase 5 – 3D-Skin-Rendering

### [x] T10: Skin laden und Mesh — ✅
- `astra-core::skin`: Steve vom offiziellen Textur-Server, Cache `cache\skins\steve.png` (atomar), Prüfung als Vertrauensgrenze (≤ 256 KB, PNG, 64×64 oder 64×32), Legacy 64×32 → 64×64 mit gespiegelten linken Gliedmaßen; 4 Tests.
- `astra-core::http`: ein gemeinsamer `reqwest`-Client (rustls, Windows-Zertifikatsspeicher, Timeouts).
- `skin/mesh.rs`: 12 Quader (6 Teile + Überzug) im Standard-Layout, Classic/Slim; 3 Tests.
- **Abweichung:** kein eigenes Crate `astra-render`, sondern Modul `crates/astra-app/src/skin/` (ein Nutzer; Mesh trotzdem fensterlos testbar).

### [x] T11: 3D-Ansicht — ✅
- wgpu im iced-`shader`-Widget: 4× MSAA in eigene Textur, Auflösen, vormultipliziert auf die Bühne geblendet; Nearest-Sampling; Haupt-, Füll- und violettes Randlicht; Überzug mit Transparenz, beidseitig.
- Ziehen mit Trägheit, **← / → drehen in 30°-Schritten** (WCAG-Alternative zum Ziehen), Hinweis „Ziehen oder ← → zum Drehen“, Einblend-Drehung beim Laden.
- Bodenschatten aus der echten Projektion berechnet; Kamera-Tests (passt in jeder Drehung, nutzt > 70 % der Höhe).
- Zustände: lädt (Skeleton) · bereit (3D) · offline ohne Cache (flache Ersatzfigur + Hinweis).
- Gemessen: CPU im Leerlauf 0 ms / 16 s, RAM 144 MB, Fenster nach ~555 ms. Steht auf **Start** (Navigation v2), nicht mehr auf Profile.

### [~] T12: Nametag und Idle-Animation
- [x] Nametag in Pixel-Schrift (seit Phase 3), kein erfundener Name ohne Login
- [ ] Idle-Animation (Atmen/Armschwung) – **bewusst ausgelassen**: bräuchte dauerhaft Frames, und der Schalter dafür gehört auf die noch fehlende Einstellungsseite

### Checkpoint Phase 5
- [x] Screenshots geprüft · [ ] Skin-Darstellung vom Nutzer abgenommen

---

## ~~Phase 6 – Update-System~~ — entfällt (2026-11-22)
T13–T16 (signiertes Manifest, `xtask release`, Update-Flow, Rollback) sind gestrichen. Client-Versionen werden manuell über GitHub Releases verteilt (T38).

---

## Phase 7 – Microsoft-Auth

### [x] T17: OAuth PKCE mit Loopback *(Code fertig, echter Login durch Nutzer ausstehend)*
**Description:** System-Browser öffnen, Loopback-Listener auf `127.0.0.1:<random>`, `state`-Prüfung, Code-Tausch → MSA-Tokens.
**Acceptance criteria:**
- [ ] Login im Browser liefert Tokens
- [x] Falscher `state` → abgelehnt (Test)
- [x] Abbruch im Browser → sauberer UI-Zustand (Abbrechen-Chip, 5-min-Timeout)
**Verification:** Standard + manueller Login
**Dependencies:** T01, T06 · **Files:** `crates/astra-core/src/auth/{oauth,loopback}.rs` · **Scope:** M

### [x] T18: Xbox/XSTS/Minecraft-Kette *(Capes folgen mit Phase Capes)*
**Description:** XBL → XSTS → login_with_xbox → entitlements → profile; Fehlercodes auf verständliche Meldungen abbilden.
**Acceptance criteria:**
- [ ] Name, UUID, Skin-URL, Capes geladen
- [x] Bekannte XSTS-Fehler + fehlender Spielbesitz + fehlende Mojang-Freigabe → klare Meldung
**Verification:** Unit-Tests mit Fixture-Antworten + echter Login
**Dependencies:** T17 · **Files:** `crates/astra-core/src/auth/{xbox,minecraft}.rs` · **Scope:** M

### [x] T19: DPAPI-Token-Speicher, Refresh, Logout
**Description:** Refresh-Token per DPAPI verschlüsselt speichern, stiller Refresh beim Start, Logout löscht alles.
**Acceptance criteria:**
- [x] Kein Token im Klartext auf der Platte (Test)
- [ ] Login übersteht Neustart
- [x] Abgelaufener Refresh → „Sitzung abgelaufen“, Token gelöscht; offline bleibt der Spieler angemeldet
**Verification:** Standard + manuell
**Dependencies:** T18 · **Files:** `crates/astra-core/src/auth/store.rs` · **Scope:** S

### [x] T20: Account-Bereich in der oberen Leiste + echter Skin (Avatar = Gesicht des Skins)
**Description:** Nicht angemeldet: „Mit Microsoft anmelden“. Angemeldet: Avatar, Name, Status, Menü mit Logout. Profile-Ansicht zeigt echten Skin + Nametag.
**Acceptance criteria:**
- [ ] Beide Zustände wie abgestimmt
- [ ] Gecachter Skin/Name sofort beim Start sichtbar
**Verification:** Manuell
**Dependencies:** T19, T12 · **Files:** `crates/astra-app/src/views/{topbar,account}.rs` · **Scope:** S

### Checkpoint Phase 7
- [ ] Login/Logout/Refresh end-to-end · Review mit Nutzer

---

## Phase 8 – Instance-Management — ✅ umgesetzt in Vorabversion 0.7.0 (Plan-Phase 7)

### [x] T21: Download-Manager
Parallel (8), SHA-1-geprüft, atomar geschrieben (`name.ext.tmp`, kollisionsfrei – Test), 3 Versuche, Fortschritt pro Datei. `astra-core/src/minecraft/download.rs`.

### [x] T22: Versionen, Assets, Libraries, Java-Runtime
Mojang-Manifest (offline: Cache), Versions-JSON inkl. Vererbung, Regeln/Argumente, Assets (auch Legacy), Log4j-Konfiguration, Java aus Mojangs Runtime-Manifest. Zweiter Start lädt nichts neu.

### [x] T23: Instanzen anlegen und starten
`instances\<id>\instance.toml` + `minecraft\`; Start mit frischem Token, Log nach `logs\launcher.log`, früher Absturz → verständlicher Fehler. Smoke-Test (ignored, echtes Netz): Vanilla 1.21.4, Fabric 1.21.4, NeoForge 1.21.1 laufen 45 s stabil.

### [x] T24: Instanzen unter Profile + Spielen
Kartenraster, „Neue Instanz erstellen“ (Eigenes Profil / Aus Datei), Instanzansicht, Spielen mit Fortschritt auf Profile und Start.

### [x] T29: Loader
Fabric/Quilt über Meta-API, Forge (≥ 1.13) und NeoForge über den offiziellen Installer (headless). Inkompatible Kombinationen im Dialog gesperrt mit Grund.

### [x] T30: Inhalte + Modrinth
Mods/Resourcepacks/Shader/Datapacks (pro Welt) mit Metadaten, an/aus (Mods), Entfernen mit Bestätigung; Modrinth-Browser mit Instanz-Filtern, Sortierung, „Mehr laden“, Abhängigkeiten, Erkennung installierter Inhalte per Hash; Iris-Installation für Shader.

### [x] T30b: Import
`.mrpack` (Hosts/Hash/Pfade geprüft), Prism/MultiMC (.zip), CurseForge (.zip: ohne Mod-Downloads, Hinweis).

### [x] T30c: Instanz-Einstellungen
Name, Version, Loader (+ Version), Java automatisch/eigener Pfad, RAM (Grenze = System-RAM), JVM-Argumente, Fenstergröße/Vollbild, Ordner öffnen, Löschen mit Bestätigung.

### Checkpoint Phase 8
- [x] Vom leeren Rechner bis ins Spiel nur über Astra (Smoke-Test)
- [ ] Review mit Nutzer (echter Login, Modrinth-Installation, Import)

Offen/später: CurseForge-Downloads (API-Schlüssel), Instanz-Icons, Export, Forge < 1.13.

---

## Phase 7.1 — ✅ umgesetzt in Vorabversion 0.7.1

### [x] Abhängigkeiten mit echtem Instanzzustand
Installierte Inhalte werden zum Installationszeitpunkt per Hash bei Modrinth erkannt (nicht mehr nur die aktuelle Kategorie, kein Wettlauf mit dem Laden). Passende Abhängigkeiten → keine Rückfrage; unpassende (Version/Loader, exakt geforderte Version) → Konflikt mit Ersetzen-Option. Tests + Live-Check (Continuity: Fabric API „bereits installiert“).

### [x] Mod-Updates
`version_files/update` mit Loader + Minecraft-Version der Instanz; nie Downgrades; neue Abhängigkeiten werden mitinstalliert; neue Datei wird hash- und inhaltsgeprüft, erst dann ersetzt sie die alte (deaktivierte bleiben deaktiviert).

### [x] Astra Mods + Astra FPS Boost
Eigene Fabric-Mod (`mods/astra-fps-boost`, Java, Mojang-Namen; Builds für 1.21.7–1.21.11 und 26.1–26.3), im Launcher eingebettet. Funktionen: FPS-Grenze neuer Instanzen aufheben, Hintergrund-Drosselung (30 FPS ohne Fokus), Telemetrie aus, ZGC-Profil (seit 0.10.1 entfernt, siehe `docs/performance.md`). Messung 1.21.11, 1280×720, eigene Welt (45 s nach 15 s Aufwärmen): neue Vanilla-Instanz 112 FPS → mit Astra FPS Boost 585–663 FPS. Ohne Mod, aber gleiche Einstellungen: 578–678 FPS (der Mod-Code selbst ist FPS-neutral). ZGC: 0,1 %-Perzentil 10,4–11,1 ms statt 12,7–13,6 ms. Netzwerk: nichts zu gewinnen (Vanilla setzt TCP_NODELAY), nur weniger Telemetrie-Requests.

### [x] Startparameter pro Instanz (Einstellungen → Erweitert)

### [ ] Welt-Bug „Instanz schließt nach Speichern“
Analyse: Launcher unbeteiligt (Exit-Code 0, sauberes `Stopping!` direkt nach dem Speichern, keine Start-/Stop-Signale vom Launcher). Verdacht VulkanMod 0.6.8 + Not Enough Vulkan. Gegenprobe durch Nutzer (beide deaktivieren) steht aus.

---

## Phase 9 – News + Admin (Option A gewählt: GitHub, kein eigener Server – siehe plan.md §8)

### [x] T25: News-Repo und Format — ✅ `10Majestic10/astraclient-news` (privat), README als Admin-Anleitung
**Description:** Eine Markdown-Datei pro News mit Kopfdaten (`title`, `publish_at`, `status: draft|published|retracted`, optional `image`); Bildordner; Beispiel-News; Kurzanleitung für Admins (Erstellen, Bearbeiten, Löschen, Veröffentlichen, Zurückziehen im GitHub-Web-Editor).
**Acceptance criteria:**
- [ ] Ein Admin kann ohne Claude Code und ohne Client eine News anlegen und zurückziehen
- [ ] Repo privat, 2FA und Branch-Schutz aktiv
**Dependencies:** None · **Files:** (News-Repo) `news/*.md`, `README.md` · **Scope:** S

### [x] T26: Build-Action: prüfen + `news.json` veröffentlichen — ✅ `scripts/build.mjs` + 4 Tests; Ziel: `gh-pages` von `astraclient-releases` per Deploy-Key
**Description:** GitHub Action bei Push und stündlich: validiert jede Datei (Pflichtfelder, Datum, Status, Bildtyp ≤ 1 MB), baut `news.json` nur aus `published` mit `publish_at <= jetzt`, veröffentlicht mit Bildern auf GitHub Pages.
**Acceptance criteria:**
- [ ] Entwürfe, zurückgezogene und zukünftige News erscheinen nie in `news.json` (Test mit Beispieldateien)
- [ ] Ungültige Datei → Build rot, bisherige `news.json` bleibt online
**Dependencies:** T25 · **Files:** (News-Repo) `.github/workflows/publish.yml`, Build-Skript · **Scope:** M

### [x] T28: News-Panel im Client — ✅ `astra-core::news` (ETag, Cache, Zeitfilter, Bildprüfung), Lesansicht mit Markdown ohne Roh-HTML, Links nur nach Bestätigung
**Description:** Rechte Spalte mit Karten (Bild lazy, Titel, Datum), Detailansicht, Cache + Revalidierung; Markdown ohne Roh-HTML; Links nur nach Bestätigung.
**Acceptance criteria:**
- [ ] Offline → gecachte News, kein Fehler-Popup
- [ ] Admin veröffentlicht → erscheint nach Neustart/Refresh im Client
**Verification:** Manuell end-to-end
**Dependencies:** T26, T07 · **Files:** `crates/astra-core/src/news.rs`, `crates/astra-app/src/view/news.rs` · **Scope:** M

### Checkpoint Phase 9
- [ ] News-Workflow end-to-end · Review mit Nutzer

---

## Phase 10 – Mods / Skins / Capes / Profile-Ausbau — ✅ umgesetzt in Vorabversion 0.9.0 (Plan-Phase 9)

### [x] T29: Fabric-Loader für Instanzen — ✅ seit 0.7.0

### [x] T30: Mods-Ansicht — ✅ global über ganz Modrinth (`mods/`): Suche (300 ms entprellt, Generationszähler gegen veraltete Antworten), Filter Modloader/Version/Kategorie (Listen von Modrinth), Sortierung, „Mehr laden“, Icon-Cache, Lade-/Leer-/Fehlerzustände. „Installieren“ öffnet „Zu welcher Instanz hinzufügen?“ mit Zustand pro Instanz (Installiert / Update / Nicht kompatibel + Grund); Plan mit Abhängigkeiten/Konflikten wie im Instanz-Browser (gemeinsames `ui::plan_review`). Live geprüft: Sodium → Fabric 1.21.11, danach Iris ohne Rückfrage (Sodium erkannt).

### [x] T31: Skins-Ansicht — ✅ Bibliothek (`astra-core::skins`, validiert + neu kodiert, SHA-1 als Name, Duplikate zusammengeführt), 3D-Vorschau, Classic/Slim, Entfernen mit Rückfrage, Kontoskin als „Aktiv“ erkannt (Pixelvergleich) und speicherbar. „Aktivieren“ = Mojang-API (`/minecraft/profile/skins`, Multipart). *Nicht live ausgelöst (würde den echten Kontoskin ändern).*

### [x] T32: Capes-Ansicht — ✅ **eigene** Astra-Capes statt Mojang-Capes: Katalog-Repo + GitHub Pages, Cloudflare Worker + KV, Nachweis per Mojang-Spielerzertifikat, Galerie mit Kategorien/Suche/Sperren, Cape im 3D-Modell. Sichtbarkeit im Spiel: Cape Provider + Mod „Astra Capes“ (Astra Mods). Live geprüft: Cape setzen → Textur über die Cape-Provider-URL → zurücksetzen. *Im Spiel (Cape Provider rendert das Cape) noch nicht gesehen.*

### [ ] T33: Profile-Ausbau
**Acceptance criteria:** [ ] Account-Details, Spielzeit pro Instanz, zuletzt gespielt · **Dependencies:** T24 · **Scope:** S

### Checkpoint Phase 10
- [ ] Alle Sidebar-Bereiche mit Kernfunktion · Review mit Nutzer

---

## Phase 11 – Performance

### [x] T34: Budgets messen — ✅ `tools/perf.ps1` (pro Seite: bis Fenster, RAM, CPU im Leerlauf), Ergebnisse in `docs/performance.md`. CI-Überwachung bewusst nicht (Runner ohne GPU/Fenster).
**Acceptance criteria:** [ ] Start < 800 ms · RAM idle < 150 MB · CPU idle ≈ 0 % · Messung reproduzierbar dokumentiert · **Dependencies:** T28, T24 · **Scope:** M

### [x] T35: Profilieren und optimieren — ✅ 0.10.0: Mod-Erkennung 446 → 190 ms, wiederholt 447 → 4 ms (156 Jars); Mod-Icons verkleinert (≈ 7 → 2 MB pro 40 Treffer). Alle Budgets erfüllt.
**Acceptance criteria:** [ ] Alle Budgets erfüllt; Änderungen mit Vorher/Nachher-Zahlen · **Dependencies:** T34 · **Scope:** M

---

## Phase 12 – Testing / Security / Release

### [x] T36: Fuzzing der Parser — ✅ `astra-core/src/fuzz.rs` (10 Ziele, Stable, Profil `fuzz`). 2 Funde behoben (Bibliothekspfad mit `..`, Überlauf im Zertifikats-Zeitstempel). Details: `docs/security.md`
**Acceptance criteria:** [ ] Fuzz-Targets für Versions-JSON, `news.json`, Archiv-Pfade; 1 h ohne Crash · **Dependencies:** T22, T28 · **Scope:** S

### [x] T37: Security-Review — ✅ `docs/security.md`. Behoben: Forge-/NeoForge-Installer werden vor dem Ausführen gegen die Maven-SHA-1 geprüft
**Acceptance criteria:** [ ] Review von Auth, Token-Speicher, News-Verarbeitung, Rechten im News-Repo; alle kritischen Funde behoben · **Dependencies:** T35 · **Scope:** M

### [~] T38: Release 1.0 (manuelle Verteilung) — `tools/release.ps1` baut ZIP + SHA-256 + Release Notes + Download-Seite (`release/`). Offen: GitHub Release + Seite veröffentlichen (nach Freigabe), Testversion an Tester
**Acceptance criteria:** [ ] Release-Build als ZIP/Installer in GitHub Releases mit SHA-256 in den Release Notes; Installation in einen anderen Ordner als die Nutzerdaten; Download-Seite mit SmartScreen-Hinweis; Testversion an Tester · **Dependencies:** T37 · **Scope:** M

### [x] T39: Astra Visuals (1.1.0) — ✅ Fabric-Mod `mods/astra-visuals` für MC 1.21.11 (Fabric API 0.141.7). Module: Polarlicht, Glühwürmchen, Vollhelligkeit, Blockrahmen, Partikelspur, Sprungkreise, Zoom, Messer (Karambit/Butterfly × 4 Skins, Zieh-/Ansehen-Animation), Fadenkreuz, HUD (FPS, CPS, Koordinaten, Tasten). Menü per Button im Pausenmenü oder Rechts-Shift, Suche, HUD-Editor mit Einrasten, `config/astra-visuals.json` (atomar, fehlertolerant). Als Astra Mod im Launcher (braucht Fabric API).

### [x] T39b: Astra Visuals 1.1.0 Überarbeitung — ✅ Eigene Effekt-Texturen (`tools/fx_textures.py`) und additive Textur-Pipeline statt Minecraft-Partikel: Polarlicht als gefaltete Lichtvorhänge mit Strahlen am Nordhimmel, Glühwürmchen-Schwarm mit eigener Simulation (Flugbahnen, Blinken, Ein-/Ausblenden), Lichtspur als Band + Funkelsterne, Sprung-Sigil. Fullbright über den Helligkeitsfaktor der Lightmap (verträgt Gamma Utils), Custom Crosshair Mod wird bei aktivem Astra-Fadenkreuz ausgeblendet. Messer neu (`tools/knife_assets.py`, 64-px-Skins inkl. Smaragd): Butterfly aus drei Teilen mit Zieh-, Leerlauf-, Schlag- und Ansehen-Animation, Karambit-Spins. 3D-Skins (`tools/skin_models.py`): Astronaut, Roboter Bolt, Kristallgolem, Geist – ersetzen das Spielermodell inkl. Arm, Galerie mit Live-Vorschau. Menü: Icons, Filter-Chips, Leer-Zustand, runde Ecken, Version aus den Metadaten. Launcher entfernt beim Installieren ältere Versionen desselben Astra-Mods. Gametests: `ASTRA_TEST=fx|knife|skin|gui|probe`, Haupttest inkl. Respawn, Pausenmenü, Weltwechsel.
**Acceptance criteria:** [x] Client-Gametest `gradlew runClientGameTest` grün: kein Button im Titelbildschirm, echte Klicks auf Schalter/Chips/Regler/Farben, Suche, HUD-Editor-Drag, Speichern + Laden, 5 kaputte Configs ohne Absturz, Welt mit allen Modulen (Screenshots in `build/run/clientGameTest/screenshots`) · [ ] Abnahme durch Nutzer im echten Launcher

### Checkpoint: Complete
- [ ] Alle Akzeptanzkriterien erfüllt · Release 1.0 freigegeben
