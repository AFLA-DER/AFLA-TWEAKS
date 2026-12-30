# The window the desktop lives in: a title bar of today around a screen.
# WSL's own bar is from another time, and the screen alone would wear it.
import ctypes
import os
import signal
import socket
import subprocess
import sys

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_version("GdkX11", "3.0")
from gi.repository import Gdk, GdkPixbuf, GdkX11, GLib, Gtk

name, size, number, dark, areas, logo, full_words, leave_words = sys.argv[1:9]
keys_words, keys_leave_words, keys_alone_words = sys.argv[9:12]
back, text = ("#1b1b1e", "#f4f4f5") if dark == "yes" else ("#f1f1f2", "#18181a")
CSS = """
* { font-family: "Inter", "Noto Sans", sans-serif; }
window, .screen { background: BACK; }
decoration { background: BACK; box-shadow: none; border: none; border-radius: 0; }
window.whole decoration { padding: 0; margin: 0; }
headerbar { min-height: 40px; padding: 0; border: none; border-radius: 0; box-shadow: none;
  background: BACK; color: TEXT; }
headerbar .title { font-size: 13px; font-weight: 600; }
headerbar:backdrop .title, headerbar:backdrop button { opacity: 0.6; }
headerbar image.logo { margin: 0 4px 0 12px; }
headerbar button { min-width: 46px; min-height: 40px; padding: 0; margin: 0; border: none;
  border-radius: 0; background: none; box-shadow: none; text-shadow: none;
  -gtk-icon-shadow: none; color: TEXT; }
headerbar button:hover { background: alpha(TEXT, 0.1); }
headerbar button.window-close:hover { background: #c42b1c; color: #ffffff; }
.hint { background: BACK; }
.hint label { padding: 10px 18px; font-size: 13px; color: TEXT; }
"""

pointer = ctypes.c_void_p
x11 = ctypes.CDLL("libX11.so.6")
xrandr = ctypes.CDLL("libXrandr.so.2")
x11.XOpenDisplay.restype = pointer
x11.XDefaultVisual.restype = pointer
x11.XDefaultRootWindow.restype = ctypes.c_ulong
x11.XVisualIDFromVisual.restype = ctypes.c_ulong
host = pointer(x11.XOpenDisplay(None))

# The whole keyboard, Windows' own keys too: the app holds it while this window
# is in front and says here each key that goes down or up.
try:
    xtst = ctypes.CDLL("libXtst.so.6")
except OSError:
    xtst = None
typist = pointer(x11.XOpenDisplay(None))
# The app, what it said so far of a word, and whether it holds the keyboard.
app, rest, keys = None, b"", False
# The keys down, and whether the Windows key is down and nothing else was.
held, alone, SUPER = set(), False, (125, 126)
# As on Windows, that key opens the menu; unless the person gave it something
# else to do.
MENU = """
export DISPLAY=":$0" DBUS_SESSION_BUS_ADDRESS="$(cat ~/.cache/afla-desktop.bus)"
xfconf-query -c xfce4-keyboard-shortcuts -p /commands/custom/Super_L >/dev/null ||
    xfce4-popup-whiskermenu || xfce4-popup-applicationsmenu
"""

style = Gtk.CssProvider()
style.load_from_data(CSS.replace("BACK", back).replace("TEXT", text).encode())
Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(), style, 900)
settings = Gtk.Settings.get_default()
settings.props.gtk_application_prefer_dark_theme = dark == "yes"
settings.props.gtk_titlebar_double_click = "none"

