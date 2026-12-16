# Release Linux

Gli asset pubblicati (GitHub Releases, updater in-app) si buildano
**solo in Docker**, mai sulla macchina locale:

```bash
./tools/release.sh            # tag da VERSION
./tools/release.sh v1.0.99    # tag esplicito
```

Perché: `docker/Dockerfile.release` usa la base Ubuntu 22.04
(glibc **2.35**) — la più bassa che copre ancora una distro supportata e
diffusa (Ubuntu 22.04 LTS, Debian 12+, Fedora 37+; scendere a 2.31
significherebbe puntare solo a sistemi fuori supporto). La build locale
su una distro rolling (es. CachyOS, glibc 2.44) produce binari che su
quelle macchine non partono (`version 'GLIBC_2.44' not found`); resta
libera per sviluppo, test e uso personale (`./install.sh`), ma non va
mai in `dist/`.

Il gate è doppio: il Dockerfile verifica il tetto GLIBC a fine build
(argomento `GLIBC_MAX`, default `2.35`) e `tools/release.sh` +
`tools/package-release.sh` lo riverificano sull'host prima di scrivere
gli asset. Se il gate fallisce, l'asset non è pubblicabile.

Output in `dist/`:

- `oxipad-<tag>-linux-x86_64` (+ `.sha256`) — binario grezzo per l'updater
- `oxipad-<tag>-linux-x86_64.tar.gz` (+ `.sha256`) — binario + documentazione

## Checklist di pubblicazione (release corretta e completa)

Una release è "completa" solo quando tutti i punti sono verificati:

1. Albero committato e pushato su `master`; `VERSION` = tag da pubblicare.
2. `./tools/release.sh` (Docker): gate GLIBC ≤ 2.35 in immagine e su host,
   e `--version` del binario riporta il commit reale (niente `sconosciuto`).
3. Tag `v<versione>` pushato: parte il workflow Windows che allega
   `oxipad-<tag>-windows-x86_64.exe` (+ `.sha256`) alla release.
4. Release GitHub `OxiPad <versione>` con i 4 asset Linux
   (`gh release create v<versione> dist/oxipad-<tag>-linux-x86_64*`).
5. Attendere che il workflow Windows sia `success` e verificare che
   tutti i 6 asset siano presenti sulla pagina della release.
6. `sha256sum -c` sugli asset scaricati (o in `dist/`) prima dell'annuncio.

Verifica manuale del tetto su un binario esistente:

```bash
objdump -T <binario> | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1
```
