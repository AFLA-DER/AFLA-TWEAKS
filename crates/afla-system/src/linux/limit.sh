# Gives a distribution its own part of what Linux may use.
# Before it: name, processors, memory (in MB); empty, no limit of its own.
main() {
    top=/sys/fs/cgroup
    group="$top/afla-$name"
    echo "+cpu +memory" >"$top/cgroup.subtree_control"
    mkdir -p "$group" || return
    time=max
    if [ -n "$processors" ]; then time=$((processors * 100000)); fi
    echo "$time 100000" >"$group/cpu.max" || return
    # Under what its programs already hold, Linux would close some of them:
    # then it waits for the next time the distribution opens.
    held=$(awk '$1 == "anon" { print int($2 / 1048576) }' "$group/memory.stat")
    if [ -z "$memory" ] || [ "${held:-0}" -lt "$memory" ]; then
        echo "${memory:-max}${memory:+M}" >"$group/memory.max" || return
    fi
    # What WSL starts from now on is born in the same place as what started it.
    # The services stay where systemd follows them.
    for one in /proc/[0-9]*; do
        read -r place <"$one/cgroup" || continue
        case "$place" in
        0::/ | 0::/init.scope | 0::/afla-*) ;;
        *) continue ;;
        esac
        if [ "$one" = /proc/1 ] && [ "$(cat /proc/1/comm)" = systemd ]; then continue; fi
        echo "${one#/proc/}" >"$group/cgroup.procs"
    done 2>/dev/null
    return 0
}
main 2>&1 </dev/null
exit $?
