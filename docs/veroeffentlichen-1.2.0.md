# Astra Client 1.2.0 veröffentlichen (Cape-Erweiterung)

Alles ist fertig gebaut und getestet. Das fertige Release-Paket liegt in
`C:\Users\mika1\Downloads\Astra-1.2.0-Release\` – du musst nichts selbst bauen.

**Reihenfolge einhalten:** erst der Cape-Dienst, dann der Katalog, zuletzt der Launcher.
Sonst fragt der neue Launcher im Spiel eine Adresse ab, die es noch nicht gibt, und Astra-Capes
sind kurz unsichtbar. Jeden Befehl einzeln in PowerShell ausführen.

## 1. Cape-Dienst aktualisieren (Cloudflare Worker)

```powershell
cd C:\Users\mika1\astraclient-capes\worker
```

```powershell
npm install
```

```powershell
npx wrangler login
```

Es öffnet sich der Browser: bei Cloudflare anmelden und zustimmen. Danach:

```powershell
npx wrangler deploy
```

**Prüfen:** Diese Adresse im Browser öffnen:
`https://astra-capes.astra-capes-worker.workers.dev/v1/animated/00000000000000000000000000000000`
Richtig ist der Text **`no cape`**. Steht dort `{"error":"Nicht gefunden."}`, ist der neue Dienst
noch nicht online.

(Der Dienst enthält schon die Astra-Erkennung für 1.2.1 – das schadet 1.2.0 nicht.)

## 2. Cape-Katalog veröffentlichen (57 Capes)

```powershell
cd C:\Users\mika1\astraclient-capes
```

Tests (müssen „fail 0“ zeigen):

```powershell
node --test scripts/build.test.mjs worker/test/worker.test.mjs
```

```powershell
git add -A
```

```powershell
git commit -m "Cape-Sammlung: 53 neue Capes, 15 animiert; animierte Capes und Astra-Erkennung im Dienst"
```

```powershell
git push
```

**Prüfen:** Auf GitHub im Repo `astraclient-capes` unter **Actions** muss ein grüner Haken
erscheinen (1–2 Minuten). Danach zeigt
`https://10majestic10.github.io/astraclient-releases/capes/catalog.json` die neuen Capes
(z. B. nach „galaxie“ suchen).

## 3. Launcher 1.2.0 veröffentlichen

Mit dem fertigen Paket aus Downloads (ein Befehl, du bist bei GitHub schon angemeldet):

```powershell
cd C:\Users\mika1\Downloads\Astra-1.2.0-Release
```

```powershell
gh release create v1.2.0 AstraClient-1.2.0-windows-x64.zip SHA256SUMS.txt -R 10Majestic10/astraclient-releases -t "Astra Client 1.2.0" -F RELEASE_NOTES.md
```

Oder im Browser: GitHub → Repo `astraclient-releases` → **Releases → Draft a new release**,
Tag `v1.2.0`, Titel `Astra Client 1.2.0`, Text aus `RELEASE_NOTES.md`, die ZIP und
`SHA256SUMS.txt` hochladen, **Publish release**.

`site\index.html` ist die Download-Seite für diese Version – nur nötig, wenn du eine Download-Seite
betreibst.

**Den Code des Launchers hier nicht committen:** Der Arbeitsstand ist schon 1.2.1. Das passiert in
der Anleitung für 1.2.1.

## 4. Kurz testen

1. Den Launcher aus dem Release starten → **Capes**: oben steht „57 Capes“, Filter **Animiert** zeigt 15.
2. Ein animiertes Cape (z. B. Galaxie) anlegen.
3. Eine Fabric-Instanz mit Astra Mods starten: Das Cape bewegt sich hinter deiner Figur (F5).

## Wenn etwas schiefgeht

- **Capes im Spiel unsichtbar:** Schritt 1 fehlt oder ist fehlgeschlagen. Die Prüfadresse aus
  Schritt 1 öffnen und `npx wrangler deploy` wiederholen.
- **Launcher zeigt nur die alten 4 Capes:** Schritt 2 fehlt oder Actions ist rot. Auf GitHub unter
  Actions den Fehler ansehen; meist reicht es, den Fehler in der genannten `capes/...md`-Datei zu
  beheben und erneut zu pushen.
- **`wrangler deploy` meldet fehlende Rechte:** `npx wrangler login` erneut ausführen und mit dem
  Cloudflare-Konto anmelden, unter dem der Dienst „astra-capes“ läuft.
- **`gh release create` meldet „already exists“:** Die Version ist schon veröffentlicht – nichts tun.
- Nichts davon löscht Daten: Die Cape-Auswahl der Spieler bleibt im Dienst gespeichert.
