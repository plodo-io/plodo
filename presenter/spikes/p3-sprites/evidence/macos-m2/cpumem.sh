#!/bin/bash
# usage: cpumem.sh label args...   (runs 25 s, samples CPU% and RSS of the spike with top)
label=$1; shift
B=/Users/larsbaunwall/Repos/plodo/presenter/spikes/target/release/p3-sprites
$B "$@" --seconds=25 --out=cm-$label.txt > cm-$label.log 2>&1 &
pid=$!
sleep 7
top -pid $pid -l 5 -s 3 -stats pid,cpu,mem,threads 2>/dev/null | grep -E "^ *$pid " > cm-$label.top
wait $pid 2>/dev/null
awk -v l=$label '{cpu+=$2; n++; m=$3; gsub(/[A-Z+-]/,"",m); if (m+0>mx) mx=m+0} END {printf "%-14s mean CPU %5.1f %%  (of one core)  mem %s MB (last)  samples %d\n", l, cpu/n, mx, n}' cm-$label.top
