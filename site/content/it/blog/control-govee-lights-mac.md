---
title: Come controllare le mie luci Govee da un Mac
description: Controlla le tue luci Govee da un Mac via Wi-Fi con Studio, un'app gratuita per macOS: installala, attiva LAN Control, trova le luci, colori e scene.
summary: Installa Govee Toolkit Studio, un'app gratuita per macOS su Apple silicon, e attiva LAN Control per ogni luce nell'app Govee Home. Al primo avvio, scegli Consenti quando macOS chiede l'accesso alla rete locale. Studio trova poi le luci sul tuo Wi-Fi e gestisce accensione, luminosità, colore e scene dal Mac.
image_alt: Come controllare le mie luci Govee da un Mac, accanto a un portatile con il pannello di Studio nella barra dei menu e una striscia di luci colorate
source: 297196d93eb4608f5c1a7c4e3ec6e5506c4639c2
---

Per controllare le luci Govee da un Mac, installa Studio, attiva
**LAN Control** per ogni luce nell'app Govee Home e lascia che l'app acceda
alla rete locale al primo avvio. Studio parla poi con le luci attraverso il
tuo Wi-Fi, direttamente dal Mac. Ci vogliono pochi minuti, e due passaggi
spiegano quasi tutte le luci che non compaiono. Li trovi entrambi qui sotto.

## Cosa mi serve per iniziare? {#what-do-i-need-before-i-start}

Ti servono tre cose:

1. Una luce Govee collegata al Wi-Fi. [La pagina dei dispositivi](/devices/)
   elenca i modelli che hanno LAN Control.
2. Un Mac con chip Apple (M1 o successivo), sulla stessa rete Wi-Fi della
   luce.
3. L'app Govee Home sul telefono, una sola volta, per attivare un
   interruttore.

Studio funziona senza account. Ogni comando va dal Mac alla luce, sul tuo
Wi-Fi.

## Come attivo LAN Control? {#how-do-i-turn-on-lan-control}

Apri l'app Govee Home, scegli la tua luce, apri le sue impostazioni e attiva
**LAN Control**. Fallo una volta per ogni luce.

È il passaggio che molti saltano. Senza l'interruttore, la luce ignora ogni
richiesta dalla tua rete, e Studio non trova niente. La luce risponde ancora
al telefono, quindi sembra tutto a posto.

