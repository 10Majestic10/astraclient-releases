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

## Phase 8 – Instance-Management

### [ ] T21: Download-Manager
**Description:** Parallele Downloads (Semaphore), Streaming in `.part` mit Hash-Prüfung, atomares Rename, Retry mit Backoff, Fortschritts-Channel.
**Acceptance criteria:**
- [ ] Hash-Fehler → Retry, danach Fehler; `.part` nie als fertig gewertet (Test)
**Verification:** `cargo test -p astra-core`
**Dependencies:** T06 · **Files:** `crates/astra-core/src/download.rs` · **Scope:** S

### [ ] T22: Versionen, Assets, Libraries, Java-Runtime
**Description:** Piston-Meta-Manifest, Versions-JSON, Assets/Libraries in `shared\`, passende Java-Runtime aus Mojangs Runtime-Manifest.
**Acceptance criteria:**
- [ ] Vollständiger Download einer Vanilla-Version, alle Hashes geprüft
- [ ] Zweiter Download derselben Version lädt nichts neu
**Verification:** Integrationstest (ignored, mit Netz) + manuell
**Dependencies:** T21 · **Files:** `crates/astra-mc/src/{manifest,version,assets,java}.rs` · **Scope:** M

### [ ] T23: Instanzen anlegen und starten
**Description:** `instances\<uuid>\instance.toml` + eigenes `game\`; Launch-Argumente auflösen, Prozess starten/stoppen, Log-Capture.
**Acceptance criteria:**
- [ ] Vanilla startet und ist online spielbar (mit Login aus T19)
- [ ] Zwei Instanzen teilen keine veränderlichen Dateien (Test)
**Verification:** Standard + manueller Spielstart
**Dependencies:** T22, T19 · **Files:** `crates/astra-mc/src/{instance,launch}.rs` · **Scope:** M

### [ ] T24: Instanz-Chips und Spielen-Button
**Description:** Topbar-Chips (Icon + Name, „+“-Chip mit Anlegen-Dialog), Auswahl; „Spielen“-Button in Profile startet ausgewählte Instanz, Fortschritt/Status sichtbar.
**Acceptance criteria:**
- [ ] Anlegen, Auswählen, Starten, Stoppen aus der UI
- [ ] Button deaktiviert mit Hinweis ohne Login/Instanz
**Verification:** Manuell
**Dependencies:** T23, T20 · **Files:** `crates/astra-app/src/views/{topbar,instances,profile}.rs` · **Scope:** M

### Checkpoint Phase 8
- [ ] Vom leeren Rechner bis ins Spiel nur über Astra · Review mit Nutzer

---

## Phase 9 – News + Admin (Option A gewählt: GitHub, kein eigener Server – siehe plan.md §8)

### [ ] T25: News-Repo und Format *(Nutzer legt privates Repo `astraclient-news` an)*
**Description:** Eine Markdown-Datei pro News mit Kopfdaten (`title`, `publish_at`, `status: draft|published|retracted`, optional `image`); Bildordner; Beispiel-News; Kurzanleitung für Admins (Erstellen, Bearbeiten, Löschen, Veröffentlichen, Zurückziehen im GitHub-Web-Editor).
**Acceptance criteria:**
- [ ] Ein Admin kann ohne Claude Code und ohne Client eine News anlegen und zurückziehen
- [ ] Repo privat, 2FA und Branch-Schutz aktiv
**Dependencies:** None · **Files:** (News-Repo) `news/*.md`, `README.md` · **Scope:** S

### [ ] T26: Build-Action: prüfen + `news.json` veröffentlichen
**Description:** GitHub Action bei Push und stündlich: validiert jede Datei (Pflichtfelder, Datum, Status, Bildtyp ≤ 1 MB), baut `news.json` nur aus `published` mit `publish_at <= jetzt`, veröffentlicht mit Bildern auf GitHub Pages.
**Acceptance criteria:**
- [ ] Entwürfe, zurückgezogene und zukünftige News erscheinen nie in `news.json` (Test mit Beispieldateien)
- [ ] Ungültige Datei → Build rot, bisherige `news.json` bleibt online
**Dependencies:** T25 · **Files:** (News-Repo) `.github/workflows/publish.yml`, Build-Skript · **Scope:** M

### [ ] T28: News-Panel im Client
**Description:** Rechte Spalte mit Karten (Bild lazy, Titel, Datum), Detailansicht, Cache + Revalidierung; Markdown ohne Roh-HTML; Links nur nach Bestätigung.
**Acceptance criteria:**
- [ ] Offline → gecachte News, kein Fehler-Popup
- [ ] Admin veröffentlicht → erscheint nach Neustart/Refresh im Client
**Verification:** Manuell end-to-end
**Dependencies:** T26, T07 · **Files:** `crates/astra-core/src/news.rs`, `crates/astra-app/src/view/news.rs` · **Scope:** M

### Checkpoint Phase 9
- [ ] News-Workflow end-to-end · Review mit Nutzer

---

## Phase 10 – Mods / Skins / Capes / Profile-Ausbau

### [ ] T29: Fabric-Loader für Instanzen
**Acceptance criteria:** [ ] Fabric-Instanz anlegen + starten · **Dependencies:** T23 · **Scope:** S

### [ ] T30: Mods-Ansicht (Modrinth, pro Instanz)
**Acceptance criteria:** [ ] Suchen, installieren, entfernen, aktivieren/deaktivieren; Hash-geprüft · **Dependencies:** T29 · **Scope:** M

### [ ] T31: Skins-Ansicht
**Acceptance criteria:** [ ] Skin hochladen (Classic/Slim), Vorschau im 3D-Viewer, aktiv setzen via Mojang-API · **Dependencies:** T20 · **Scope:** M

### [ ] T32: Capes-Ansicht
**Acceptance criteria:** [ ] Besessene Capes anzeigen, aktiv setzen/entfernen, Cape im 3D-Modell · **Dependencies:** T31 · **Scope:** S

### [ ] T33: Profile-Ausbau
**Acceptance criteria:** [ ] Account-Details, Spielzeit pro Instanz, zuletzt gespielt · **Dependencies:** T24 · **Scope:** S

### Checkpoint Phase 10
- [ ] Alle Sidebar-Bereiche mit Kernfunktion · Review mit Nutzer

---

## Phase 11 – Performance

### [ ] T34: Budgets messen und in CI überwachen
**Acceptance criteria:** [ ] Start < 800 ms · RAM idle < 150 MB · CPU idle ≈ 0 % · Messung reproduzierbar dokumentiert · **Dependencies:** T28, T24 · **Scope:** M

### [ ] T35: Profilieren und optimieren
**Acceptance criteria:** [ ] Alle Budgets erfüllt; Änderungen mit Vorher/Nachher-Zahlen · **Dependencies:** T34 · **Scope:** M

---

## Phase 12 – Testing / Security / Release

### [ ] T36: Fuzzing der Parser
**Acceptance criteria:** [ ] Fuzz-Targets für Versions-JSON, `news.json`, Archiv-Pfade; 1 h ohne Crash · **Dependencies:** T22, T28 · **Scope:** S

### [ ] T37: Security-Review
**Acceptance criteria:** [ ] Review von Auth, Token-Speicher, News-Verarbeitung, Rechten im News-Repo; alle kritischen Funde behoben · **Dependencies:** T35 · **Scope:** M

### [ ] T38: Release 1.0 (manuelle Verteilung)
**Acceptance criteria:** [ ] Release-Build als ZIP/Installer in GitHub Releases mit SHA-256 in den Release Notes; Installation in einen anderen Ordner als die Nutzerdaten; Download-Seite mit SmartScreen-Hinweis; Testversion an Tester · **Dependencies:** T37 · **Scope:** M

### Checkpoint: Complete
- [ ] Alle Akzeptanzkriterien erfüllt · Release 1.0 freigegeben
