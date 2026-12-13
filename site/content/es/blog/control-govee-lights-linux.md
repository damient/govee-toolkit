---
title: Cómo controlar mis luces Govee en Linux
description: Controla tus luces Govee desde Linux por Wi-Fi con Studio: instala el servidor, activa LAN Control, abre Studio en el navegador, colores y escenas.
summary: Instala el servidor de Studio con cargo install govee-toolkit-server, arráncalo con govee-server y abre http://127.0.0.1:4080 en un navegador. Antes, activa LAN Control para cada luz en la app Govee Home. Studio encuentra entonces las luces en tu Wi-Fi y ajusta el encendido, el brillo, el color y las escenas desde Linux, sin cuenta.
image_alt: Cómo controlar mis luces Govee en Linux, junto a un terminal que arranca Studio y una tira de luces de colores
source: 22c589c7c29ca5f5a15ef702c0b25eccefd50fcf
---

Para controlar luces Govee desde Linux, instala el servidor de Studio,
activa **LAN Control** para cada luz en la app Govee Home y abre Studio en
tu navegador. El servidor habla con las luces por tu propio Wi-Fi, y el
navegador muestra la app. Dos comandos la instalan. Cuando una luz no
aparece, casi siempre es un cortafuegos que bloquea sus respuestas: ese
paso está más abajo.

## ¿Qué necesito antes de empezar? {#what-do-i-need-before-i-start}

Necesitas cuatro cosas:

1. Una luz Govee conectada al Wi-Fi. [La página de dispositivos](/devices/)
   lista los modelos que tienen LAN Control.
2. Un ordenador con Linux en la misma red Wi-Fi que la luz. Un PC de
   sobremesa, un portátil o una Raspberry Pi sirven.
