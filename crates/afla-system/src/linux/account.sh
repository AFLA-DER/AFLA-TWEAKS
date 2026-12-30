# The person's own account, which can install programs with sudo.
# Before it: user, pass.
main() {
    # Arch comes without the keys of its programs, with or without their folder,
    # and without sudo.
    if command -v pacman >/dev/null && ! command -v sudo >/dev/null; then
        pacman-key --init && pacman-key --populate || return
        pacman -Syu --noconfirm sudo || return
    fi
    if id "$user" >/dev/null 2>&1; then
        echo afla:taken
        return 1
    fi
    group=wheel
    if getent group sudo >/dev/null; then group=sudo; fi
    getent group "$group" >/dev/null || groupadd "$group" || return
    useradd -m -s "$(command -v bash || echo /bin/sh)" -G "$group" "$user" || return
    # `printf` is part of the shell: the password is in no list of programs.
    if ! printf '%s:%s\n' "$user" "$pass" | chpasswd; then
        userdel -r "$user"
        return 1
    fi
    # Where the group is this one, sudo is off or asks for the password of an
    # administrator who has none.
    if [ "$group" = wheel ]; then
        mkdir -p /etc/sudoers.d
        printf '%s\n' 'Defaults:%wheel !targetpw' '%wheel ALL=(ALL:ALL) ALL' \
            >/etc/sudoers.d/afla-wheel
        chmod 440 /etc/sudoers.d/afla-wheel
    fi
}
main 2>&1 </dev/null
exit $?
