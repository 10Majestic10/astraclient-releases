# Implementation Plan: Astra Client

Status: **in Umsetzung** (Phasen 0–10 fertig, Vorabversion 0.10.1). Aufgabenliste: [`tasks/todo.md`](todo.md) · Design: [`docs/design/DESIGN.md`](../docs/design/DESIGN.md)

## Overview

Astra Client ist ein hochwertiger, minimalistischer Minecraft-Client/Launcher für Windows, vollständig in Rust.
Kernbestandteile: GPU-gerendertes 3D-Skin als visueller Mittelpunkt, sichere Microsoft-/Minecraft-Anmeldung,
getrennte Minecraft-Instanzen und extern verwaltete News.

**Kein Auto-Update-System** (Entscheidung 2026-11-22): kein Updater, kein automatischer Download, keine automatische
Installation, keine Update-Pipeline. Neue Versionen werden manuell als Installer bzw. ZIP über GitHub Releases
verteilt. Die Architektur verbaut ein späteres Update-System nicht, enthält aber keinen Code dafür.

## Entscheidungen

| Thema | Entscheidung |
|---|---|
| Sprache | Rust für den gesamten Client (und ggf. Backend) |
| UI-Framework | **iced `=0.14.0`** (wgpu 27), Spike T02 bestanden |
| Grafik-Backend | **DX12 fest auf Windows** (109 MB statt ~210 MB RAM); `WGPU_BACKEND` hat Vorrang |
| Auto-Update | **entfällt** (siehe oben). Velopack-Spike T03 wurde entfernt (bleibt in der Git-Historie). |
| Verteilung | Manuell: Release-Build als ZIP bzw. Installer in GitHub Releases (`astraclient-releases`) |
| Code-Signing-Zertifikat | Ohne. SmartScreen-Warnung beim ersten Start wird akzeptiert. |
| Eigene Domain | Keine nötig (siehe Backend) |
| Crates | Nur Crates mit Code: `astra-core`, `astra-app`. Der Skin-Renderer ist ein Modul (`astra-app/src/skin/`), kein eigenes Crate. Weitere (`astra-mc`) entstehen mit ihrer Phase. |
| Workspace-Mitglieder | explizite Liste statt `crates/*` (Tool-Ausgaben brechen den Build nicht) |
| Datenordner | `%LOCALAPPDATA%\AstraClient`; eine Installation liegt immer in einem **anderen** Ordner, damit Deinstallieren nie Instanzen/Welten löscht |
| Navigation | Start (Home: Skin, Spielen, News) · Profile (Instanzen, einziges „Neue Instanz erstellen“) · Mods · Skins · Capes · Einstellungen |
| Design | „Immersive Stage“, Quelle der Wahrheit `crates/astra-app/src/theme.rs`, Details in DESIGN.md |
| Barrierefreiheit | alle Text-/Flächen-Paare ≥ 4,5:1 per Test; Transparenz für iced's lineare Farbmischung umgerechnet |

## 1. Gesamtarchitektur

| Teil | Inhalt | Ort |
|---|---|---|
| Client | `astra-client.exe` | Windows-PC des Nutzers |
| News-Backend | privates Repo `astraclient-news` → GitHub Action → `news.json` auf GitHub Pages | GitHub (Option A) |
| Downloads | Client-Versionen zum manuellen Herunterladen | GitHub Releases |

Externe Dienste, die der Client **direkt** anspricht (kein eigener Server nötig): Microsoft Identity, Xbox Live/XSTS,
Minecraft Services (Profil, Skins, Capes), Mojang Piston-Meta (Versionen, Assets, Java-Runtimes), später Modrinth.

## 2. Rust-Architektur

- **Async:** Tokio; iced nutzt dieselbe Runtime.
- **UI-Modell:** Elm-Architektur. Jede I/O ist ein `Task`; `update`/`view` berühren nie Platte oder Netz.
- **Fehler:** `thiserror` in Libraries, `anyhow` nur in Binaries. Fehler werden zu UI-Zuständen, nie zu Panics.
- **Logging:** `tracing` rotierend in `%LOCALAPPDATA%\AstraClient\logs`, Panics landen im Log, Secrets über `Secret<T>` (kommt mit Phase 7).
- **HTTP:** ein gemeinsamer `reqwest::Client` (rustls, Pool, Timeouts) – kommt mit der ersten Netzfunktion.
- **Config:** `serde` + `toml`, atomar geschrieben.
- **Bewusst nicht:** DI-Framework, Trait pro Service, Plugin-API.

## 3. Crate-Struktur (Ziel)

