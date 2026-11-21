# Implementation Plan: Astra Client

Status: **Planung freigegeben zur Überarbeitung – noch keine Implementierung.**
Aufgabenliste: [`tasks/todo.md`](todo.md)

## Overview

Astra Client ist ein hochwertiger, minimalistischer Minecraft-Launcher/Client für Windows, vollständig in Rust.
Kernbestandteile: GPU-gerendertes 3D-Skin als visueller Mittelpunkt, sichere Microsoft-/Minecraft-Anmeldung,
getrennte Minecraft-Instanzen, extern verwaltete News und ein signiertes Auto-Update-System mit separatem Updater.

## Entscheidungen aus Rückfragen

| # | Frage | Entscheidung |
|---|---|---|
| 1 | Wo startet man das Spiel? | In der Ansicht **Profile**. Profile ist die Startansicht: 3D-Skin + Nametag + „Spielen“-Button für die in der oberen Leiste ausgewählte Instanz. |
| 2 | „Kommt bald“ in der Sidebar? | **Kein** Sidebar-Eintrag. Noch nicht fertige Bereiche zeigen intern eine „Kommt bald“-Ansicht. |
| 3 | Backend-Hosting | **Oracle Cloud Always Free** (Ampere A1, ARM64) mit eigenem `astra-server`. Headless-CMS (z. B. Directus) ist selbst gehostet zwar kostenlos, läuft aber auf Node.js mit deutlich mehr RAM/CPU-Bedarf als eine einzelne Rust-Binary – kein Performance-Vorteil. |
| 4 | Code-Signing-Zertifikat | **Ohne.** SmartScreen-Warnung beim ersten Installieren wird akzeptiert. Update-Sicherheit hängt nicht daran (Ed25519-Signatur). |
| 5 | Eigene Domain | **Keine.** News-Server über kostenlose DynDNS-Subdomain (z. B. DuckDNS) + Let's Encrypt via Caddy. Update-Dateien über **GitHub Releases** (kostenlos, HTTPS, CDN, keine Domain nötig). |

## Entscheidungen aus Phase 0 (Spikes)

| Thema | Entscheidung | Grundlage |
|---|---|---|
| UI-Framework | **iced `=0.14.0`** (wgpu 27) | T02: eigener wgpu-Renderer mit Tiefenpuffer im `shader`-Widget läuft, 0 % CPU im Leerlauf |
| Grafik-Backend | **DX12 fest auf Windows** | T02: 109 MB RAM mit DX12 vs. 149 MB Vulkan vs. ~210 MB Auto |
| Updater | **Velopack `=1.2.161`** + eigene minisign-Schicht (`SignedSource`), **kein** eigener `astra-updater` | T03: Manipulation, fremder Schlüssel, Downgrade, ausgetauschtes Paket, manipulierter Feed abgewehrt; echtes Update + Neustart funktioniert |
| Signaturformat | **minisign** (Ed25519), Crates `minisign` (xtask) + `minisign-verify` (Client) | T03 |
| Rollback | Eigener Boot-Zähler + gesichertes Vorgängerpaket (Velopack rollt kaputte neue Versionen nicht selbst zurück) | T03, umgesetzt in T16 |

Damit entfällt die Crate `astra-updater` (Abschnitt 3/10 beschreiben das Modell, das Velopack umsetzt).

## Entscheidungen aus Phase 1–2

| Thema | Entscheidung |
|---|---|
| Crates | Es existieren nur Crates, die Code haben (`astra-core`, `astra-app`). Weitere entstehen mit ihrer Phase. |
| Datenordner vs. Installation | Daten in `%LOCALAPPDATA%\AstraClient`, Velopack-Installation **muss** einen anderen Ordner nutzen (packId `Astra` → `%LOCALAPPDATA%\Astra`), sonst löscht die Deinstallation Instanzen und Welten. |
| Exe-Name | `astra-client.exe`; Release-Build ohne Konsolenfenster |
| Backend | DX12 wird in `main` gesetzt, `WGPU_BACKEND` aus der Umgebung hat Vorrang |
| Workspace-Mitglieder | explizite Liste statt `crates/*`, damit Tool-Ausgaben (z. B. `graphify-out`) den Build nicht brechen |

