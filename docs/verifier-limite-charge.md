# Vérifier la limite de charge logicielle d'un modèle (recherche du 2026-12-01)

## Ce qui existe
- **Noyau mainline** (sous Nura/postmarketOS) : sur les vieux Samsung (rt5033, max77693, max14577, max8997…), aucun interrupteur ni seuil en %. Il y a un seul levier : baisser la tension de fin de charge dans le device tree (par exemple 3,8 V, ce qui donne environ 40 à 50 %).
  - Il faut recompiler le .dtb.
  - Une mise à jour du noyau efface la modification.
  - Le chargeur se bloque si la batterie est déjà au-dessus de la nouvelle tension.
- **Noyau Samsung downstream** (sec_battery) :
  - `batt_slate_mode` (1 coupe, 0 rétablit) est en écriture pour root sur presque toutes les générations. C'est l'interrupteur que LineageOS utilise lui-même.
  - `batt_full_capacity` donne un plafond en %, mais seulement sur les noyaux d'environ 2019 et après.
  - `store_mode` plafonne la charge vers 60 à 70 %, mais ne se désactive qu'au redémarrage.
- **LineageOS « Charging control »** sur Samsung : a21s, a71, gta4l, gts4lv, sm7125, sm7325, sm6150, universal9830… (modèles de 2019 à 2022).
- **One UI stock** : « Protéger la batterie » (85 %) à partir de One UI 4 environ, avec Adaptatif et Maximum à 80 % depuis One UI 6.1.

## Méthode, une fois la référence connue
1. Trouver le nom de code sur le wiki (wiki.postmarketos.org/wiki/Devices), puis noter la catégorie et l'état de la ligne Battery/Charging.
2. Regarder le noyau du port dans pmaports (`device/*/linux-*`) : mainline ou downstream ?
3. En mainline : repérer le chargeur dans le .dts du modèle, puis vérifier `property_is_writeable` dans `drivers/power/supply/<pilote>.c`.
4. Sur l'appareil : lancer `ls -l /sys/class/power_supply/*/`. Les fichiers `-rw-` sont les candidats : `status`, `input_current_limit`, `charge_control_*`, `batt_slate_mode`, `batt_full_capacity`.
5. Écrire une valeur en root. Surveiller `status` et `current_now` pendant 5 minutes, puis vérifier que la charge reprend.
6. Si rien n'est modifiable : baisser la tension de fin de charge dans le device tree.
7. Côté LineageOS : chercher `charging_control` dans `android_device_samsung_<plateforme>`.

## Service
Un service OpenRC en boucle, qui lit `capacity` et bascule l'interrupteur avec une hystérésis (par exemple coupure à 55 %, reprise à 45 %). Une boucle plutôt qu'une écriture unique, car le réglage se perd au redémarrage et peut être remis à zéro au rebranchement.

Sources principales : torvalds/linux drivers/power/supply ; github.com/bryansplace/PostmarketOS-limit-battery-voltage ; github.com/fanzu8/chargecap ; LineageOS android_kernel_samsung_* (sec_battery) ; LineageOS android_device_samsung_a21s-common.
