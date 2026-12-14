#!/bin/zsh
# Memory benchmark: cold-launch each terminal with its DEFAULT shell, idle 6 s
# at the prompt, record RSS via ps, kill, repeat. $1 = runs per terminal
# (default 3). 7shell's server runs in-process, so like the other terminals it
# is one number for one process.
set -u
SELF=${0:A}
HERE=${SELF:h}
REPO=${HERE:h:h}
WORK=${7SHELL_BENCH_DIR:-$REPO/.bench}
7SHELL_BIN=${7SHELL_BIN:-$REPO/target/release/7shell}
RUNS=${1:-3}
R=$WORK/results
mkdir -p $R

rss_kb() { ps -o rss= -p ${1:-0} 2>/dev/null | awk '{print $1+0}' }

out=$R/mem-7shell.txt
: > $out
for i in $(seq 1 $RUNS); do
  cfg=$WORK/cfg-mem
  rm -rf $cfg && mkdir -p $cfg && print -- '{}' > $cfg/config.json
  $7SHELL_BIN --config-dir $cfg >/dev/null 2>&1 &
  pid=$!
  sleep 6
  print -- "run $i: $(rss_kb $pid) KB" >> $out
  kill $pid 2>/dev/null
  sleep 1
  pkill -9 -f -- "$cfg" 2>/dev/null
  sleep 1
done
print -- done >> $out

out=$R/mem-alacritty.txt
: > $out
for i in $(seq 1 $RUNS); do
  : > $WORK/alacritty-empty.toml
  /Applications/Alacritty.app/Contents/MacOS/alacritty --config-file $WORK/alacritty-empty.toml >/dev/null 2>&1 &
  pid=$!
  sleep 6
  print -- "run $i: $(rss_kb $pid) KB" >> $out
  kill $pid 2>/dev/null
  sleep 2
done
print -- done >> $out

out=$R/mem-ghostty.txt
: > $out
for i in $(seq 1 $RUNS); do
  /Applications/Ghostty.app/Contents/MacOS/ghostty --config-default-files=false >/dev/null 2>&1 &
  pid=$!
  sleep 6
  print -- "run $i: $(rss_kb $pid) KB" >> $out
  kill $pid 2>/dev/null
  sleep 2
done
print -- done >> $out

out=$R/mem-kitty.txt
: > $out
for i in $(seq 1 $RUNS); do
  /Applications/kitty.app/Contents/MacOS/kitty --config NONE >/dev/null 2>&1 &
  pid=$!
  sleep 6
  print -- "run $i: $(rss_kb $pid) KB" >> $out
  kill $pid 2>/dev/null
  sleep 2
done
print -- done >> $out

echo "=== mem results ==="
for f in $R/mem-*.txt; do
  echo "--- $f"
  cat $f
done
