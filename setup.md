# Astra Client – Setup vor dem ersten Build

Diese Anleitung listet alles, was **du** einmalig einrichten musst. Claude kann diese Schritte nicht für dich erledigen (Konten, Zahlungsdaten, Logins).

**Grundregel:** Passwörter, Tokens und private Schlüssel gibst du nie im Chat weiter. Alles, was Claude braucht, steht in der Checkliste am Ende – nichts davon ist geheim.

| # | Schritt | Wann nötig | Dauer |
|---|---|---|---|
| 1 | Entwicklungswerkzeuge | **sofort** (Phase 0) | ~30 min |
| 2 | GitHub | **sofort** (Phase 0) | ~15 min |
| 3 | Microsoft/Azure + Mojang-Antrag | **sofort** – Freigabe dauert Wochen | ~20 min + Wartezeit |
| 4 | Signaturschlüssel | Phase 0 (Update-Spike) – zusammen mit Claude | ~10 min |
| 5 | Oracle Cloud | spätestens Phase 9 (News) | ~45 min |
| 6 | DuckDNS | zusammen mit Oracle | ~5 min |

---

## 1. Entwicklungswerkzeuge (Windows)

### 1.1 Visual Studio Build Tools (C++-Linker für Rust)
1. https://visualstudio.microsoft.com/de/visual-cpp-build-tools/ → **Build Tools herunterladen**
2. Im Installer **„Desktopentwicklung mit C++“** auswählen (enthält MSVC + Windows SDK) → Installieren.

### 1.2 Rust
1. https://rustup.rs → `rustup-init.exe` herunterladen und ausführen → Standardinstallation (`1`).
2. Neues Terminal öffnen und prüfen:

```powershell
rustc --version
```

```powershell
cargo --version
```

### 1.3 Git
https://git-scm.com/download/win → Standardoptionen. Danach Namen und E-Mail setzen:

```powershell
git config --global user.name "DEIN NAME"
```

```powershell
git config --global user.email "DEINE@MAIL"
```

### 1.4 GitHub CLI
https://cli.github.com → installieren. Login machst du in Schritt 2.

### 1.5 .NET 8 SDK (nur für das Velopack-Paketierwerkzeug `vpk`)
Velopack selbst ist Rust, aber das Werkzeug, das Installer/Update-Pakete *baut*, ist ein .NET-Tool. Es läuft nur auf deinem Rechner beim Release, nicht beim Nutzer.
1. https://dotnet.microsoft.com/download/dotnet/8.0 → **SDK** x64 installieren.
2. Danach:

```powershell
dotnet tool install -g vpk
```

### 1.6 Editor (optional, empfohlen)
VS Code + Erweiterung **rust-analyzer**.

---

## 2. GitHub

Du brauchst **zwei Repositories**:

| Repo | Sichtbarkeit | Zweck |
|---|---|---|
| `astraclient` | **privat** (oder öffentlich, wie du willst) | Quellcode |
| `astraclient-releases` | **öffentlich** | nur Update-Dateien; der Client lädt hier ohne Login herunter |

Das Release-Repo muss öffentlich sein, weil Nutzer sonst keine Updates laden können. Es enthält keinen Code, nur signierte Pakete.

1. Konto auf https://github.com (falls noch nicht vorhanden), **Zwei-Faktor-Authentifizierung aktivieren** (Settings → Password and authentication). Wer dein GitHub-Konto übernimmt, könnte sonst Releases austauschen.
2. Im Terminal anmelden (öffnet den Browser):

```powershell
gh auth login
```

3. Beide Repos anlegen (leer, ohne README – Claude legt den Inhalt an):

```powershell
gh repo create astraclient --private
```

```powershell
gh repo create astraclient-releases --public
```

---

## 3. Microsoft-Login (Azure) + Mojang-Freigabe

Ohne diesen Schritt funktioniert die Microsoft-Anmeldung nicht. **Die Mojang-Prüfung dauert oft mehrere Wochen – daher jetzt erledigen.** Alle anderen Phasen laufen in der Zwischenzeit weiter.

### 3.1 App registrieren
1. https://portal.azure.com mit deinem Microsoft-Konto anmelden (kostenlos, kein Abo nötig für App-Registrierungen).
2. Suche oben: **„App-Registrierungen“** → **Neue Registrierung**.
3. Felder:
   - **Name:** `Astra Client`
   - **Unterstützte Kontotypen:** **„Nur persönliche Microsoft-Konten“**
   - **Umleitungs-URI:** Plattform **„Öffentlicher Client/nativ (mobil und Desktop)“**, Wert `http://127.0.0.1`
4. **Registrieren**.
5. Auf der Übersichtsseite die **Anwendungs-ID (Client-ID)** kopieren. Sie ist nicht geheim – die brauchen wir später in der Config.
6. **Kein Client-Secret erstellen.** Ein Desktop-Programm kann kein Geheimnis schützen; wir nutzen PKCE.

### 3.2 Minecraft-API-Zugang beantragen
Neue App-IDs dürfen die Minecraft-Dienste erst nach Freigabe durch Mojang nutzen.
1. Formular: https://aka.ms/mce-reviewappid (falls der Link nicht mehr geht: nach „Minecraft Java Edition app ID review“ suchen).
2. Angeben: die Client-ID aus 3.1, Projektname „Astra Client“, kurze Beschreibung („Launcher zum Starten von Minecraft Java mit Microsoft-Konto“), Kontakt-Mail.
3. Bestätigungsmail aufheben. Die Freigabe kommt per Mail.

