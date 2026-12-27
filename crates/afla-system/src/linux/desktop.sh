# The desktop, a browser and the window that holds them.
# Before it: with (what installs programs here), packages, locale.
main() {
    # The app reads what they say.
    export LC_ALL=C.UTF-8
    case "$with" in
    apt)
        export DEBIAN_FRONTEND=noninteractive
        # Just installed, it may be updating itself.
        set -- -y -q -o DPkg::Lock::Timeout=300
        # Stopped halfway the last time, it has something to finish first.
        dpkg --configure -a || return
        apt-get "$@" update || return
        apt-get "$@" --no-install-recommends -o APT::Status-Fd=3 install $packages 3>&1 || return
        ;;
    dnf) dnf -y --setopt=install_weak_deps=False install $packages || return ;;
    zypper) zypper --non-interactive install --no-recommends $packages || return ;;
    pacman)
        # A new Arch has no keys until its terminal opens the first time.
        pacman-key --init && pacman-key --populate || return
        pacman -Syu --noconfirm --needed $packages || return
        ;;
    *) return 1 ;;
    esac
    # Where languages are made on the spot.
    if [ -f /etc/locale.gen ] && ! grep -q "^$locale" /etc/locale.gen; then
        echo "$locale UTF-8" >>/etc/locale.gen
        locale-gen
    fi
    command -v Xephyr >/dev/null && command -v startxfce4 >/dev/null &&
        python3 -c 'import gi; gi.require_version("Gtk", "3.0")'
}
main 2>&1 </dev/null
exit $?
