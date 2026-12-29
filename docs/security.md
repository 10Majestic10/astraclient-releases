# Sicherheit (Phase 11, Version 1.0.0)

## Fuzzing der Parser (T36)

`crates/astra-core/src/fuzz.rs`: mutationsbasiertes Fuzzing ohne Nightly-Toolchain. Jedes Ziel
startet mit echten Beispielen, verändert sie (Bits, Bytes, Wörterbuch-Token wie `..`, `C:\`,
`${`, sehr große Zahlen, Abschneiden, Zusammenfügen) und prüft: keine Panik und Pfade bleiben in
ihrem Ordner.

| Ziel | Eingabe von |
|---|---|
| `news` | `news.json` (GitHub) |
| `version_json`, `versions` | Versions-JSON von Mojang/Fabric/Quilt/Installern, Versionsvergleich, Maven-Namen |
| `import_raw`, `import_entries` | `.mrpack`/Prism/CurseForge-Archive: rohe Bytes und gültige Zips mit bösen Pfaden; nichts darf außerhalb des Zielordners landen |
| `mod_metadata` | `fabric.mod.json`, `quilt.mod.json`, `mods.toml`, `pack.mcmeta` in beliebigen Jars |
| `images`, `cape_catalog` | Skin-/Cape-PNGs, Cape-Katalog |
| `certificate` | Mojang-Spielerzertifikat (PEM, Zeitstempel) |
| `instance_toml` | `instance.toml` (von Hand bearbeitbar) |

Bei jedem `cargo test` laufen je 300 Eingaben. Langer Lauf (Profil `fuzz` = Release mit
Überlaufprüfung):

```powershell
$env:ASTRA_FUZZ_SECS=360; cargo test --profile fuzz -p astra-core fuzz_ -- --nocapture
```

**Gefunden und behoben:**

1. Bibliothekspfade aus Versions-JSON konnten mit `..` aus `shared\libraries` herausführen
   (Download und Classpath an beliebiger Stelle). `meta::under` verwirft jetzt `.`, `..`,
   Laufwerksangaben und Backslashes.
2. Unsinnige Zeitstempel im Mojang-Zertifikat (`99999999999999-01-01…`) führten zu einem
   Ganzzahlüberlauf. `auth::iso_millis` prüft jetzt alle Felder auf gültige Bereiche.

**Ergebnis (2026-12-04):** 60 Fuzz-Minuten (10 Ziele × 6 min, Profil `fuzz`, 12 min Laufzeit
parallel) ohne Absturz – zusammen ≈ 790 Mio. Eingaben, davon ≈ 136 000 Archive und 74 000 Mod-Jars
(Dateizugriffe machen diese Ziele langsamer).

## Sicherheitsprüfung (T37)

| Bereich | Stand |
|---|---|
| Anmeldung | OAuth 2.0 Authorization Code + PKCE (S256) im Systembrowser; Rückruf nur auf `127.0.0.1` mit zufälligem Port; `state` gegen CSRF geprüft; Zeitlimit. Öffentliche Client-ID, kein Client-Secret. |
| Token-Speicher | Nur das Refresh-Token und das Profil, verschlüsselt mit Windows DPAPI (an das Benutzerkonto gebunden). Access-Tokens nur im Speicher. Keine Tokens in Logs (geprüft). |
| Spielstart | Access-Token als Startargument von Minecraft (wie beim offiziellen Launcher); nicht im Launcher-Log. |
| Downloads | Mojang/Java/Bibliotheken/Assets mit SHA-1; Modrinth nur von `cdn.modrinth.com` mit SHA-1, Dateinamen ohne Pfad; `.mrpack` nur von erlaubten Hosts mit Hash. **Neu:** Forge-/NeoForge-Installer (werden ausgeführt) gegen die `.sha1` des offiziellen Maven geprüft – auch eine bereits vorhandene Kopie. |
| Archive | Zip-Slip-Schutz (`safe_join`), Größen- und Eintragslimits; gefuzzt. |
| News | Größenlimits, Markdown wird nur angezeigt (kein HTML), Links nur `http(s)` und erst nach Bestätigung; Bilder nur `images/<name>` vom News-Server, max. 1 MB. |
| Capes | Katalog: nur sichere IDs und Texturpfade. Auswahl: signiert mit dem Mojang-Spielerzertifikat, Zeitstempel gegen Wiederholung, 10 s Sperre; der Worker prüft Mojangs Signatur. Keine Geheimnisse im Client. |
| Repos | `astraclient`, `-news`, `-capes` privat, einziger Mitarbeiter ist der Inhaber; Workflow-Token nur lesend. Branch-Schutz ist für private Repos im Gratis-Plan nicht verfügbar. `astraclient-releases` öffentlich, zwei Deploy-Keys (News, Capes) mit Schreibrecht, nur als Secrets in den privaten Repos. |
| Abhängigkeiten | `cargo deny check`: Advisories, Lizenzen, Quellen ok. Worker: `npm audit` ohne Funde. |
| Geheimnisse | Keine Schlüssel, Tokens oder Passwörter im Repository oder in der exe (geprüft per Mustersuche). |

**Bewusst akzeptiert:**

- Die exe ist nicht code-signiert (Zertifikat kostet Geld) → SmartScreen-Hinweis auf der
  Download-Seite, SHA-256 in den Release Notes.
- Bereits geladene Bibliotheken/Assets werden beim Start nur auf Größe geprüft, nicht erneut
  gehasht (wie beim offiziellen Launcher; sonst mehrere Sekunden pro Start). Ausgeführte
  Installer werden immer gehasht.
- Ein abgeflossener Deploy-Key könnte News oder den Cape-Katalog auf GitHub Pages ändern. Der
  Client begrenzt den Schaden (keine Skripte, Link-Bestätigung, sichere IDs/Pfade).
