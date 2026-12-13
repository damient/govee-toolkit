---
title: Comment contrôler mes lumières Govee sous Linux
description: Pilotez vos lumières Govee depuis Linux en Wi-Fi avec Studio : installation du serveur, LAN Control, Studio dans le navigateur, couleurs et scènes.
summary: Installez le serveur de Studio avec cargo install govee-toolkit-server, lancez-le avec govee-server, et ouvrez http://127.0.0.1:4080 dans un navigateur. Activez d'abord LAN Control pour chaque lumière dans l'app Govee Home. Studio trouve alors les lumières sur votre Wi-Fi et règle l'allumage, la luminosité, la couleur et les scènes depuis Linux, sans compte.
image_alt: Comment contrôler mes lumières Govee sous Linux, à côté d'un terminal qui lance Studio et d'une bande de lumières colorées
source: 22c589c7c29ca5f5a15ef702c0b25eccefd50fcf
---

Pour contrôler vos lumières Govee depuis Linux, installez le serveur de
Studio, activez **LAN Control** pour chaque lumière dans l'app Govee Home, et
ouvrez Studio dans votre navigateur. Le serveur parle aux lumières par votre
propre Wi-Fi, et le navigateur affiche l'app. Deux commandes suffisent à
l'installer. Quand une lumière n'apparaît pas, c'est le plus souvent un
pare-feu qui bloque ses réponses : l'étape est plus bas.

## De quoi ai-je besoin pour commencer ? {#what-do-i-need-before-i-start}

Il vous faut quatre choses :

1. Une lumière Govee connectée en Wi-Fi. [La page des appareils](/devices/)
   liste les modèles qui ont LAN Control.
2. Un ordinateur sous Linux sur le même réseau Wi-Fi que la lumière. Un PC
   fixe, un portable ou un Raspberry Pi font l'affaire.
