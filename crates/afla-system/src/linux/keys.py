# Between the app and the desktop's window: what one says goes to the other,
# until one of them ends.
import os
import select
import socket

window = socket.socket(socket.AF_UNIX)
window.connect(os.path.expanduser("~/.cache/afla-desktop.sock"))
other = {0: window.fileno(), window.fileno(): 1}
while True:
    for one in select.select(list(other), [], [])[0]:
        said = os.read(one, 4096)
        if not said:
            raise SystemExit
        os.write(other[one], said)
