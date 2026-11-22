# Astra Client – Einrichtung (was du selbst erledigen musst)

Diese Anleitung listet alles, was **du** einmalig einrichten musst. Claude kann diese Schritte nicht für dich erledigen (Konten, Logins, Zahlungsdaten).

**Grundregel:** Passwörter, Tokens und private Schlüssel gibst du nie im Chat weiter. Alles, was Claude braucht, steht in der Checkliste am Ende – nichts davon ist geheim.

| # | Schritt | Wann nötig | Stand |
|---|---|---|---|
| 1 | Entwicklungswerkzeuge | sofort | ✅ erledigt |
| 2 | GitHub (Code + Downloads) | sofort | ✅ erledigt |
| 3 | Microsoft/Azure + Mojang-Antrag | sofort – Freigabe dauert Wochen | ✅ beantragt |
| 4 | News-Repo (Option A, gewählt) | Phase „News“ | offen |
| 5 | Oracle Cloud + DuckDNS | nicht gewählt (Option B) | nicht nötig |

Es gibt **kein Auto-Update-System** (Entscheidung 2026-11-22): keine Signaturschlüssel, kein .NET/`vpk`, keine Update-Pakete.

---

## 1. Entwicklungswerkzeuge (Windows)

### 1.1 Visual Studio Build Tools (C++-Linker für Rust)
1. https://visualstudio.microsoft.com/de/visual-cpp-build-tools/ → **Build Tools herunterladen**
2. Im Installer **„Desktopentwicklung mit C++“** auswählen → Installieren.

### 1.2 Rust
1. https://rustup.rs → `rustup-init.exe` ausführen → Standardinstallation.
2. Neues Terminal öffnen und prüfen:

```powershell
cargo --version
```

### 1.3 Git und GitHub CLI
- Git: https://git-scm.com/download/win → Standardoptionen.
- GitHub CLI: https://cli.github.com → installieren.

### 1.4 Editor (optional, empfohlen)
VS Code + Erweiterung **rust-analyzer**.

---

## 2. GitHub

| Repo | Sichtbarkeit | Zweck |
|---|---|---|
| `astraclient` | privat | Quellcode |
| `astraclient-releases` | öffentlich | Projektseite (auch für die Mojang-Prüfung) und **manuelle Downloads** neuer Client-Versionen über GitHub Releases |

**Zwei-Faktor-Authentifizierung aktivieren** (Settings → Password and authentication) – wer dein GitHub-Konto übernimmt, könnte sonst Downloads austauschen.

```powershell
gh auth login
```

---

## 3. Microsoft-Login (Azure) + Mojang-Freigabe

Erledigt. Zur Erinnerung: Azure-App „Astra Client“, nur persönliche Microsoft-Konten, Plattform „Öffentlicher Client/nativ“, Umleitung `http://127.0.0.1`, **kein Client-Secret** (PKCE). Mojang-Freigabe über https://aka.ms/mce-reviewappid beantragt – Bestätigung kommt per Mail (auch Spam-Ordner prüfen).

Der Login braucht **keinen eigenen Server**: Der Client spricht direkt mit Microsoft, Xbox und Mojang.

---

## 4. News-Repo (Option A – gewählt)

Erst nötig, wenn die News-Phase beginnt. Für News ist kein eigener Server nötig:

1. Privates Repo anlegen:

```powershell
gh repo create astraclient-news --private
```

2. In den Repo-Einstellungen: **Branch-Schutz** für `main` aktivieren und nur Personen Schreibrecht geben, die News verwalten dürfen (alle mit 2FA).
3. GitHub Pages wird von Claude über eine GitHub Action eingerichtet: Sie prüft die News-Dateien und veröffentlicht daraus nur die freigegebenen News als `news.json`.

Verwalten (ohne Client, ohne Claude Code): im Browser auf github.com im Repo eine News-Datei anlegen, bearbeiten oder löschen; „veröffentlichen“ und „zurückziehen“ ist ein Feld in der Datei. Eine Kurzanleitung legt Claude im Repo ab.

---

## 5. Oracle Cloud + DuckDNS (nur bei News-Option B)

**Aktuell nicht nötig.** Nur relevant, wenn statt Option A ein eigener News-Server mit eigenem Admin-Panel gewünscht ist oder später serverseitige Funktionen dazukommen (eigene Astra-Konten, Freunde/Online-Status, Statistiken, Crash-Berichte).

Falls es so weit kommt:
- Oracle Always Free: Ubuntu 24.04 aarch64, `VM.Standard.A1.Flex` 1 OCPU / 6 GB, öffentliche IPv4, SSH-Key (`ssh-keygen -t ed25519 -f $env:USERPROFILE\.ssh\astra_oracle`), Ingress-Regeln für TCP 80/443.
- DuckDNS-Subdomain (z. B. `astraclient.duckdns.org`) auf die Server-IP zeigen lassen; den DuckDNS-Token nie weitergeben.
- Oracle kann sehr wenig genutzte Always-Free-Server zurückfordern → Backups außerhalb des Servers.

Einen bereits angelegten Oracle-Server kannst du einfach ruhen lassen oder löschen – Astra Client hängt derzeit nicht davon ab.

---

## Checkliste: Was Claude von dir braucht

Nichts davon ist geheim:

- [x] Werkzeuge installiert
- [x] GitHub-Benutzername + Repos
- [x] Azure **Client-ID** (nur bei Bedarf in den Chat, keine Secrets)
- [x] Mojang-Antrag abgeschickt
- [x] News-Backend: Option A (GitHub)

**Nie in den Chat:** Passwörter, GitHub-Tokens, DuckDNS-Token, private SSH-Schlüssel, Kreditkartendaten.