## Designrichtung v2 „Immersive Stage“ (zur Freigabe)

Der erste Design-Stand (unten) wurde als zu einfach bewertet. Neue Richtung: [`docs/design/DESIGN.md`](../docs/design/DESIGN.md), klickbares Mockup: [`docs/design/mockup.html`](../docs/design/mockup.html).
Kern: Skin als Held auf einer Licht-Bühne, Glas-Panels mit Schatten statt Hairlines, Icons + Stern-Logo, Bild-News, gestaltete Leer-/Lade-/Fehlerzustände für jede Komponente, Motion-Tokens, eingefärbte Windows-Titelleiste.
Folge für den Phasenplan: Phase 3 wird zu **„Premium-Fundament“** und schließt Phase 4 (Icons, Logo, Navigation) ein – siehe `todo.md` T08a–T08h. Frühere Phase-3-Entscheidungen bleiben gültig, soweit DESIGN.md sie nicht ersetzt.

## Navigation v2 (Version 0.3.2)

| Thema | Entscheidung |
|---|---|
| Startseite | **Start** ist Home und Standard: Skin, Spielen, News rechts |
| Instanzen | gehören **ausschließlich** zu Profile (Liste, Auswahl, Erstellen); die obere Leiste zeigt nur Aktivität + Account. Ersetzt die frühere Vorgabe „Instanzen in der oberen Leiste“. |
| Profile | eigene Inhaltsseite, „In Entwicklung“ |
| News | nur auf Start |
| Absicherung | Test `each_feature_has_exactly_one_home` prüft die Zuordnung im Quelltext |

## Entscheidungen aus Phase 3 (Design-System, mit UI/UX Pro Max)

| Thema | Entscheidung |
|---|---|
| Stil | Minimalism auf dunklem Violett; eine Akzentfarbe, kein Glow, kein Rot |
| Quelle der Wahrheit | `crates/astra-app/src/theme.rs` – Komponenten nutzen nur Tokens |
| Schrift | **DM Sans** (variabel, OFL, gebündelt) statt Inter – UI/UX Pro Max „Premium Sans“ |
| Farben | Bühne `#1B1336→#0C0917`, Sidebar `#100C1D`, Karten `#1C1630`, Text `#F3F0FF/#B3A9D4/#8F85B3`, Akzent `#A78BFA`, Primär `#7C3AED` |
| Barrierefreiheit | Alle Text-/Flächen-Paare ≥ 4,5:1, per Test erzwungen; aktiver Nav-Eintrag = Fläche + Balken + Schriftgewicht (nicht nur Farbe) |
| Mindestfenster | 1040 × 640 (Sidebar + Bühne + News passen nebeneinander) |
| Nicht übernommen | Vorschläge des Generators für Muster (Landing-Storytelling), Schwarz/Gold-Palette und Luxus-Schrift passten nicht zu einem Desktop-Launcher |

## 1. Gesamtarchitektur

Drei unabhängige Systeme:

| Teil | Inhalt | Ort |
|---|---|---|
| Client | `astra-app.exe` + Updater | Windows-PC des Nutzers |
| Content-Backend | `astra-server` (News-API + Admin) + SQLite + Bilder | Oracle Always Free VM, hinter Caddy (TLS) |
| Update-Hosting | signiertes Manifest + Pakete | GitHub Releases (öffentliches Release-Repo) |

**News und Updates sind getrennt.** News = dynamischer Content mit Admin-Rechten (Backend + DB).
Updates = unveränderliche Artefakte, statisch gehostet; Vertrauen kommt aus der Signatur, nicht vom Server.
Ein kompromittierter News-Server kann keine Updates ausliefern.

