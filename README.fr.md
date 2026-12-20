<p align="center"><img src="crates/finestra/risorse/icona.svg" width="128" alt=""></p>

# Jarvis CCode

[Italiano](README.md) · [English](README.en.md) · [Español](README.es.md) · **Français** · [Deutsch](README.de.md)

Jarvis CCode est une app Mac qui réunit toutes vos sessions **Claude Code** dans une seule fenêtre : une mosaïque de vrais terminaux qui met en avant la session qui attend votre décision.

<p align="center"><img src="docs/immagini/mosaico.gif" width="900" alt="Douze sessions Claude Code dans la mosaïque de Jarvis CCode : elles travaillent, attendent un prompt, ouvrent un aperçu du navigateur et une maquette ; le coordinateur ouvre de nouvelles sessions, propose des prompts et range les sessions inactives dans la pile ; une session demande une autorisation"></p>

- **Une mosaïque de vrais terminaux** : vous y tapez directement ; la tuile où vous tapez ne bouge pas.
- **Permissions et questions au premier plan**, avec des boutons pour les réponses. Aucune session n'approuve quoi que ce soit seule : c'est toujours vous qui décidez.
- **Des sessions toujours vivantes** : un processus à part, le gardien, les maintient même quand vous fermez la fenêtre. Les sessions inactives quittent la mosaïque puis passent en veille pour libérer la mémoire ; elles reprennent la même conversation.
- **Coordinateur** (Claude ou ChatGPT/Codex) : suit les sessions, conseille, leur écrit et propose d'ouvrir des projets, aussi à la voix.
- **Revues par d'autres modèles** : adversariales avec Codex ou GLM, de sécurité périodiques avec GLM, et sur l'usage des outils et des skills. Les relecteurs travaillent dans un bac à sable sans accès aux identifiants.
- **Éditeur, images, maquettes et terminal libre** au-dessus de la mosaïque, avec ⌘+clic depuis un terminal.
- **Dictée** avec transcription en temps réel, thèmes, effet rétro par terminal, nettoyage Docker et mesure des ressources.
- **Mise à jour automatique** depuis les releases GitHub, avec vérification sha256 et retour à la version précédente si la nouvelle ne démarre pas.

L'interface et le guide complet ([docs/guida.md](docs/guida.md), aussi dans l'app sous **Aiuto → Guida di Jarvis CCode**, ⌘?) sont en italien.

## Installation

1. Téléchargez `jarvis-ccode-X.Y.Z.dmg` depuis la [dernière release](https://github.com/deduzzo/jarvis-ccode/releases/latest).
2. Ouvrez-le, glissez Jarvis CCode sur le dossier Applications et ouvrez-la depuis là.

Nécessite macOS 13 ou ultérieur avec [Claude Code](https://code.claude.com) installé. Codex, GLM, Docker et SoX sont facultatifs.

Les nouvelles versions arrivent toutes seules : la barre du haut affiche « Jarvis CCode X disponibile · Aggiorna ». La version installée est toujours dans la barre : un clic ouvre les nouveautés ([CHANGELOG.md](CHANGELOG.md)).

## Depuis le code source

Nécessite Rust (édition 2024).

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
