#!/usr/bin/env sh
# What the editor and its tests need on Ubuntu 24.04 or Debian 13, apart from Rust. Nothing is
# needed to compile: these are opened when the window starts.
set -eu

apt-get update
apt-get install -y --no-install-recommends \
    libx11-6 libx11-xcb1 libxcursor1 libxi6 libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 \
    libvulkan1 mesa-vulkan-drivers
