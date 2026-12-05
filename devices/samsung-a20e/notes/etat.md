# État du portage A20e

Mis à jour : 2026-12-04, 22:45.

## Ce qui marche

- Bootloader déverrouillé, firmware d'origine A202FXXU5CWF2 (Android 11, bootloader B:5), KG « checking ».
- TWRP officiel 3.7.0_9-0 (`devices/samsung-a20e/local/twrp/`, non versionné) installé dans RECOVERY. Il sert de poste de travail : adb root, écriture des partitions, lecture des journaux.
- postmarketOS démarre jusqu'au vrai système (OpenRC, `sshd` dans le runlevel default) avec :
  - le **noyau de TWRP** (physwizz 4.4.177, binaire extrait de l'image TWRP, chaîne `skip_initramfs` renommée) ;
  - notre initramfs, avec un hook USB réécrit pour le pilote Samsung (`devices/samsung-a20e/pmaports/device-samsung-a20e/initfs-hook.sh`) et la configuration USB générique de pmOS désactivée.
- USB réseau : l'interface `ncm0` du téléphone a l'adresse 172.16.42.1.
- **SSH fonctionne (22:01) via WSL** : `usbipd attach --wsl --busid 3-6`, adresse 172.16.42.2/24 sur l'interface `cdc_ncm` dans WSL, puis `ssh user@172.16.42.1`. Une clé SSH de root dans WSL (`/root/.ssh/id_ed25519`) est installée sur le téléphone. sshd est ouvert environ 3 min 30 après le démarrage.
- **Wi-Fi opérationnel** : NetworkManager, connecté à la Freebox avec sa vraie MAC (fixée, voir pièges), adresse **192.168.1.167**. Nom d'hôte **`androidPi1`**, annoncé en mDNS par avahi : **`ssh androidPi1`** depuis Windows (alias dans `~/.ssh/config` vers `androidPi1.local`, clé Windows installée). WSL ne résout pas le mDNS : son alias `androidPi1` pointe vers l'IP. VENDOR et EFS montés en lecture seule via fstab (firmware et MAC).
- **Limite de charge active** : service `charge-limit` (`services/charge-limit/`), coupe à 55 %, reprend à 45 %, vérification chaque minute.
- **Écran d'état** (`services/status-screen/`, service `status-screen`) : écran éteint par défaut, réveil par un bouton, veille après 30 s ou sur marche/arrêt. Il affiche l'heure, la batterie (jauge avec plage 45–55 % et courbe sur 6 h), le réseau, le système (CPU %, mémoire, disques), les températures et les services. Historique sauvegardé dans `/var/lib/status-screen/history.json`. Seconde page « Processus » façon htop (jauges par cœur, mémoire et swap, processus triés par CPU), accessible en glissant ou avec les boutons de volume, avec une petite animation. Veille : minuterie de 30 s remise à zéro par chaque toucher ou bouton ; dans les 10 dernières secondes, la luminosité baisse et un bandeau « Veille dans N s » s'affiche ; une barre fine en haut montre le temps restant. Alimentation depuis le téléphone : l'appui court sur marche/arrêt agit au **relâchement** (allume ou éteint l'écran). Un appui long de 2,5 s, ou un toucher sur l'icône ⏻ en bas à droite, ouvre le menu Éteindre / Redémarrer / Annuler. Le menu s'ouvre sur Annuler et se ferme seul après 20 s. On choisit au toucher, ou avec volume puis marche/arrêt. Réglages par variables `SCREEN_TIMEOUT`, `SCREEN_DIM_BEFORE`, `SCREEN_BRIGHTNESS`, `SCREEN_DIM_BRIGHTNESS`.
- **Capture d'écran** : `sudo status-screenshot` produit `/var/lib/status-screen/screenshot.png`, `screenshot-2.png` et `screenshot-dim.png` (les deux pages et la phase de veille) sans allumer la dalle, pour vérifier le rendu à distance.
- Sxmo (X11/dwm) est installé mais désactivé : jugé trop maigre pour le besoin. `fb-refresh` est désactivé, `status-screen` fait son propre pan.
- **/home sur USERDATA** : 23 Go en ext4 (sans `orphan_file`, que le noyau 4.4 ne connaît pas), monté via fstab.
- Racine agrandie à 3,5 Go (`resize2fs`).
- `batt_slate_mode` et `batt_capacity_max` existent dans `/sys/class/power_supply/battery/`.

## Ce qui ne marche pas encore

- **Ping et SSH depuis Windows seul** : le pilote NCM de Samsung rejette les trames de Windows (`ncm_unwrap_ntb Dropped`). Contournement : WSL (ci-dessus). Le Wi-Fi rendra l'USB inutile.
- **Démarrage lent** : le vrai système atteint le runlevel boot vers 190 s (attente de udev, `v4l_id` tué). Le runlevel default, avec sshd, vient après.
- **Notre propre noyau** (faveoled a20e-pmos) bloque presque toujours avant de lancer `/init`. Un seul démarrage réussi sur une douzaine. Cause inconnue. Le noyau de TWRP ne pose pas ce problème.
- Rien n'est encore « propre » : les correctifs vivent dans le chroot pmbootstrap (init_functions.sh modifié à la main, balises de débogage). Il faudra les porter dans les paquets.

## Prochaines étapes

1. Paquet noyau basé sur les sources physwizz (github.com/physwizz/a202R) avec la config pmOS, au lieu du binaire TWRP.
2. **Retirer la sonde de débogage de l'image BOOT** : elle survit au démarrage et consomme du CPU. Porter les correctifs initramfs dans `device-samsung-a20e` (hook USB, désactivation de la configuration USB générique, `--direct-io=off`), retirer les balises de débogage.
3. Accélérer le démarrage (udev settle, v4l).
4. Écran d'état : vérifier le réveil par le tactile et les boutons de volume.
5. Vérifier qu'un redémarrage complet retrouve seul le Wi-Fi et le SSH.
