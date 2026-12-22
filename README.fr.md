<p align="center"><img src="crates/finestra/risorse/icona.svg" width="128" alt=""></p>

# Jarvis CCode (Jarvis Coordinated Code)

[Italiano](README.md) · [English](README.en.md) · [Español](README.es.md) · **Français** · [Deutsch](README.de.md)

**Jarvis CCode** est une régie pour agents de programmation (**Claude Code**, **Codex** et **Goose**) : il garde des dizaines de sessions ouvertes dans une seule fenêtre, comme une mosaïque de vrais terminaux, et les confie à un **coordinateur**. Le coordinateur est lui-même un agent, Claude Code ou Codex au choix : il les suit toutes, comprend laquelle est bloquée et pourquoi, et la relance. Il ne vous reste que les décisions qui comptent.

Écrite entièrement en **Rust** (GPUI pour la fenêtre, alacritty_terminal pour les terminaux) : légère, rapide, sans Electron. Chaque session peut être Claude Code, Codex ou Goose, avec ton abonnement, un modèle sur le Mac ou un serveur d'entreprise : pour le coordinateur elles sont toutes pareilles, avec les mêmes alertes et la même messagerie entre instances.

<p align="center"><img src="docs/immagini/mosaico.gif" width="900" alt="Douze sessions Claude Code dans la mosaïque de Jarvis CCode : elles travaillent, attendent un prompt, ouvrent un aperçu du navigateur et une maquette ; le coordinateur ouvre de nouvelles sessions, propose des prompts et range les sessions inactives dans la pile ; une session demande une autorisation"></p>

### Le coordinateur

- **Claude Code ou Codex**, à changer d'un clic (⇄) dans sa barre. Il utilise votre abonnement, sans clé d'API, et démarre avec la voix native du programme choisi.
- **Suit toutes les sessions** : pour chacune il tient une fiche avec la tâche, l'activité, un conseil et des étiquettes, affichée sur la tuile.
- **Est prévenu tout seul** quand une session pose une question, s'arrête sur une erreur ou termine un tour avec des problèmes. Les fins de tour sans histoire arrivent groupées dans un récapitulatif, pour ne pas l'interrompre sans cesse.
- **Relance les sessions arrêtées** : il propose le bon prompt dans la session, qui part quand vous appuyez sur « Invia ».
- **Ouvre et ferme** : il ouvre une session sur un autre projet quand il le faut (en cas de doute, il vous demande), range les sessions inactives dans la pile puis en veille, et les reprend dans la même conversation.
- **Fait relire le travail** par d'autres modèles : revues adverses avec Codex ou GLM sur les changements délicats, revues de sécurité périodiques, contrôle de l'usage des outils et des skills. Les relecteurs travaillent dans un bac à sable sans accès aux identifiants.
- **N'approuve jamais une autorisation** : par conception, aucune session ni aucun coordinateur ne le peut. C'est toujours vous qui décidez.

### Agents, modèles locaux et serveurs d'entreprise

