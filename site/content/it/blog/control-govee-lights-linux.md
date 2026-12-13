---
title: Come controllare le mie luci Govee su Linux
description: Controlla le tue luci Govee da Linux via Wi-Fi con Studio: installa il server, attiva LAN Control, apri Studio nel browser, colori e scene.
summary: Installa il server di Studio con cargo install govee-toolkit-server, avvialo con govee-server e apri http://127.0.0.1:4080 in un browser. Prima attiva LAN Control per ogni luce nell'app Govee Home. Studio trova poi le luci sul tuo Wi-Fi e regola accensione, luminosità, colore e scene da Linux, senza account.
image_alt: Come controllare le mie luci Govee su Linux, accanto a un terminale che avvia Studio e a una striscia di luci colorate
source: 22c589c7c29ca5f5a15ef702c0b25eccefd50fcf
---

Per controllare le luci Govee da Linux, installa il server di Studio,
attiva **LAN Control** per ogni luce nell'app Govee Home e apri Studio nel
browser. Il server parla con le luci attraverso il tuo Wi-Fi, e il browser
mostra l'app. Bastano due comandi per installarla. Quando una luce non
compare, quasi sempre è un firewall che blocca le sue risposte: il
passaggio è più in basso.

## Cosa mi serve per iniziare? {#what-do-i-need-before-i-start}

Ti servono quattro cose:

1. Una luce Govee connessa al Wi-Fi. [La pagina dei dispositivi](/devices/)
   elenca i modelli che hanno LAN Control.
2. Un computer con Linux sulla stessa rete Wi-Fi della luce. Un PC fisso,
   un portatile o un Raspberry Pi vanno bene.
3. Rust, che compila il server. Installalo da
   [rustup.rs](https://rustup.rs) se `cargo` non è ancora sulla tua
   macchina.
4. L'app Govee Home sul telefono, una volta, per attivare un interruttore.

Studio funziona senza account. Ogni comando va dal tuo computer alla luce,
sulla tua rete locale.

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

## Come installo Studio su Linux? {#how-do-i-install-studio-on-linux}

Su Linux, Studio gira come un piccolo server che apri in un browser.
Installalo e avvialo da un terminale:

```sh
cargo install govee-toolkit-server
govee-server
```

La prima installazione compila il server, e ci vogliono alcuni minuti. Poi
apri **http://127.0.0.1:4080** in Firefox, Chrome o qualsiasi altro browser.

La schermata di benvenuto di Studio avvia la ricerca: fai clic su
**Inizia**, poi su **Cerca**.

## Come avvio Studio all'accensione del computer? {#how-do-i-start-studio-when-the-computer-boots}

Fai girare il server come servizio utente di systemd. Il servizio lo avvia
all'accensione e lo riavvia dopo un guasto, così Studio è sempre a una
scheda del browser. [La pagina di Studio](/studio/) rimanda al file del
servizio e ai suoi quattro comandi di installazione.

Conta più di quanto sembri. **Autopilot** cambia le luci secondo un orario,
e funziona solo finché il server è acceso.

## Posso usarlo su un Raspberry Pi senza schermo? {#can-i-run-it-on-a-raspberry-pi-with-no-screen}

Sì. Installa il server sul Pi come sopra e fallo girare come servizio. Poi
apri Studio da un telefono o da un computer della stessa rete, all'indirizzo
del Pi sulla porta 4080.

Un Pi senza schermo non ha un browser per attivare la condivisione, quindi
il servizio apre il server alla rete all'avvio. Il file del servizio ha una
seconda riga `ExecStart` per questo: usala al posto della prima.

Il server non ha password. Finché è aperto alla rete, qualsiasi
dispositivo di quella rete può controllare le luci.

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

![Studio in un browser su Linux, con le luci di due stanze e i loro colori](studio:home "Home mostra ogni luce con il suo colore, stanza per stanza")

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
collega il computer e riapri la luce.

Per agire su una stanza intera, sceglila in alto in **Home**. I pulsanti lì
spengono, o riaccendono, tutte le luci mostrate.

## Posso usare Studio dal telefono? {#can-i-use-studio-from-my-phone}

Sì. Apri **Mobile** in Studio, attiva **Condividi su questa rete** e
scansiona il codice con un telefono o un tablet sullo stesso Wi-Fi. Finché
la condivisione è attiva, qualsiasi dispositivo di questa rete può
controllare le luci.

## Posso controllare le mie luci Govee dal terminale? {#can-i-control-my-govee-lights-from-the-terminal}

Sì, con il comando `govee`. Legge i nomi che hai dato alle luci in Studio,
così una scorciatoia da tastiera del desktop può accendere la lampada della
scrivania o cambiarne il colore:

```sh
cargo install govee-toolkit-cli
govee on desk
govee color desk "#ff3d00"
govee brightness desk 40
```

Un nome corrisponde per intero e senza badare a maiuscole e minuscole:
`Desk` trova `desk`, e `des` non trova niente.
[Nomi e gruppi](/docs/targets/) mostra come controllare un gruppo di luci
con un comando, e [il riferimento](/docs/reference/) elenca ogni comando.

## Perché una luce non compare in Studio? {#why-does-a-light-not-appear-in-studio}

Controlla questi punti, in ordine:

1. **LAN Control è attivo** per quella luce, nell'app Govee Home.
2. **Il computer e la luce sono sulla stessa rete.** Un Wi-Fi ospiti, e
   alcune reti mesh, li tengono separati, anche nella stessa casa.
3. **Il firewall lascia passare le risposte.** Le luci rispondono alla
   ricerca sulla porta UDP 4002. Un firewall come ufw o firewalld che scarta
   questo traffico nasconde tutte le luci: consenti la porta UDP 4002 dalla
   tua rete locale. [Risoluzione dei problemi](/docs/troubleshooting/) dà
   le altre cause.
4. **Il modello ha LAN Control.** Cercalo nella
   [pagina dei dispositivi](/devices/).
5. **Nessun altro programma occupa la connessione che serve a Studio.** Un
   altro programma che controlla le luci può prenderla. Ferma quel
   programma, poi cerca di nuovo.

Poi fai clic su **Cerca di nuovo** nella configurazione, o su **Aggiorna** in
**Home**.

## Cos'altro può fare Studio su Linux? {#what-else-can-studio-do-on-linux}

Lo stesso server fa più che impostare un colore:

- **Libreria** tiene le tue scene, canzoni e colori preferiti a un clic.
- **Palco** riproduce spettacoli di luce a tempo con un brano.
- **Autopilot** cambia l'atmosfera di ogni stanza da solo, per tutta la sera
  o secondo un orario. Un Pi acceso tutto il giorno rispetta l'orario.
- **Live** fa seguire alle luci, in tempo reale, la musica che sente un
  microfono o un altro ingresso del computer.
