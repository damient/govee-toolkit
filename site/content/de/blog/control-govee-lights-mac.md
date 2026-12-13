---
title: Meine Govee-Lichter am Mac steuern
description: Steuere Govee-Lichter vom Mac über WLAN mit Studio, einer kostenlosen App für macOS: installieren, LAN Control einschalten, Lichter finden, Farben und Szenen.
summary: Installiere Govee Toolkit Studio, eine kostenlose App für macOS auf Apple Silicon, und schalte in der Govee Home App für jedes Licht LAN Control ein. Wähle beim ersten Start Erlauben, wenn macOS nach dem lokalen Netzwerk fragt. Studio findet dann die Lichter in deinem WLAN und steuert Ein und Aus, Helligkeit, Farbe und Szenen vom Mac aus.
image_alt: Meine Govee-Lichter am Mac steuern, neben einem Laptop mit dem Menüleisten-Fenster von Studio und einem Streifen farbiger Lichter
source: 297196d93eb4608f5c1a7c4e3ec6e5506c4639c2
---

Um Govee-Lichter vom Mac aus zu steuern, installierst du Studio, schaltest
in der Govee Home App für jedes Licht **LAN Control** ein und lässt die App
beim ersten Start auf dein lokales Netzwerk zugreifen. Studio spricht dann
über dein eigenes WLAN mit den Lichtern, direkt vom Mac. Das dauert ein paar
Minuten, und zwei Schritte erklären fast jedes Licht, das nicht auftaucht.
Beide stehen weiter unten.

## Was brauche ich, bevor ich anfange? {#what-do-i-need-before-i-start}

Du brauchst drei Dinge:

1. Ein Govee-Licht, das im WLAN ist. [Die Geräteseite](/devices/) listet die
   Modelle mit LAN Control.
2. Einen Mac mit Apple Chip (M1 oder neuer), im selben WLAN wie das Licht.
3. Die Govee Home App auf deinem Handy, ein einziges Mal, für einen Schalter.

Studio läuft ohne Konto. Jeder Befehl geht vom Mac zum Licht, in deinem
eigenen WLAN.

## Wie schalte ich LAN Control ein? {#how-do-i-turn-on-lan-control}

Öffne die Govee Home App, wähle dein Licht, öffne seine Einstellungen und
schalte **LAN Control** ein. Das machst du einmal pro Licht.

Diesen Schritt vergessen viele. Ohne den Schalter ignoriert das Licht jede
Anfrage aus deinem Netzwerk, und Studio findet nichts. Am Handy funktioniert
das Licht weiter, also fällt nichts auf.

