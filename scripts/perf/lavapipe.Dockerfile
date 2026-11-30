FROM archlinux:latest
RUN pacman -Sy --noconfirm --needed vulkan-swrast vulkan-icd-loader xorg-server-xvfb libxkbcommon-x11 libxcursor libxrandr libxi alsa-lib mesa xorg-xauth && pacman -Scc --noconfirm
