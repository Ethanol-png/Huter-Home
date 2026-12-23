#!/usr/bin/env bash
# Builds a small home network inside this machine: a router, a PC and pretend
# devices, each in its own network namespace. Then checks that Hüter finds every
# device, and that one that joins later is reported as new. Needs root.
#
# usage: devices.sh <path to the look_around example>
set -euo pipefail

look=$(realpath "$1")
work=$(mktemp -d)
spaces=()

cleanup() {
  for space in "${spaces[@]}"; do
    ip netns pids "$space" 2>/dev/null | xargs -r kill 2>/dev/null || true
    ip netns del "$space" 2>/dev/null || true
  done
  rm -rf "$work"
}
trap cleanup EXIT

space() {
  ip netns add "$1"
  spaces+=("$1")
  ip -n "$1" link set lo up
}

# join <name> <address> <mac>: plugs a device into the network
join() {
  space "$1"
  ip link add "$1-p" type veth peer name "$1-c"
  ip link set "$1-p" netns hu-net
  ip -n hu-net link set "$1-p" master home up
  ip link set "$1-c" netns "$1"
  ip -n "$1" link set "$1-c" name eth0 address "$3"
  ip -n "$1" addr add "$2/24" dev eth0
  ip -n "$1" link set eth0 up
}

expect() {
  if ! grep -qE "$1" "$work/out"; then
    echo "missing: $1" >&2
    cat "$work/out" >&2
    exit 1
  fi
}

look() {
  timeout 60 ip netns exec hu-pc "$look" devices "$work/list.json" >"$work/out"
  tail -n +2 "$work/out"
}

space hu-net
ip -n hu-net link add home type bridge
ip -n hu-net link set home up
join hu-router 10.77.0.1 b8:27:eb:00:00:01
join hu-pc 10.77.0.2 00:15:5d:00:00:02
ip -n hu-pc route add default via 10.77.0.1
for i in $(seq 10 29); do
  join "hu-d$i" "10.77.0.$i" "a4:83:e7:00:00:$(printf %02x "$i")"
done
# One device drops everything it can, and still has to be found.
ip netns exec hu-d10 sh -c 'echo 1 >/proc/sys/net/ipv4/icmp_echo_ignore_all'
# One has an open Telnet door.
ip netns exec hu-d11 python3 -c '
import socket
s = socket.create_server(("0.0.0.0", 23))
while True: s.accept()' &

echo "== first look"
look
[ "$(grep -c '^device' "$work/out")" = 22 ]
expect '^device b8:27:eb:00:00:01 \[10.77.0.1\] .*kind=Router'
expect '^device a4:83:e7:00:00:0a \[10.77.0.10\] .*maker=Some\("Apple"\).*new=false'
expect '^door 10.77.0.11 23 Telnet risky=true'
[ "$(grep -c 'new=true' "$work/out")" = 0 ]

echo "== a new device joins, another leaves"
join hu-new 10.77.0.99 da:a1:19:00:00:99
ip -n hu-d12 link set eth0 down
ip -n hu-pc neigh flush dev eth0
look
[ "$(grep -c 'new=true' "$work/out")" = 1 ]
expect '^device da:a1:19:00:00:99 \[10.77.0.99\] .*online=true new=true'
expect '^device a4:83:e7:00:00:0c .*online=false new=false'
echo "== ok"
