# Steam Haptics Studio

*[English version](README.md)*

Lecteur haptique MIDI pour **Steam Controller 2026** : parcourt un dossier de fichiers MIDI,
les joue sur les quatre actionneurs haptiques de la manette, et permet de **naviguer dans le
morceau** — ce que l'outil en ligne de commande dont il dérive ne sait pas faire.

Application de bureau native écrite en Rust avec [egui](https://github.com/emilk/egui).
Un seul binaire, pas de runtime web.

## Pourquoi

[SteamHapticsSinger](https://github.com/CrazyCritic89/SteamHapticsSinger) joue un fichier MIDI
sur les haptiques d'un Steam Controller, du début à la fin, en ligne de commande. Pas de
pause, pas de position, aucun moyen de sauter à 1:12 — ni de voir ce que contient une
bibliothèque.

Steam Haptics Studio donne les deux : une bibliothèque navigable, et un seek exact. Un clic
dans le piano roll éteint les quatre actionneurs, cherche le curseur par dichotomie dans la
liste des notes, et reprend à cet instant. Ça coûte des microsecondes, parce que le lecteur
est du Rust natif qui parle HID directement, et non un sous-processus qu'on relance.

## Lancer

Double-clic sur **`run.bat`** (il compile le binaire s'il manque). On peut aussi y
glisser-déposer un dossier ou un `.mid`. **`diagnostic.bat`** affiche la trace d'énumération
HID — à utiliser quand la manette n'est pas détectée.

Le binaire est à `target\release\steam-haptics-studio.exe`. Il est autonome : il ne dépend
que de DLL système, on peut le copier ailleurs ou lui faire un raccourci.

En ligne de commande :

```bash
cargo run                  # ouvre la dernière bibliothèque utilisée
cargo run -- <dossier>     # ouvre une bibliothèque
cargo run -- <fichier.mid> # ouvre un morceau et son dossier
cargo run -- --lang en     # force la langue pour cette exécution (en / fr)
cargo run -- --devices     # trace d'énumération HID
cargo test                 # suite de tests
```

Le dossier racine, la géométrie de la fenêtre et la langue sont mémorisés d'un lancement à
l'autre.

## Ce que ça fait

- Arbre navigable des `.mid` / `.midi` d'un dossier, récursif. Les dossiers sans aucun MIDI
  sont écartés.
- Piano roll à quatre voies, une par actionneur, avec playhead. Clic ou glisser n'importe où
  pour sauter à cet endroit.
- Zoom et défilement : la molette zoome autour du curseur, <kbd>Maj</kbd>+molette fait
  défiler, et **Suivre** recadre sur le playhead quand il sort. Un morceau long s'ouvre sur
  une fenêtre de 20 secondes, plutôt qu'écrasé sur un seul écran.
- Transport : lecture, pause, stop, boucle, fichier suivant / précédent.
- Réglages modifiables en cours de lecture : permutation rumble / trackpad, limitation à deux
  canaux, velocity vers gain, note-off avant note-on, intervalle du tick, gain par
  actionneur.
- Diagnostic par fichier : canaux ignorés et chevauchements de notes — les deux raisons
  habituelles pour qu'un MIDI non préparé sonne mal.
- Bouton **Gamme de test** : un do majeur ascendant, pour vérifier l'accord à l'oreille.
- Français et anglais, au choix depuis la barre de statut. Suit la langue du système par
  défaut.

Seuls les canaux MIDI 0 à 3 sont joués — il y a quatre actionneurs. Le reste est compté et
signalé. Un actionneur est monophonique : les notes qui se chevauchent sur un même canal sont
signalées elles aussi, un accord ne sortira pas comme un accord.

## Matériel

Steam Controller 2026 uniquement (VID `0x28DE`, PID `0x1302`, puck `0x1304`). Passer par le
puck pour atteindre la manette est normal et pris en charge.

Sans manette branchée, l'application reste entièrement utilisable : elle charge, dessine et
navigue, seul le retour haptique manque. Une nouvelle énumération est tentée à chaque
lecture, et la barre de statut propose un bouton de reconnexion.

Si la manette n'est pas trouvée, cliquer sur **Diagnostic** : il liste tous les périphériques
Valve que voit hidapi, avec leur usage page, s'ils s'ouvrent et s'ils émettent. Le critère de
l'amont est un périphérique en usage page `0xFF00` qui envoie effectivement des données.

## Compiler

Demande une chaîne Rust et, sous Windows, les MSVC Build Tools.

```bash
cargo build --release
```

## Crédits

Le protocole haptique, les tables de fréquence et le mapping canal → actionneur proviennent de
[SteamHapticsSinger](https://github.com/CrazyCritic89/SteamHapticsSinger) de CrazyCritic89,
lui-même dérivé de SteamControllerSinger de Pila, sous licence BSD 3-Clause.

Ce projet est distribué sous cette même licence — voir [`LICENSE`](LICENSE), le fichier amont
étant conservé verbatim dans [`LICENSE-UPSTREAM`](LICENSE-UPSTREAM). Aucun droit d'auteur
supplémentaire n'est revendiqué sur le code écrit ici : les seuls détenteurs sont les auteurs
de l'amont, dont la licence impose de conserver la notice.

L'arithmétique de l'amont est reproduite telle quelle, y compris le découpage
`freq % 0xFF` / `freq / 0xFF`, qui n'est pas un découpage en octets et en diverge dès
`freq >= 255`. Les tables de fréquence ont été calibrées avec ce code : le « corriger »
désaccorderait la lecture.
