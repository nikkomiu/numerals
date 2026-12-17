#!/usr/bin/env bash
# System libraries Numerals needs to build on Linux: X11/XCB and OpenGL for the editor window,
# ALSA for MIDI devices (the Launchkey pads, the app's audio and MIDI), JACK for the app, and
# D-Bus for the Secret Service (Hooktheory "Remember me").
set -euo pipefail

sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  libasound2-dev \
  libdbus-1-dev \
  libgl-dev \
  libjack-jackd2-dev \
  libx11-xcb-dev \
  libxcb1-dev \
  libxcb-dri2-0-dev \
  libxcb-icccm4-dev \
  libxcb-shape0-dev \
  libxcb-xfixes0-dev \
  libxcursor-dev \
  libxkbcommon-dev \
  libxkbcommon-x11-dev
