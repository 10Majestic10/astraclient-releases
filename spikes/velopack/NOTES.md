# Spike T03 – Velopack + Ed25519-signiertes Manifest

**Ergebnis: bestanden → Velopack 1.2.161 + eigene minisign-Signaturschicht. Kein eigener Updater nötig.**

## Aufbau
- `velopack = "=1.2.161"` (passend zu `vpk` 1.2.161), Feature **`public-utils`** nötig, um `UpdateSource` selbst zu implementieren
- `SignedSource` umschließt Velopacks Quelle:
  1. lädt `astra-manifest.<channel>.json` + `.minisig`, prüft mit eingebettetem Public Key (`minisign-verify`)
  2. lehnt Versionen `<=` der installierten ab
  3. filtert Velopacks (unsignierten) Feed auf Einträge, deren Dateiname **und** SHA-256 **und** Größe im signierten Manifest stehen
  4. hasht jeden Download selbst nach (zusätzlich zu Velopacks eigener SHA-256-Prüfung)
- Signieren: `minisign`-Crate (Standard-minisign-Format, mit CLI `minisign -V` prüfbar)
- Deltas deaktiviert (`MaximumDeltasBeforeFallback: -1`), wie im Plan

## Getestet (installierte 0.0.1 gegen Feed mit 0.0.2)
| Szenario | Ergebnis |
|---|---|
| A: Manifest verändert, alte Signatur | ✅ abgelehnt – „signature verification failed“ |
| B: mit fremdem Schlüssel signiert | ✅ abgelehnt – „different key“ |
| C: gültig signiert, aber Version 0.0.1 (Replay/Downgrade) | ✅ abgelehnt – „not newer“ |
| D: Manifest gültig, Paket auf Server ausgetauscht | ✅ abgelehnt – Checksum mismatch, `.partial` verworfen |
| F: Velopack-Feed manipuliert (anderer Hash) | ✅ nichts passiert den Filter – kein Download |
| E/G: alles gültig | ✅ Download verifiziert, Update angewendet, Neustart in 0.0.2 (`on_restarted`-Hook feuert) |
| Unit-Tests (`manifest.rs`) | ✅ 4/4 |
| Deinstallation `Update.exe uninstall --silent` | ✅ Ordner, Verknüpfungen, Registry entfernt |

## Erkenntnisse für die Umsetzung (T13–T16)
- **Rollback fehlt in Velopack:** Velopack tauscht atomar aus, rollt aber eine *kaputte neue Version* nicht automatisch zurück. Lösung für T16:
  Boot-Zähler ganz am Anfang von `main` (vor GPU/UI) → nach 10 s stabilem Betrieb auf 0; vor jedem Update das aktuelle Vollpaket in `rollback\` sichern; bei ≥ 3 fehlgeschlagenen Starts dieses Paket per `FileSource` + `AllowVersionDowngrade` wieder anwenden. Nur ein Absturz in den ersten Zeilen von `main` bleibt unabgedeckt.
- „Nicht neuer“ ist kein Fehler → im echten Client als „kein Update“ behandeln, nicht als Fehler loggen.
- `vpk` legt standardmäßig **Desktop- und Startmenü-Verknüpfung** an (`--shortcuts` ggf. anpassen).
- `Setup.exe` ist ~10 MB (enthält Update.exe), Vollpaket des Spikes 2,8 MB, Delta 2,5 KB.
- `vpk pack` warnt ohne Code-Signing – erwartet (kein Zertifikat, siehe Plan).
- Quelle wird in T15 von `FileSource` auf GitHub Releases umgestellt; das Manifest liegt dort als Release-Asset.

## Achtung
Die Schlüssel in `keys/` und `keys-evil/` sind **unverschlüsselte Wegwerf-Schlüssel nur für diesen Spike**. Niemals für echte Releases verwenden; der echte Schlüssel wird in T14 passwortgeschützt erzeugt.
