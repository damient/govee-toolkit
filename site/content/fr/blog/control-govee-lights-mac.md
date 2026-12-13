---
title: Comment contrôler mes lumières Govee sur Mac
description: Pilotez vos lumières Govee depuis un Mac en Wi-Fi avec Studio, app gratuite pour macOS : installation, LAN Control, recherche des lumières, couleurs et scènes.
summary: Installez Govee Toolkit Studio, une app gratuite pour macOS sur Apple silicon, et activez LAN Control pour chaque lumière dans l'app Govee Home. Au premier lancement, choisissez Autoriser quand macOS demande l'accès au réseau local. Studio trouve alors les lumières sur votre Wi-Fi et règle l'allumage, la luminosité, la couleur et les scènes depuis le Mac.
image_alt: Comment contrôler mes lumières Govee sur Mac, à côté d'un portable avec le panneau de Studio dans la barre des menus et une bande de lumières colorées
source: 297196d93eb4608f5c1a7c4e3ec6e5506c4639c2
---

Pour contrôler vos lumières Govee depuis un Mac, installez Studio, activez
**LAN Control** pour chaque lumière dans l'app Govee Home, et laissez l'app
accéder à votre réseau local au premier lancement. Studio parle ensuite aux
lumières par votre propre Wi-Fi, directement depuis le Mac. Tout prend
quelques minutes, et deux étapes expliquent presque toutes les lumières qui
n'apparaissent pas. Les deux sont détaillées plus bas.

## De quoi ai-je besoin pour commencer ? {#what-do-i-need-before-i-start}

Il vous faut trois choses :

1. Une lumière Govee connectée au Wi-Fi. [La page des appareils](/devices/)
   liste les modèles qui ont LAN Control.
2. Un Mac avec une puce Apple (M1 ou plus récent), sur le même réseau Wi-Fi
   que la lumière.
3. L'app Govee Home sur votre téléphone, une seule fois, pour activer un
   interrupteur.

Studio fonctionne sans compte. Chaque commande va du Mac à la lumière, sur
votre propre Wi-Fi.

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

## Comment installer Studio sur macOS ? {#how-do-i-install-studio-on-macos}

Téléchargez le fichier .dmg sur [la page Studio](/studio/), puis :

1. Ouvrez le fichier .dmg et glissez **Govee Toolkit Studio** dans
   Applications.
2. Ouvrez l'app depuis Applications.
3. macOS bloque ce premier lancement, car l'app n'est pas signée. Ouvrez
   **Réglages Système**, puis **Confidentialité et sécurité**, descendez et
   cliquez sur **Ouvrir quand même**.

Studio s'ouvre alors dans sa propre fenêtre. Cette étape ne se fait qu'une
fois : les lancements suivants s'ouvrent directement.

## Pourquoi macOS demande-t-il l'accès aux appareils du réseau local ? {#why-does-macos-ask-to-find-devices-on-my-local-network}

Studio cherche les lumières sur votre réseau local, et macOS demande cette
permission pour chaque app. Choisissez **Autoriser**.

L'écran d'accueil de Studio vous guide : cliquez sur **Commencer**, puis sur
**Chercher**, et répondez à la fenêtre de macOS. La recherche reprend après
votre réponse.

Si vous avez cliqué sur **Ne pas autoriser**, la recherche ne trouve rien,
même avec LAN Control activé. Pour changer votre réponse, ouvrez
**Réglages Système**, puis **Confidentialité et sécurité**, puis
**Réseau local**, et activez **Govee Toolkit Studio**. Le bouton
**Ouvrir les Réglages** de l'écran d'accueil vous y mène. Cliquez ensuite
sur **Chercher à nouveau**.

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

![Studio sur un Mac, avec les lumières de deux pièces et leurs couleurs](studio:home "Accueil affiche chaque lumière avec sa couleur, pièce par pièce")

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
internet, connectez le Mac, puis rouvrez la lumière.

Pour agir sur toute une pièce, choisissez-la en haut d'**Accueil**. Les
boutons à côté éteignent, ou rallument, toutes les lumières affichées.

## Puis-je contrôler mes lumières Govee depuis la barre des menus du Mac ? {#can-i-control-my-govee-lights-from-the-mac-menu-bar}

Oui. Une fois l'accueil terminé, Studio place une icône dans la barre des
menus. Un clic ouvre un petit panneau qui allume ou éteint toutes les
lumières, règle la luminosité et lance vos scènes favorites. Un clic droit
ouvre Studio ou le quitte.

![Le panneau de Studio dans la barre des menus, avec les boutons Allumer et Éteindre, la luminosité et les scènes favorites](menu-bar-panel-dark.jpg "Un clic sur l'icône de la barre des menus ouvre le panneau")

Quand vous fermez la fenêtre, Studio continue de tourner dans la barre des
menus. Un clic sur l'icône du Dock fait revenir la fenêtre.

## Pourquoi une lumière n'apparaît-elle pas dans Studio ? {#why-does-a-light-not-appear-in-studio}

Vérifiez ces points, dans l'ordre :

1. **LAN Control est activé** pour cette lumière, dans l'app Govee Home.
2. **Le Mac et la lumière sont sur le même réseau.** Un Wi-Fi invité, et
   certains réseaux maillés, les séparent, même dans une seule maison.
3. **Studio a la permission Réseau local**, dans Réglages Système,
   Confidentialité et sécurité, Réseau local.
4. **Le modèle a LAN Control.** Cherchez-le sur
   [la page des appareils](/devices/).
5. **Aucun autre programme ne garde la connexion dont Studio a besoin.** Une
   autre app qui pilote les lumières peut la prendre. Fermez cette app, ou
   redémarrez le Mac, puis relancez la recherche.
   [Dépannage](/docs/troubleshooting/) l'explique.

Cliquez ensuite sur **Relancer la recherche** dans la configuration, ou sur
**Actualiser** dans **Accueil**.

## Que peut faire d'autre Studio sur un Mac ? {#what-else-can-studio-do-on-a-mac}

La même app fait suivre le Mac à vos lumières :

- **Live** projette votre écran ou votre musique sur les lumières d'une
  pièce, en temps réel, pour un film ou un jeu.
- **Bibliothèque** garde vos scènes, vos morceaux et vos couleurs favoris à
  un clic.
- **Scène** joue des spectacles de lumière calés sur un morceau.
- **Autopilot** change l'ambiance de chaque pièce tout seul, toute la soirée
  ou selon un horaire.

![Live projette l'écran du Mac sur les lumières d'une pièce](studio:live "Live envoie les couleurs de l'écran à chaque zone des lumières")

Pour utiliser Studio depuis votre téléphone, ouvrez **Mobile**, activez
**Partager sur ce réseau**, et scannez le code. Tant que le partage est
actif, tout appareil de ce réseau peut contrôler les lumières.
