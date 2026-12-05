# Pièges rencontrés sur l'A20e

Format : symptôme → cause → parade. Confiance entre parenthèses quand la cause n'est pas prouvée.

## Flash et Download mode

- **Heimdall dans WSL (usbipd) : timeouts en Download mode.** → Le Download mode ne supporte pas bien le relais USB/IP. → Heimdall compilé pour Windows (`tools/heimdall.exe`, non versionné) + pilote WinUSB via Zadig sur « Gadget Serial » 04E8:685D.
- **Noms de partitions.** → Le PIT de l'A20e les écrit en MAJUSCULES : BOOT, RECOVERY, SYSTEM, VBMETA, DTB, DTBO, CACHE, USERDATA. → Les utiliser tels quels avec Heimdall.
- **Heimdall refuse un fichier « trop gros » alors qu'il tient.** → Contrôle de taille erroné de Heimdall. → `--skip-size-check`.
- **Transfert brut de SYSTEM qui échoue en fin de session.** → Le bootloader veut une image sparse. → `img2simg`, `deviceinfo_flash_sparse="true"`.
- **« SYSTEM: error validating footer ».** → AVB actif. → Flasher VBMETA avec une image AVB flags=2 (`devices/samsung-a20e/scripts/make-vbmeta-disabled.py`).
- **Écran turquoise « An error has occurred while updating ».** → Session Heimdall mal terminée. → Refaire un petit flash propre (BOOT seul).
- **« Failed to send handshake ».** → Un `adb` lancé en arrière-plan gêne, et une poignée de main ratée bloque les suivantes. → `adb kill-server`, puis relancer le Download mode (rebrancher ne suffit pas).
- **Le flash sparse de SYSTEM corrompt l'image** : le premier Mo de SYSTEM (la GPT) et le premier Mo de la partition pmOS_root étaient à zéro, le reste identique. (Cause exacte inconnue, confiance 6 que ce soit le traitement sparse du bootloader.) → **Écrire SYSTEM depuis TWRP** (`adb push` de l'image brute puis `dd`), et vérifier le md5.

## Démarrage

- **Boucle de redémarrage juste après l'avertissement « bootloader unlocked ».** → Le DTB Samsung passe `skip_initramfs` sur la ligne de commande (démarrage Android system-as-root) : le noyau ignore l'initramfs, tente de monter SYSTEM et panique. → Neutraliser `skip_initramfs` dans `init/initramfs.c` (déjà fait dans le commit pmOS de faveoled), ou renommer la chaîne dans un binaire.
- **Écran figé sur l'avertissement « not running Samsung official software ».** → Ne prouve pas que le téléphone est bloqué : le noyau garde l'image du bootloader jusqu'à ce que l'espace utilisateur ouvre le framebuffer, ce qui arrive tard. → Juger sur l'USB et les journaux, et attendre au moins 3 à 4 minutes.
- **Notre noyau (faveoled a20e-pmos, gcc6) ne lance presque jamais `/init`**, que l'initramfs soit le nôtre ou celui de TWRP. Le noyau de TWRP (physwizz) démarre à tous les coups. (Cause inconnue.) → Utiliser le noyau physwizz.
- **BOOT ou RECOVERY : même comportement.** La partition n'est pas en cause.
- **Le bootloader ignore les adresses de chargement de l'en-tête.** La version d'en-tête (v0 ou v1) n'a pas d'importance non plus.
- **BOOT fait 36 Mio.** Le noyau physwizz (30 Mo) plus l'initramfs pmOS en gzip ne tient pas. → Recompresser l'initramfs en xz (5,7 Mo) : le noyau physwizz a `CONFIG_RD_XZ`.
- **zstd.** Le noyau 4.4 ne sait pas décompresser l'initramfs zstd, le défaut de mkinitfs depuis octobre 2026. → `deviceinfo_initfs_compression="gzip"`.
- **TWRP se relance tout seul au démarrage.** → Un `adb reboot recovery` a laissé « boot-recovery » dans MISC (p14), et une image non-TWRP dans RECOVERY ne l'efface pas. → Démarrer TWRP une fois, il efface la consigne.
- **Appuyer sur Volume haut pendant que pmOS démarre** le fait passer en shell de débogage (`check_keys`), avec un disque de journaux USB.

## USB réseau