Fehlt der Schalter in den Einstellungen, prüfe, dass das Licht in der Govee
Home App im WLAN ist, zieh den Stecker, steck ihn wieder ein und schau nach
etwa 30 Minuten erneut nach.
[Fehlerbehebung](/docs/troubleshooting/#the-lan-control-switch-is-missing)
nennt die Details.

## Wie installiere ich Studio auf macOS? {#how-do-i-install-studio-on-macos}

Lade die .dmg-Datei von [der Studio-Seite](/studio/) herunter, dann:

1. Öffne die .dmg-Datei und zieh **Govee Toolkit Studio** in den Ordner
   Programme.
2. Öffne die App aus dem Ordner Programme.
3. macOS blockiert diesen ersten Start, weil die App nicht signiert ist.
   Öffne **Systemeinstellungen**, dann **Datenschutz & Sicherheit**, scrolle
   nach unten und klicke auf **Dennoch öffnen**.

Studio öffnet sich dann in einem eigenen Fenster. Das machst du einmal: die
nächsten Starts öffnen sich sofort.

## Warum fragt macOS nach Geräten im lokalen Netzwerk? {#why-does-macos-ask-to-find-devices-on-my-local-network}

Studio sucht in deinem lokalen Netzwerk nach Lichtern, und macOS fragt jede
App nach dieser Erlaubnis. Wähle **Erlauben**.

Der Willkommensbildschirm von Studio führt dich durch: klicke auf
**Los geht's**, dann auf **Suchen**, und beantworte das Fenster von macOS.
Die Suche läuft nach deiner Antwort weiter.

Hast du **Nicht erlauben** gewählt, findet die Suche nichts, auch mit
eingeschaltetem LAN Control. Um deine Antwort zu ändern, öffne
**Systemeinstellungen**, dann **Datenschutz & Sicherheit**, dann
**Lokales Netzwerk**, und schalte **Govee Toolkit Studio** ein. Der Knopf
**Einstellungen öffnen** im Willkommensbildschirm bringt dich dorthin. Klicke
danach auf **Erneut suchen**.

## Wie finde ich meine Govee-Lichter und ordne sie Räumen zu? {#how-do-i-find-my-govee-lights-and-put-them-in-rooms}

Nach der Suche zeigt Studio, wie viele Lichter geantwortet haben. Benenne sie
und ordne sie gleich Räumen zu, oder später unter **Start** mit
**Einrichtung starten**.

Die Einrichtung hat zwei Schritte:

1. **Lichter finden** listet die neuen Lichter in deinem Netzwerk.
2. **Räume** ordnet sie zu. Zieh ein Licht auf einen Raum, oder klicke auf
   das Licht und dann auf den Raum. Ein Licht kann in mehreren Räumen sein.

Klicke auf **Fertig**, und **Start** zeigt jedes Licht mit seiner Farbe,
Raum für Raum.

![Studio auf einem Mac, mit den Lichtern von zwei Räumen und ihren Farben](studio:home "Start zeigt jedes Licht mit seiner Farbe, Raum für Raum")

## Wie ändere ich Farbe, Helligkeit und Szene? {#how-do-i-change-the-color-brightness-and-scene}

Unter **Start** schaltet der Schalter eines Lichts es ein oder aus, und der
Regler stellt seine Helligkeit ein. Ein Klick auf das Licht öffnet seine
Steuerung, in Tabs:

| Tab | Was er macht |
| --- | ------------ |
| **Farbe** | Eine Farbe vom Farbrad, ein wärmeres oder kühleres Weiß, die Helligkeit. |
| **Szenen** | Die fertigen Szenen des Modells, nach Kategorie. |
| **Musik** | Die Musikeffekte eines Lichts mit Mikrofon. |
| **Segmente** | Eine Farbe pro Zone, bei einem Streifen mit Zonen. |
| **Zeichnen** | Eine Farbe pro LED, von Hand gemalt. |
| **Presets** | Deine eigenen Farben und Zeichnungen, für später gespeichert. |

Die Tabs hängen vom Modell ab: eine Lampe ohne Zonen hat keinen Tab
**Segmente**.

![Die Steuerung einer Tischlampe, im Tab Szenen](studio:panel "Der Tab Szenen listet die Szenen des Lichts, nach Kategorie")

Die Szenenliste kommt beim ersten Öffnen für ein Modell aus dem Internet.
Zeigt der Tab **Szenen**, dass Szenen aus dem Internet laden, verbinde den
Mac und öffne das Licht erneut.

Um einen ganzen Raum zu steuern, wähle ihn oben unter **Start**. Die Knöpfe
dort schalten alle gezeigten Lichter aus oder wieder ein.

## Kann ich meine Govee-Lichter über die Menüleiste des Mac steuern? {#can-i-control-my-govee-lights-from-the-mac-menu-bar}

Ja. Nach dem Willkommensbildschirm legt Studio ein Symbol in die Menüleiste.
Ein Klick öffnet ein kleines Feld, das alle Lichter ein- oder ausschaltet,
die Helligkeit einstellt und deine Lieblingsszenen spielt. Ein Rechtsklick
öffnet Studio oder beendet es.

![Das Feld von Studio in der Menüleiste, mit den Knöpfen An und Aus, der Helligkeit und den Lieblingsszenen](menu-bar-panel-dark.jpg "Ein Klick auf das Symbol in der Menüleiste öffnet das Feld")

Wenn du das Fenster schließt, läuft Studio in der Menüleiste weiter. Ein
Klick auf das Symbol im Dock holt das Fenster zurück.

## Warum erscheint ein Licht nicht in Studio? {#why-does-a-light-not-appear-in-studio}

Prüfe diese Punkte, der Reihe nach:

1. **LAN Control ist an** für dieses Licht, in der Govee Home App.
2. **Mac und Licht sind im selben Netzwerk.** Ein Gast-WLAN und manche
   Mesh-Systeme trennen sie, auch in einem Haus.
3. **Studio hat die Erlaubnis Lokales Netzwerk**, in Systemeinstellungen,
   Datenschutz & Sicherheit, Lokales Netzwerk.
4. **Das Modell hat LAN Control.** Such es auf
   [der Geräteseite](/devices/).
5. **Kein anderes Programm hält die Verbindung, die Studio braucht.** Eine
   andere App, die die Lichter steuert, kann sie belegen. Schließ diese App
   oder starte den Mac neu, dann suche erneut.
   [Fehlerbehebung](/docs/troubleshooting/) erklärt es.

Klicke danach auf **Erneut suchen** in der Einrichtung, oder auf
**Aktualisieren** unter **Start**.

## Was kann Studio auf dem Mac noch? {#what-else-can-studio-do-on-a-mac}

Dieselbe App lässt die Lichter dem Mac folgen:

- **Live** bringt deinen Bildschirm oder deine Musik auf die Lichter eines
  Raums, in Echtzeit, für einen Film oder ein Spiel.
- **Bibliothek** hält deine Lieblingsszenen, Songs und Farben einen Klick
  entfernt.
- **Bühne** spielt Lichtshows im Takt eines Musikstücks.
- **Autopilot** wechselt die Stimmung jedes Raums von selbst, den ganzen
  Abend oder nach Zeitplan.

![Live bringt den Bildschirm des Mac auf die Lichter eines Raums](studio:live "Live schickt die Farben des Bildschirms an jede Zone der Lichter")

Um Studio vom Handy aus zu nutzen, öffne **Mobil**, schalte
**In diesem Netzwerk teilen** ein und scanne den Code. Solange das Teilen an
ist, kann jedes Gerät in diesem Netzwerk die Lichter steuern.
