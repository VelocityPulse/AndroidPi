# Journal des essais A20e

## 2026-12-02

- Outillage installé (WSL, pmbootstrap 3.13.0 depuis la forge Nura, kpartx).
- Bootloader déverrouillé.
- Noyau faveoled a20e-pmos compilé : il fallait copier le firmware ACPM dans le dossier de sortie.

## 2026-12-04

| # | Essai | Résultat | Leçon |
|---|---|---|---|
| 1 | boot.img pmOS (v0, zstd) dans BOOT, rootfs sparse dans SYSTEM | Boucle, pas d'USB | — |
| 2 | En-tête v1, KASLR off, noyau stock, gzip, initramfs intégré | Boucle à chaque fois | `skip_initramfs` dans le DTB (découvert à l'essai 3) |
| 3 | Notre noyau avec `skip_initramfs` neutralisé | Rien en 60 s | — |
| 4 | + `--direct-io=off`, `panic=0` | Figé sur l'avertissement | Figé ≠ planté (cf. pieges.md) |
| 5 | TWRP officiel dans RECOVERY | Marche | Poste de travail adb |
| 6 | Lecture de SYSTEM depuis TWRP | GPT (1er Mo) à zéro | Flash sparse non fiable |
| 7 | Notre noyau, GPT restaurée | **USB « POSTMARKETOS » vu une fois** | Seul succès de notre noyau |
| 8 | + sonde après l'USB | Figé, rien écrit | — |
| 9 | Noyau TWRP + notre ramdisk, BOOT | Boucle, KPON | Le noyau TWRP obéit à `skip_initramfs` |
| 10 | Noyau TWRP, chaîne `skip_initramfs` renommée | Figé, rien écrit (sonde trop tardive) | — |
| 11 | Notre noyau + balises dès le début | Rien écrit, même avec écrivain en arrière-plan (validé dans TWRP) | /init ne tourne pas avec notre noyau |
| 12 | Notre noyau + ramdisk pmOS dans RECOVERY | Figé | BOOT ou RECOVERY, même chose |
| 13 | Notre noyau + ramdisk TWRP | TWRP ne démarre pas | Notre noyau en cause |
| 14 | **Noyau TWRP + notre ramdisk + balises** | **/init tourne, stage 2 atteint** | Coupables : notre noyau, puis USB et sous-partitions |
| 15 | Diagnostic des sous-partitions dans TWRP | `pmOS_root` illisible : 1er Mo à zéro | SYSTEM réécrit en entier depuis TWRP, md5 OK |
| 16 | Hook USB « TWRP-like », générique actif | UDC -22, fonctions vides | L'échec générique laisse un état irrécupérable |
| 17 | Test NCM en direct dans TWRP | Windows voit UsbNcm « Up » | La séquence est bonne |
| 18 | Configuration USB générique désactivée + hook complet | **`ncm0` 172.16.42.1, switch_root, vrai système jusqu'à 190 s+** | Windows : trames NCM rejetées (`ncm_unwrap_ntb Dropped`) |
| 19 | Téléphone passé à WSL (usbipd, `cdc_ncm`) | **Ping OK, SSH OK à 22:01** (sshd ouvert à 21:57, démarrage à 21:53) | Windows est le problème, pas le téléphone |
| 20 | NetworkManager installé hors ligne, VENDOR et EFS montés | **Wi-Fi connecté (192.168.1.78), SSH depuis Windows en Wi-Fi** | Le firmware Wi-Fi vient de la partition VENDOR d'Android |
| 21 | Limite de charge, fb-refresh, racine agrandie, Sxmo dwm par apk en Wi-Fi | **Sxmo affiché** (fond d'écran et éléments) | Écran = pan obligatoire ; pas de VT, donc pas d'autologin |
| 22 | Écran d'état maison (Python + Pillow, pan direct), captures d'écran, /home sur USERDATA | **Écran d'état v2 validé par capture, /home = 22 Go libres** | Une capture distante permet d'itérer sur l'UI sans le téléphone en main |
| 23 | Renommage en androidPi1, MAC Wi-Fi fixée, avahi (mDNS) | **`ssh androidPi1` depuis Windows**, sans IP | IP perdue après redémarrage à cause de la MAC aléatoire ; noyau paranoid network (GID 3003) |

Relecture Opus (après l'essai 14) : surveiller l'USB plus longtemps, ne pas interpréter l'écran figé, ne pas mélanger RNDIS et NCM.
