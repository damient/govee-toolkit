---
title: Meine Govee-Lichter unter Linux steuern
description: Steuere deine Govee-Lichter unter Linux per WLAN mit Studio: Server installieren, LAN Control einschalten, Studio im Browser öffnen, Farben und Szenen.
summary: Installiere den Studio-Server mit cargo install govee-toolkit-server, starte ihn mit govee-server und öffne http://127.0.0.1:4080 im Browser. Schalte vorher für jedes Licht LAN Control in der Govee Home App ein. Studio findet dann die Lichter in deinem WLAN und steuert Ein/Aus, Helligkeit, Farbe und Szenen unter Linux, ohne Konto.
image_alt: Meine Govee-Lichter unter Linux steuern, neben einem Terminal, das Studio startet, und einem Streifen farbiger Lichter
source: 22c589c7c29ca5f5a15ef702c0b25eccefd50fcf
---

Um Govee-Lichter unter Linux zu steuern, installiere den Studio-Server,
schalte für jedes Licht **LAN Control** in der Govee Home App ein und öffne
Studio im Browser. Der Server spricht über dein eigenes WLAN mit den
Lichtern, und der Browser zeigt die App. Zwei Befehle installieren sie.
Fehlt ein Licht, blockiert meist eine Firewall seine Antworten: dieser
Schritt steht weiter unten.

## Was brauche ich, bevor ich anfange? {#what-do-i-need-before-i-start}

Du brauchst vier Dinge:

1. Ein Govee-Licht im WLAN. [Die Geräteseite](/devices/) listet die
   Modelle mit LAN Control.
2. Einen Linux-Rechner im selben WLAN wie das Licht. Ein Desktop-PC, ein
   Laptop oder ein Raspberry Pi reichen.
3. Rust, das den Server baut. Installiere es über
   [rustup.rs](https://rustup.rs), wenn `cargo` noch nicht auf deinem
   Rechner ist.
4. Die Govee Home App auf dem Handy, einmal, für einen Schalter.

Studio funktioniert ohne Konto. Jeder Befehl geht von deinem Rechner zum
Licht, in deinem eigenen Netzwerk.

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

## Wie installiere ich Studio unter Linux? {#how-do-i-install-studio-on-linux}

Unter Linux läuft Studio als kleiner Server, den du im Browser öffnest.
Installiere und starte ihn im Terminal:

```sh
cargo install govee-toolkit-server
govee-server
```

Die erste Installation kompiliert den Server, das dauert ein paar Minuten.
Öffne dann **http://127.0.0.1:4080** in Firefox, Chrome oder einem anderen
Browser.

Der Willkommensbildschirm von Studio startet die Suche: klicke auf
**Los geht's** und dann auf **Suchen**.

## Wie startet Studio beim Hochfahren des Rechners? {#how-do-i-start-studio-when-the-computer-boots}

Lass den Server als systemd-Benutzerdienst laufen. Der Dienst startet ihn
beim Hochfahren und nach einem Fehler neu, und Studio ist immer nur einen
Browser-Tab entfernt. [Die Studio-Seite](/studio/) verlinkt die Dienstdatei
und ihre vier Einrichtungsbefehle.

Das zählt mehr, als es scheint. **Autopilot** ändert die Lichter nach
Zeitplan, und er läuft nur, solange der Server läuft.

## Kann ich es auf einem Raspberry Pi ohne Bildschirm nutzen? {#can-i-run-it-on-a-raspberry-pi-with-no-screen}

Ja. Installiere den Server auf dem Pi wie oben und lass ihn als Dienst
laufen. Öffne Studio dann von einem Handy oder Rechner im selben Netzwerk,
unter der Adresse des Pi auf Port 4080.

Ein Pi ohne Bildschirm hat keinen Browser, um das Teilen einzuschalten,
also öffnet der Dienst den Server beim Start für das Netzwerk. Die
Dienstdatei enthält dafür eine zweite `ExecStart`-Zeile: nutze sie statt der
ersten.

Der Server hat kein Passwort. Solange er für das Netzwerk offen ist, kann
jedes Gerät in diesem Netzwerk die Lichter steuern.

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

![Studio im Browser unter Linux, mit den Lichtern von zwei Räumen und ihren Farben](studio:home "Start zeigt jedes Licht mit seiner Farbe, Raum für Raum")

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
Rechner und öffne das Licht erneut.

Um einen ganzen Raum zu steuern, wähle ihn oben unter **Start**. Die Knöpfe
dort schalten alle gezeigten Lichter aus oder wieder ein.

## Kann ich Studio vom Handy aus nutzen? {#can-i-use-studio-from-my-phone}

Ja. Öffne **Mobil** in Studio, schalte **In diesem Netzwerk teilen** ein und
scanne den Code mit einem Handy oder Tablet im selben WLAN. Solange das
Teilen an ist, kann jedes Gerät in diesem Netzwerk die Lichter steuern.

## Kann ich meine Govee-Lichter im Terminal steuern? {#can-i-control-my-govee-lights-from-the-terminal}

Ja, mit dem Befehl `govee`. Er liest die Namen, die du den Lichtern in
Studio gegeben hast. So kann ein Tastenkürzel deines Desktops die
Schreibtischlampe einschalten oder ihre Farbe ändern:

```sh
cargo install govee-toolkit-cli
govee on desk
govee color desk "#ff3d00"
govee brightness desk 40
```

Ein Name passt nur als Ganzes und ohne Rücksicht auf Groß- und
Kleinschreibung: `Desk` findet `desk`, und `des` findet nichts.
[Namen und Gruppen](/docs/targets/) zeigt, wie du eine Gruppe von Lichtern
mit einem Befehl steuerst, und [die Referenz](/docs/reference/) listet jeden
Befehl.

## Warum erscheint ein Licht nicht in Studio? {#why-does-a-light-not-appear-in-studio}

Prüfe diese Punkte, der Reihe nach:

1. **LAN Control ist an** für dieses Licht, in der Govee Home App.
2. **Rechner und Licht sind im selben Netzwerk.** Ein Gast-WLAN und manche
   Mesh-Systeme trennen sie, auch in einem Haus.
3. **Deine Firewall lässt die Antworten durch.** Die Lichter antworten auf
   die Suche über UDP-Port 4002. Eine Firewall wie ufw oder firewalld, die
   diesen Verkehr verwirft, versteckt jedes Licht: erlaube UDP-Port 4002 aus
   deinem lokalen Netzwerk. [Fehlerbehebung](/docs/troubleshooting/) nennt
   die anderen Ursachen.
4. **Das Modell hat LAN Control.** Such es auf
   [der Geräteseite](/devices/).
5. **Kein anderes Programm hält die Verbindung, die Studio braucht.** Ein
   anderes Programm, das die Lichter steuert, kann sie belegen. Beende
   dieses Programm, dann suche erneut.

Klicke danach auf **Erneut suchen** in der Einrichtung, oder auf
**Aktualisieren** unter **Start**.

## Was kann Studio unter Linux noch? {#what-else-can-studio-do-on-linux}

Derselbe Server kann mehr, als eine Farbe zu setzen:

- **Bibliothek** hält deine Lieblingsszenen, Songs und Farben einen Klick
  entfernt.
- **Bühne** spielt Lichtshows im Takt eines Musikstücks.
- **Autopilot** wechselt die Stimmung jedes Raums von selbst, den ganzen
  Abend oder nach Zeitplan. Ein Pi, der den ganzen Tag läuft, hält den
  Zeitplan ein.
- **Live** lässt die Lichter in Echtzeit der Musik folgen, die ein Mikrofon
  oder ein anderer Eingang des Rechners hört.
