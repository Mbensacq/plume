# Plume

Dictée vocale **100 % locale** pour Windows, écrite en Rust. Un raccourci
clavier (ou souris) lance l'écoute ; le texte, ponctué, est **collé là où se
trouve le curseur**, dans n'importe quelle application. La reconnaissance utilise
Parakeet de NVIDIA ou, au choix, Whisper d'OpenAI (tous deux via
[whisper.cpp](https://github.com/ggml-org/whisper.cpp)), sur la carte graphique
quand c'est possible. Rien ne quitte l'ordinateur.

- Transcription **pendant** que tu parles : à l'arrêt, il ne reste que la fin à traiter.
- Un seul `plume.exe`, sans installation ; le modèle se télécharge au premier lancement.
- Réglages dans un fichier texte commenté, `plume.toml`.

> Plume 1 (Python) est archivé sur la branche
> [`archive/plume-1-python`](https://github.com/Mbensacq/plume/tree/archive/plume-1-python).

## Installation

1. Récupère `plume-windows-x64.exe` :
   - dans **Releases** quand une version y est publiée ;
   - sinon dans l'onglet **Actions** du dépôt GitHub : dernière exécution
     réussie de « CI » sur `main`, section **Artifacts** (fichier zip à
     décompresser).

   `plume-windows-x64-cpu.exe` est la variante sans carte graphique.
2. Range-le dans un dossier à toi, par exemple `C:\Plume\`, et renomme-le
   `plume.exe` si tu veux.
3. Double-clic. Windows SmartScreen peut prévenir que l'éditeur est inconnu
   (le programme n'est pas signé) : « Informations complémentaires » puis
   « Exécuter quand même ».
4. Au premier lancement, Plume télécharge le modèle (669 Mo pour
   `parakeet`). L'avancement s'affiche à l'écran ; tu peux déjà dicter,
   le texte arrivera dès que le modèle sera prêt.

Plume se lance ensuite tout seul à l'ouverture de ta session Windows. Pour
l'éviter : `lancer_au_demarrage = false` dans `plume.toml` (section
`[divers]`).

Configuration requise : Windows 10 ou 11 (64 bits). Pour la carte graphique,
un pilote à jour (NVIDIA, AMD ou Intel, via Vulkan). Si la carte graphique
n'est pas utilisable, Plume passe tout seul sur le processeur, en plus lent.

Si Windows refuse de lancer Plume en signalant que `vulkan-1.dll` est
introuvable (ordinateur sans pilote graphique : machine virtuelle, bureau à
distance…), prends la variante `plume-windows-x64-cpu.exe`.

Le modèle par défaut, `parakeet`, est rapide même sans carte graphique : mesuré
avec `plume.exe` sur 4 cœurs, environ 0,2 s de calcul par seconde de parole,
contre 1,8 s pour Whisper `large-v3-turbo`. Une dictée de 3 min 45 est prête 2 s
après l'arrêt.

## Utilisation

| Action | Effet |
|---|---|
| Appui **court** sur le raccourci | Démarre l'écoute ; un nouvel appui l'arrête |
| Appui **long** (plus de 0,35 s) | Écoute tant que le raccourci est maintenu |
| **Échap** pendant l'écoute | Annule : rien n'est écrit |
| Clic sur l'icône | Menu : copier la dernière dictée, choisir le modèle, le micro, la façon d'écrire le texte, le lancement avec Windows |

Raccourci par défaut : **Ctrl + Alt + Espace**.

Couleur de l'icône : gris = chargement, violet = prêt, rouge = écoute,
orange = transcription, rouge foncé = problème (survole-la pour le détail).
Au survol, Plume indique aussi ce qui transcrit : le nom de la carte
graphique, ou « processeur » (plus lent) si aucune carte n'est utilisable.

L'indicateur en bas de l'écran affiche « Écoute 0:12 » puis
« Transcription… ». Il ne prend jamais le focus : le texte va bien dans ta
fenêtre.

## Réglages

Le modèle, le micro, la façon d'écrire le texte et le lancement avec Windows se
choisissent dans le menu de l'icône. Le reste se règle dans un fichier texte.

Le fichier `plume.toml` est créé à côté de `plume.exe` au premier lancement,
avec une explication pour chaque ligne. Après modification : clic sur l'icône,
puis « Recharger les réglages ». Une ligne que Plume ne comprend pas (faute de
frappe, valeur impossible) est signalée et ignorée ; les autres réglages
restent pris en compte.

| Section | Ce qu'on y règle |
|---|---|
| `[raccourci]` | Touches (`"Ctrl+Alt+Espace"`, `"F13"`, `"Ctrl+Souris4"`…), mode (`auto`, `maintenir`, `basculer`), Échap |
| `[transcription]` | Modèle, langue, carte graphique, précision, **vocabulaire** (noms propres et jargon à reconnaître, environ 300 caractères au plus) |
| `[sortie]` | `coller`, `taper` ou `presse-papiers` ; espace finale ; restauration du presse-papiers |
| `[interface]` | Indicateur affiché ou non, en haut ou en bas |
| `[audio]` | Micro à utiliser (vide = micro par défaut de Windows) |
| `[divers]` | Historique des dictées, mise à jour automatique, lancement à l'ouverture de session |
| `[corrections]` | `"mot mal reconnu" = "correction"`, appliqué au texte final |

Modèles disponibles : `parakeet` (conseillé), et les modèles Whisper
`large-v3-turbo`, `large-v3` (3,1 Go), `medium`, `small`, `base`, `tiny`, ou le
chemin d'un fichier `.bin`.

| | Parakeet (par défaut) | Whisper `large-v3-turbo` |
|---|---|---|
| Vitesse sans carte graphique | 4 à 5 fois plus rapide que la parole | Presque 2 fois plus lent que la parole |
| Erreurs (13 phrases françaises lues) | 5,3 % des mots | 6,5 % des mots |
| Langue | Détectée toute seule, non réglable | Imposée par `langue` |
| `vocabulaire` | Sans effet | Pris en compte |
| `[corrections]` | Oui | Oui |

Vocabulaire ou correction ? Un mot **mal reconnu** (Whisper entend autre
chose) va dans `vocabulaire`, avec un modèle Whisper. Un mot **bien reconnu mais mal écrit** (« git
hub » au lieu de « GitHub ») va dans `[corrections]`, qui ne coûte rien en
vitesse. Ne corrige jamais un vrai mot français : il serait remplacé partout.

## Fichiers

Tous dans le dossier de `plume.exe` (ou `%LOCALAPPDATA%\Plume` si ce dossier
n'est pas modifiable).

| Fichier | Contenu |
|---|---|
| `plume.toml` | Réglages |
| `modeles\` | Modèles Whisper téléchargés |
| `historique.txt` | Toutes les dictées, horodatées (désactivable) |
| `derniere-dictee.txt` | La dictée en cours ou la dernière, écrite au fil de l'eau |
| `plume.log` | Journal : à joindre en cas de problème |

## Limites connues

- **Fenêtres lancées en administrateur** : Windows interdit à un programme
  normal d'y envoyer des touches. Le raccourci et le collage n'y fonctionnent
  que si Plume est lui aussi lancé en administrateur.
- **Jeux** : certains jeux refusent Ctrl+V dans leur chat ; passe alors
  `[sortie] mode = "taper"`. En plein écran exclusif, l'indicateur peut ne pas
  être visible (l'icône change quand même de couleur).
- **Presse-papiers** : après un collage, Plume remet le texte, l'image ou les
  fichiers qui s'y trouvaient. Les formats enrichis (texte mis en forme) ne
  sont restaurés qu'en texte simple. Les dictées apparaissent dans
  l'historique du presse-papiers de Windows (`Win + V`).
- **Langue avec Parakeet** : il la détecte seul. Sur un très mauvais son, il peut
  exceptionnellement écrire un passage en anglais ou en majuscules ; un mot isolé
  très court (« et », « le ») peut ne rien donner. Whisper n'a pas ces défauts.
- **Téléphone** : pas encore. Le cœur (`src/` hors `app/`) ne dépend pas de
  Windows pour pouvoir servir plus tard à une version Android.

## Différences avec Plume 1

| | Plume 1 (Python) | Plume (Rust) |
|---|---|---|
| Longues dictées | Tout est transcrit à l'arrêt : l'attente grandit avec la durée | Transcription **pendant** que tu parles, découpée aux pauses |
| Phrases en boucle, texte inventé | Contexte Whisper qui se propage, silences envoyés au modèle | Contexte maîtrisé, silences et bruits de clavier écartés, boucles supprimées |
| Installation | Python, environnement virtuel, ~1,5 Go de paquets, WSL | Un seul `plume.exe` |
| Interface | Fenêtre avec thèmes | Icône près de l'horloge + petit indicateur pendant l'écoute |
| Déclenchement | Appui pour démarrer, appui pour arrêter | **Appui court** = démarrer/arrêter, **appui long** = parler en maintenant |
| Sortie | Frappe caractère par caractère | **Collage** instantané (frappe toujours possible) |
| Réglages | Fenêtre | Fichier texte commenté `plume.toml` |
| Longues dictées interrompues | Un plantage perd tout | Le texte est écrit sur le disque morceau par morceau |

Le mode IA (Ollama), les thèmes, le mode « en direct » et le mélange de
plusieurs sources n'ont pas été repris.

## Développement

| Document | Contenu |
|---|---|
| [`docs/developpement.md`](docs/developpement.md) | Installer l'environnement (WSL Ubuntu), compiler, tester, obtenir un `plume.exe`, branches, publier une version |
| [`docs/architecture.md`](docs/architecture.md) | Comment Plume fonctionne, module par module, et où modifier quoi |

Démarrage rapide sous WSL Ubuntu (prérequis détaillés dans
[`docs/developpement.md`](docs/developpement.md)) :

```bash
git clone --recurse-submodules https://github.com/Mbensacq/plume.git ~/plume && cd ~/plume
cargo test --release
cargo run --release -- --transcrire tests/data/librivox-fr-12s.wav --modele tiny
```

## Licence

Plume est distribué sous licence [MIT](LICENSE). Il s'appuie sur
[whisper.cpp](https://github.com/ggml-org/whisper.cpp) et sur les modèles
Whisper d'OpenAI, publiés eux aussi sous licence MIT, ainsi que sur le modèle
[Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) de
NVIDIA, sous licence [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/deed.fr).
