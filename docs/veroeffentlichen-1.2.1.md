# Astra Client 1.2.1 veröffentlichen (Astra-Spieler im Nametag und in der Tabliste)

**Vorher muss 1.2.0 veröffentlicht sein** (Anleitung `Astra-1.2.0-veroeffentlichen.md`).
Das fertige Paket liegt in `C:\Users\mika1\Downloads\Astra-1.2.1-Release\`.
Jeden Befehl einzeln in PowerShell ausführen.

## Was 1.2.1 bringt

Wer ebenfalls mit Astra Client spielt, bekommt im Spiel **✦ Astra | Name** – im Nametag und in der
Tabliste. So funktioniert es:

- Solange das Spiel läuft, meldet der Launcher dem Astra-Dienst „spielt gerade mit Astra“ (alle
  15 Minuten erneuert, beim Beenden zurückgenommen, sonst nach 30 Minuten vergessen). Die Meldung
  ist mit dem Mojang-Zertifikat des Spielers signiert – niemand kann jemand anderen als Astra-Spieler
  ausgeben, kein Token und kein Passwort verlässt den PC.
- Astra Visuals fragt im Spiel einmal für alle Spieler der Tabliste nach (höchstens 100 pro Anfrage),
  merkt sich die Antwort, fragt nur neue Spieler und alle 5 Minuten erneut. Wer den Server verlässt,
  wird vergessen; Serverwechsel und Reconnect fangen leer an. Ist der Dienst nicht erreichbar, gibt
  es einfach keine Abzeichen – das Spiel läuft normal weiter.
- Server müssen nichts installieren. Auf Servern im Offline-Modus (gecrackt) gibt es keine
  Abzeichen, dort lassen sich Spieler nicht prüfen.
- Abschaltbar im Launcher (Capes → „Als Astra-Spieler erkennbar“) und im Spiel
  (Astra Visuals → Spieler → Astra-Spieler, getrennt für Nametag und Tabliste).
- Bestehende Instanzen bekommen das neue Astra Visuals beim nächsten Start automatisch.

## 1. Cape-Dienst prüfen

Die Erkennung läuft über denselben Dienst wie die Capes. Wurde er in Schritt 1 der 1.2.0-Anleitung
aktualisiert, ist sie schon online. **Prüfen:** diese Adresse im Browser öffnen:

`https://astra-capes.astra-capes-worker.workers.dev/v1/presence?u=00000000000000000000000000000000`

Richtig ist **`{"astra":[]}`**. Steht dort `{"error":"Nicht gefunden."}`, den Dienst neu hochladen:

```powershell
cd C:\Users\mika1\astraclient-capes\worker
```

```powershell
npx wrangler deploy
```

## 2. Launcher 1.2.1 veröffentlichen

```powershell
cd C:\Users\mika1\Downloads\Astra-1.2.1-Release
```

```powershell
gh release create v1.2.1 AstraClient-1.2.1-windows-x64.zip SHA256SUMS.txt -R 10Majestic10/astraclient-releases -t "Astra Client 1.2.1" -F RELEASE_NOTES.md
```

(Oder im Browser wie bei 1.2.0, mit Tag `v1.2.1`.)

## 3. Code sichern (1.2.0 und 1.2.1 zusammen)

```powershell
cd C:\Users\mika1\astraclient
```

```powershell
git add -A
```

```powershell
git commit -m "1.2.0 und 1.2.1: Cape-Sammlung, animierte Capes, neue Galerie, Astra-Spieler im Nametag und in der Tabliste"
```

```powershell
git push
```

## 4. Kurz testen

1. Den Launcher 1.2.1 starten: unten links steht **Vollversion 1.2.1**.
2. **Capes**: der Schalter „Als Astra-Spieler erkennbar“ ist an.
3. Eine Fabric-Instanz mit Astra Mods starten und einem Server beitreten, Tab drücken: vor deinem
   Namen steht **✦ Astra |**. Mit einem Freund, der ebenfalls Astra 1.2.1 nutzt, siehst du das
   Abzeichen auch über seinem Kopf. Bis es erscheint, können bis zu 1–2 Minuten vergehen.

## Wenn etwas schiefgeht

- **Kein Abzeichen bei dir selbst:** Prüfadresse aus Schritt 1 öffnen. Spielst du mit einem
  Microsoft-Konto (nicht offline)? Ist im Launcher „Als Astra-Spieler erkennbar“ an? In Astra
  Visuals (Pausenmenü) unter Spieler → Astra-Spieler eingeschaltet?
- **Abzeichen bleibt nach dem Beenden noch kurz:** normal, spätestens nach 5 Minuten weg.
- **Cloudflare-Limit:** Der kostenlose Cloudflare-Plan erlaubt 1 000 Schreibvorgänge pro Tag.
  Pro Spielstunde sind das etwa 5 pro Spieler – reicht für rund 200 Spielstunden am Tag. Danach
  bleiben neue Meldungen bis Mitternacht (UTC) aus; Capes funktionieren weiter.