```
crates/
├─ astra-app/     bin – iced UI, Views, Theme, Lifecycle            (existiert)
├─ astra-core/    lib – Pfade, Config, Logging, HTTP, Downloads,
│                       Auth, Token-Speicher, News-Client          (existiert, wächst)
└─ astra-mc/      lib – Versionen, Instanzen, Java, Launch          (Phase 7)
```
Entfallen gegenüber dem ersten Plan: `astra-updater`, `xtask` (Release-Signierung), `astra-protocol` (existierte nur für das signierte Update-Manifest; News-DTOs liegen in `astra-core`).
Ein `astra-server` entsteht **nur**, wenn für News Option B (eigener Server) gewählt wird.

## 4. UI-Architektur

Siehe DESIGN.md §5 (Layout pro Seite), §6 (Tokens), §7 (Komponenten), §8 (Zustände). Kurz:
- Sidebar: Start · Profile · Mods · Skins · Capes, Einstellungen unten, Version „Vorabversion“.
- Topbar: nur Aktivität (Downloads) + Account.
- Start: Skin + Spielen + News rechts. Profile: Instanzen. Übrige Seiten: „In Entwicklung“.
- Nicht gebaute Aktionen zeigen „Noch nicht verfügbar“ statt nichts zu tun.

## 5. Rendering-Architektur

- Umgesetzt in 0.5.0: `astra-core::skin` lädt/prüft/cacht den Skin (Legacy 64×32 konvertiert), `astra-app/src/skin/` baut das Mesh (Classic/Slim, Overlay) und rendert es.
- Nearest-Sampling, 4× MSAA, Key-/Ambient-/Rim-Licht, Schatten-Blob; Drag-to-rotate; optionale Idle-Animation.
- Render nur bei Bedarf (0 % GPU im Ruhezustand), Pause bei Minimieren.
- Steve wird nicht gebündelt, sondern beim Erststart vom offiziellen Textur-Server geladen und gecacht.

## 6. Microsoft-Login

OAuth 2.0 Authorization Code + **PKCE** im System-Browser, Loopback `127.0.0.1:<zufällig>` mit `state`-Prüfung; öffentlicher Client ohne Secret → **kein eigener Server nötig**.
```
MS OAuth (PKCE) → XBL → XSTS → Minecraft login_with_xbox → entitlements → profile (Name, UUID, Skins, Capes)
```
- Token-Speicher: nur MSA-Refresh-Token, **Windows DPAPI** (`CryptProtectData`, Benutzer-Scope) in einer Datei; Access-Tokens nur im RAM (`zeroize`).
- Refresh still beim Start; Fehlerfälle (kein Xbox-Profil, Kinderkonto, kein Spielbesitz, abgelaufen, offline) als verständliche Zustände.
- Abhängigkeit: Mojang-Freigabe der Azure-App (beantragt, T01).

## 7. Instance-Management

```
%LOCALAPPDATA%\AstraClient\
├─ shared\        unveränderlich, hash-geprüft: libraries, assets, versions, runtimes
└─ instances\<uuid>\  instance.toml + eigenes game\ (saves, mods, config, logs)
```
Download-Manager mit begrenzter Parallelität, Hash-Prüfung, atomarem Schreiben, Retry. Launch via `tokio::process`. Loader: Vanilla, Fabric, Quilt (Meta-API), Forge ≥ 1.13 und NeoForge (offizieller Installer). Import: `.mrpack`, Prism/MultiMC, CurseForge (ohne Mod-Downloads). Inhalte über Modrinth (Filter aus der Instanz, Abhängigkeiten, Hash-Erkennung).
Umgesetzt in 0.7.0: `astra-core::{instance, minecraft, modrinth}`, `astra-app/src/instances/` (eigener Zustand, `App` leitet nur weiter).
Instanzen werden **nur auf Profile** angelegt, gewählt und verwaltet.

## 8. News-/Admin-System

Anforderungen (unverändert): News nicht im Client hardcodiert; Admins erstellen, bearbeiten, löschen, veröffentlichen und ziehen zurück (Titel, Inhalt, Veröffentlichungsdatum, optionales Bild) **ohne den Client**; Rechte werden **serverseitig** durchgesetzt; normale Nutzer können nichts ändern.

Client-Seite (gleich für jede Backend-Option): `astra-core::news` lädt `news.json` per HTTPS mit ETag, cacht es lokal, zeigt beim Start sofort den Cache, filtert `publish_at <= jetzt`, rendert Markdown ohne Roh-HTML, Bilder lazy.

