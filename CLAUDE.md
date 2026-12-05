# Android Pi

Recycler de vieux téléphones, branchés en permanence, en machines Linux : un serveur CLI accessible en SSH, et un écran domotique (météo, album photo). L'écran est optionnel.

Clément écrit en français et vit en France. Réponds en français.

## Comment répondre à Clément

Deux patterns d'erreur déjà commis, à ne pas refaire :

1. **Répondre au cas général au lieu de son cas.** Une réponse type, valable pour n'importe qui, au lieu de la filtrer par sa situation : en France, ses téléphones, ses contraintes, son niveau. D'où, par le passé, du contexte américain, du jargon non expliqué et des marques survolées. Avant d'envoyer, se demander ce qui, dans la réponse, ne le concerne pas, et le retirer.
2. **Déborder de la question.** Ajouter des conseils, des démarches ou des remarques non demandés : quoi demander à ses proches, l'heure qu'il est, des pistes qu'il a écartées. Répondre à la question posée, et à rien d'autre.

Autres règles :
- Donner un score de confiance (1 à 10) sur toute information incertaine, et dire comment la vérifier.
- Expliquer le jargon au premier usage (port, mainline, downstream, sysfs…). Son niveau : a souvent débloqué des Android (boot menus, recovery), découvre Linux embarqué.
- Quand il reformule ce qui a été dit, citer le passage exact avant de confirmer ou corriger.
- Ne jamais produire de .docx.

## Matériel