Externe Dienste: Microsoft Identity, Xbox Live/XSTS, Minecraft Services, Mojang Piston-Meta (Versionen, Assets, Java-Runtimes), später Modrinth.

## 2. Rust-Architektur

- **Async:** Tokio (Multi-Thread). iced nutzt dieselbe Runtime → eine Runtime im Prozess.
- **UI-Modell:** Elm-Architektur (State → Message → Update → View). Jede I/O ist ein `Task`, Ergebnisse kommen als `Message` zurück. Der UI-Thread führt strukturell keine I/O aus.
- **Fehler:** `thiserror` in Libraries, `anyhow` nur in Binaries. Fehler werden zu UI-Zuständen, nie zu Panics.
- **Logging:** `tracing` + `tracing-subscriber` + `tracing-appender` (rotierend, `%LOCALAPPDATA%\AstraClient\logs`). Secrets über `Secret<T>`-Wrapper mit redaktierendem `Debug`.
- **HTTP:** ein gemeinsamer `reqwest::Client` (rustls, Pool, Timeouts).
- **Config:** `serde` + `toml`, atomar geschrieben (tmp-Datei → rename).
- **Bewusst nicht:** DI-Framework, Trait pro Service, Plugin-API. Konkrete Structs; Traits erst bei zweiter Implementierung.

## 3. Cargo-/Crate-Struktur

Cargo Workspace (gemeinsames Lockfile, Profile, geteilte Protokoll-Crate).

```
astraclient/
├─ Cargo.toml              (workspace)
├─ rust-toolchain.toml
├─ deny.toml
├─ crates/
│  ├─ astra-app/           bin  – iced UI, Views, Theme, Lifecycle
│  ├─ astra-render/        lib  – wgpu Skin-Renderer
│  ├─ astra-mc/            lib  – Versionen, Instanzen, Java, Launch
│  ├─ astra-core/          lib  – Pfade, Config, HTTP, Downloads, Auth, Token-Speicher, News-Client, Update-Check
│  ├─ astra-protocol/      lib  – DTOs (News, Update-Manifest), Ed25519-Verifikation
│  ├─ astra-updater/       bin  – winziger Updater (nur falls Velopack-Spike scheitert, sonst entfällt)
│  └─ astra-server/        bin  – axum News-API + Admin
└─ xtask/                  bin  – Release bauen, Manifest signieren, hochladen
```

| Crate | Begründung |
|---|---|
| `astra-app` | UI + App zusammen: eine separate UI-Crate hätte keinen zweiten Nutzer. |
| `astra-render` | Schwere GPU-Deps isoliert, Mesh-Builder ohne Fenster testbar. |
| `astra-mc` | Größter Fachbereich, komplett ohne UI testbar. |
| `astra-core` | Infrastruktur + Auth + Backend-Client. Auth/Netz bewusst Module, keine eigenen Crates. |
| `astra-protocol` | Von Client, Updater **und** Server genutzt → Formate driften nie auseinander. |
| `astra-updater` | Muss klein und unabhängig sein; hängt nur von `astra-protocol` ab. |
| `astra-server` | Läuft auf Linux ARM64, völlig andere Deps. |
| `xtask` | Release-Tooling; privater Signaturschlüssel bleibt offline. |

## 4. UI-Architektur

**Framework: iced (Version gepinnt).** Reines Rust, wgpu-GPU-Rendering, keine Webview (deutlich weniger RAM als Electron/Tauri),
`shader`-Widget bettet den eigenen wgpu-Skin-Renderer ins Layout ein, Elm-Architektur erzwingt Hintergrund-I/O.
Verworfen: egui (Immediate Mode, schwer hochwertig zu stylen), Slint (Lizenz/wgpu-Interop), Tauri (HTML-UI).
Risiko: iced < 1.0 → Version pinnen, Spike in Phase 0. Fallback: Slint.