window = Gtk.Window(title=name)
bar = Gtk.HeaderBar(title=name, has_subtitle=False)
window.set_titlebar(bar)
window.set_default_size(*map(int, size.split("x")))
screen = Gtk.DrawingArea()
screen.get_style_context().add_class("screen")
# The screen inside only fits in a window with the display's own colors.
plain = x11.XVisualIDFromVisual(pointer(x11.XDefaultVisual(host, 0)))
screen.set_visual(GdkX11.X11Screen.lookup_visual(Gdk.Screen.get_default(), plain))
# How to leave the full screen, for a moment: the bar with the button is away.
# Not a window of its own, which would take the keys.
hint = Gtk.EventBox(halign=Gtk.Align.CENTER, valign=Gtk.Align.START, margin_top=24)
hint.get_style_context().add_class("hint")
hint.add(Gtk.Label(visible=True))
hint.set_no_show_all(True)
over = Gtk.Overlay()
over.add(screen)
over.add_overlay(hint)
window.add(over)

try:
    image = Gtk.Image.new_from_pixbuf(GdkPixbuf.Pixbuf.new_from_file_at_size(logo, 18, 18))
    image.get_style_context().add_class("logo")
    bar.pack_start(image)
except GLib.Error:
    pass


def monitor():
    return Gdk.Display.get_default().get_monitor_at_window(window.get_window())


def work_area():
    """The part of the monitor Windows' taskbar leaves free: WSL doesn't say it."""
    display = Gdk.Display.get_default()
    all = [display.get_monitor(at) for at in range(display.get_n_monitors())]
    here = monitor()
    rect = here.get_geometry()
    all.sort(key=lambda one: (one.get_geometry().x, one.get_geometry().y))
    insets = [[float(part) for part in one.split(",")] for one in areas.split(";") if one]
    left, top, right, bottom = insets[all.index(here)] if len(insets) == len(all) else [0] * 4
    return (
        rect.x + round(rect.width * left),
        rect.y + round(rect.height * top),
        round(rect.width * (1 - left - right)),
        round(rect.height * (1 - top - bottom)),
    )


hiding = 0
before = None
# It was as large as the monitor when it went full screen.
was_whole = False
full = False


def place():
    # `get_position` takes away a frame that WSL declares and doesn't draw: the
    # window would come back higher and more to the left each time.
    x, y = window.get_position()
    _, left, top = window.get_window().get_origin()
    frame = window.get_window().get_root_origin()
    return (x + left - frame.x, y + top - frame.y) + tuple(window.get_size())


def whole(on):
    """As large as the monitor and back. WSL's own way puts it in the wrong place."""
    global before
    classes = window.get_style_context()
    if on:
        before = before or place()
        classes.add_class("whole")
        x, y, wide, high = work_area()
        rect = (x, y, wide, high - bar.get_preferred_height()[1])
    else:
        classes.remove_class("whole")
        rect, before = before, None
    window.move(rect[0], rect[1])
    window.resize(rect[2], rect[3])
    largest.set_image(symbol("window-restore" if on else "window-maximize"))


def say(words):
    global hiding
    hint.get_child().set_text(words)
    hint.show()
    # Over the screen inside, which is a window of the display's.
    hint.get_window().ensure_native()
    hint.get_window().raise_()
    if hiding:
        GLib.source_remove(hiding)
    hiding = GLib.timeout_add(3500, hush)


def hush(*_):
    global hiding
    if hiding:
        GLib.source_remove(hiding)
    hiding = 0
    hint.hide()
    return False


def explain(one, words):
    """Says what a button does while the mouse is on it. Not with a tooltip: WSL
    puts that in front of the window, and the keys go there."""
    one.get_accessible().set_name(words)
    one.connect("enter-notify-event", lambda *_: say(words))
    # The bar goes away with the full screen, whose own writing stays.
    one.connect("leave-notify-event", lambda *_: hint.get_child().get_text() == words and hush())


def full_screen():
    """Only the desktop, over Windows' taskbar too; the second time, as it was."""
    global before, was_whole, full
    full = not full
    if full:
        was_whole = before is not None
        before = before or place()
        window.get_style_context().add_class("whole")
        bar.hide()
        rect = monitor().get_geometry()
        window.move(rect.x, rect.y)
        window.resize(rect.width, rect.height)
        window.set_keep_above(True)
        say(keys_leave_words if keys else leave_words)
    else:
        tell_app("leave")
        hush()
        window.set_keep_above(False)
        bar.show()
        whole(was_whole)


