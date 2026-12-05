# Leçons générales (au-delà de l'A20e)

1. **Avoir un poste de travail sur le téléphone avant tout.** Sans TWRP, chaque essai coûtait un passage en Download mode et ne donnait aucun journal. Avec TWRP et adb : écriture des partitions en 30 s, lecture des journaux, tests dans un chroot.
2. **Ne jamais déboguer à l'aveugle plus de deux essais.** Les six premiers essais n'avaient aucun retour, et ont coûté le plus de temps. Mettre une sonde (balises vers une partition libre) dès le premier échec.
3. **Changer une seule pièce à la fois, et croiser.** Les images hybrides (noyau A + ramdisk B) ont tranché en deux essais ce que les variantes de config n'avaient pas tranché en six.
4. **Prendre le noyau connu pour démarrer** (celui de TWRP ou d'une ROM) comme référence. Un noyau « communautaire » marqué « booting: yes » sur le wiki n'est pas une garantie : sur l'A20e, la page dit « flashing: N », et personne n'a documenté sa méthode.
5. **Vérifier ce qui est réellement écrit** sur la partition (md5 relu), surtout après un flash sparse. Préférer `dd` depuis la recovery.
6. **Les noyaux Samsung ont leurs propres pilotes** (gadget USB composite, sec_debug, decon). Le code générique de pmOS suppose un comportement mainline. Lire le code du pilote plutôt que deviner.
7. **Un écran figé ou noir n'est pas un diagnostic.** Juger sur l'USB, les journaux, et attendre assez longtemps (le premier démarrage pmOS peut prendre plusieurs minutes).
8. **Windows est un mauvais hôte pour l'USB réseau des gadgets Samsung** : RNDIS en erreur, NCM rejeté. Prévoir Linux (WSL + usbipd).
9. **La branche edge de pmOS change vite** (zstd par défaut, `--direct-io`). Ces changements cassent les vieux noyaux 4.4 downstream. Lire les annonces de nura.eco avant de reconstruire.