**Layout:**
```
┌────────┬──────────────────────────────────────────────────┐
│ ☆      │ [Instanz-Chips ……… + ]          [Avatar Name ▾]  │  ← EINE obere Leiste
│ Astra  ├─────────────────────────────────────┬────────────┤
│ Client │            ┌ Nametag ┐              │  News      │
│        │              3D-Skin                │  Karte     │
│ Profile│                                     │  Karte     │
│ Mods   │            [ Spielen ]              │  Karte     │
│ Skins  │                                     │   …        │
│ Capes  │                                     │            │
│        │                                     │            │
│ ⚙ Eins.│                                     │            │
└────────┴─────────────────────────────────────┴────────────┘
```
- **Sidebar:** Stern-Logo (weiß), „Astra Client“, Einträge **Profile, Mods, Skins, Capes**; **Einstellungen** unten angepinnt. Keine weiteren Einträge. Icons: Lucide (ISC), einheitlicher Outline-Stil, weiß, als SVG.
- **Profile = Startansicht:** 3D-Skin, Nametag, „Spielen“-Button (startet ausgewählte Instanz; deaktiviert mit Hinweis, wenn nicht eingeloggt oder keine Instanz).
- **Obere Leiste:** links Instanz-Chips (Icon/Thumbnail + Modpack-Name, „+“ zum Anlegen), rechts Account-Bereich (nicht angemeldet: „Mit Microsoft anmelden“; angemeldet: Avatar, Name, Status, Menü mit Logout).
- **News:** rechte Spalte, Karten mit Bild, Titel, Datum; Klick öffnet Detail.
- **Router:** `enum Route { Profile, Mods, Skins, Capes, Settings }`. Unfertige Routen rendern eine gemeinsame `ComingSoonView`.
- **Design-Tokens** (ein Modul `theme`, keine Farben außerhalb):
  - Hintergrund: Gradient `#0D0A18` → `#17112B`, dezente radiale Aufhellung `#2A1F4D` (~25 %) hinter dem Skin
  - Flächen `#1C1533`, Rand Weiß 6 %, Akzent `#8B5CF6`, Hover `#A78BFA`
  - Text `#F5F3FF` / sekundär `#B4A9D6`; kein Rot – Fehlerfarbe gedämpftes Rosé `#E8A0BF`
  - Spacing 4/8/12/16/24/32, Radien 8/12
  - Schriften: Inter (OFL) für UI, offene Pixel-Schrift (z. B. Monocraft, OFL) für das Nametag
  - Animation nur 120–180 ms ease-out (Hover, Routenwechsel), kein Glow

## 5. Rendering-Architektur

- `astra-render` baut das Mesh aus dem 64×64-Skin-PNG: Kopf, Körper, Arme, Beine + Overlay-Layer (~0,5 px aufgebläht). Classic (4 px) / Slim (3 px) aus Profildaten; Legacy 64×32 wird konvertiert.
- Nearest-Sampling (scharfe Pixel), 4× MSAA, sRGB.
- Licht: Key-Light (Lambert) + Ambient + dezentes lila Rim-Light; weicher Schatten-Blob am Boden.
- Interaktion: Drag-to-rotate mit Trägheit; optionale Idle-Animation (abschaltbar).
- **Render nur bei Bedarf:** statisch 0 % GPU; Animation max. 60 FPS; pausiert bei Minimieren/Fokusverlust.
- Nametag: iced-Overlay, Pixel-Schrift auf halbtransparentem dunklem Hintergrund.
- **Steve:** nicht gebündelt (Mojang-Asset). Erststart lädt vom offiziellen Textur-Server, danach Cache. Offline ohne Cache: neutrale Silhouette + „Nicht angemeldet“. Keine erfundenen Nutzerdaten.

## 6. Microsoft-Login-Architektur

