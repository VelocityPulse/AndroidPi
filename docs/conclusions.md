# Conclusions des échanges (1er décembre 2026)

Résumé de la conversation du projet « Android Pi » et des deux recherches menées. Les scores de confiance sont ceux donnés au moment de la recherche.

## 1. Pourquoi quitter Android

- Un Android Samsung ou Huawei d'origine, avec services Google et surcouche du fabricant, ne sera jamais propre : même en retirant des applis par `adb`, une partie reste et se connecte à leurs serveurs. Clément a eu raison sur ce point.
- LineageOS sans services Google est un entre-deux propre, mais reste Android. Clément veut quitter Android, donc c'est un repli, pas le plan.
- Le vrai gain d'un Linux natif : de vrais services (OpenRC), pas d'appli tuée en arrière-plan, pas de télémétrie.

## 2. postmarketOS (Nura), concrètement

- Distribution Linux basée sur Alpine, installée à la place d'Android. SSH, `apk`, services, interface graphique seulement si on la veut.
- Renommée **Nura** en septembre 2026 (postmarketos.org redirige vers nura.eco ; confiance 8, annonce non lue).
- Deux familles de noyau :
  - **mainline** : noyau Linux officiel, propre et à jour. Wi-Fi, écran et charge marchent souvent, pas toujours.
  - **downstream** : vieux noyau Android du constructeur. Démarre, mais GPU et parfois Wi-Fi manquent.
- Catégories d'appareils : main (très peu, fiables), community (utilisable, bénévoles), testing (aucune garantie), downstream, archived. Pour un serveur SSH sans écran, testing suffit souvent (il faut juste Wi-Fi et SSH).
- **Port** = adaptation de l'OS à un modèle précis (description du matériel + noyau). Un port « expérimental » démarre mais certaines pièces ne sont pas branchées.
- Pourquoi si peu de ports utilisables : pas de documentation des puces (surtout MediaTek), pilotes fermés liés au noyau Android, code des fabricants jamais intégré au noyau officiel, travail bénévole. Le progrès se fait au niveau de la puce : tous les modèles d'une puce bien supportée en profitent. Pour juger un port : date de dernière mise à jour et nombre de contributeurs.
- OS et interface sont séparés : Phosh, Sxmo ou rien ne sont que des paquets, ajoutables ou retirables avec `apk` sans réinstaller. Phosh au repos prend quelques centaines de Mo de RAM (confiance 5), soit un quart ou un tiers d'un vieux téléphone à 1-2 Go. Sur le serveur, une interface coûte RAM et chaleur, et la chaleur abîme la batterie.

## 3. Installation sur Samsung (confiance 7)

