# Outillage sur le PC Windows (état au 2026-12-02)

## Déjà présent
- WSL2 avec Ubuntu 24.04 (distribution par défaut), git et Python 3.12 dedans. `sudo` y demande le mot de passe : les commandes `apt` sont à lancer par Clément.
- Côté Windows : git, adb et fastboot (Android SDK, `%LOCALAPPDATA%\Android\Sdk\platform-tools`), scoop.

## À installer
1. **usbipd-win** (Windows) : fait passer un appareil USB de Windows vers WSL. Absent des buckets scoop (main, extras, nonportable), donc exception à la règle scoop :
   ```powershell
   winget install --exact dorssel.usbipd-win
   ```
2. **pmbootstrap** (dans Ubuntu WSL) : la version `apt` d'Ubuntu est trop vieille, et PyPI est abandonné (toutes les versions retirées). On installe depuis la forge Nura avec pipx. Installé le 2026-12-02, version 3.13.0.
   ```bash
   sudo apt update && sudo apt install -y pipx
   pipx install git+https://gitlab.nura.eco/nura/pmbootstrap.git
   ```
   Mise à jour : `pipx upgrade pmbootstrap`.
3. **Heimdall** : rien à installer à part. `pmbootstrap flasher` l'installe dans son propre environnement (confiance 8).

## Brancher le téléphone dans WSL
Dans un PowerShell administrateur, une seule fois par appareil :
```powershell
usbipd list
usbipd bind --busid <BUSID>
```
Puis, à chaque session (PowerShell normal) :
```powershell
usbipd attach --wsl --busid <BUSID> --auto-attach
```
`--auto-attach` compte : en passant en Download mode, le téléphone se déconnecte et réapparaît comme un autre appareil USB.

## Samsung Galaxy S20 FE
Deux variantes en France, deux pages sur le wiki (wiki.nura.eco) :
- SM-G780F, puce Exynos 990, nom de code `samsung-r8s`
- SM-G781B (5G), puce Snapdragon 865, nom de code `samsung-r8q`

Les deux sont classées **« Not Packaged »** : aucun port dans pmaports, donc pas d'installation prête avec `pmbootstrap init`. Il faudrait créer le port soi-même.

## Samsung Galaxy A20e (vérifié le 2026-12-02)
- SM-A202F, Exynos 7884B, nom de code `samsung-a20e`. Wiki : wiki.nura.eco/wiki/Samsung_Galaxy_A20e_(samsung-a20e).
- Catégorie downstream, **non packagé** (absent de pmaports), mais **démarre** : un contributeur a publié un noyau 4.4 adapté (github.com/faveoled/android_kernel_exynos_7885, branche `a20e-pmos`, defconfig `a20e_pmos_defconfig`). Une capture le montre sous Sxmo.
- État : USB réseau Y, eMMC Y, tactile Y, écran P, Wi-Fi P, `pmbootstrap flasher` N (flash manuel), chiffrement N, batterie non testée.
- Charge : le pilote `drivers/battery_v2/sec_battery.c` de ce noyau expose `batt_slate_mode` (et `store_mode`), pas `batt_full_capacity`. Donc limite 55/45 % faisable avec le service en boucle (code vérifié, fonctionnement réel non testé : confiance 7).
- Travail restant : construire le port local (section suivante), puis flasher à la main.

## Port local de l'A20e (`devices/samsung-a20e/`)
Construit à partir du port archivé `samsung-a20` (même puce) de pmaports et du noyau de faveoled (commit `b1ac988`, branche `a20e-pmos`). `devices/samsung-a20e/scripts/install-port.sh` copie les deux paquets dans le pmaports de pmbootstrap et calcule leurs sommes de contrôle.

Ordre, dans Ubuntu (WSL) :
1. `pmbootstrap init` : tout par défaut, juste pour télécharger pmaports.
2. `sh devices/samsung-a20e/scripts/install-port.sh`
3. `pmbootstrap init` à nouveau : vendor `samsung`, device `a20e`, interface `none`.
4. `pmbootstrap install` : compile le noyau et construit l'image.

Pas encore fait : le paquet des firmwares (Wi-Fi, son), et le flash (le wiki note que `pmbootstrap flasher` ne marche pas sur ce modèle).