**Flow:** OAuth 2.0 Authorization Code + **PKCE** im **System-Browser**, Loopback-Redirect `http://127.0.0.1:<zufälliger Port>` mit `state`-Prüfung. Keine eingebettete Webview, Passwort berührt den Client nie.

```
MS OAuth (PKCE) → MSA access + refresh token
→ XBL user.authenticate → XSTS authorize (Token + uhs)
→ Minecraft login_with_xbox → MC access token (~24 h)
→ entitlements (Spiel gekauft?) → profile (Name, UUID, Skins, Capes)
```
- **Token-Speicher:** nur MSA-Refresh-Token, verschlüsselt mit **Windows DPAPI** (`CryptProtectData`, Benutzer-Scope, `windows`-Crate) in Datei unter `%LOCALAPPDATA%`. Access-Tokens nur im RAM, `zeroize` beim Drop.
  Nicht Credential Manager/`keyring`: Blob-Limit ~2,5 KB, MS-Refresh-Tokens können daran stoßen.
- **Refresh:** still beim Start; UI zeigt bis dahin gecachtes Profil. Vor jedem Spielstart Gültigkeitsprüfung.
- **Fehlerfälle:** kein Xbox-Profil, Kinderkonto (XSTS 2148916238), kein Spielbesitz, Refresh abgelaufen (→ sauber abgemeldet), Rate-Limit, offline.
- **Logout:** Datei löschen, RAM leeren, UI → Steve.
- **Vorlaufzeit:** Neue Azure-App-IDs brauchen Mojang-Freigabe für die Minecraft-API (Formular, Wochen). Antrag in Phase 0.

## 7. Instance-Management

```
%LOCALAPPDATA%\AstraClient\
├─ shared\                 unveränderlich, inhaltsadressiert, hash-geprüft
│  ├─ libraries\  assets\objects\  versions\  runtimes\
└─ instances\<uuid>\
   ├─ instance.toml        Name, MC-Version, Loader, Java, RAM, JVM-Args, Icon
   └─ game\                eigenes gameDir: saves, mods, config, options.txt, logs
```
- Veränderliches nur pro Instanz; geteilt werden nur unveränderliche, hash-identifizierte Dateien → Platzersparnis ohne gegenseitige Beeinflussung.
- **Download-Manager** (`astra-core`): Semaphore (~16 parallel), Streaming in `.part` mit gleichzeitiger SHA-1/SHA-256-Prüfung, atomares Rename, Retry mit Backoff, Fortschritt per Channel.
- **Launch:** Versions-JSON auflösen (Argumente, OS-Regeln, Natives), passende Java-Runtime aus Mojangs Runtime-Manifest, `tokio::process::Command`, Log-Capture, Status in UI, Stoppen = Kill.
- **Loader:** Vanilla → Fabric → später NeoForge/Forge. Modpacks später via `.mrpack` (Modrinth).

## 8. News-/Admin-System

- **`astra-server`:** axum + SQLite (`sqlx`, Migrationen) + serverseitig gerenderte Admin-Seiten (askama). Eine Binary, kein SPA-Build. Läuft auf Oracle Always Free (ARM64), Caddy davor für TLS.
- **Tabelle `news`:** id, title, body (Markdown), image_path?, status (draft | published | retracted), publish_at, created_at, updated_at, author_id.
- **Öffentlich:** `GET /v1/news?limit=20` → nur `published` mit `publish_at <= now`; ETag + Cache-Control. Client cacht, zeigt sofort, revalidiert mit `If-None-Match`.
- **Admin `/admin`:** Erstellen, Bearbeiten, Löschen, Veröffentlichen, Zurückziehen, Titel, Inhalt, Veröffentlichungsdatum, optionales Bild.
  Login mit argon2-Hash, Session-Cookie (`HttpOnly`, `Secure`, `SameSite=Strict`), CSRF-Token, Login-Rate-Limit, optional TOTP.
  `role = admin` wird **in jedem Handler serverseitig** geprüft. Der Client enthält keinen Admin-Code.
