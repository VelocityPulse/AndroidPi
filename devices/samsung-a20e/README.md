# Galaxy A20e (SM-A202F) sous postmarketOS

Tout ce qu'on apprend en portant postmarketOS (Nura) sur l'A20e. À tenir à jour à chaque session.

![Écran d'état](screenshots/status-screen-main.png)

## Notes d'investigation

| Fichier | Contenu |
|---|---|
| [notes/etat.md](notes/etat.md) | Où on en est, ce qui marche, ce qui reste |
| [notes/pieges.md](notes/pieges.md) | Les pièges rencontrés, leur symptôme, leur cause, la parade |
| [notes/methodes.md](notes/methodes.md) | Les techniques de travail et de débogage qui ont fait leurs preuves |
| [notes/journal.md](notes/journal.md) | Chronologie des essais et de leurs résultats |
| [notes/tendances.md](notes/tendances.md) | Leçons générales, valables pour d'autres Samsung et d'autres téléphones |

## Contenu du dossier

| Dossier | Contenu |
|---|---|
| [pmaports/](pmaports/) | Paquets du port : `device-samsung-a20e` (deviceinfo, hook USB de l'initramfs) et `linux-samsung-a20e` (noyau et sa config) |
| [scripts/](scripts/) | Construction (`install-port.sh`, `configure.sh`, `rebuild-*.sh`), images de démarrage (`make-bootimg.py`, `make-vbmeta-disabled.py`, `make-recovery-img.py`), flash (`flash-boot-and-watch.ps1`, `print-pit.sh`), sondes de débogage (`apply-markers.*`, `probe.snippet`, `*-test.sh`) |
| [logs/](logs/) | Journaux du téléphone : `sec_log*.txt` (journal noyau Samsung), `dbg*.txt` (balises de la sonde de démarrage), `pit.txt` (table des partitions), `raw/` (dumps bruts) |
| [screenshots/](screenshots/) | Captures de l'écran d'état (le nom du réseau Wi-Fi est masqué) |
| `local/` | Non versionné : firmware d'origine, TWRP, images de test flashées |

Services utilisés sur ce téléphone, communs à tous les appareils : [`services/charge-limit`](../../services/charge-limit/), [`services/status-screen`](../../services/status-screen/). Outillage PC : [`docs/outillage-pc.md`](../../docs/outillage-pc.md).