3. Rust, qui compile le serveur. Installez-le depuis
   [rustup.rs](https://rustup.rs) si `cargo` n'est pas encore sur votre
   machine.
4. L'app Govee Home sur votre téléphone, une seule fois, pour activer un
   interrupteur.

Studio fonctionne sans compte. Chaque commande va de votre ordinateur à la
lumière, sur votre propre réseau local.

## Comment activer LAN Control ? {#how-do-i-turn-on-lan-control}

Ouvrez l'app Govee Home, choisissez votre lumière, ouvrez ses réglages, puis
activez **LAN Control**. Faites-le une fois pour chaque lumière.

C'est l'étape que l'on oublie. Sans cet interrupteur, la lumière ignore
toute demande venue de votre réseau, et Studio ne trouve rien. La lumière
répond toujours au téléphone, donc rien ne semble anormal.

Si l'interrupteur n'apparaît pas dans les réglages, vérifiez que la lumière
est bien en Wi-Fi dans l'app Govee Home, débranchez-la, rebranchez-la, et
regardez de nouveau après environ 30 minutes.
[Dépannage](/docs/troubleshooting/#the-lan-control-switch-is-missing) donne
les détails.

## Comment installer Studio sous Linux ? {#how-do-i-install-studio-on-linux}

Sous Linux, Studio tourne comme un petit serveur que vous ouvrez dans un
navigateur. Installez-le et lancez-le depuis un terminal :

```sh
cargo install govee-toolkit-server
govee-server
```

La première installation compile le serveur, ce qui prend quelques minutes.
Ouvrez ensuite **http://127.0.0.1:4080** dans Firefox, Chrome ou tout autre
navigateur.

L'écran d'accueil de Studio lance la recherche : cliquez sur **Commencer**,
puis sur **Chercher**.

## Comment lancer Studio au démarrage de l'ordinateur ? {#how-do-i-start-studio-when-the-computer-boots}

Faites tourner le serveur comme service utilisateur systemd. Le service le
lance au démarrage et le relance après une panne, et Studio reste à un
onglet de distance. [La page Studio](/studio/) renvoie au fichier du service
et à ses quatre commandes d'installation.

C'est plus important qu'il n'y paraît. **Autopilot** change les lumières
selon un horaire, et il ne tourne que tant que le serveur tourne.

## Puis-je l'utiliser sur un Raspberry Pi sans écran ? {#can-i-run-it-on-a-raspberry-pi-with-no-screen}

Oui. Installez le serveur sur le Pi comme plus haut, et faites-le tourner
comme service. Ouvrez ensuite Studio depuis un téléphone ou un ordinateur du
même réseau, à l'adresse du Pi sur le port 4080.

Un Pi sans écran n'a pas de navigateur pour activer le partage, donc le
service ouvre le serveur au réseau dès le démarrage. Le fichier du service
contient une seconde ligne `ExecStart` pour cela : utilisez-la à la place de
la première.

Le serveur n'a pas de mot de passe. Tant qu'il est ouvert au réseau, tout
appareil de ce réseau peut contrôler les lumières.

## Comment trouver mes lumières Govee et les ranger par pièce ? {#how-do-i-find-my-govee-lights-and-put-them-in-rooms}

Après la recherche, Studio affiche le nombre de lumières qui ont répondu.
Nommez-les et rangez-les par pièce tout de suite, ou plus tard depuis
**Accueil** avec **Lancer la configuration**.

La configuration a deux étapes :

1. **Trouver les lumières** liste les nouvelles lumières de votre réseau.
2. **Pièces** les place. Glissez une lumière sur une pièce, ou cliquez sur la
   lumière puis sur la pièce. Une lumière peut être dans plusieurs pièces.

Cliquez sur **Terminer**, et **Accueil** affiche chaque lumière avec sa
couleur, pièce par pièce.

![Studio dans un navigateur sous Linux, avec les lumières de deux pièces et leurs couleurs](studio:home "Accueil affiche chaque lumière avec sa couleur, pièce par pièce")

## Comment changer la couleur, la luminosité et la scène ? {#how-do-i-change-the-color-brightness-and-scene}

Sur **Accueil**, l'interrupteur d'une lumière l'allume ou l'éteint, et le
curseur règle sa luminosité. Un clic sur la lumière ouvre ses commandes, en
onglets :

| Onglet | Ce qu'il fait |
| ------ | ------------- |
| **Couleur** | Une couleur de la roue, un blanc plus chaud ou plus froid, la luminosité. |
| **Scènes** | Les scènes toutes prêtes du modèle, par catégorie. |
| **Musique** | Les effets musicaux d'une lumière qui a un micro. |
| **Segments** | Une couleur par zone, sur un ruban qui a des zones. |
| **Dessin** | Une couleur par LED, peinte à la main. |
| **Préréglages** | Vos couleurs et vos dessins, gardés pour plus tard. |

Les onglets dépendent du modèle : une lampe sans zones n'a pas d'onglet
**Segments**.

![Les commandes d'une lampe de table, sur l'onglet Scènes](studio:panel "L'onglet Scènes liste les scènes de la lumière, par catégorie")

La liste des scènes vient d'internet la première fois que vous l'ouvrez pour
un modèle. Si l'onglet **Scènes** indique que les scènes se chargent depuis
internet, connectez l'ordinateur, puis rouvrez la lumière.

Pour agir sur toute une pièce, choisissez-la en haut d'**Accueil**. Les
boutons à côté éteignent, ou rallument, toutes les lumières affichées.

## Puis-je utiliser Studio depuis mon téléphone ? {#can-i-use-studio-from-my-phone}

Oui. Ouvrez **Mobile** dans Studio, activez **Partager sur ce réseau**, et
scannez le code avec un téléphone ou une tablette sur le même Wi-Fi. Tant
que le partage est actif, tout appareil de ce réseau peut contrôler les
lumières.

## Puis-je contrôler mes lumières Govee depuis le terminal ? {#can-i-control-my-govee-lights-from-the-terminal}

Oui, avec la commande `govee`. Elle lit les noms que vous avez donnés aux
lumières dans Studio, donc un raccourci clavier de votre bureau peut allumer
la lampe du bureau ou changer sa couleur :

```sh
cargo install govee-toolkit-cli
govee on desk
govee color desk "#ff3d00"
govee brightness desk 40
```

Un nom se compare en entier et sans tenir compte de la casse : `Desk`
trouve `desk`, et `des` ne trouve rien.
[Noms et groupes](/docs/targets/) montre comment piloter un groupe de
lumières en une commande, et [la référence](/docs/reference/) liste toutes
les commandes.

## Pourquoi une lumière n'apparaît-elle pas dans Studio ? {#why-does-a-light-not-appear-in-studio}

Vérifiez ces points, dans l'ordre :

1. **LAN Control est activé** pour cette lumière, dans l'app Govee Home.
2. **L'ordinateur et la lumière sont sur le même réseau.** Un Wi-Fi invité,
   et certains réseaux maillés, les séparent, même dans une seule maison.
3. **Votre pare-feu laisse passer les réponses.** Les lumières répondent à
   la recherche sur le port UDP 4002. Un pare-feu comme ufw ou firewalld qui
   bloque ce trafic cache toutes les lumières : autorisez le port UDP 4002
   depuis votre réseau local. [Dépannage](/docs/troubleshooting/) donne les
   autres causes.
4. **Le modèle a LAN Control.** Cherchez-le sur
   [la page des appareils](/devices/).
5. **Aucun autre programme ne tient la connexion dont Studio a besoin.** Un
   autre programme qui contrôle les lumières peut la prendre. Arrêtez ce
   programme, puis relancez la recherche.

Cliquez ensuite sur **Relancer la recherche** dans la configuration, ou sur
**Actualiser** dans **Accueil**.

## Que peut faire d'autre Studio sous Linux ? {#what-else-can-studio-do-on-linux}

Le même serveur fait plus que régler une couleur :

- **Bibliothèque** garde vos scènes, morceaux et couleurs favoris à un clic.
- **Scène** joue des spectacles de lumière en rythme avec un morceau.
- **Autopilot** change l'ambiance de chaque pièce tout seul, toute la soirée
  ou selon un horaire. Un Pi allumé toute la journée tient l'horaire.
- **Live** fait suivre aux lumières la musique qu'entend un micro ou une
  autre entrée de l'ordinateur, en temps réel.
