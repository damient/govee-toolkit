---
title: How to control my Govee lights on a Mac
description: Control your Govee lights from a Mac over Wi-Fi with Studio, a free app for macOS: install it, turn on LAN Control, find the lights, set color and scenes.
summary: Install Govee Toolkit Studio, a free app for macOS on Apple silicon, and turn on LAN Control for each light in the Govee Home app. On the first launch, choose Allow when macOS asks to reach the local network. Studio then finds the lights on your Wi-Fi and sets power, brightness, color and scenes from the Mac.
date: 2026-12-02
category: guides
tags: macos, studio, setup, lan
image: cover.jpg
image_alt: How to control my Govee lights on a Mac, beside a laptop with the menu bar panel of Studio and a strip of colored lights
cta: studio
---

To control Govee lights from a Mac, install Studio, turn on **LAN Control**
for each light in the Govee Home app, and let the app reach your local
network on its first launch. Studio then talks to the lights over your own
Wi-Fi, straight from the Mac. The whole setup takes a few minutes, and two
steps account for almost every light that does not show up. Both are below.

## What do I need before I start?

You need three things:

1. A Govee light that is on Wi-Fi. [The devices page](/devices/) lists the
   models that carry LAN Control.
2. A Mac with Apple silicon (M1 or later), on the same Wi-Fi network as the
   light.
3. The Govee Home app on your phone, once, to turn on one switch.

Studio works with no account. Each command goes from the Mac to the light,
on your own Wi-Fi.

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

## How do I install Studio on macOS?

Download the .dmg file from [the Studio page](/studio/), then:

1. Open the .dmg file and drag **Govee Toolkit Studio** into Applications.
2. Open the app from Applications.
3. macOS blocks this first launch, because the app is unsigned. Open
   **System Settings**, then **Privacy & Security**, scroll down and click
   **Open Anyway**.

Studio then opens in its own window. You do this once: the next launches
open straight away.

## Why does macOS ask to find devices on my local network?

Studio searches your local network for lights, and macOS asks each app for
that permission. Choose **Allow**.

The welcome screen of Studio walks you through it: click **Get started**,
then **Search**, and answer the macOS dialog. The search goes on after your
answer.

If you clicked **Don't Allow**, the search finds nothing, even with LAN
Control on. To change your answer, open **System Settings**, then
**Privacy & Security**, then **Local Network**, and turn on **Govee Toolkit
Studio**. The **Open Settings** button in the welcome screen takes you
there. Then click **Search again**.

## How do I find my Govee lights and put them in rooms?

After the search, Studio shows how many lights answered. Name them and put
them in rooms now, or later from **Home** with **Start setup**.

The setup has two steps:

1. **Find lights** lists the new lights on your network.
2. **Rooms** places them. Drag a light onto a room, or click the light and
   then the room. A light can be in several rooms.

Click **Finish**, and **Home** shows every light with its color, room by
room.

![Studio on a Mac, with the lights of two rooms and their colors](studio:home "Home shows each light with its color, room by room")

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
connect the Mac, then open the light again.

To act on a whole room, pick it at the top of **Home**. The buttons there
turn off, or back on, every light shown.

## Can I control my Govee lights from the Mac menu bar?

Yes. Once the welcome is done, Studio puts an icon in the menu bar. A click
opens a small panel that turns every light on or off, sets the brightness
and plays your favorite scenes. A right click opens Studio or quits.

![The menu bar panel of Studio, with the power buttons, the brightness and the favorite scenes](menu-bar-panel-dark.jpg "A click on the icon in the menu bar opens the panel")

When you close the window, Studio keeps running in the menu bar. A click on
the Dock icon brings the window back.

## Why does a light not appear in Studio?

Check these, in order:

1. **LAN Control is on** for that light, in the Govee Home app.
2. **The Mac and the light share one network.** A guest Wi-Fi, and some mesh
   setups, keep them apart, even in one house.
3. **Studio has the Local Network permission**, in System Settings, Privacy
   & Security, Local Network.
4. **The model carries LAN Control.** Look for it on
   [the devices page](/devices/).
5. **No other program holds the connection that Studio needs.** Another app
   that controls the lights can take it. Close that app, or restart the Mac,
   then search again. [Troubleshooting](/docs/troubleshooting/) explains it.

Then click **Scan again** in the setup, or **Refresh** on **Home**.

## What else can Studio do on a Mac?

The same app makes the lights follow the Mac:

- **Live** maps your screen or your music onto the lights of a room, in real
  time, for a movie or a game.
- **Library** keeps your favorite scenes, songs and colors one click away.
- **Stage** plays light shows in time with a music track.
- **Autopilot** changes the mood of each room on its own, all evening or on
  a schedule.

![Live mapping the screen of the Mac onto the lights of a room](studio:live "Live sends the colors of the screen to each zone of the lights")

To use Studio from your phone, open **Mobile**, turn on **Share on this
network**, and scan the code. While sharing is on, any device on that
network can control the lights.