1. Options développeur, puis « Déverrouillage OEM » si l'option existe (souvent absente avant 2016). Download mode : Volume bas + Home/Bixby + Power.
2. Sur un PC Linux : `pmbootstrap init` (modèle, interface `none`, SSH activé), puis `pmbootstrap install`.
3. `pmbootstrap flasher flash_rootfs`, puis `flash_kernel` (Heimdall, équivalent libre d'Odin). Certains modèles passent plutôt par TWRP et `adb sideload` : la page wiki du modèle le dit.
4. Brancher en USB : le téléphone apparaît comme carte réseau, `ssh user@172.16.42.1`. Configurer le Wi-Fi avec `nmcli`.

Le bootloader Samsung reste en place (il démarre le noyau). Tout le reste, Android compris, disparaît.

## 4. Le risque de charge

- Le gonflement des batteries branchées en continu pendant des années est bien documenté (témoignages concordants, dont 3 batteries sur 3 gonflées).
- Aucun réglage universel : tout dépend du pilote du modèle.
- **Prise connectée : refusée par Clément.** La limite doit être logicielle.
- Constat contre-intuitif : sur vieux Samsung, le **noyau downstream** est mieux armé que le mainline.
  - downstream (`sec_battery`) : `batt_slate_mode` coupe/rétablit la charge, génération S III à S10 (confiance 8). `batt_full_capacity` (plafond en %) sur noyaux 2019+. `store_mode` plafonne vers 60-70 % mais ne se désactive qu'au redémarrage.
  - mainline (rt5033, max77693, max14577, max8997…) : aucun interrupteur ni seuil. Seul levier : tension de fin de charge dans le device tree (3,8 V ≈ 40-50 %), recompilation à chaque mise à jour, et le chargeur se bloque si la batterie est déjà au-dessus.
- Samsung les mieux portés en mainline : Galaxy A3/A5/E7 2015, S4 mini VE, S III, Tab 2/Tab A, en community d'après une liste de 2024 (confiance 7).
- Plan retenu : service en boucle, coupure à 55 %, reprise à 45 %. Une boucle plutôt qu'une écriture unique, car le réglage se perd au redémarrage et peut être remis à zéro au rebranchement.
- Retirer la batterie : déconseillé (bootloader qui refuse de démarrer, thermistance à bricoler). Une batterie déjà gonflée ne doit pas rester branchée.

## 5. Huawei

- Codes de déverrouillage arrêtés par Huawei en juillet 2018. Clément n'en a pas.
- Sans ouvrir le téléphone : service payant par USB (DC-Unlocker) sur certains vieux Kirin, parfois après rétrogradation du firmware (confiance 5).
- En ouvrant le téléphone : **PotatoNV**, outil libre, exploite un mode de secours des Kirin via un point de test sur la carte mère, Kirin 620 à 960 (confiance 7). Dos souvent collé : sèche-cheveux et médiator.
- Kirin 970 et plus : aucune voie connue.
- Même déverrouillé, très peu de ports postmarketOS. L'IA peut aider à identifier la puce, trouver le point de test, guider en direct, écrire un port et le service de charge. Le tournevis reste à Clément.

## 6. CMF Phone 1 (réserve)

- Port postmarketOS non officiel en testing, noyau 6.18 patché. Tests du 12 septembre 2026 : SSH par USB et tactile OK, Wi-Fi ne s'associe pas, rendu logiciel sans GPU, batterie lue mais aucune limite de charge. Pas mûr.
- Projet perso en mainline Linux 7.2, un seul appareil, non recoupé (confiance 4).
- Aucun port Ubuntu Touch (celui qui existe vise le Nothing Phone 1).

## 7. Marques (modèles vendus en France)

- **Pixel** : le plus simple à déverrouiller. Pixel 1 à 3a (Snapdragon) : ports corrects, 3a le mieux suivi. Pixel 6 et plus (Tensor) : support Linux faible. Meilleur pour le déverrouillage, pas pour le support.
- **Samsung** : modèles européens déverrouillables. 2012-2016 : zone la plus riche en ports. 2017-2022 : surtout expérimental, LineageOS mieux servi. Atout : le noyau d'origine a un interrupteur de charge.
- **Xiaomi** : déverrouillage officiel via Mi Unlock, avec délai imposé ; durci depuis HyperOS (2023-2024). Seuls les Snapdragon valent le coup (Poco F1 le meilleur, Redmi Note 4, Redmi 2, Mi A1/A2). Redmi MediaTek à éviter (confiance 6).
- **OnePlus 6/6T, Poco F1** : référence du mainline, et interrupteur de charge mainline via `qcom_smbx` (confiance 6, à tester).
- **Nothing** : bootloader officiellement déverrouillable, mais CMF en MediaTek. Nothing Phone (1) en Qualcomm, port expérimental.

## Sources

- Catégories d'appareils : https://docs.postmarketos.org/pmaports/main/packaging/device-categorization.html
- Hackaday, limiter la tension : https://hackaday.com/2026/02/01/limiting-battery-risk-on-repurposed-smartphones-with-postmarketos/
- Procédure bryansplace : https://github.com/bryansplace/PostmarketOS-limit-battery-voltage
- chargecap : https://github.com/fanzu8/chargecap
- Fil HN serveur maison : https://news.ycombinator.com/item?id=42340065
- Huawei arrête les codes : https://www.gsmarena.com/huaweis_bootloader_unlock_service_is_being_shut_down-news-31268.php
- Blog Nura : https://nura.eco/blog/2026/02/26/pmOS-update-2026-02/
- Port pmOS CMF Phone 1 : https://github.com/xxxvik-xakerxxx/nothing-tetris-pmaports
- cmf-mainline : https://github.com/rajmahavir/cmf-mainline
- Code noyau : torvalds/linux `drivers/power/supply` ; LineageOS `android_kernel_samsung_*` (sec_battery) ; LineageOS `android_device_samsung_a21s-common`