| Appareil | État | Notes |
|---|---|---|
| Huawei (d'avant 2023) | Au placard, modèle inconnu | Aucun code de déverrouillage. Probablement bloqué. |
| Samsung Galaxy S20 FE | Au placard, variante exacte (SM-G780F ou SM-G781B) à confirmer | Candidat principal. Aucun port postmarketOS packagé (« Not Packaged », 2026-12-02). Outillage PC : `docs/outillage-pc.md`. |
| Samsung Galaxy A20e (SM-A202F) | Disponible | Candidat suivant (2026-12-02) : non packagé mais démarre avec un noyau communautaire, `batt_slate_mode` présent. Détails dans `docs/outillage-pc.md`. |
| CMF Phone 1 (Nothing, MediaTek Dimensity 7300, nom de code `tetris`) | En réserve | Port postmarketOS pas mûr (voir docs/conclusions.md). |

Récupérer un autre téléphone auprès de ses proches serait une chance, pas un plan. Ne pas lui suggérer quoi leur demander.

## Décisions

- 2026-12-01 : postmarketOS partout où c'est possible, installé sans interface (`none` dans `pmbootstrap init`). L'interface graphique s'ajoute après l'installation avec `apk`, selon le rôle de l'appareil. Sxmo est l'option légère.
- Limite de charge : un service en boucle (OpenRC) qui coupe la charge vers 55 % et la reprend vers 45 %.

## Exigences (non négociables)

- Quitter Android complètement : OS propre et léger, sans bloatware ni télémétrie. Il ne veut plus entendre parler d'Android.
- Batterie : plafonner la charge, à 50 % si nécessaire.
- **Pas de prise connectée**, refus ferme. La limite de charge doit être logicielle.
- Il accepte un support postmarketOS moins mûr que la catégorie community, au moins pour le Samsung.
- Rien d'illégal (« aucun crackage ») : l'IA sert à guider le bricolage.

## Grille d'exploitabilité, modèles vendus en France (confiance 7)

- **Très exploitable** : vieux Snapdragon chez OnePlus, Xiaomi, Pixel 1 à 3a ou Fairphone, et Samsung de 2012 à 2016.
- **Moyennement** : Samsung de 2017 à 2022 (LineageOS mieux servi), Snapdragon récent, Motorola, Sony, Pixel 6 et plus (Tensor).
- **Peu exploitable** : MediaTek, Huawei et Honor.

Deux critères décident : le bootloader se déverrouille-t-il, et la puce est-elle supportée par Linux ?

## Connaissances techniques clés

Détail et sources dans `docs/conclusions.md`. Méthode de vérification d'un modèle dans `docs/verifier-limite-charge.md`.

- postmarketOS : distribution Linux basée sur Alpine, renommée **Nura** en septembre 2026 (postmarketos.org redirige vers nura.eco ; confiance 7-8). Installation avec `pmbootstrap` depuis un PC Linux, bootloader déverrouillé obligatoire.
- Samsung : pas de fastboot. On flashe en Download mode avec Heimdall (`pmbootstrap flasher`), ou par TWRP et `adb sideload` selon le modèle. Premier accès : USB réseau, `ssh user@172.16.42.1`, puis Wi-Fi avec `nmcli`.
- Charge, noyau Samsung downstream : `sec_battery` expose `batt_slate_mode` (1 coupe, 0 rétablit), de la génération S III à S10 (confiance 8). Noyaux de 2019 et après : `batt_full_capacity`, plafond en %. Inconvénient : pas de correctifs de sécurité, Wi-Fi ou écran parfois mal gérés.
- Charge, noyau mainline sur vieux Samsung : aucun réglage dans sysfs. Seul levier : baisser la tension de fin de charge dans le device tree (vers 3,8 V, soit 40 à 50 %), à recompiler à chaque mise à jour du noyau.
- OnePlus 6/6T et Poco F1 (puce de charge pmi8998) : le pilote mainline `qcom_smbx` permet d'écrire `status` pour couper l'entrée USB (confiance 6, à tester).
- LineageOS : contrôle de charge intégré sur les Samsung de 2019 à 2022 (A21s, A71, A52, S20…). Repli seulement, puisqu'il veut quitter Android.
- Huawei : codes de déverrouillage arrêtés en juillet 2018. Pistes légales selon la puce : PotatoNV avec point de test, téléphone ouvert (Kirin 620 à 960, confiance 7), ou service payant par USB type DC-Unlocker (certains vieux Kirin, confiance 5). Rien au-delà du Kirin 970. Ports postmarketOS pour Huawei rares.
- Retirer la batterie : déconseillé (souvent le bootloader refuse de démarrer). Une batterie déjà gonflée ne doit pas rester branchée.

## Questions ouvertes

- Modèles exacts des deux téléphones, et puce Kirin du Huawei.
- Si le Huawei est bloqué, lequel prime : le serveur ou l'écran ?

## Dépôt (public : github.com/VelocityPulse/AndroidPi)

- Structure décrite dans `README.md` : `docs/` (transverse), `services/` (services OpenRC réutilisables), `devices/<marque>-<modèle>/` (notes, pmaports, scripts, logs, screenshots), `devices/*/local/` et `tools/` jamais versionnés.
- Nouvel appareil : nouveau dossier `devices/<marque>-<modèle>/` avec la même structure de notes (`etat`, `pieges`, `methodes`, `journal`, `tendances`).
- Le dépôt est public : jamais de mot de passe, SSID, adresse MAC, IMEI, numéro de série ou clé dans un fichier versionné ou une capture. Masquer avant de committer.
- Scripts : chemins relatifs à leur emplacement, jamais de chemin absolu propre à la machine.
- Commits : pas de mention de Claude en co-auteur.

## Prochaine étape

A20e : base de connaissances complète dans `devices/samsung-a20e/` (état, pièges, méthodes, journal, leçons). La lire avant toute reprise, et la tenir à jour.

État au 2026-12-04 soir : postmarketOS démarre jusqu'au vrai système avec le **noyau de TWRP** (physwizz) et un hook USB réécrit pour le pilote composite Samsung. Le téléphone répond au ping sur 172.16.42.1 **via WSL** (usbipd attach du busid 3-6, pilote `cdc_ncm`). Windows seul ne marche pas : le pilote NCM Samsung rejette ses trames. Les correctifs sont encore dans le chroot pmbootstrap, pas dans les paquets (voir `devices/samsung-a20e/notes/etat.md`). TWRP est dans RECOVERY et sert de poste de travail (adb root). Le mot de passe de l'utilisateur du téléphone a été choisi par Clément : Claude ne doit pas le choisir.
