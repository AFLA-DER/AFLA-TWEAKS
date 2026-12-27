# The desktop in a window: a screen inside a window, and XFCE on it.
# Before it: size, dpi, layout, locale, title, and anyway: no more restarts.
log=~/.cache/afla-desktop.log
one=~/.cache/afla-desktop.pid

# Which copy is in the clipboard of a screen.
stamp() {
    timeout 2 xclip -d "$1" -selection clipboard -o -t TIMESTAMP 2>/dev/null | cksum
}

pass() {
    text=$(timeout 5 xclip -d "$1" -selection clipboard -o -t UTF8_STRING 2>/dev/null; echo x)
    text=${text%x}
    [ -n "$text" ] && printf %s "$text" | xclip -d "$2" -selection clipboard -i
}

# Text copied in Windows can be pasted on the desktop, and the other way.
share_clipboard() {
    there=$(stamp "$host")
    here=$(stamp "$DISPLAY")
    while kill -0 "$screen" 2>/dev/null; do
        sleep 1
        now=$(stamp "$host")
        if [ "$now" != "$there" ]; then
            pass "$host" "$DISPLAY"
        elif [ "$(stamp "$DISPLAY")" != "$here" ]; then
            pass "$DISPLAY" "$host"
        else
            continue
        fi
        there=$(stamp "$host")
        here=$(stamp "$DISPLAY")
    done
}

main() {
    cd ~ || return
    mkdir -p ~/.cache
    host=${DISPLAY:-:0}
    if ! command -v Xephyr >/dev/null || ! command -v startxfce4 >/dev/null; then
        echo afla:missing
        return 1
    fi
    if [ ! -S "/tmp/.X11-unix/X${host#:}" ]; then
        echo afla:windowless
        return 1
    fi
    # Started again while its virtual machine was still on, WSL sometimes shows
    # windows that cannot be seen: only a restart of the machine helps.
    if [ -z "$anyway" ] && grep -q 'use_gfxredir = 0' /mnt/wslg/weston.log 2>/dev/null; then
        echo afla:stale
        return 1
    fi
    if [ "$(cat "/proc/$(cat "$one" 2>/dev/null)/comm" 2>/dev/null)" = Xephyr ]; then
        echo afla:already
        return
    fi
    # Letters as large as Windows' own, until the person chooses.
    xfce=~/.config/xfce4/xfconf/xfce-perchannel-xml
    if [ ! -e "$xfce" ]; then
        mkdir -p "$xfce"
        cat >"$xfce/xsettings.xml" <<END
<?xml version="1.0" encoding="UTF-8"?>
<channel name="xsettings" version="1.0">
  <property name="Xft" type="empty">
    <property name="DPI" type="int" value="$dpi"/>
  </property>
</channel>
END
    fi
    number=1
    while [ -e "/tmp/.X$number-lock" ] && kill -0 $(cat "/tmp/.X$number-lock") 2>/dev/null; do
        number=$((number + 1))
    done
    Xephyr ":$number" -screen "$size" -resizeable -title "$title" >"$log" 2>&1 &
    screen=$!
    echo "$screen" >"$one"
    # Without this, some programs would open among Windows' own.
    unset WAYLAND_DISPLAY
    export DISPLAY=":$number" XDG_SESSION_TYPE=x11 GDK_BACKEND=x11 QT_QPA_PLATFORM=xcb \
        SDL_VIDEODRIVER=x11 MOZ_ENABLE_WAYLAND=0
    if locale -a 2>/dev/null | grep -qix "$(echo "$locale" | sed 's/UTF-8/utf8/')"; then
        export LANG="$locale" LANGUAGE="${locale%%_*}"
    fi
    tries=0
    until setxkbmap -layout "$layout" 2>/dev/null; do
        tries=$((tries + 1))
        if [ "$tries" -gt 50 ] || ! kill -0 "$screen" 2>/dev/null; then
            tail -n 3 "$log"
            kill "$screen" 2>/dev/null
            return 1
        fi
        sleep 0.1
    done
    # Each keyboard has its own map, and the first key takes the one of its own.
    for device in 3 4 5 6 7 8 9; do
        setxkbmap -device "$device" -layout "$layout" 2>/dev/null
    done
    share_clipboard >/dev/null 2>&1 &
    echo afla:open
    dbus-run-session -- startxfce4 >>"$log" 2>&1
    kill "$screen" 2>/dev/null
}
main 2>&1 </dev/null
exit $?