- **Bilder:** Magic-Byte-Prüfung, Größenlimit, Re-Encode zu WebP (entfernt EXIF), Hash-Dateinamen.
- Admin-Konto wird per CLI-Befehl auf dem Server angelegt (`astra-server create-admin`), keine offene Registrierung.

## 9. Auto-Update-System

**Basis: Velopack** (Rust-Kern, offizielle Rust-Crate): Installer, Hintergrund-Download, Delta-Pakete, Austausch beim Neustart, Rollback-Struktur, native GitHub-Releases-Quelle. Funktioniert ohne Code-Signing-Zertifikat.

**Zusätzliche Signaturschicht** (Velopack sichert nur per HTTPS + Hash im Feed):
1. `xtask release` erzeugt Velopack-Paket + `manifest.json` (version, channel, target `windows-x86_64`, size, sha256, release_notes, published_at, artifacts[]) und signiert es mit **Ed25519** (minisign-kompatibel, Schlüssel offline).
2. Client lädt Manifest + `.sig` aus GitHub Releases, **verifiziert gegen eingebetteten Public Key** (Liste mit 2 Keys für Rotation).
3. Version `<=` installiert → verworfen (Downgrade-Schutz).
4. Download im Hintergrund mit Fortschritt; SHA-256 gegen *signiertes* Manifest.
5. Erst danach Übergabe an Velopack zum Anwenden.

**Ablauf:** Check 5 s nach Start (Hintergrund), dann alle 6 h → dezenter Hinweis mit Größe + Release Notes → Download → Verifikation → „Neu starten“ → Austausch → Neustart → neue Version schreibt **healthy-Marker** → sonst automatischer Rollback.

**Fallback** (falls Spike scheitert): eigener `astra-updater` nach Modell in Abschnitt 10 (~1–2 Wochen Aufwand).

**Ohne Zertifikat:** SmartScreen warnt beim ersten Installer-Start („Weitere Informationen → Trotzdem ausführen“). Updates selbst sind davon nicht betroffen.

## 10. Updater-Architektur

