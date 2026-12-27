# The window the desktop lives in: a title bar of today around a screen.
# WSL's own bar is from another time, and the screen alone would wear it.
import ctypes
import signal
import subprocess
import sys

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_version("GdkX11", "3.0")
from gi.repository import Gdk, GdkPixbuf, GdkX11, GLib, Gtk

name, size, number, dark, areas, logo = sys.argv[1:7]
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
headerbar button.close:hover { background: #c42b1c; color: #ffffff; }
"""

pointer = ctypes.c_void_p
x11 = ctypes.CDLL("libX11.so.6")
xrandr = ctypes.CDLL("libXrandr.so.2")
x11.XOpenDisplay.restype = pointer
x11.XDefaultVisual.restype = pointer
x11.XDefaultRootWindow.restype = ctypes.c_ulong
x11.XVisualIDFromVisual.restype = ctypes.c_ulong
host = pointer(x11.XOpenDisplay(None))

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
window.add(screen)

try:
    image = Gtk.Image.new_from_pixbuf(GdkPixbuf.Pixbuf.new_from_file_at_size(logo, 18, 18))
    image.get_style_context().add_class("logo")
    bar.pack_start(image)
except GLib.Error:
    pass


def work_area():
    """The part of the monitor Windows' taskbar leaves free: WSL doesn't say it."""
    display = Gdk.Display.get_default()
    all = [display.get_monitor(at) for at in range(display.get_n_monitors())]
    here = display.get_monitor_at_window(window.get_window())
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


before = None


def whole(on):
    """As large as the monitor and back. WSL's own way puts it in the wrong place."""
    global before
    classes = window.get_style_context()
    if on:
        before = window.get_position() + window.get_size()
        classes.add_class("whole")
        x, y, wide, high = work_area()
        rect = (x, y, wide, high - bar.get_allocated_height())
    else:
        classes.remove_class("whole")
        rect, before = before, None
    window.move(rect[0], rect[1])
    window.resize(rect[2], rect[3])
    largest.set_image(symbol("restore" if on else "maximize"))


def symbol(what):
    return Gtk.Image.new_from_icon_name("window-%s-symbolic" % what, Gtk.IconSize.MENU)


def button(what, act):
    one = Gtk.Button(image=symbol(what), can_focus=False)
    one.get_style_context().add_class(what)
    one.connect("clicked", lambda *_: act())
    bar.pack_end(one)
    return one


button("close", window.close)
largest = button("maximize", lambda: whole(before is None))
button("minimize", window.iconify)


def pressed(_, event):
    # The bar has no window of its own: its clicks are the frame's.
    twice = event.type == Gdk.EventType.DOUBLE_BUTTON_PRESS and event.button == 1
    if twice and event.window == window.get_window():
        whole(before is None)
    return twice


def changed(_, event):
    if event.new_window_state & Gdk.WindowState.MAXIMIZED:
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
    return False


window.set_position(Gtk.WindowPosition.CENTER)
window.show_all()
screen.get_window().ensure_native()
Gdk.Display.get_default().sync()
scale = screen.get_scale_factor()
wide, high = screen.get_allocated_width() * scale, screen.get_allocated_height() * scale
# Without `-noreset` it would forget the keyboard's layout as soon as the
# program that sets it ends, being the only one there. `-parent` counts for
# the `-screen` after it.
server = subprocess.Popen(
    ["Xephyr", ":" + number, "-noreset", "-resizeable"]
    + ["-parent", hex(screen.get_window().get_xid()), "-screen", "%dx%d" % (wide, high)]
)
screen.connect("size-allocate", sized)
window.connect("window-state-event", changed)
window.connect("notify::is-active", lambda *_: GLib.timeout_add(30, focus))
window.connect("button-press-event", pressed)
window.connect("destroy", lambda *_: server.terminate())
GLib.timeout_add(500, focus)
GLib.child_watch_add(GLib.PRIORITY_DEFAULT, server.pid, lambda *_: Gtk.main_quit())
signal.signal(signal.SIGTERM, lambda *_: server.terminate())
GLib.timeout_add(500, lambda: True)
Gtk.main()
