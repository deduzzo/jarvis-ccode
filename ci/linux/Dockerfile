# Ambiente per compilare e provare Jarvis CCode su Linux (anche la finestra, su schermo virtuale).
FROM rust:1-bookworm
RUN apt-get update && apt-get install -y --no-install-recommends \
      libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libxcb1-dev \
      libvulkan-dev mesa-vulkan-drivers libfontconfig-dev libfreetype-dev libasound2-dev \
      libssl-dev pkg-config cmake clang libgtk-3-dev libwebkit2gtk-4.1-dev libxdo-dev \
      xvfb xauth imagemagick bubblewrap xdg-dbus-proxy dbus-daemon dbus-tests dbus-bin git sox zsh lsof procps python3 \
    && rm -rf /var/lib/apt/lists/*
ENV CARGO_TARGET_DIR=/target
WORKDIR /src
