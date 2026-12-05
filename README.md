# Android Pi

Recycler de vieux téléphones Android, branchés en permanence, en petites machines Linux : un serveur accessible en SSH, et éventuellement un écran d'information (état du système, météo, album photo).

Principes :

- **Quitter Android complètement** : [postmarketOS](https://postmarketos.org) (renommé Nura en 2026), une distribution Linux basée sur Alpine, installée sans interface graphique.
- **Préserver la batterie** d'un téléphone toujours branché : la charge est plafonnée par logiciel (coupure vers 55 %, reprise vers 45 %), sans prise connectée.
- Tout est fait légalement, sur du matériel dont le bootloader se déverrouille officiellement.

## Appareils

| Appareil | Dossier | État |
|---|---|---|
| Samsung Galaxy A20e (SM-A202F, Exynos 7884) | [`devices/samsung-a20e/`](devices/samsung-a20e/) | postmarketOS démarre, Wi-Fi, SSH, limite de charge et écran d'état fonctionnent. Port pas encore propre (voir [état](devices/samsung-a20e/notes/etat.md)). |
| Samsung Galaxy S20 FE | — | Pas encore commencé. |

## Organisation du dépôt

```
docs/                       Connaissances transverses, valables pour tous les appareils
  conclusions.md            Synthèse des recherches : pourquoi postmarketOS, quels téléphones, la charge
  outillage-pc.md           Outils côté PC (WSL, pmbootstrap, Heimdall, usbipd…)
  verifier-limite-charge.md Comment vérifier qu'un modèle permet de plafonner la charge
services/                   Services OpenRC réutilisables d'un appareil à l'autre
  charge-limit/             Plafond de charge (batt_slate_mode des noyaux Samsung)
  status-screen/            Écran d'état tactile (batterie, réseau, système, processus)
  fb-refresh/               Rafraîchissement du framebuffer Samsung (remplacé par status-screen)
devices/<appareil>/         Un dossier par téléphone
  README.md                 Index de l'appareil
  notes/                    Notes d'investigation (voir ci-dessous)
  pmaports/                 Paquets postmarketOS du port (device-*, linux-*)
  scripts/                  Scripts de construction, de flash et de débogage
  logs/                     Journaux récupérés du téléphone (texte ; bruts dans logs/raw/)
  screenshots/              Captures de l'écran du téléphone
  local/                    Firmware, images, binaires : jamais versionné (voir .gitignore)
tools/                      Outils PC binaires (Heimdall, Bifrost) : jamais versionné
```

### Notes d'investigation

Chaque appareil a la même structure de notes, tenue à jour à chaque session :

| Fichier | Contenu |
|---|---|
| `etat.md` | Où on en est : ce qui marche, ce qui reste, prochaines étapes |
| `pieges.md` | Pièges rencontrés : symptôme, cause, parade |
| `methodes.md` | Techniques de travail et de débogage qui ont fait leurs preuves |
| `journal.md` | Chronologie des essais et de leurs résultats |
| `tendances.md` | Leçons générales, valables au-delà de cet appareil |

Pour un nouvel appareil : copier cette structure dans `devices/<marque>-<modèle>/`.

## Ce qui n'est pas dans le dépôt

Firmware Samsung, images flashables, TWRP et outils binaires restent en local (`devices/*/local/`, `tools/`) : ils sont lourds, souvent sous licence du constructeur, et se retéléchargent (Bifrost pour le firmware, twrp.me pour TWRP, Heimdall depuis le dépôt de Henrik Grimler). Les données personnelles (mot de passe, réseau Wi-Fi, adresses MAC) sont masquées.
