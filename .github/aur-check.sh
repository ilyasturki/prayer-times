#!/usr/bin/env bash
# Usage, as root in a fresh archlinux:base-devel container, beside the PKGBUILD: aur-check.sh <version>
set -euo pipefail
version=$1

pacman -Syu --noconfirm pacman-contrib
useradd -m builder
echo "builder ALL=(ALL) NOPASSWD: ALL" > /etc/sudoers.d/builder
chown -R builder:builder .
sudo -u builder updpkgsums
sudo -u builder makepkg --syncdeps --install --noconfirm

test "$(prayer-times --version)" = "prayer-times $version"
prayers=$(sudo -u builder prayer-times --no-geolocation --latitude 48.8566 --longitude 2.3522 \
    --timezone Europe/Paris --method FRANCE prayers --date 2026-01-01)
grep '^Fajr at ' <<< "$prayers"

package=$(pacman -Qoq /usr/bin/prayer-times)
for file in \
    /usr/share/bash-completion/completions/prayer-times \
    /usr/share/zsh/site-functions/_prayer-times \
    /usr/share/fish/vendor_completions.d/prayer-times.fish \
    /usr/lib/systemd/user/prayer-times.service \
    /usr/share/icons/hicolor/128x128/apps/prayer-times.png \
    "/usr/share/licenses/$package/LICENSE"; do
    test -s "$file" || { echo "missing $file"; exit 1; }
done
echo "$package $version installed and runs"
