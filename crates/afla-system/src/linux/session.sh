# The desktop in a window: a screen inside a window, and XFCE on it.
# Before it: look.sh and its words; window (window.py), title, size, areas,
# layout, locale, drawing (the logo), full and leave (what it says of the full
# screen), keys, keys_leave and keys_alone (of the whole keyboard), and anyway:
# no more restarts.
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
    if ! command -v Xephyr >/dev/null || ! command -v startxfce4 >/dev/null ||
        ! python3 -c 'import gi; gi.require_version("Gtk", "3.0")' 2>/dev/null; then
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
    if grep -q Xephyr "/proc/$(cat "$one" 2>/dev/null)/cmdline" 2>/dev/null; then
        echo afla:already
        return
    fi
    logo=~/.local/share/icons/afla-linux.svg
    mkdir -p ~/.local/share/icons
    printf %s "$drawing" >"$logo"
    first_look >"$log" 2>&1
    # The network, and the screens on it, are the same for every distribution.
    number=1
    while grep -q "/tmp/.X11-unix/X$number\$" /proc/net/unix ||
        { [ -e "/tmp/.X$number-lock" ] && kill -0 $(cat "/tmp/.X$number-lock") 2>/dev/null; }; do
        number=$((number + 1))
    done
    # The app types on this keyboard, the display's fifth thing: for the mouse
    # AltGr must be what it is on the others.
    DISPLAY="$host" setxkbmap -device 5 -layout "$layout" >>"$log" 2>&1
    GDK_BACKEND=x11 python3 -c "$window" "$title" "$size" "$number" "$dark" "$areas" "$logo" \
        "$full" "$leave" "$keys" "$keys_leave" "$keys_alone" >>"$log" 2>&1 &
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
    # The window opens the menu from outside: it has to know where to ask.
    dbus-run-session -- sh -c 'echo "$DBUS_SESSION_BUS_ADDRESS" >"$0"; exec startxfce4' \
        ~/.cache/afla-desktop.bus >>"$log" 2>&1
    kill "$screen" 2>/dev/null
    # What the desktop leaves behind would keep Linux on for nothing: it is now
    # a child of what started this script.
    for one in /proc/[0-9]*; do
        if [ "$(sed 's/.*) . //; s/ .*//' "$one/stat" 2>/dev/null)" = "$PPID" ] &&
            [ "${one#/proc/}" != $$ ]; then
            kill "${one#/proc/}"
        fi
    done 2>/dev/null
}
main 2>&1 </dev/null
exit $?