---

## 4. Update-Signaturschlüssel

Jedes Update wird mit einem privaten Schlüssel signiert; der Client prüft mit dem öffentlichen Schlüssel. **Wer den privaten Schlüssel hat, kann Updates an alle Nutzer ausliefern.**

Den Schlüssel erzeugen wir **gemeinsam in Phase 0** (Claude liefert den Befehl über `xtask`), damit das Format sicher passt. Vorbereiten kannst du jetzt schon:

- Einen Speicherort **außerhalb** des Projektordners festlegen, z. B. `C:\Users\<du>\.astra-keys\`.
- Ein **Backup-Medium** (USB-Stick oder Passwort-Manager mit Dateianhang). Geht der Schlüssel verloren, können bestehende Installationen keine Updates mehr annehmen.
- Der private Schlüssel kommt **nie** ins Git-Repo, nie in den Chat, nie auf den Oracle-Server.

---

## 5. Oracle Cloud (Always Free) – für den News-Server

Erst ab Phase 9 nötig. Kann früher gemacht werden, weil die Kontoerstellung manchmal hakt.

### 5.1 Konto
1. https://www.oracle.com/cloud/free/ → **Kostenlos starten**.
2. Eine Kreditkarte wird zur Identitätsprüfung verlangt; Always-Free-Ressourcen kosten nichts.
3. **Home-Region:** `Germany Central (Frankfurt)` – **kann später nicht geändert werden**, und Always-Free-Server gibt es nur in der Home-Region.

### 5.2 SSH-Schlüssel erzeugen (auf deinem PC)

```powershell
ssh-keygen -t ed25519 -f $env:USERPROFILE\.ssh\astra_oracle
```

Passphrase setzen. Es entstehen `astra_oracle` (privat, bleibt bei dir) und `astra_oracle.pub` (öffentlich, kommt zu Oracle).

### 5.3 Server erstellen
1. Oracle-Konsole → **Compute → Instanzen → Instanz erstellen**.
2. **Image:** Canonical Ubuntu 24.04 (die **aarch64**-Variante wird automatisch gewählt, wenn die Form unten Ampere ist).
3. **Form ändern** → **Ampere** → `VM.Standard.A1.Flex` → **1 OCPU, 6 GB RAM** (reicht locker; frei wären bis 4 OCPU / 24 GB).
4. **Netzwerk:** neues VCN anlegen lassen, **öffentliche IPv4-Adresse zuweisen: Ja**.
5. **SSH-Schlüssel:** „Public Key hochladen“ → `astra_oracle.pub`.
6. **Erstellen.**

**Häufiges Problem:** „Out of host capacity“. Dann eine andere Availability Domain im selben Dialog wählen oder es zu einer anderen Tageszeit erneut versuchen.

7. Nach dem Start die **öffentliche IP-Adresse** notieren.

### 5.4 Ports 80/443 öffnen (zwei Stellen!)
**a) Oracle-Firewall:** Instanz → Subnetz → **Sicherheitsliste** → Ingress-Regeln hinzufügen:
- Quelle `0.0.0.0/0`, TCP, Zielport `80`
- Quelle `0.0.0.0/0`, TCP, Zielport `443`

**b) Firewall im Ubuntu-Image** (Oracle-Ubuntu blockiert standardmäßig alles außer SSH): das übernimmt später das Setup-Skript aus Task T27. Hier nichts tun.

### 5.5 Verbindung testen

```powershell
ssh -i $env:USERPROFILE\.ssh\astra_oracle ubuntu@DEINE_IP
```

Wenn du die Ubuntu-Shell siehst: fertig. Mit `exit` wieder raus. Den Rest (Updates, Caddy, Dienst, Backups) richtet das Setup-Skript ein.

### 5.6 Hinweis
Oracle kann Always-Free-Server, die sehr lange kaum ausgelastet sind, zurückfordern. Deshalb sind tägliche Backups außerhalb des Servers eingeplant (Task T27). Du bekommst vorher eine Mail von Oracle.

---

## 6. DuckDNS – kostenlose Adresse für HTTPS

Für ein gültiges HTTPS-Zertifikat braucht der Server einen Namen statt nur einer IP.

1. https://www.duckdns.org → mit GitHub anmelden.
2. Subdomain wählen, z. B. `astraclient` → **add domain** → ergibt `astraclient.duckdns.org`.
3. Im Feld **current ip** die Oracle-IP aus 5.3 eintragen → **update ip**.
4. Den angezeigten **Token** nicht weitergeben (damit kann jeder deine Adresse umleiten).

---

## Checkliste: Was Claude von dir braucht

Nichts davon ist geheim:

- [ ] Schritt 1 erledigt (`cargo --version` funktioniert)
- [ ] GitHub-Benutzername + Namen der beiden Repos
- [ ] Azure **Client-ID** (keine Secrets!)
- [ ] Mojang-Antrag abgeschickt (ja/nein)
- [ ] *(später)* DuckDNS-Adresse, z. B. `astraclient.duckdns.org`
- [ ] *(später)* Oracle-IP und dass der SSH-Login klappt

**Nie in den Chat:** Passwörter, GitHub-Tokens, DuckDNS-Token, privater Signaturschlüssel, privater SSH-Schlüssel, Kreditkartendaten.

Sobald die ersten vier Punkte erledigt sind, kann Phase 0 starten.