Chaque session démarre avec le programme et le modèle que tu choisis dans **Jarvis CCode → Nuova sessione con…** (l'app est en italien) (⇧⌘N). L'★ choisit celui de ⌘N.

- **Claude Code** avec ton compte Anthropic.
- **Codex** avec ton compte ChatGPT : les mêmes hooks que Claude Code, donc les mêmes alertes, les permissions décidées par toi sur la tuile, les questions entre sessions et la conversation reprise après la mise en veille.
- **Goose** (Block, open source, en Rust) : avec le fournisseur de sa configuration ou ton abonnement Claude. C'est le choix pour les modèles que Claude Code et Codex n'utilisent pas : Ollama, serveurs compatibles OpenAI ou Anthropic. Il confirme les actions risquées dans son propre terminal.
- **IA locale sur le Mac** avec [Unsloth Studio](https://unsloth.ai) : le panneau liste les modèles téléchargés, les chargés en premier. Jarvis CCode charge le modèle optimisé (cache KV 8 bits, un slot par session, vision coupée, prompt système réduit : dans les essais le premier prompt passe de 36 620 à 18 592 tokens et les tours suivants ne relisent que le nouveau) et configure Claude Code pour cette seule session, sans toucher à la configuration globale.
- **IA d'entreprise sur un serveur** : tu donnes au coordinateur l'adresse, le modèle et la clé éventuelle, il enregistre le profil (pour Claude Code ou Goose) avec un fichier de réglages utilisable aussi ailleurs. Les clés restent dans des fichiers lisibles par toi seul.

Avec un modèle local ou d'entreprise **la session écrit le code et le coordinateur le vérifie** : il propose la session avec une première tâche petite et vérifiable, qui ne démarre qu'avec ton accord, reçoit aussitôt chaque fin de tour, contrôle le travail et donne la directive suivante.

### La mosaïque

- **De vrais terminaux**, jusqu'à 30 sessions à la fois : vous y écrivez directement, et la tuile où vous écrivez ne bouge pas.
- **Ce qui a besoin de vous passe devant** : autorisations et questions se soulèvent avec leurs boutons de réponse ; chaque tuile montre son état (travaille, attend un prompt, demande une autorisation), les sous-agents actifs et ceux qui sont bloqués.
- **Des sessions toujours vivantes** : un processus séparé, le gardien, les garde même si vous fermez la fenêtre. Les sessions inactives quittent la mosaïque, vont dans la pile puis en veille pour libérer de la mémoire.
- **Les projets à portée de main** : ⌘K cherche parmi projets et sessions ; chaque projet peut se décrire dans un fichier `REGIA.md`, et une session peut demander d'ouvrir un autre projet quand le travail l'exige.
- **Un texte qui s'adapte** au nombre de tuiles et à la fenêtre, avec un facteur réglable.

### Au-dessus de la mosaïque

⌘+clic sur ce qui apparaît dans un terminal :

- **fichier** → éditeur avec numéros de ligne, recherche et enregistrement ;
- **image** → aperçu en grand ;
- **lien** → page dans Jarvis CCode, d’un simple clic (sous Linux et Windows : navigateur, sur demande) ;
- **commande** → terminal libre avec la commande déjà écrite, qui ne part qu'avec votre Entrée ;
- **maquette** → une session vous montre les variantes d'une page, vous approuvez, demandez une modification ou reportez, et la réponse revient à la session.

### Et encore

- **Ressources sous contrôle** : processeur et mémoire du Mac et de chaque session, processus et sous-agents oubliés (il demande d'abord à la session, puis vérifie), nettoyage des ressources Docker laissées derrière.
- **Dictée** avec transcription en temps réel, **thèmes** même par terminal, **effet rétro** fidèle à cool-retro-term.
- **Mise à jour automatique** depuis GitHub, avec vérification sha256 et retour à la version précédente si la nouvelle ne démarre pas. Signée et notarisée par Apple.
- **Un journal** de tout ce qu'il fait, sans jamais enregistrer de texte, de touches ni de secrets.

L'interface et le guide complet ([docs/guida.md](docs/guida.md), aussi dans l'app sous **Aiuto → Guida di Jarvis CCode**, ⌘?) sont en italien.

## Installation

1. Téléchargez `jarvis-ccode-X.Y.Z.dmg` depuis la [dernière release](https://github.com/deduzzo/jarvis-ccode/releases/latest).
2. Ouvrez-le, glissez Jarvis CCode sur le dossier Applications et ouvrez-la depuis là.

Nécessite macOS 13 ou ultérieur avec [Claude Code](https://code.claude.com) installé. Codex, GLM, Docker et SoX sont facultatifs.

Les nouvelles versions arrivent toutes seules : la barre du haut affiche « Jarvis CCode X disponibile · Aggiorna ». La version installée est toujours dans la barre : un clic ouvre les nouveautés ([CHANGELOG.md](CHANGELOG.md)).

## Depuis le code source

Nécessite Rust 1.100 ou plus récent (édition 2024) : `rustup update stable`. Avec un Rust plus ancien, la compilation s'arrête tout de suite. Sur Mac, il faut aussi Xcode avec le Metal Toolchain, qui compile les shaders de la fenêtre : `xcodebuild -downloadComponent MetalToolchain`.

```sh
cargo test --workspace              # tous les tests
./crates/finestra/impacchetta.sh    # crée target/Jarvis CCode.app
./crates/finestra/installa.sh       # l'installe dans /Applications (Jarvis CCode fermée)
```

### Publier une version

```sh
./crates/finestra/rilascia.sh 0.2.0
```

Les nouveautés s'écrivent au fil de l'eau dans [CHANGELOG.md](CHANGELOG.md), sous `## [Unreleased]`, dans le même commit que le code. Le script en fait la nouvelle version avec date et heure, les utilise comme notes de release, met à jour la version, lance tous les tests, empaquette, crée commit et tag et publie la release GitHub avec `jarvis-ccode-0.2.0.dmg` (à télécharger) et `jarvis-ccode-0.2.0.zip` avec `.sha256` (ce que cherche la mise à jour automatique). Avec un certificat Developer ID dans le trousseau, l'app et l'image disque sont signées pour la distribution. Nécessite `gh` authentifié. Si quelque chose échoue avant le commit, rien n'est publié.

## Structure

| Dossier | Contenu |
| --- | --- |
| `crates/finestra` | L'app : fenêtre, mosaïque, superpositions, réglages, mises à jour (GPUI) |
| `crates/custode` | Le gardien : sessions et terminaux (alacritty_terminal), hooks, coordinateur, revues, nettoyage Docker ; la commande `regia` utilisée par les sessions |
| `crates/protocollo` | Messages entre fenêtre et gardien (JSON sur socket Unix), journal |
| `crates/mosaico` | Disposition des tuiles |
| `docs` | Guide, spécification, décisions et comptes rendus de tests |

## Journal et signalements

Jarvis CCode écrit un journal dans `~/Library/Logs/jarvis-ccode/` : type et nombre des messages, jamais le texte, les frappes ni les secrets. Joignez-le quand vous signalez un problème.

## Licence

MIT : voir [LICENSE](LICENSE).