Se l'interruttore non è nelle impostazioni, controlla che la luce sia in
Wi-Fi nell'app Govee Home, staccala, ricollegala e guarda di nuovo dopo
circa 30 minuti.
[Risoluzione dei problemi](/docs/troubleshooting/#the-lan-control-switch-is-missing)
dà i dettagli.

## Come installo Studio su macOS? {#how-do-i-install-studio-on-macos}

Scarica il file .dmg dalla [pagina di Studio](/studio/), poi:

1. Apri il file .dmg e trascina **Govee Toolkit Studio** in Applicazioni.
2. Apri l'app da Applicazioni.
3. macOS blocca questo primo avvio, perché l'app non è firmata. Apri
   **Impostazioni di Sistema**, poi **Privacy e sicurezza**, scorri in basso
   e fai clic su **Apri comunque**.

Studio si apre poi nella sua finestra. Lo fai una volta sola: gli avvii
successivi si aprono subito.

## Perché macOS chiede di trovare dispositivi sulla rete locale? {#why-does-macos-ask-to-find-devices-on-my-local-network}

Studio cerca le luci sulla tua rete locale, e macOS chiede questo permesso a
ogni app. Scegli **Consenti**.

La schermata di benvenuto di Studio ti guida: fai clic su **Inizia**, poi su
**Cerca**, e rispondi alla finestra di macOS. La ricerca continua dopo la tua
risposta.

Se hai scelto **Non consentire**, la ricerca non trova niente, anche con LAN
Control attivo. Per cambiare risposta, apri **Impostazioni di Sistema**, poi
**Privacy e sicurezza**, poi **Rete locale**, e attiva
**Govee Toolkit Studio**. Il pulsante **Apri Impostazioni** della schermata
di benvenuto ti porta lì. Poi fai clic su **Cerca di nuovo**.

## Come trovo le mie luci Govee e le metto nelle stanze? {#how-do-i-find-my-govee-lights-and-put-them-in-rooms}

Dopo la ricerca, Studio mostra quante luci hanno risposto. Dai loro un nome e
mettile nelle stanze subito, o più tardi da **Home** con
**Avvia la configurazione**.

La configurazione ha due passaggi:

1. **Trova le luci** elenca le nuove luci della tua rete.
2. **Stanze** le sistema. Trascina una luce su una stanza, oppure fai clic
   sulla luce e poi sulla stanza. Una luce può stare in più stanze.

Fai clic su **Fine**, e **Home** mostra ogni luce con il suo colore, stanza
per stanza.

![Studio su un Mac, con le luci di due stanze e i loro colori](studio:home "Home mostra ogni luce con il suo colore, stanza per stanza")

## Come cambio colore, luminosità e scena? {#how-do-i-change-the-color-brightness-and-scene}

In **Home**, l'interruttore di una luce la accende o la spegne, e il cursore
regola la luminosità. Un clic sulla luce apre i suoi comandi, in schede:

| Scheda | Cosa fa |
| ------ | ------- |
| **Colore** | Un colore dalla ruota, un bianco più caldo o più freddo, la luminosità. |
| **Scene** | Le scene pronte del modello, per categoria. |
| **Musica** | Gli effetti musicali di una luce con microfono. |
| **Segmenti** | Un colore per zona, su una striscia che ha zone. |
| **Disegno** | Un colore per LED, dipinto a mano. |
| **Preset** | I tuoi colori e disegni, salvati per dopo. |

Le schede dipendono dal modello: una lampada senza zone non ha la scheda
**Segmenti**.

![I comandi di una lampada da tavolo, nella scheda Scene](studio:panel "La scheda Scene elenca le scene della luce, per categoria")

L'elenco delle scene arriva da internet la prima volta che lo apri per un
modello. Se la scheda **Scene** dice che le scene si caricano da internet,
collega il Mac e riapri la luce.

Per agire su una stanza intera, sceglila in alto in **Home**. I pulsanti lì
spengono, o riaccendono, tutte le luci mostrate.

## Posso controllare le mie luci Govee dalla barra dei menu del Mac? {#can-i-control-my-govee-lights-from-the-mac-menu-bar}

Sì. Finito il benvenuto, Studio mette un'icona nella barra dei menu. Un clic
apre un piccolo pannello che accende o spegne tutte le luci, regola la
luminosità e avvia le tue scene preferite. Un clic destro apre Studio o lo
chiude.

![Il pannello di Studio nella barra dei menu, con i pulsanti Accendi e Spegni, la luminosità e le scene preferite](menu-bar-panel-dark.jpg "Un clic sull'icona nella barra dei menu apre il pannello")

Quando chiudi la finestra, Studio resta attivo nella barra dei menu. Un clic
sull'icona nel Dock riporta la finestra.

## Perché una luce non compare in Studio? {#why-does-a-light-not-appear-in-studio}

Controlla questi punti, in ordine:

1. **LAN Control è attivo** per quella luce, nell'app Govee Home.
2. **Il Mac e la luce sono sulla stessa rete.** Un Wi-Fi ospiti, e alcune
   reti mesh, li tengono separati, anche nella stessa casa.
3. **Studio ha il permesso Rete locale**, in Impostazioni di Sistema, Privacy
   e sicurezza, Rete locale.
4. **Il modello ha LAN Control.** Cercalo nella
   [pagina dei dispositivi](/devices/).
5. **Nessun altro programma occupa la connessione che serve a Studio.**
   Un'altra app che controlla le luci può prenderla. Chiudi quell'app, o
   riavvia il Mac, poi cerca di nuovo.
   [Risoluzione dei problemi](/docs/troubleshooting/) lo spiega.

Poi fai clic su **Cerca di nuovo** nella configurazione, o su **Aggiorna** in
**Home**.

## Cos'altro può fare Studio su un Mac? {#what-else-can-studio-do-on-a-mac}

La stessa app fa seguire il Mac alle luci:

- **Live** porta lo schermo o la musica sulle luci di una stanza, in tempo
  reale, per un film o un gioco.
- **Libreria** tiene le tue scene, canzoni e colori preferiti a un clic.
- **Palco** riproduce spettacoli di luce a tempo con un brano.
- **Autopilot** cambia l'atmosfera di ogni stanza da solo, per tutta la sera
  o secondo un orario.

![Live porta lo schermo del Mac sulle luci di una stanza](studio:live "Live invia i colori dello schermo a ogni zona delle luci")

Per usare Studio dal telefono, apri **Mobile**, attiva
**Condividi su questa rete** e scansiona il codice. Finché la condivisione è
attiva, qualsiasi dispositivo di questa rete può controllare le luci.
