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

### [x] T03: Spike Velopack + Ed25519-Manifest — ✅ bestanden, siehe `spikes/velopack/NOTES.md`
**Description:** Minimal-App mit Velopack; eigenes signiertes Manifest wird vor der Übergabe an Velopack geprüft; Quelle GitHub Releases (Test-Repo).
**Acceptance criteria:**
- [ ] Gültiges Update 0.0.1 → 0.0.2 wird angewendet und neu gestartet
- [ ] Manipuliertes Manifest / falscher Hash / niedrigere Version werden abgelehnt
- [ ] Entscheidung Velopack vs. eigener Updater in `spikes/velopack/NOTES.md`
**Verification:** Drei Szenarien manuell durchspielen
**Dependencies:** None · **Files:** `spikes/velopack/*` · **Scope:** M

### Checkpoint Phase 0
- [ ] Framework (iced/Slint) und Updater (Velopack/eigen) mit Nutzer bestätigt

---

## Phase 1 – Workspace-Grundlage

### [x] T04: Cargo Workspace anlegen — ✅ build/clippy/test/deny grün. **Abweichung:** nur `astra-core` + `astra-app` angelegt; `astra-render`, `astra-mc`, `astra-protocol`, `astra-server`, `xtask` entstehen mit ihrer Phase (keine leeren Crates). `astra-updater` entfällt (T03).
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

### [→ T08d/T08g] T09: Sidebar und Navigation — in Phase 3 v2 aufgegangen
**Description:** Weißer Stern + „Astra Client“, Einträge Profile, Mods, Skins, Capes; Einstellungen unten. Lucide-Icons (weiß, Outline). Aktiver Zustand, Hover, Tastaturnavigation. Unfertige Routen → `ComingSoonView`.
**Acceptance criteria:**
- [ ] Genau diese 5 Einträge, kein weiterer
- [ ] Aktive Route sichtbar hervorgehoben
- [ ] Tab/Enter navigiert
**Verification:** Standard + manueller Klicktest
**Dependencies:** T08 · **Files:** `crates/astra-app/src/views/sidebar.rs`, `assets/icons/*` · **Scope:** S

### Checkpoint Phase 2–4
- [ ] Shell sieht aus wie abgestimmt · Review mit Nutzer

---

## Phase 5 – 3D-Skin-Rendering

### [ ] T10: Skin-Mesh-Builder
**Description:** `astra-render` erzeugt aus Skin-PNG Vertex-/UV-Daten für Classic/Slim inkl. Overlay; Legacy 64×32 → 64×64.
**Acceptance criteria:**
- [ ] Unit-Tests: Classic, Slim, Legacy-Konvertierung
- [ ] Ungültige Bildgrößen → Fehler statt Panic
**Verification:** `cargo test -p astra-render`
**Dependencies:** T04 · **Files:** `crates/astra-render/src/{mesh,skin}.rs` · **Scope:** S

### [ ] T11: Skin-Viewport mit Licht und Steve
**Description:** wgpu-Pipeline im iced-shader-Widget: Nearest-Sampling, MSAA 4×, Key/Ambient/Rim-Licht, Schatten-Blob, Drag-Rotation mit Trägheit, Render-on-demand. Steve-Textur beim Erststart laden + cachen; Offline-Fallback Silhouette.
**Acceptance criteria:**
- [ ] Steve sichtbar mittig in Profile-Ansicht
- [ ] Idle ohne Animation ≈ 0 % GPU
- [ ] Offline ohne Cache → Silhouette + „Nicht angemeldet“
**Verification:** Manuell + Task-Manager
**Dependencies:** T09, T10 · **Files:** `crates/astra-render/src/{pipeline,shader.wgsl}`, `crates/astra-app/src/views/profile.rs` · **Scope:** M

### [ ] T12: Nametag und Idle-Animation
**Description:** Nametag-Overlay (Pixel-Schrift, halbtransparent) über dem Modell; optionale Idle-Animation (60-FPS-Cap, pausiert bei Fokusverlust), Schalter in Einstellungen.
**Acceptance criteria:**
- [ ] Nicht angemeldet: kein erfundener Name
- [ ] Animation aus → 0 % GPU; minimiert → pausiert
**Verification:** Manuell
**Dependencies:** T11 · **Files:** `crates/astra-app/src/views/{profile,settings}.rs` · **Scope:** S

