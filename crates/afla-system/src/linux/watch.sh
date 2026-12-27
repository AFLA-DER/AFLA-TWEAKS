# Says every few seconds how much the distribution uses, until nothing else is
# open in it: following it must not keep it on.
# Each thing Windows opened has its own "Relay"; one that ended may leave it
# behind, a child of the first process.
others() {
    [ "$(cat /proc/[0-9]*/stat 2>/dev/null | grep '^[0-9]* (Relay(' |
        grep -vc ') [A-Z] 1 ')" -gt 1 ]
}

while others; do
    read -r on _ </proc/uptime
    # The time of what already ended is in what started it.
    own=$(cat /proc/[0-9]*/stat 2>/dev/null | sed 's/.*) //' |
        awk '{ all += $12 + $13 + $14 + $15 } END { print all + 0 }')
    # Memory shared by more programs counts once.
    memory=$(cat /proc/[0-9]*/smaps_rollup 2>/dev/null |
        awk '$1 == "Pss:" { all += $2 } END { print all + 0 }')
    echo "afla:use $on $own $memory" || exit
    sleep 3
done
