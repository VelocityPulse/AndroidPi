# Méthodes de travail qui ont fait leurs preuves

## Boucle d'itération rapide via TWRP (sans Download mode)

TWRP dans RECOVERY donne un shell root par adb. Un essai prend 30 s de PC et une manip de touches.

1. Construire l'image (WSL, `pmbootstrap --as-root chroot -r -- mkinitfs`, puis `devices/samsung-a20e/scripts/make-bootimg.py` si on mélange noyau et ramdisk).
2. `adb push image /tmp/boot.img`, puis `dd if=/tmp/boot.img of=/dev/block/mmcblk0p15 bs=1048576`, en vérifiant le md5 relu.
3. `adb reboot`, puis surveiller l'USB depuis Windows (`Get-PnpDevice`, VID_04E8) pendant **au moins 3 à 4 minutes**.
4. Retour à TWRP : **Volume bas + Power** jusqu'à l'extinction, puis aussitôt **Volume haut + Power** jusqu'au logo.

Partitions eMMC : MISC p14, BOOT p15, RECOVERY p16, DTB p17, DTBO p18, SYSTEM p25, CACHE p28, USERDATA p32.

Sous Git Bash, préfixer les commandes adb ou wsl qui contiennent des chemins `/…` par `MSYS_NO_PATHCONV=1`.

## Sonde de démarrage sur la partition CACHE

`devices/samsung-a20e/scripts/apply-markers.py` modifie `init.sh` dans le chroot :
- `dbg_mark` ajoute « étape + uptime » à `/dbg.txt` et à `/dev/kmsg` ;
- `dbg_writer`, lancé juste après `mount_proc_sys_dev`, attend la partition `cache` (via `PARTNAME=cache` dans uevent), puis y recopie chaque seconde les balises, `ps`, l'état USB, `ifconfig`, le journal init et `dmesg`.

Lecture depuis TWRP : `adb shell dd if=/dev/block/mmcblk0p28 bs=4096 count=256 > dump.bin`, puis couper au premier octet nul.

La sonde meurt au `switch_root` (pmOS tue les `sh`). Après, lire les journaux du vrai système.

## Lire les journaux du vrai système

pmOS_root commence au secteur 999424 de SYSTEM (488 Mio) et fait 232 Mio.

```
adb exec-out 'dd if=/dev/block/mmcblk0p25 bs=1048576 skip=488 count=232' > root-after.img
# dans WSL :
mount -t ext4 -o loop,ro,noload root-after.img /root/rootafter
```

`/var/log/dmesg` est écrit par le service OpenRC `dmesg`.

## Tester l'initramfs pmOS dans TWRP (même noyau que le nôtre)

Extraire le cpio en tar (WSL, `cpio -idm`), `adb push`, `tar -xf` dans `/tmp/pmos`, monter proc, sys et devtmpfs, puis `chroot /tmp/pmos /bin/busybox sh -c "/bin/busybox --install -s; …"`. On peut ainsi rejouer des étapes de l'init, comme `losetup -P` et `blkid --uuid` pour les sous-partitions, sans redémarrer.

## Tester une config USB en direct dans TWRP

Lancer un script en arrière-plan avec `setsid sh script &` (`nohup` et `/system/bin/sh` n'existent pas dans TWRP). Il bascule le gadget, note tout dans `/tmp`, puis restaure `mtp,adb` au bout de 40 s. Attention : la restauration a échoué une fois. Prévoir de redémarrer TWRP.

## Isoler noyau et espace utilisateur

Mélanger les pièces avec `devices/samsung-a20e/scripts/make-bootimg.py` (`--kernel-from`, `--ramdisk-from`, `--header-from`, `--cmdline-from`) :
- notre noyau + ramdisk TWRP ;
- noyau TWRP + notre ramdisk.

C'est ce qui a prouvé que notre noyau était en cause.

## Agents

- Recherche web : Sonnet, avec un brief qui liste tout ce qui a déjà été essayé.
- Relecture indépendante : Opus, avec la chronologie complète. Il a corrigé deux biais : on observait trop peu de temps, et on interprétait mal l'écran figé.