def symbol(what):
    return Gtk.Image.new_from_icon_name(what + "-symbolic", Gtk.IconSize.MENU)


def button(what, act):
    one = Gtk.Button(image=symbol(what), can_focus=False)
    one.get_style_context().add_class(what)
    one.connect("clicked", lambda *_: act())
    bar.pack_end(one)
    return one


button("window-close", window.close)
largest = button("window-maximize", lambda: whole(before is None))
button("window-minimize", window.iconify)
explain(button("view-fullscreen", full_screen), full_words)
if xtst:
    explain(button("input-keyboard", lambda: ask_keyboard()), keys_words)

# Ctrl + Alt + Enter: the keys go to the screen inside, so it is asked to the
# display. With Num and Caps Lock on it is another shortcut for it.
RETURN, CTRL_ALT, LOCKS = 0xFF0D, 4 | 8, (0, 2, 16, 2 | 16)


def take_shortcut():
    code = x11.XKeysymToKeycode(host, ctypes.c_ulong(RETURN))
    mine = ctypes.c_ulong(window.get_window().get_xid())
    for lock in LOCKS:
        x11.XGrabKey(host, code, CTRL_ALT | lock, mine, 0, 1, 1)
    x11.XFlush(host)
    GLib.io_add_watch(x11.XConnectionNumber(host), GLib.IO_IN, shortcut)


def shortcut(*_):
    event = (ctypes.c_long * 24)()
    while x11.XPending(host):
        x11.XNextEvent(host, event)
        # KeyPress: only the shortcut is asked for.
        if ctypes.cast(event, ctypes.POINTER(ctypes.c_int))[0] == 2:
            full_screen()
    return True


def wait_for_app():
    """The app comes here once the desktop is open; a new one takes the place."""
    file = os.path.expanduser("~/.cache/afla-desktop.sock")
    if os.path.lexists(file):
        os.unlink(file)
    door = socket.socket(socket.AF_UNIX)
    door.bind(file)
    door.listen()

    def comes(*_):
        global app, rest
        if app:
            app.shutdown(socket.SHUT_RDWR)
            leave_app()
        app, rest = door.accept()[0], b""
        app.setblocking(False)
        GLib.io_add_watch(app.fileno(), GLib.IO_IN | GLib.IO_HUP, app_says, app)
        return True

    GLib.io_add_watch(door.fileno(), GLib.IO_IN, comes)


def leave_app():
    global app
    app = None
    whole_keyboard(False)


def tell_app(word):
    if app:
        try:
            app.send(word.encode() + b"\n")
        except OSError:
            pass


def app_says(_, __, one):
    """A key down (+30) or up (-30), all of them up, the whole keyboard on, off."""
    global rest
    if one is not app:
        one.close()
        return False
    try:
        said = app.recv(4096)
    except BlockingIOError:
        return True
    except OSError:
        said = b""
    if not said:
        one.close()
        leave_app()
        return False
    *words, rest = (rest + said).split(b"\n")
    for word in words:
        if word[:1] in (b"+", b"-"):
            press(int(word[1:]), word[:1] == b"+")
            # Answered once the display has it.
            tell_app("ok")
        elif word == b"up":
            let_go()
        else:
            whole_keyboard(word == b"on")
    return True


def ask_keyboard():
    if app:
        tell_app("enter")
    else:
        say(keys_alone_words)


def whole_keyboard(on):
    global keys
    let_go()
    if keys != on:
        keys = on
        if full != on:
            full_screen()


def press(code, down):
    global alone
    if down:
        held.add(code)
        alone = code in SUPER and len(held) == 1
    else:
        held.discard(code)
    # As if it was typed: the mouse knows of Ctrl and Shift too.
    xtst.XTestFakeKeyEvent(typist, code + 8, down, ctypes.c_ulong(0))
    x11.XSync(typist, 1)
    if alone and not down:
        alone = False
        subprocess.Popen(["sh", "-c", MENU, number], stderr=subprocess.DEVNULL)