3. Rust, que compila el servidor. Instálalo desde
   [rustup.rs](https://rustup.rs) si `cargo` aún no está en tu equipo.
4. La app Govee Home en tu móvil, una vez, para activar un interruptor.

Studio funciona sin cuenta. Cada comando va de tu ordenador a la luz, en tu
propia red local.

## ¿Cómo activo LAN Control? {#how-do-i-turn-on-lan-control}

Abre la app Govee Home, elige tu luz, abre sus ajustes y activa
**LAN Control**. Hazlo una vez para cada luz.

Este es el paso que la gente se salta. Sin el interruptor, la luz ignora
cualquier petición de tu red, y Studio no encuentra nada. La luz sigue
respondiendo al móvil, así que nada parece ir mal.

Si el interruptor no está en los ajustes, comprueba que la luz está en Wi-Fi
en la app Govee Home, desenchúfala, vuelve a enchufarla y mira otra vez tras
unos 30 minutos.
[Solución de problemas](/docs/troubleshooting/#the-lan-control-switch-is-missing)
da los detalles.

## ¿Cómo instalo Studio en Linux? {#how-do-i-install-studio-on-linux}

En Linux, Studio funciona como un pequeño servidor que abres en un
navegador. Instálalo y arráncalo desde un terminal:

```sh
cargo install govee-toolkit-server
govee-server
```

La primera instalación compila el servidor, lo que tarda unos minutos.
Después abre **http://127.0.0.1:4080** en Firefox, Chrome o cualquier otro
navegador.

La pantalla de bienvenida de Studio inicia la búsqueda: haz clic en
**Empezar** y luego en **Buscar**.

## ¿Cómo arranco Studio al encender el ordenador? {#how-do-i-start-studio-when-the-computer-boots}

Ejecuta el servidor como servicio de usuario de systemd. El servicio lo
arranca al encender y lo reinicia tras un fallo, y Studio queda siempre a
una pestaña del navegador. [La página de Studio](/studio/) enlaza el
archivo del servicio y sus cuatro comandos de instalación.

Esto importa más de lo que parece. **Autopilot** cambia las luces según un
horario, y solo funciona mientras el servidor funciona.

## ¿Puedo usarlo en una Raspberry Pi sin pantalla? {#can-i-run-it-on-a-raspberry-pi-with-no-screen}

Sí. Instala el servidor en la Pi como arriba y ejecútalo como servicio.
Después abre Studio desde un móvil o un ordenador de la misma red, en la
dirección de la Pi y el puerto 4080.

Una Pi sin pantalla no tiene navegador para activar el uso compartido, así
que el servicio abre el servidor a la red al arrancar. El archivo del
servicio trae una segunda línea `ExecStart` para eso: úsala en lugar de la
primera.

El servidor no tiene contraseña. Mientras está abierto a la red, cualquier
dispositivo de esa red puede controlar las luces.

## ¿Cómo encuentro mis luces Govee y las pongo en habitaciones? {#how-do-i-find-my-govee-lights-and-put-them-in-rooms}

Tras la búsqueda, Studio muestra cuántas luces han respondido. Ponles nombre
y colócalas en habitaciones ahora, o más tarde desde **Inicio** con
**Empezar la configuración**.

La configuración tiene dos pasos:

1. **Buscar luces** lista las luces nuevas de tu red.
2. **Habitaciones** las coloca. Arrastra una luz a una habitación, o haz clic
   en la luz y luego en la habitación. Una luz puede estar en varias
   habitaciones.

Haz clic en **Terminar**, e **Inicio** muestra cada luz con su color,
habitación por habitación.

![Studio en un navegador en Linux, con las luces de dos habitaciones y sus colores](studio:home "Inicio muestra cada luz con su color, habitación por habitación")

## ¿Cómo cambio el color, el brillo y la escena? {#how-do-i-change-the-color-brightness-and-scene}

En **Inicio**, el interruptor de una luz la enciende o la apaga, y el
deslizador ajusta su brillo. Un clic en la luz abre sus controles, en
pestañas:

| Pestaña | Qué hace |
| ------- | -------- |
| **Color** | Un color de la rueda, un blanco más cálido o más frío, el brillo. |
| **Escenas** | Las escenas listas del modelo, por categoría. |
| **Música** | Los efectos musicales de una luz con micrófono. |
| **Segmentos** | Un color por zona, en una tira que tiene zonas. |
| **Dibujo** | Un color por LED, pintado a mano. |
| **Preajustes** | Tus propios colores y dibujos, guardados para más tarde. |

Las pestañas dependen del modelo: una lámpara sin zonas no tiene la pestaña
**Segmentos**.

![Los controles de una lámpara de mesa, en la pestaña Escenas](studio:panel "La pestaña Escenas lista las escenas de la luz, por categoría")

La lista de escenas llega de internet la primera vez que la abres para un
modelo. Si la pestaña **Escenas** indica que las escenas se cargan desde
internet, conecta el ordenador y vuelve a abrir la luz.

Para actuar sobre una habitación entera, elígela arriba en **Inicio**. Los
botones de ahí apagan, o vuelven a encender, todas las luces mostradas.

## ¿Puedo usar Studio desde mi móvil? {#can-i-use-studio-from-my-phone}

Sí. Abre **Móvil** en Studio, activa **Compartir en esta red** y escanea el
código con un móvil o una tableta en el mismo Wi-Fi. Mientras compartes,
cualquier dispositivo de esa red puede controlar las luces.

## ¿Puedo controlar mis luces Govee desde el terminal? {#can-i-control-my-govee-lights-from-the-terminal}

Sí, con el comando `govee`. Lee los nombres que diste a las luces en
Studio, así que un atajo de teclado de tu escritorio puede encender la
lámpara de la mesa o cambiar su color:

```sh
cargo install govee-toolkit-cli
govee on desk
govee color desk "#ff3d00"
govee brightness desk 40
```

Un nombre coincide entero y sin importar mayúsculas: `Desk` encuentra
`desk`, y `des` no encuentra nada. [Nombres y grupos](/docs/targets/)
muestra cómo controlar un grupo de luces con un comando, y
[la referencia](/docs/reference/) lista todos los comandos.

## ¿Por qué una luz no aparece en Studio? {#why-does-a-light-not-appear-in-studio}

Comprueba estos puntos, en orden:

1. **LAN Control está activado** para esa luz, en la app Govee Home.
2. **El ordenador y la luz están en la misma red.** Un Wi-Fi de invitados, y
   algunas redes mesh, los separan, incluso en una misma casa.
3. **Tu cortafuegos deja pasar las respuestas.** Las luces responden a la
   búsqueda en el puerto UDP 4002. Un cortafuegos como ufw o firewalld que
   descarta ese tráfico oculta todas las luces: permite el puerto UDP 4002
   desde tu red local. [Solución de problemas](/docs/troubleshooting/) da
   las demás causas.
4. **El modelo tiene LAN Control.** Búscalo en
   [la página de dispositivos](/devices/).
5. **Ningún otro programa ocupa la conexión que Studio necesita.** Otro
   programa que controla las luces puede tomarla. Detén ese programa y
   busca de nuevo.

Después haz clic en **Buscar de nuevo** en la configuración, o en
**Actualizar** en **Inicio**.

## ¿Qué más puede hacer Studio en Linux? {#what-else-can-studio-do-on-linux}

El mismo servidor hace más que poner un color:

- **Biblioteca** deja tus escenas, canciones y colores favoritos a un clic.
- **Escenario** reproduce espectáculos de luz al ritmo de una canción.
- **Autopilot** cambia el ambiente de cada habitación por sí solo, toda la
  noche o según un horario. Una Pi encendida todo el día mantiene el
  horario.
- **Live** hace que las luces sigan en tiempo real la música que oye un
  micrófono u otra entrada del ordenador.