- **`Couldn't write UDC` (-22) et `bind fails: -19`.** → Le pilote composite Samsung (`CONFIG_USB_ANDROID_SAMSUNG_COMPOSITE`) ne lie que les fonctions choisies dans `/sys/class/android_usb/android0/functions`. Il faut ce choix **avant** d'écrire l'UDC. Le code générique de pmOS écrit l'UDC d'abord, échoue, et laisse le gadget dans un état irrécupérable. → Désactiver `setup_usb_network` générique et construire le gadget dans le hook, dans l'ordre de TWRP : lier `ncm.usb0` dans `c.1`, `echo ncm > android0/functions`, écrire l'UDC, puis `echo 1 > android0/enable`.
- **Noms de fonctions Samsung** : `ncm` (et non `cdc_network`), `rndis`, `acm`, `adb`/`mtp` (ffs). Ce sont eux qu'il faut écrire dans `android0/functions`.
- **Windows : RNDIS en erreur (code 10).** NCM est reconnu, mais **le pilote NCM Samsung rejette les trames de Windows** (`usb:ncm_unwrap_ntb Dropped`) : pas d'ARP, pas de ping. → Passer par Linux (WSL + usbipd, `cdc_ncm`). À confirmer.
- **Le noyau de WSL n'a pas `rndis_host`.** RNDIS n'est donc pas utilisable dans WSL.
- **Windows ne reçoit pas d'adresse par DHCP** (adresse APIPA 169.254.x). → Adresse fixe 172.16.42.2/24 sur la carte, en admin.

## Wi-Fi (puce Samsung SCSC, pilote wlbt)