### Checkpoint Phase 5
- [ ] Skin-Darstellung vom Nutzer abgenommen

---

## Phase 6 – Update-System

### [ ] T13: Update-Manifest und Signaturprüfung (`astra-protocol`)
**Description:** Manifest-Typen (version, channel, target, artifacts[full|delta], sha256, size, notes, published_at) + Ed25519-Verifikation gegen Key-Liste.
**Acceptance criteria:**
- [ ] Tests: gültig ✓, manipuliert ✗, falscher Key ✗, Downgrade ✗
**Verification:** `cargo test -p astra-protocol`
**Dependencies:** T04 · **Files:** `crates/astra-protocol/src/{update,sign}.rs` · **Scope:** S

### [ ] T14: `xtask release`
**Description:** Release-Build, Velopack-Paket, Manifest erzeugen + offline signieren, Upload zu GitHub Releases (öffentliches Release-Repo).
**Acceptance criteria:**
- [ ] Ein Befehl erzeugt und veröffentlicht ein Release
- [ ] Private Key wird nie ins Repo geschrieben (`.gitignore`, Pfad per Env)
**Verification:** Test-Release im Release-Repo
**Dependencies:** T13 · **Files:** `xtask/src/*` · **Scope:** M

### [ ] T15: Update-Flow im Client
**Description:** Check 5 s nach Start + alle 6 h, Manifest-Verifikation, Hintergrund-Download mit Fortschritt, SHA-256-Prüfung, dezenter Hinweis mit Release Notes, „Neu starten“ → Velopack apply.
**Acceptance criteria:**
- [ ] UI bleibt während Download flüssig (kein Frame > 16 ms spürbar)
- [ ] Ungültiges Manifest → kein Download, Log-Eintrag
**Verification:** Update 0.1.0 → 0.1.1 aus echtem Release
**Dependencies:** T14, T07 · **Files:** `crates/astra-core/src/update.rs`, `crates/astra-app/src/views/update_banner.rs` · **Scope:** M

### [ ] T16: Healthy-Marker und Rollback
**Description:** Neue Version schreibt nach erfolgreichem Start einen healthy-Marker; fehlt er, Rückkehr zur vorigen Version.
**Acceptance criteria:**
- [ ] Absichtlich crashender Build wird automatisch zurückgerollt
**Verification:** Manueller Test mit Crash-Build
**Dependencies:** T15 · **Files:** `crates/astra-app/src/main.rs` (+ `crates/astra-updater/*` bei Fallback) · **Scope:** S

### Checkpoint Phase 6
- [ ] Erster interner Testbuild installiert, Update + Rollback funktionieren · Review mit Nutzer

---

## Phase 7 – Microsoft-Auth

### [ ] T17: OAuth PKCE mit Loopback
**Description:** System-Browser öffnen, Loopback-Listener auf `127.0.0.1:<random>`, `state`-Prüfung, Code-Tausch → MSA-Tokens.
**Acceptance criteria:**
- [ ] Login im Browser liefert Tokens
- [ ] Falscher `state` → abgelehnt (Test)
- [ ] Abbruch im Browser → sauberer UI-Zustand
**Verification:** Standard + manueller Login
**Dependencies:** T01, T06 · **Files:** `crates/astra-core/src/auth/{oauth,loopback}.rs` · **Scope:** M

### [ ] T18: Xbox/XSTS/Minecraft-Kette
**Description:** XBL → XSTS → login_with_xbox → entitlements → profile; Fehlercodes auf verständliche Meldungen abbilden.
**Acceptance criteria:**
- [ ] Name, UUID, Skin-URL, Capes geladen
- [ ] Bekannte XSTS-Fehler + fehlender Spielbesitz → klare Meldung
**Verification:** Unit-Tests mit Fixture-Antworten + echter Login
**Dependencies:** T17 · **Files:** `crates/astra-core/src/auth/{xbox,minecraft}.rs` · **Scope:** M

