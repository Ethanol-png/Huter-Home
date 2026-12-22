#!/usr/bin/env bash
# Compares Hüter's network speed test with M-Lab's own ndt7 client and with
# iperf3, on a line of known speed between two network namespaces. Needs root,
# iperf3, jq, and M-Lab's tools:
#
#   go install github.com/m-lab/ndt-server@v0.26.1
#   go install github.com/m-lab/ndt7-client-go/cmd/ndt7-client@v0.10.1
#
# usage: speed.sh <speed example> <ndt-server> <ndt7-client>
set -euo pipefail

speed=$(realpath "$1") server=$(realpath "$2") client=$(realpath "$3")
down=100 up=20 # Mbit/s
work=$(mktemp -d)

cleanup() {
  for space in hu-inet hu-pc; do
    ip netns pids "$space" 2>/dev/null | xargs -r kill 2>/dev/null || true
    ip netns del "$space" 2>/dev/null || true
  done
  rm -rf "$work"
}
trap cleanup EXIT

ip netns add hu-inet
ip netns add hu-pc
ip link add hu-a type veth peer name hu-b
ip link set hu-a netns hu-inet name eth0
ip link set hu-b netns hu-pc name eth0
for side in "hu-inet 10.78.0.1 $down" "hu-pc 10.78.0.2 $up"; do
  read -r space address rate <<<"$side"
  ip -n "$space" link set lo up
  ip -n "$space" addr add "$address/24" dev eth0
  ip -n "$space" link set eth0 up
  # 10 ms each way, and a queue that takes a quarter of a second to drain.
  ip netns exec "$space" tc qdisc add dev eth0 root handle 1: \
    tbf rate "${rate}mbit" burst 32kbit latency 250ms
  ip netns exec "$space" tc qdisc add dev eth0 parent 1: handle 2: \
    netem delay 10ms limit $((rate * 25))
done

cd "$work"
openssl req -x509 -newkey rsa:2048 -nodes -keyout key.pem -out cert.pem -days 2 \
  -subj /CN=localhost 2>/dev/null
mkdir data
ip netns exec hu-inet "$server" -cert cert.pem -key key.pem -datadir data \
  -ndt7_addr :4443 -ndt7_addr_cleartext :8080 >server.log 2>&1 &
ip netns exec hu-inet iperf3 -s >/dev/null &
for _ in $(seq 50); do
  ip netns exec hu-inet bash -c '</dev/tcp/10.78.0.1/8080' 2>/dev/null && break
  sleep 0.1
done

in_pc() { timeout 60 ip netns exec hu-pc "$@"; }
in_pc "$speed" ws://10.78.0.1:8080 2>/dev/null >ours.json
in_pc "$client" -scheme ws -server 10.78.0.1:8080 -format json >theirs.json 2>/dev/null
in_pc iperf3 -c 10.78.0.1 -t 8 -R -J >iperf-down.json
in_pc iperf3 -c 10.78.0.1 -t 8 -J >iperf-up.json

cat ours.json
summary=$(tail -n 1 theirs.json)
failed=0
compare() {
  jq -nr --arg name "$1" --argjson ours "$2" --argjson other "$3" \
    '"\($name): \($ours*10|round/10), reference \($other*10|round/10)",
     if (($ours / $other - 1) | fabs) > 0.1 then error("more than 10% apart") else empty end' ||
    failed=1
}
ours() { jq ".$1" ours.json; }
compare "download, M-Lab's client" "$(ours download_mbps)" "$(jq '.Download.Throughput.Value' <<<"$summary")"
compare "upload, M-Lab's client" "$(ours upload_mbps)" "$(jq '.Upload.Throughput.Value' <<<"$summary")"
compare "download, iperf3" "$(ours download_mbps)" "$(jq '.end.sum_received.bits_per_second / 1e6' iperf-down.json)"
compare "upload, iperf3" "$(ours upload_mbps)" "$(jq '.end.sum_received.bits_per_second / 1e6' iperf-up.json)"
# The idle line takes 20 ms there and back.
jq -e '.delay.ms > 19 and .delay.ms < 25' ours.json >/dev/null || { echo "wrong delay"; failed=1; }
exit "$failed"
