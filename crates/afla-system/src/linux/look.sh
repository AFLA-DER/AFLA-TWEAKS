# The desktop's first look: the app's theme, the distribution's color and one
# bar at the bottom. Later on it is the person's, and nothing here changes it.
# The theme is Arc, or Materia where the distribution has only that.
# Before it: dark, color, dpi, logo.
first_look() {
    xfce=~/.config/xfce4/xfconf/xfce-perchannel-xml
    [ -e "$xfce" ] && return
    mkdir -p "$xfce" ~/.local/share/backgrounds
    if [ "$dark" = yes ]; then
        theme=Arc-Dark other=Materia-dark icons=Papirus-Dark scheme=prefer-dark ground=#121215 shade=.5 bar=#1b1b1e paper=#1b1b1e ink=#f4f4f5
    else
        theme=Arc other=Materia-light icons=Papirus-Light scheme=default ground=#eceef2 shade=.4 bar=#f1f1f2 paper=#ffffff ink=#18181a
    fi
    [ -d "/usr/share/themes/$theme" ] || theme=$other
    picture=~/.local/share/backgrounds/afla.svg
    cat >"$picture" <<END
<svg xmlns="http://www.w3.org/2000/svg" width="2560" height="1440" viewBox="0 0 2560 1440">
  <defs>
    <radialGradient id="a" cx="78%" cy="8%" r="75%">
      <stop offset="0" stop-color="$color" stop-opacity="$shade"/>
      <stop offset="1" stop-color="$color" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="b" cx="12%" cy="105%" r="60%">
      <stop offset="0" stop-color="$color" stop-opacity="$shade"/>
      <stop offset="1" stop-color="$color" stop-opacity="0"/>
    </radialGradient>
    <filter id="c" x="0" y="0" width="100%" height="100%">
      <feTurbulence type="fractalNoise" baseFrequency=".9"/>
      <feColorMatrix values="0 0 0 0 .5  0 0 0 0 .5  0 0 0 0 .5  .035 .035 0 0 0"/>
    </filter>
  </defs>
  <rect width="2560" height="1440" fill="$ground"/>
  <rect width="2560" height="1440" fill="url(#a)"/>
  <rect width="2560" height="1440" fill="url(#b)"/>
  <rect width="2560" height="1440" filter="url(#c)"/>
</svg>
END
    # As a picture it is ready at once each time the window changes size.
    python3 - "$picture" <<END && rm "$picture" && picture=${picture%.svg}.png
import sys, gi
gi.require_version("GdkPixbuf", "2.0")
from gi.repository import GdkPixbuf
drawn = GdkPixbuf.Pixbuf.new_from_file(sys.argv[1])
drawn.savev(sys.argv[1][:-3] + "png", "png", [], [])
END
    channel xsettings <<END
  <property name="Net" type="empty">
    <property name="ThemeName" type="string" value="$theme"/>
    <property name="IconThemeName" type="string" value="$icons"/>
  </property>
  <property name="Xft" type="empty">
    <property name="DPI" type="int" value="$dpi"/>
    <property name="Antialias" type="int" value="1"/>
    <property name="Hinting" type="int" value="1"/>
    <property name="HintStyle" type="string" value="hintslight"/>
    <property name="RGBA" type="string" value="none"/>
  </property>
  <property name="Gtk" type="empty">
    <property name="FontName" type="string" value="Inter 10"/>
    <property name="DecorationLayout" type="string" value=":minimize,maximize,close"/>
  </property>
END
    channel xfwm4 <<END
  <property name="general" type="empty">
    <property name="theme" type="string" value="$theme"/>
    <property name="title_font" type="string" value="Inter Bold 10"/>
    <property name="button_layout" type="string" value="|HMC"/>
    <property name="workspace_count" type="int" value="1"/>
    <property name="use_compositing" type="bool" value="true"/>
    <property name="vblank_mode" type="string" value="off"/>
  </property>
END
    channel xfce4-desktop <<END
  <property name="last-settings-migration-version" type="uint" value="1"/>
  <property name="backdrop" type="empty">
    <property name="screen0" type="empty">
      <property name="monitordefault" type="empty">
        <property name="workspace0" type="empty">
          <property name="image-style" type="int" value="5"/>
          <property name="last-image" type="string" value="$picture"/>
        </property>
      </property>
    </property>
  </property>
  <property name="desktop-icons" type="empty">
    <property name="file-icons" type="empty">
      <property name="show-filesystem" type="bool" value="false"/>
      <property name="show-removable" type="bool" value="false"/>
    </property>
  </property>
END
    menu=applicationsmenu
    find /usr/lib* -name 'libwhiskermenu.so' 2>/dev/null | grep -q . && menu=whiskermenu
    channel xfce4-panel <<END
  <property name="configver" type="int" value="2"/>
  <property name="panels" type="array">
    <value type="int" value="1"/>
    <property name="dark-mode" type="bool" value="$([ "$dark" = yes ] && echo true || echo false)"/>
    <property name="panel-1" type="empty">
      <property name="position" type="string" value="p=8;x=0;y=0"/>
      <property name="length" type="uint" value="100"/>
      <property name="position-locked" type="bool" value="true"/>
      <property name="size" type="uint" value="44"/>
      <property name="icon-size" type="uint" value="24"/>
      <property name="plugin-ids" type="array">
        <value type="int" value="1"/>
        <value type="int" value="2"/>
        <value type="int" value="3"/>
        <value type="int" value="4"/>
        <value type="int" value="5"/>
        <value type="int" value="6"/>
        <value type="int" value="7"/>
        <value type="int" value="8"/>
        <value type="int" value="9"/>
        <value type="int" value="10"/>
      </property>
    </property>
  </property>
  <property name="plugins" type="empty">
    <property name="plugin-1" type="string" value="$menu">
      <property name="button-icon" type="string" value="$logo"/>
      <property name="show-button-title" type="bool" value="false"/>
    </property>
$(launcher 2 xfce4-file-manager; launcher 3 xfce4-web-browser; launcher 4 xfce4-terminal-emulator)
    <property name="plugin-5" type="string" value="separator">
      <property name="style" type="uint" value="0"/>
    </property>
    <property name="plugin-6" type="string" value="tasklist">
      <property name="flat-buttons" type="bool" value="true"/>
      <property name="show-handle" type="bool" value="false"/>
    </property>
    <property name="plugin-7" type="string" value="separator">
      <property name="expand" type="bool" value="true"/>
      <property name="style" type="uint" value="0"/>
    </property>
    <property name="plugin-8" type="string" value="systray"/>
    <property name="plugin-9" type="string" value="clock">
      <property name="mode" type="uint" value="2"/>
      <property name="digital-layout" type="uint" value="3"/>
      <property name="digital-time-font" type="string" value="Inter Semi-Bold 10"/>
      <property name="digital-time-format" type="string" value="%H:%M"/>
    </property>
    <property name="plugin-10" type="string" value="separator">
      <property name="style" type="uint" value="0"/>
    </property>
  </property>
END
    channel xfce4-terminal <<END
  <property name="font-use-system" type="bool" value="true"/>
  <property name="misc-menubar-default" type="bool" value="false"/>
  <property name="scrolling-bar" type="string" value="TERMINAL_SCROLLBAR_NONE"/>
  <property name="color-background" type="string" value="$paper"/>
  <property name="color-foreground" type="string" value="$ink"/>
END
    # The bar is as the window's own, whatever the theme makes of it, and the
    # names on the desktop can be read on its picture.
    gtk=~/.config/gtk-3.0/gtk.css
    mkdir -p "${gtk%/*}"
    [ -e "$gtk" ] || cat >"$gtk" <<END
.xfce4-panel.background { background: $bar; }
.xfce4-panel.background, .xfce4-panel button, .xfce4-panel label { color: $ink; }
XfdesktopIconView.view, XfdesktopIconView.view.label { color: $ink; text-shadow: 0 0 3px $ground; }
END
    dbus-run-session -- gsettings set org.gnome.desktop.interface color-scheme "$scheme" 2>/dev/null
}

channel() {
    {
        echo '<?xml version="1.0" encoding="UTF-8"?>'
        echo "<channel name=\"$1\" version=\"1.0\">"
        cat
        echo '</channel>'
    } >"$xfce/$1.xml"
}

launcher() {
    cat <<END
    <property name="plugin-$1" type="string" value="launcher">
      <property name="items" type="array">
        <value type="string" value="$2.desktop"/>
      </property>
    </property>
END
}