### [ ] T19: DPAPI-Token-Speicher, Refresh, Logout
**Description:** Refresh-Token per DPAPI verschlüsselt speichern, stiller Refresh beim Start, Logout löscht alles.
**Acceptance criteria:**
- [ ] Kein Token im Klartext auf der Platte (grep über Datenordner)
- [ ] Login übersteht Neustart
- [ ] Abgelaufener Refresh → sauber abgemeldet
**Verification:** Standard + manuell
**Dependencies:** T18 · **Files:** `crates/astra-core/src/auth/store.rs` · **Scope:** S

### [ ] T20: Account-Bereich in der oberen Leiste + echter Skin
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

## Phase 9 – News + Admin

### [ ] T25: `astra-server` Grundgerüst + öffentliche News-API
**Description:** axum + SQLite (sqlx-Migrationen), `GET /v1/news` (nur veröffentlicht, ETag, Cache-Control), DTOs aus `astra-protocol`.
**Acceptance criteria:**
- [ ] Entwürfe/zurückgezogene/zukünftige News nie öffentlich (Test)
- [ ] `If-None-Match` → 304 (Test)
**Verification:** `cargo test -p astra-server`
**Dependencies:** T04 · **Files:** `crates/astra-server/src/{main,db,news_api}.rs`, `crates/astra-server/migrations/*` · **Scope:** M

### [ ] T26: Admin-Login und News-CRUD
**Description:** `create-admin`-CLI, argon2, Session-Cookie, CSRF, Rate-Limit; Admin-Seiten (askama): Erstellen, Bearbeiten, Löschen, Veröffentlichen, Zurückziehen, Datum, Bild-Upload (Magic Bytes, Limit, WebP-Re-Encode).
**Acceptance criteria:**
- [ ] Jeder Admin-Endpoint ohne gültige Admin-Session → 401/403 (Test pro Route)
- [ ] Fehlendes CSRF-Token → abgelehnt (Test)
- [ ] Nicht-Bild-Upload → abgelehnt (Test)
**Verification:** `cargo test -p astra-server` + manueller Durchlauf
**Dependencies:** T25 · **Files:** `crates/astra-server/src/{auth,admin,upload}.rs`, `crates/astra-server/templates/*` · **Scope:** L → bei Umsetzung in Login / CRUD / Upload teilen

### [ ] T27: Deployment auf Oracle Always Free
**Description:** Cross-Build aarch64, Setup-Skript (Nutzer, systemd, Caddy, DuckDNS, Firewall, SSH key-only, Auto-Updates), tägliches Backup in Oracle Object Storage.
**Acceptance criteria:**
- [ ] `https://<name>.duckdns.org/v1/news` erreichbar mit gültigem Zertifikat
- [ ] Wiederherstellung aus Backup getestet
**Verification:** curl + Restore-Test
**Dependencies:** T26 · **Files:** `deploy/*` · **Scope:** M

### [ ] T28: News-Panel im Client
**Description:** Rechte Spalte mit Karten (Bild lazy, Titel, Datum), Detailansicht, Cache + Revalidierung; Markdown ohne Roh-HTML; Links nur nach Bestätigung.
**Acceptance criteria:**
- [ ] Offline → gecachte News, kein Fehler-Popup
- [ ] Admin veröffentlicht → erscheint nach Neustart/Refresh im Client
**Verification:** Manuell end-to-end
**Dependencies:** T27, T07 · **Files:** `crates/astra-core/src/news.rs`, `crates/astra-app/src/views/news.rs` · **Scope:** M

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
**Acceptance criteria:** [ ] Fuzz-Targets für Versions-JSON, Update-Manifest, Archiv-Pfade; 1 h ohne Crash · **Dependencies:** T22, T13 · **Scope:** S

### [ ] T37: Security-Review
**Acceptance criteria:** [ ] Review von Auth, Token-Speicher, Updater, Admin; alle kritischen Funde behoben · **Dependencies:** T35 · **Scope:** M

### [ ] T38: Beta-Channel und Release 1.0
**Acceptance criteria:** [ ] Beta an Tester, Feedback eingearbeitet; Stable 1.0 veröffentlicht; Download-Seite mit SmartScreen-Hinweis · **Dependencies:** T37 · **Scope:** M

### Checkpoint: Complete
- [ ] Alle Akzeptanzkriterien erfüllt · Release 1.0 freigegeben
