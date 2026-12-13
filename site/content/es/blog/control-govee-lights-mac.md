---
title: Cómo controlar mis luces Govee desde un Mac
description: Controla tus luces Govee desde un Mac por Wi-Fi con Studio, una app gratuita para macOS: instálala, activa LAN Control, encuentra las luces, colores y escenas.
summary: Instala Govee Toolkit Studio, una app gratuita para macOS en Apple silicon, y activa LAN Control para cada luz en la app Govee Home. En el primer arranque, elige Permitir cuando macOS pida acceso a la red local. Studio encuentra entonces las luces en tu Wi-Fi y controla el encendido, el brillo, el color y las escenas desde el Mac.
image_alt: Cómo controlar mis luces Govee desde un Mac, junto a un portátil con el panel de Studio en la barra de menús y una tira de luces de colores
source: 297196d93eb4608f5c1a7c4e3ec6e5506c4639c2
---

Para controlar tus luces Govee desde un Mac, instala Studio, activa
**LAN Control** para cada luz en la app Govee Home y deja que la app acceda a
tu red local en el primer arranque. Studio habla entonces con las luces por
tu propio Wi-Fi, directamente desde el Mac. Todo lleva unos minutos, y dos
pasos explican casi todas las luces que no aparecen. Los dos están más abajo.

## ¿Qué necesito antes de empezar? {#what-do-i-need-before-i-start}

Necesitas tres cosas:

1. Una luz Govee conectada al Wi-Fi. [La página de dispositivos](/devices/)
   lista los modelos que tienen LAN Control.
2. Un Mac con chip de Apple (M1 o posterior), en la misma red Wi-Fi que la
   luz.
3. La app Govee Home en tu móvil, una sola vez, para activar un interruptor.

Studio funciona sin cuenta. Cada orden va del Mac a la luz, por tu propio
Wi-Fi.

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

## ¿Cómo instalo Studio en macOS? {#how-do-i-install-studio-on-macos}

Descarga el archivo .dmg desde [la página de Studio](/studio/) y luego:

1. Abre el archivo .dmg y arrastra **Govee Toolkit Studio** a Aplicaciones.
2. Abre la app desde Aplicaciones.
3. macOS bloquea este primer arranque, porque la app no está firmada. Abre
   **Ajustes del Sistema**, luego **Privacidad y seguridad**, baja y haz
   clic en **Abrir igualmente**.

Studio se abre entonces en su propia ventana. Esto se hace una vez: los
siguientes arranques se abren directamente.

## ¿Por qué macOS pide acceso a los dispositivos de la red local? {#why-does-macos-ask-to-find-devices-on-my-local-network}

Studio busca luces en tu red local, y macOS pide ese permiso a cada app.
Elige **Permitir**.

La pantalla de bienvenida de Studio te guía: haz clic en **Empezar**, luego
en **Buscar**, y responde a la ventana de macOS. La búsqueda sigue después
de tu respuesta.

Si elegiste **No permitir**, la búsqueda no encuentra nada, aunque LAN
Control esté activado. Para cambiar tu respuesta, abre
**Ajustes del Sistema**, luego **Privacidad y seguridad**, luego
**Red local**, y activa **Govee Toolkit Studio**. El botón
**Abrir Ajustes** de la pantalla de bienvenida te lleva allí. Después haz
clic en **Buscar de nuevo**.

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

![Studio en un Mac, con las luces de dos habitaciones y sus colores](studio:home "Inicio muestra cada luz con su color, habitación por habitación")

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
internet, conecta el Mac y vuelve a abrir la luz.

Para actuar sobre una habitación entera, elígela arriba en **Inicio**. Los
botones de ahí apagan, o vuelven a encender, todas las luces mostradas.

## ¿Puedo controlar mis luces Govee desde la barra de menús del Mac? {#can-i-control-my-govee-lights-from-the-mac-menu-bar}

Sí. Al terminar la bienvenida, Studio pone un icono en la barra de menús. Un
clic abre un pequeño panel que enciende o apaga todas las luces, ajusta el
brillo y reproduce tus escenas favoritas. Un clic derecho abre Studio o lo
cierra.

![El panel de Studio en la barra de menús, con los botones Encender y Apagar, el brillo y las escenas favoritas](menu-bar-panel-dark.jpg "Un clic en el icono de la barra de menús abre el panel")

Cuando cierras la ventana, Studio sigue funcionando en la barra de menús. Un
clic en el icono del Dock trae la ventana de vuelta.

## ¿Por qué una luz no aparece en Studio? {#why-does-a-light-not-appear-in-studio}

Comprueba estos puntos, en orden:

1. **LAN Control está activado** para esa luz, en la app Govee Home.
2. **El Mac y la luz están en la misma red.** Un Wi-Fi de invitados, y
   algunas redes mesh, los separan, incluso en una misma casa.
3. **Studio tiene el permiso Red local**, en Ajustes del Sistema, Privacidad
   y seguridad, Red local.
4. **El modelo tiene LAN Control.** Búscalo en
   [la página de dispositivos](/devices/).
5. **Ningún otro programa ocupa la conexión que Studio necesita.** Otra app
   que controla las luces puede tomarla. Cierra esa app, o reinicia el Mac, y
   busca de nuevo. [Solución de problemas](/docs/troubleshooting/) lo
   explica.

Después haz clic en **Buscar de nuevo** en la configuración, o en
**Actualizar** en **Inicio**.

## ¿Qué más puede hacer Studio en un Mac? {#what-else-can-studio-do-on-a-mac}

La misma app hace que las luces sigan al Mac:

- **Live** lleva tu pantalla o tu música a las luces de una habitación, en
  tiempo real, para una película o un juego.
- **Biblioteca** deja tus escenas, canciones y colores favoritos a un clic.
- **Escenario** reproduce espectáculos de luz al ritmo de una canción.
- **Autopilot** cambia el ambiente de cada habitación por sí solo, toda la
  noche o según un horario.

![Live lleva la pantalla del Mac a las luces de una habitación](studio:live "Live envía los colores de la pantalla a cada zona de las luces")

Para usar Studio desde tu móvil, abre **Móvil**, activa
**Compartir en esta red** y escanea el código. Mientras compartes, cualquier
dispositivo de esa red puede controlar las luces.