Velopacks `Update.exe` erfüllt die Updater-Rolle. Gleiches Modell für den Fallback:
```
AstraClient\
├─ astra-updater.exe       Einstieg der Verknüpfung, ~1 MB
├─ state.json              { active: "1.4.0", previous: "1.3.2" }
├─ app-1.3.2\astra-app.exe
└─ app-1.4.0\astra-app.exe
```
1. Client hat Update nach `app-1.4.0\` entpackt + verifiziert → startet `astra-updater --apply 1.4.0 --wait <pid>` → beendet sich.
2. Updater wartet auf Prozessende (Timeout), **verifiziert erneut** (vertraut dem Client nicht).
3. `state.json` atomar ersetzen (tmp → `MoveFileEx` REPLACE) = atomarer Versionswechsel.
4. Neue Version starten, bis 30 s auf healthy-Marker warten; sonst `active = previous` und alte Version starten.
5. Alte Versionen aufräumen (vorige behalten), beenden.

Keine async-Runtime, keine GUI-Bibliothek, eigenes Log, Deps nur `astra-protocol` + `windows`.

## 11. Delta-Updates

| Kriterium | Bewertung |
|---|---|
| Einsparung | Client ~15–30 MB (komprimiert ~8–12 MB) → Delta spart ~5–10 MB pro Update. Gering. |
| Komplexität | Patch-Ketten, Fallback auf Vollpaket, mehr Testfälle. |
| Sicherheit | Hash des *Ergebnisses* muss im signierten Manifest stehen. |
| Wartbarkeit | Mit Velopack nahezu kostenlos, im Eigenbau teuer. |

**Entscheidung:** Start mit Vollpaketen. Manifest hat ab Tag 1 `artifacts: [{ kind: "full"|"delta", from?, url, sha256, size }]` → Deltas später ohne Formatänderung einschaltbar.

## 12. Backend-Architektur

```
Oracle Cloud Always Free (Ampere A1, Ubuntu ARM64)
└─ Caddy (TLS via Let's Encrypt, Host: <name>.duckdns.org)
   └─ astra-server (systemd) ── SQLite + /var/lib/astra/uploads
      Backups: täglich (sqlite .backup + uploads) in Oracle Object Storage (Always Free)

GitHub (öffentliches Release-Repo, z. B. astra-client-releases)
└─ Releases: manifest-<channel>-<target>.json + .sig + Velopack-Pakete
```
- **Channels:** `stable`, `beta`. **Targets:** zunächst `windows-x86_64`; Schema erlaubt weitere (`windows-aarch64`, `macos-*`, `linux-*`).
- `astra-server` wird per Cross-Compile für `aarch64-unknown-linux-gnu` gebaut.
- Oracle-Hinweis: Always-Free-VMs können bei dauerhaft sehr niedriger Auslastung zurückgefordert werden → Backups außerhalb der VM, Setup als Skript reproduzierbar.
- News-Server und Update-Hosting kennen einander nicht.

## 13. Sicherheitskonzept

| Bedrohung | Maßnahme |
|---|---|
| Manipuliertes Update | Ed25519-signiertes Manifest, SHA-256, eingebetteter Public Key, HTTPS |
| Downgrade/Replay | streng steigende Version, `published_at` im signierten Manifest |
| Defektes Update | atomarer Wechsel, healthy-Marker, automatischer Rollback |
| Token-Diebstahl | DPAPI, nur Refresh-Token auf Platte, `zeroize`, nie geloggt, PKCE, Loopback nur `127.0.0.1` + `state` |
| Admin-Missbrauch | serverseitige Rollenprüfung pro Request, argon2, CSRF, Rate-Limit, optional TOTP, keine Registrierung |
| Bösartige News | Markdown ohne Roh-HTML, Bilder re-encodiert, Links nur nach Bestätigung im System-Browser |
| Manipulierte Spieldateien | jede Mojang-Datei gegen SHA-1 aus Manifest |
| Path Traversal (Archive/Modpacks) | Pfade normalisieren und auf Zielordner begrenzen |
| Supply Chain | wenige Deps, `cargo-deny` + `cargo-audit` in CI |
| Server-Härtung | nur Ports 80/443 + SSH (Key-only), automatische Sicherheitsupdates, Server läuft als eigener Nutzer |

Rechtlich: keine Minecraft-Dateien/Mojang-Assets bündeln, „Minecraft“ nicht im Produktnamen, Mojang Brand Guidelines beachten.

## 14. Performance-Konzept

**Budgets (Phase 11 gemessen, in CI überwacht):** Kaltstart bis erster Frame < 800 ms · RAM idle < 150 MB · CPU idle ≈ 0 % · kein Frame > 16 ms während Downloads.

- **Start:** Fenster + gecachter Zustand (Profil, Skin, News, Instanzen) sofort; Netzwerk danach parallel; Update-Check +5 s.
- **Lazy:** Unteransichten, Instanz-Details, News-Bilder (nur sichtbare, Decode im Worker, auf Kartengröße skaliert).
- **Threading:** I/O in Tokio; CPU-lastiges (Bild-Decode, Hashing, Entpacken) in `spawn_blocking`; UI-Thread nur Layout + Render.
- **Netz:** ETags, ein Connection-Pool, kein Polling außer 6-h-Update-Check.
- **Build:** `lto = "thin"`, `codegen-units = 1`, `opt-level = 3`, `strip = true`, minimale Crate-Features.

## 15. Phasenplan

Abweichung von der Ausgangsreihenfolge: **Phase 0** für Dinge mit Vorlaufzeit; **Update-System vor Auth/Instanzen**, damit jeder spätere Testbuild automatisch aktualisiert wird und das sicherheitskritischste System früh steht.

| # | Phase | Ergebnis | Checkpoint |
|---|---|---|---|
| 0 | Vorbereitung & Spikes | Azure-App + Minecraft-API-Antrag; Spike iced-shader; Spike Velopack + Ed25519 | Framework- und Updater-Entscheidung bestätigt |
| 1 | Workspace-Grundlage | Workspace, Crates, Lints, CI, Logging, Pfade, Config | `cargo build` grün, Graphify-Graph |
| 2 | Launcher-Shell | Fenster, Runtime, Router, Layout-Gerüst | Start < 800 ms |
| 3 | Design-System | Tokens, Schriften, Icons, Basis-Widgets, ComingSoonView | visuelle Abnahme |
| 4 | Sidebar & Navigation | Logo, 4 Einträge + Einstellungen, aktiver Zustand | jede Route erreichbar |
| 5 | 3D-Skin-Rendering | Steve, Licht, Rotation, Nametag, Render-on-demand | 0 % GPU idle |
| 6 | Update-System | xtask release, signiertes Manifest, GitHub Releases, Rollback | Update 0.1.0 → 0.1.1 ohne Eingriff |
| 7 | Microsoft-Auth | Login, Refresh, Logout, DPAPI, echter Skin/Name/Avatar | Login übersteht Neustart |
| 8 | Instance-Management | Vanilla anlegen/laden/starten/stoppen, Chips, Spielen-Button | Vanilla online spielbar |
| 9 | News + Admin | `astra-server` auf Oracle, Admin-CRUD, News-Panel | Admin veröffentlicht, Client zeigt |
| 10 | Mods / Skins / Capes / Profile-Ausbau | Fabric, Modrinth-Mods, Skin-Upload, Cape-Wahl | jede Ansicht mit Kernfunktion |
| 11 | Performance | Budgets messen, profilieren, optimieren | alle Budgets erfüllt |
| 12 | Testing / Security / Release | Security-Review, Fuzzing, Beta-Channel, 1.0 | Release 1.0 |

## 16. Erste Entwicklungsphase (nach Freigabe)

1. Azure-App registrieren + Minecraft-API-Zugang beantragen (Nutzer, extern).
2. Spike iced-shader in `spikes/` (Wegwerf).
3. Spike Velopack + Ed25519 in `spikes/`.
4. Workspace + Crates + Toolchain + Lints + `deny.toml` + CI.
5. `astra-core::{paths, config, logging}` mit Tests.
6. Leeres Fenster mit lila Hintergrund; Graphify-Graph als Architektur-Baseline.

Checkpoint: Spike-Ergebnisse + Fenster vorstellen, bevor Phase 2 beginnt.

## Risks and Mitigations

| Risiko | Impact | Mitigation |
|---|---|---|
| Mojang-Freigabe der Azure-App dauert/abgelehnt | Hoch | Antrag sofort (Phase 0); Phasen 1–6 sind unabhängig davon |
| iced-API-Änderungen / Grenzen beim Styling | Mittel | Version pinnen, Spike; Fallback Slint |
| Velopack + eigene Signaturprüfung schwer kombinierbar | Mittel | Spike; Fallback eigener Updater (Abschnitt 10) |
| Oracle reclaimt Always-Free-VM | Mittel | tägliche Backups außerhalb, reproduzierbares Setup-Skript |
| SmartScreen-Warnung ohne Zertifikat | Niedrig | akzeptiert; Hinweis auf Download-Seite |
| Verlust des Signaturschlüssels | Hoch | 2 Public Keys eingebettet, Backup des Private Keys offline |
| DuckDNS-Ausfall | Niedrig | Client zeigt gecachte News; Hostname per Update änderbar |

## Open Questions

- Name des öffentlichen GitHub-Release-Repos.
- DuckDNS-Subdomain-Name für den News-Server.