def let_go():
    global alone
    alone = False
    for code in list(held):
        press(code, False)


def pressed(_, event):
    # The bar has no window of its own: its clicks are the frame's.
    twice = event.type == Gdk.EventType.DOUBLE_BUTTON_PRESS and event.button == 1
    if twice and event.window == window.get_window():
        whole(before is None)
    return twice


def changed(_, event):
    if event.new_window_state & Gdk.WindowState.MAXIMIZED and not full:
        window.unmaximize()
        GLib.timeout_add(100, lambda: before is None and whole(True))
    return False


def inside():
    """The window of the screen, a child of ours that GTK doesn't know."""
    root, parent, all, count = ctypes.c_ulong(), ctypes.c_ulong(), pointer(), ctypes.c_uint()
    mine = ctypes.c_ulong(screen.get_window().get_xid())
    refs = map(ctypes.byref, (root, parent, all, count))
    x11.XQueryTree(host, mine, *refs)
    if not count.value:
        return None
    found = ctypes.cast(all, ctypes.POINTER(ctypes.c_ulong))[count.value - 1]
    x11.XFree(all)
    return ctypes.c_ulong(found)


waiting = 0


def fit():
    global waiting
    waiting = 0
    if one := inside():
        scale = screen.get_scale_factor()
        wide, high = screen.get_allocated_width(), screen.get_allocated_height()
        x11.XMoveResizeWindow(host, one, 0, 0, wide * scale, high * scale)
        x11.XFlush(host)
        GLib.timeout_add(200, tell)
    return False


def tell():
    # The screen says its new size to the desktop only when somebody asks it.
    if display := x11.XOpenDisplay((":" + number).encode()):
        root = ctypes.c_ulong(x11.XDefaultRootWindow(pointer(display)))
        xrandr.XRRGetScreenResources(pointer(display), root)
        x11.XCloseDisplay(pointer(display))
    return False


def sized(*_):
    # Once it stops: the desktop draws everything again each time.
    global waiting
    if waiting:
        GLib.source_remove(waiting)
    waiting = GLib.timeout_add(80, fit)


def focus(*_):
    # The keys go to the desktop, not to its bar.
    if window.is_active() and (one := inside()):
        x11.XSetInputFocus(host, one, 2, ctypes.c_ulong(0))
        x11.XFlush(host)
        if keys:
            say(keys_leave_words)
    return False


window.set_position(Gtk.WindowPosition.CENTER)
window.show_all()
screen.get_window().ensure_native()
Gdk.Display.get_default().sync()
scale = screen.get_scale_factor()
wide, high = screen.get_allocated_width() * scale, screen.get_allocated_height() * scale
# Without `-noreset` it would forget the keyboard's layout as soon as the
# program that sets it ends, being the only one there. Ctrl + Shift would keep
# the mouse inside. `-parent` counts for the `-screen` after it.
server = subprocess.Popen(
    ["Xephyr", ":" + number, "-noreset", "-resizeable", "-no-host-grab"]
    + ["-parent", hex(screen.get_window().get_xid()), "-screen", "%dx%d" % (wide, high)]
)
screen.connect("size-allocate", sized)
window.connect("window-state-event", changed)
window.connect("notify::is-active", lambda *_: GLib.timeout_add(30, focus))
window.connect("button-press-event", pressed)
window.connect("destroy", lambda *_: server.terminate())
GLib.timeout_add(500, focus)
take_shortcut()
wait_for_app()
GLib.child_watch_add(GLib.PRIORITY_DEFAULT, server.pid, lambda *_: Gtk.main_quit())
signal.signal(signal.SIGTERM, lambda *_: server.terminate())
GLib.timeout_add(500, lambda: True)
Gtk.main()
