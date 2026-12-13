---
title: How to control my Govee lights on Linux
description: Control your Govee lights from Linux over Wi-Fi with Studio: install the server, turn on LAN Control, open Studio in a browser, set color and scenes.
summary: Install the Studio server with cargo install govee-toolkit-server, start it with govee-server, and open http://127.0.0.1:4080 in a browser. Turn on LAN Control for each light in the Govee Home app first. Studio then finds the lights on your Wi-Fi and sets power, brightness, color and scenes from Linux, with no account.
date: 2026-12-05
category: guides
tags: linux, studio, setup, lan
image: cover.jpg
image_alt: How to control my Govee lights on Linux, beside a terminal that starts Studio and a strip of colored lights
cta: studio
---

To control Govee lights from Linux, install the Studio server, turn on
**LAN Control** for each light in the Govee Home app, and open Studio in your
browser. The server talks to the lights over your own Wi-Fi, and the browser
shows the app. Two commands install it. A firewall that drops one kind of
traffic explains most of the lights that do not show up: that step is below.

## What do I need before I start?

You need four things:

1. A Govee light that is on Wi-Fi. [The devices page](/devices/) lists the
   models that carry LAN Control.
2. A Linux computer on the same Wi-Fi network as the light. A desktop, a
   laptop or a Raspberry Pi all do.
3. Rust, which builds the server. Install it from
   [rustup.rs](https://rustup.rs) if `cargo` is not on your machine yet.
4. The Govee Home app on your phone, once, to turn on one switch.

Studio works with no account. Each command goes from your computer to the
light, on your own network.

## How do I turn on LAN Control?

Open the Govee Home app, select your light, open its settings, then turn on
**LAN Control**. Do this once for each light.

This is the step people skip. Without the switch, the light ignores every
request from your network, and Studio has nothing to find. The light still
works from the phone, so nothing looks wrong.

If the switch is not in the settings, check that the light is on Wi-Fi in
the Govee Home app, unplug it, plug it back in, and look again after about
30 minutes. [Troubleshooting](/docs/troubleshooting/#the-lan-control-switch-is-missing)
has the details.

## How do I install Studio on Linux?

On Linux, Studio runs as a small server that you open in a browser. Install
it and start it from a terminal:

```sh
cargo install govee-toolkit-server
govee-server
```

The first install compiles the server, which takes a few minutes. Then open
**http://127.0.0.1:4080** in Firefox, Chrome or any other browser.

The welcome screen of Studio starts the search: click **Get started**, then
**Search**.

## How do I start Studio when the computer boots?

Run the server as a systemd user service. The service starts it at boot and
restarts it after a failure, so Studio is always one browser tab away.
[The Studio page](/studio/) links to the service file and its four setup
commands.

This matters more than it looks. **Autopilot** changes the lights on a
schedule, and it runs only while the server runs.

## Can I run it on a Raspberry Pi with no screen?

Yes. Install the server on the Pi as above, and run it as a service. Then
open Studio from a phone or a computer of the same network, at the address
of the Pi on port 4080.

A Pi with no screen has no browser to switch sharing on, so the service
opens the server to the network at start. The service file carries a second
`ExecStart` line for that: use it in place of the first.

The server has no password. While it is open to the network, any device on
that network can control the lights.

## How do I find my Govee lights and put them in rooms?

After the search, Studio shows how many lights answered. Name them and put
them in rooms now, or later from **Home** with **Start setup**.

The setup has two steps:

1. **Find lights** lists the new lights on your network.
2. **Rooms** places them. Drag a light onto a room, or click the light and
   then the room. A light can be in several rooms.

Click **Finish**, and **Home** shows every light with its color, room by
room.

![Studio in a browser on Linux, with the lights of two rooms and their colors](studio:home "Home shows each light with its color, room by room")

## How do I change the color, brightness and scene?

On **Home**, the switch on a light turns it on or off, and the slider sets
its brightness. A click on the light opens its controls, in tabs:

| Tab | What it does |
| --- | ------------ |
| **Color** | A color from the wheel, a white temperature, the brightness. |
| **Scenes** | The ready-made scenes of the model, by category. |
| **Music** | The music effects of a light with a microphone. |
| **Segments** | One color per zone, on a strip that has zones. |
| **Draw** | One color per LED, painted by hand. |
| **Presets** | Your own colors and drawings, saved for later. |

The tabs depend on the model: a lamp with no zones shows no **Segments**
tab.

![The controls of a table lamp, on the Scenes tab](studio:panel "The Scenes tab lists the scenes of the light, by category")

The scene list comes from the internet the first time you open it for a
model. If the **Scenes** tab says that scenes load from the internet,
connect the computer, then open the light again.

To act on a whole room, pick it at the top of **Home**. The buttons there
turn off, or back on, every light shown.

## Can I use Studio from my phone?

Yes. Open **Mobile** in Studio, turn on **Share on this network**, and scan
the code with a phone or a tablet on the same Wi-Fi. While sharing is on,
any device on that network can control the lights.

## Can I control my Govee lights from the terminal?

Yes, with the `govee` command. It reads the names that you gave the lights
in Studio, so a keyboard shortcut of your desktop can turn on the desk lamp
or change its color:

```sh
cargo install govee-toolkit-cli
govee on desk
govee color desk "#ff3d00"
govee brightness desk 40
```

A name matches whole and ignores case: `Desk` finds `desk`, and `des` finds
nothing. [Names and groups](/docs/targets/) shows how to drive a group of
lights with one command, and [the reference](/docs/reference/) lists every
command.

## Why does a light not appear in Studio?

Check these, in order:

1. **LAN Control is on** for that light, in the Govee Home app.
2. **The computer and the light share one network.** A guest Wi-Fi, and some
   mesh setups, keep them apart, even in one house.
3. **Your firewall lets the answers in.** The lights answer the search on
   UDP port 4002. A firewall such as ufw or firewalld that drops this
   traffic hides every light: allow UDP port 4002 from your local network.
   [Troubleshooting](/docs/troubleshooting/) has the other causes.
4. **The model carries LAN Control.** Look for it on
   [the devices page](/devices/).
5. **No other program holds the connection that Studio needs.** Another
   program that controls the lights can take it. Stop that program, then
   search again.

Then click **Scan again** in the setup, or **Refresh** on **Home**.

## What else can Studio do on Linux?

The same server does more than set a color:

- **Library** keeps your favorite scenes, songs and colors one click away.
- **Stage** plays light shows in time with a music track.
- **Autopilot** changes the mood of each room on its own, all evening or on
  a schedule. A Pi that runs all day keeps the schedule.
- **Live** makes the lights follow the music that a microphone or another
  input of the computer hears, in real time.