**Gewählt (2026-11-22) – Option A: News aus GitHub, kein eigener Server**
- Umgesetzt in 0.8.0: privates Repo `10Majestic10/astraclient-news` → Action → Branch `gh-pages` des öffentlichen `astraclient-releases` (GitHub Pages gibt es im kostenlosen Plan nur für öffentliche Repos; Entwürfe bleiben trotzdem privat). Feed: `https://10majestic10.github.io/astraclient-releases/news/news.json`.
- Privates Repo `astraclient-news`: eine Markdown-Datei pro News mit Kopfdaten (`title`, `publish_at`, `status: draft|published|retracted`, optional `image`), Bilder daneben.
- Admins bearbeiten im GitHub-Web-Editor (Datei anlegen/ändern/löschen, Bild per Drag & Drop) – „Veröffentlichen/Zurückziehen“ = `status` ändern.
- GitHub Action (bei jedem Push + stündlich für zeitgesteuerte News): prüft jede Datei (Pflichtfelder, Datum, Bildgröße/-typ), baut aus allen `published`-Einträgen mit `publish_at <= jetzt` ein `news.json` und veröffentlicht es mit den Bildern auf GitHub Pages. Eine ungültige Datei lässt den Build scheitern, die alte `news.json` bleibt online.
- Rechte: nur Personen mit Schreibrecht auf das private Repo (von GitHub serverseitig durchgesetzt, 2FA Pflicht, Branch-Schutz). Entwürfe bleiben privat, weil nur das gebaute Ergebnis öffentlich ist.
- Kosten 0 €, keine Wartung, Änderungshistorie und Rückgängig über Git.

**Nicht gewählt – Option B: eigener `astra-server` auf dem Oracle-Server** (bleibt als Weg, falls später ein eigenes Admin-Panel oder Server-Funktionen kommen)
axum + SQLite + serverseitig gerenderte Admin-Seiten (Login argon2, Session-Cookie, CSRF, Rate-Limit, optional TOTP), Bild-Upload mit Prüfung, Caddy + Let's Encrypt über eine DuckDNS-Subdomain, tägliche Backups. Lohnt sich, wenn ein eigenes, gestaltetes Admin-Panel gewünscht ist oder später serverseitige Funktionen kommen (siehe §9).

## 8a. Custom Capes (Phase 9)
- **Katalog:** privates Repo `10Majestic10/astraclient-capes` (`capes/<id>.md` + `capes/<id>.png`) → Action → `gh-pages` von `astraclient-releases`, Ordner `capes/` (`catalog.json`, `textures/`). Neue Capes ohne Client-Release.
- **Zuordnung Spieler → Cape:** Cloudflare Worker `astra-capes` + KV (kostenloser Plan, kein Zahlungsmittel hinterlegt): `GET /v1/capes/<uuid>` (PNG), `GET /v1/players/<uuid>`, `POST /v1/select`. URL: `https://astra-capes.astra-capes-worker.workers.dev`.
- **Nachweis:** Mojang-Spielerzertifikat (`/player/certificates`, dieselben Schlüssel wie Chat-Signaturen). Der Client signiert `astra-cape:v1:<uuid>:<cape>:<ts>`; der Worker prüft Mojangs Signatur über (UUID, Ablauf, Schlüssel) und die Anfrage-Signatur, lehnt Wiederholungen (Zeitstempel) und Wechsel < 10 s ab. Kein Token und kein Geheimnis verlässt den Client. `hasJoined` scheidet aus: Mojang antwortet Cloudflare Workers mit 403.
- **Sichtbarkeit im Spiel:** Fabric-Mod Cape Provider (Modrinth `orXAsira`, 1.21–26.3) + eigene Mod **Astra Capes** (nur `fabric.mod.json` mit `custom.cape.url`, kein Code). Astra Mods installiert beide (plus Fabric API) in Fabric/Quilt-Instanzen. Forge/NeoForge: keine Cape-Provider-Version → nur Vorschau im Client, so beschriftet.

## 9. Backend und Oracle-Server

| Funktion | Eigener Server nötig? |
|---|---|
| Microsoft-Login, Profil, Skin, Capes | nein – direkt Microsoft/Xbox/Mojang |
| Instanzen, Spieldateien, Java | nein – direkt Mojang-CDN, lokal gespeichert |
| Mods | nein – Modrinth-API direkt |
| Client-Download | nein – GitHub Releases |
| News lesen + verwalten | **ein** Backend nötig – Option A (GitHub) oder B (Oracle) |
| Mögliche spätere Funktionen: eigene Astra-Konten, Freunde/Online-Status, Statistiken, Crash-Berichte, eigenes Admin-Panel | ja – dann eigener Server (Oracle) |

**Entscheidung:** Der Oracle-Server wird **für den aktuellen Funktionsumfang nicht** verwendet (Option A gewählt). Er wird wieder interessant, sobald eine der späteren Server-Funktionen konkret geplant wird.