- **Aucun outil Wi-Fi avec l'interface `none`** : ni nmcli, ni wpa_supplicant, ni iw. Le téléphone n'a pas Internet pour les installer. → `apk fetch -R` dans le chroot rootfs de pmbootstrap (WSL), `scp`, puis `apk add --no-network *.apk` sur le téléphone. Paquets : networkmanager, -cli, -wifi, -openrc, wpa_supplicant(-openrc), iw, **dbus + dbus-openrc** (sinon « networkmanager needs service(s) dbus »).
- **`fw_init() failed (-2)`, « WLBT fw base dir is not found », « /vendor not mounted yet ».** → Le pilote du noyau physwizz cherche le firmware `mx140.bin` dans `/vendor/etc/wifi` (partition VENDOR d'Android, toujours présente). → Monter VENDOR en lecture seule sur `/vendor` (fstab).
- **Adresse MAC** lue dans `/efs/wifi/.mac.info`. → Monter la partition EFS en lecture seule sur `/efs` (fstab). Ne jamais l'écrire : elle contient l'IMEI et les calibrations.
- **`ping` refusé pour l'utilisateur** (« can't create raw socket ») : normal, il faut root.
- **L'IP change à chaque démarrage** (192.168.1.78, puis .115). Le pilote charge bien la vraie MAC (`xx:xx:xx:xx:xx:xx`, masquée ici), mais NetworkManager la remplace par une MAC aléatoire (`0e:…`, bit « locale »). La Freebox voit donc un nouvel appareil. → `/etc/NetworkManager/conf.d/00-fixed-mac.conf` (`wifi.cloned-mac-address=permanent`, `wifi.scan-rand-mac-address=no`) et `nmcli connection modify … 802-11-wireless.cloned-mac-address permanent`. Pour trouver le téléphone perdu : balayage ping du /24, puis test du port 22 sur les machines inconnues de l'ARP.
- **`socket() failed: Permission denied` pour un service non root** (avahi). Le noyau Samsung a `CONFIG_ANDROID_PARANOID_NETWORK` : seuls root et le groupe **GID 3003** (`inet` d'Android) peuvent ouvrir une socket. → Groupe `aid_inet:x:3003:` créé, avec le compte du service comme membre (`addgroup avahi aid_inet` de busybox n'a pas ajouté le membre ; j'ai édité `/etc/group` directement). À faire pour tout futur démon qui abandonne root.

## Accès et écran

- **L'écran garde l'avertissement du bootloader indéfiniment** (pas de console graphique). → `echo 0 > /sys/class/backlight/panel/brightness` et `echo 1 > /sys/class/graphics/fb0/blank`, au démarrage via `/etc/local.d/screen-off.start` (service `local`).
- **Root** : `sudo` (pas doas). En SSH non interactif : `sudo -S -p ''` avec le mot de passe sur l'entrée standard.
- **DNS de WSL cassé** (« Temporary failure resolving ») : `/etc/resolv.conf` → `nameserver 1.1.1.1`, à refaire après un redémarrage de WSL.

## Écran (decon, framebuffer)

- **Écrire dans `/dev/fb0` ne change rien à l'écran.** → Le pilote decon de Samsung ne pousse l'image vers la dalle que sur `FBIOPAN_DISPLAY`. → Service `fb-refresh` (`services/fb-refresh/`) qui fait un pan toutes les 50 ms quand l'écran n'est pas mis en veille. Format des pixels : 32 bits, octets R, G, B, A (`0000ffff` donne du bleu).
- **Pas de DRM ni de GPU utilisable** : ni Phosh, ni Plasma, ni Sxmo/sway (Wayland). Seul X11 avec `xf86-video-fbdev` peut fonctionner : Sxmo « de-dwm ».
- **`echo 0 > /sys/class/graphics/fb0/blank`** rallume la dalle (journal `hx83102d_init`), mais l'écran reste noir tant qu'on ne fait pas de pan.

## Interface graphique (Sxmo X11)

- **tinydm s'arrête aussitôt** : son `autologin` ouvre un TTY, « open tty failed: No such device or address ». Ce noyau n'a pas de console VT utilisable. → Lancer la session sans autologin : `su -l user -c tinydm-run-session` (il reste à en faire un service au démarrage).
- **« Only console users are allowed to run the X server »** (Xorg.wrap). → `/etc/X11/Xwrapper.config` : `allowed_users=anybody`, `needs_root_rights=yes`.
- **Xorg fbdev** : `/etc/X11/xorg.conf.d/10-fbdev.conf` (Driver fbdev, `/dev/fb0`, ShadowFB). L'affichage n'apparaît que grâce au service `fb-refresh`.
- **Sxmo affiche** fond d'écran et barre (22:28). « No deviceprofile found samsung,armv8 » : il manque un profil d'appareil Sxmo (boutons, rotation, tactile).
- **Sxmo est volontairement minimaliste** (menus par les boutons de volume, gestes). Phosh et Plasma sont impossibles sans GPU ni DRM.

## Écran d'état maison

- **Load average inutilisable** : environ 20 au repos, à cause des threads noyau Samsung en état D. → Mesurer l'utilisation CPU par différence sur `/proc/stat`.
- **Capteurs** : `/sys/class/thermal/thermal_zone*` (types BIG, LITTLE, G3D, ac, battery), `/proc/net/wireless` (qualité sur 70), `battery/current_now` en mA et `voltage_now` en µV.
- **Entrées** : `gpio_keys` (marche/arrêt = 116, volume) et `sec_touchscreen`. Ignorer les relâchements de touche et les EV_SYN, sinon l'écran se rallume juste après l'appui qui l'éteint. elogind a déjà `HandlePowerKey=ignore`.
- **`pkill -f motif` en SSH avec sudo** tue aussi sa propre commande si elle contient le motif. Passer par un fichier PID (`/run/status-screen.pid`).

- **Page « Processus » (style htop)** : glisser horizontalement, ou volume haut/bas, pour changer de page. Le geste est lu sur `sec_touchscreen` (ABS_MT_POSITION_X, fin du contact = TRACKING_ID -1 ou BTN_TOUCH 0), avec une échelle tirée de `EVIOCGABS`.
- **Processus fantômes après le débogage** : la sonde initramfs (`busybox ash /init`, pas le PID 1) survit au switch_root et écrit sur CACHE chaque seconde (75 % CPU), et un `dd` vers `/dev/fb0` lancé sans pan tournait à 140 % CPU. → Toujours retirer les sondes des images de démarrage définitives. Écrire dans fb0 avec `dd` est à proscrire : passer par mmap et pan.

- **Appui court contre appui long** : agir à l'appui (value 1) empêche tout appui long, car l'écran s'éteindrait avant que le menu apparaisse. → Noter l'heure de l'appui, ouvrir le menu quand 2,5 s sont écoulées pendant que le bouton est tenu, et ne traiter l'appui court qu'au relâchement (value 0). Ignorer l'autorépétition (value 2).

## Stockage

- **USERDATA (p32, 23,8 Go)** formaté en ext4 pour /home. `mkfs.ext4 -O ^orphan_file` : le noyau 4.4 refuse la fonction orphan_file.

## Paquets

- **Système de fichiers racine pas agrandi** : la partition pmOS_root a bien été étendue à 3,6 Go dans SYSTEM au premier démarrage, mais pas l'ext4 (218 Mo, plein à 97 % après Python). → `apk add e2fsprogs-extra` puis `resize2fs /dev/loop0p2`, à chaud.
- **« UNTRUSTED signature » sur les paquets pmOS copiés à la main** : le miroir Nura signe chaque paquet avec des clés `pmos@local-…` absentes du trousseau. C'est l'index APKINDEX signé qui fait foi. → Ne pas copier des .apk : donner Internet au téléphone (Wi-Fi) et faire `apk update && apk add` normalement. Ne pas utiliser `--allow-untrusted`.
- **`apk fetch` dans le chroot pmbootstrap** reprend les .apk du cache partagé. Pratique pour les paquets Alpine, mais ils ne passent pas la vérification de signature une fois isolés de leur index.

## Journaux et diagnostic

- **pstore ne contient jamais le journal du noyau.** La zone ramoops du DT ne fait que 32 Ko, pmsg seulement. `/proc/last_kmsg` est absent dans TWRP, et `sec_debug_save_last_kmsg` répond « no data » au niveau de debug « low ». → Ne pas compter dessus.
- **Un reset forcé (Volume bas + Power) n'efface pas toute la RAM** (pmsg survit), mais ne garde pas non plus de journal noyau.
- **Balises écrites trop tôt** : avant que l'eMMC soit énumérée, `/sys/class/block/mmcblk0p*` n'existe pas. → Noter dans un fichier en RAM, et laisser un processus en arrière-plan recopier vers CACHE quand la partition apparaît.
- **TWRP mount refuse `-o loop,offset`** sur une partition. → Récupérer la région avec `adb exec-out dd …` et la monter dans WSL (`-o loop,ro,noload`).
- **`sh -n` d'Ubuntu (dash) rejette `init_functions.sh`** (`exec > >(…)`). C'est normal : le script vise l'ash de busybox.