## 10. Sicherheitskonzept

| Bedrohung | Maßnahme |
|---|---|
| Token-Diebstahl | DPAPI, nur Refresh-Token auf Platte, `zeroize`, nie geloggt, PKCE, Loopback nur `127.0.0.1` + `state` |
| Unbefugte News-Änderung | Option A: GitHub-Schreibrecht + 2FA + Branch-Schutz · Option B: serverseitige Rollenprüfung pro Request, argon2, CSRF, Rate-Limit |
| Bösartige/kaputte News | Markdown ohne Roh-HTML, Bildtyp/-größe geprüft (Build bzw. Upload), Links nur nach Bestätigung im System-Browser, Client übersteht kaputtes JSON (Cache bleibt) |
| Manipulierte Spieldateien | jede Mojang-Datei gegen SHA-1 aus Manifest |
| Path Traversal (Archive/Modpacks) | Pfade normalisieren, auf Zielordner begrenzen |
| Gefälschte Client-Downloads | nur über das offizielle GitHub-Repo; SHA-256 der Release-Datei in den Release Notes |
| Supply Chain | wenige Deps, `cargo-deny` in CI |
| Server-Härtung (nur Option B) | Ports 80/443 + SSH key-only, automatische Sicherheitsupdates, eigener Dienst-Nutzer |

Rechtlich: keine Minecraft-Dateien/Mojang-Assets bündeln, „Minecraft“ nicht im Produktnamen, Mojang Brand Guidelines beachten.

## 11. Performance-Konzept

Budgets: Kaltstart < 800 ms · RAM idle < 150 MB · CPU idle ≈ 0 % · kein Frame > 16 ms während Downloads.
Gecachter Zustand sofort, Netzwerk danach parallel; Lazy-Loading von Bildern; CPU-Arbeit in `spawn_blocking`; ETags; kein Polling (News nur beim Start und auf Wunsch neu laden).

## 12. Phasenplan

| # | Phase | Stand |
|---|---|---|
| 0 | Vorbereitung & Spike iced | ✅ |
| 1 | Workspace-Grundlage | ✅ (CI auf GitHub offen) |
| 2–4 | Shell, Design-System, Premium-Fundament, Navigation v2, Tastatur-Navigation | ✅ |
| 5 | 3D-Skin-Rendering (Steve, MSAA, Licht, Drehen per Maus und Pfeiltasten) | ✅ (Idle-Animation bewusst ausgelassen) |
| 6 | Microsoft-Auth | Code fertig; echter Login-Test steht aus (Mojang-Freigabe unbekannt) |
| 7 | Instance-Management (+ Loader, Modrinth, Import) | fertig in 0.7.0, Review mit Nutzer offen |
| 7.1 | Abhängigkeiten, Mod-Updates, Astra Mods (Astra FPS Boost) | fertig in 0.7.1; Welt-Bug: Ursache vermutlich VulkanMod, Test durch Nutzer offen |
| 8 | News über GitHub (Option A) | fertig in 0.8.0 (Veröffentlichung wartet auf Deploy-Key-Freigabe) |
| 9 | Mods (global), Skins (Konto), eigene Capes (Cloudflare + Cape Provider) | fertig in 0.9.0 |
| 10 | Performance | fertig in 0.10.0, FPS-Korrektur 0.10.1 (`docs/performance.md`) |
| 11 | Fuzzing, Security, Release 1.0, Astra Mods nachträglich | 1.0.0 gebaut (`docs/security.md`, `tools/release.ps1`); Veröffentlichung wartet auf Freigabe |
| 12 | Astra Visuals (Fabric-Mod, MC 1.21.11) | fertig in 1.1.0: `mods/astra-visuals`, In-Game-Test `gradlew runClientGameTest` |

## Risks and Mitigations

| Risiko | Impact | Mitigation |
|---|---|---|
| Mojang-Freigabe der Azure-App dauert/abgelehnt | Hoch | beantragt; Phasen 5, 7, 8 sind unabhängig davon |
| iced-API-Änderungen | Mittel | Version gepinnt |
| Nutzer bleiben auf alten Versionen (kein Auto-Update) | Mittel | dezenter Hinweis „Neue Version verfügbar“ wäre später möglich (nur Anzeige, kein Download) – bewusst nicht geplant |
| GitHub-Konto kompromittiert (News, Downloads) | Hoch | 2FA, Branch-Schutz, nur nötige Schreibrechte |
| SmartScreen-Warnung ohne Zertifikat | Niedrig | akzeptiert; Hinweis auf der Download-Seite |

## Open Questions

- keine
