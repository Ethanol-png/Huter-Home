#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# A test network around a real OpenWrt router in QEMU. Needs root and
# /dev/net/tun; works without KVM.
#
#   [home]  192.168.1.x -- eth0 \
#                                [router] eth1 -- 203.0.113.1 [internet]
#   [guest] by DHCP     -- eth2 /
#
# "internet" is a network namespace that plays the provider, a web server and
# the public DNS resolvers, so nothing here leaves this machine.
#
#   lab.sh up <disk image>     start (the image itself is never written to)
#   lab.sh wait                wait until the router's web server answers
#   lab.sh in <home|guest|internet> <command...>
#   lab.sh power-cut           stop the router without warning, and start it again
#   lab.sh console <text>      type a line on the router's serial console; what
#                              it prints is in $HUETER_LAB/console.log
#   lab.sh down
set -euo pipefail

HERE=$(dirname "$(realpath "$0")")
LAB=${HUETER_LAB:-/tmp/hueter-lab}
RESOLVERS="9.9.9.9 149.112.112.112 1.1.1.2 1.0.0.2 1.1.1.3 1.0.0.3"

ns() { ip netns exec "hu-$1" "${@:2}"; }

# The cables live in a namespace of their own ("wires"), away from the firewall
# rules that Docker and others add to the host.
link() { # <namespace> <tap> <address or ->
	ns wires ip tuntap add dev "$2" mode tap
	ns wires ip link add "br-$2" type bridge
	ns wires ip link add "$2-p" type veth peer name eth0 netns "hu-$1"
	ns wires ip link set "$2" master "br-$2" up
	ns wires ip link set "$2-p" master "br-$2" up
	ns wires ip link set "br-$2" up
	ns "$1" ip link set lo up
	ns "$1" ip link set eth0 up
	[ "$3" = - ] || ns "$1" ip addr add "$3" dev eth0
}

start_router() {
	# The three network cards match the drawing above.
	#
	# A restart inside QEMU takes minutes without KVM, because the PC firmware
	# runs from slow memory the second time. So QEMU ends when the router
	# restarts (-no-reboot), and starts again. A power cut ends it with an error,
	# which also ends the loop.
	local accel="-cpu max"
	[ -w /dev/kvm ] && accel="-accel kvm -cpu host"
	cat > "$LAB/router.sh" <<-EOF
		while qemu-system-x86_64 -M q35 $accel -m 256 -smp 2 -display none -no-reboot \
			-drive "file=$LAB/disk.qcow2,if=virtio,format=qcow2" \
			-netdev tap,id=lan,ifname=hu-lan,script=no,downscript=no \
			-device virtio-net-pci,netdev=lan,mac=52:54:00:aa:00:01 \
			-netdev tap,id=wan,ifname=hu-wan,script=no,downscript=no \
			-device virtio-net-pci,netdev=wan,mac=52:54:00:aa:00:02 \
			-netdev tap,id=opt,ifname=hu-opt,script=no,downscript=no \
			-device virtio-net-pci,netdev=opt,mac=52:54:00:aa:00:03 \
			-chardev "socket,id=con,path=$LAB/console.sock,server=on,wait=off,logfile=$LAB/console.log,logappend=on" \
			-serial chardev:con -pidfile "$LAB/qemu.pid"; do :; done
	EOF
	setsid ip netns exec hu-wires bash "$LAB/router.sh" > "$LAB/qemu.log" 2>&1 < /dev/null &
}

stop_router() {
	[ -s "$LAB/qemu.pid" ] || return 0
	local pid
	pid=$(cat "$LAB/qemu.pid")
	kill -9 "$pid" 2>/dev/null || true
	while kill -0 "$pid" 2>/dev/null; do sleep 0.2; done
	rm -f "$LAB/qemu.pid"
}

case "${1:-}" in
up)
	mkdir -p "$LAB"
	rm -f "$LAB/console.log"
	qemu-img create -q -f qcow2 -F "${3:-raw}" -b "$(realpath "$2")" "$LAB/disk.qcow2"
	for n in wires home guest internet; do
		ip netns add "hu-$n"
	done
	link home hu-lan 192.168.1.50/24
	ns home ip route add default via 192.168.1.1
	link internet hu-wan 203.0.113.1/24
	link guest hu-opt -

	# 198.51.100.66 plays an address on a list of criminal networks.
	for a in $RESOLVERS 198.51.100.10 198.51.100.66; do
		ns internet ip addr add "$a/32" dev lo
	done
	# The provider: DHCP on the wire, and every resolver answers with its own
	# address for whoami.hueter-lab.org, so a test can see who was really asked.
	ns internet dnsmasq --no-resolv --no-hosts --pid-file="$LAB/isp.pid" --port=0 \
		--interface=eth0 --dhcp-range=203.0.113.100,203.0.113.150,1h \
		--dhcp-option=option:router,203.0.113.1 --dhcp-option=option:dns-server,198.51.100.10 \
		--dhcp-leasefile="$LAB/isp.leases" --log-facility="$LAB/isp.log"
	for a in $RESOLVERS 198.51.100.10; do
		ns internet dnsmasq --no-resolv --no-hosts --pid-file="$LAB/dns-$a.pid" --bind-interfaces \
			--listen-address="$a" --except-interface=lo --address="/whoami.hueter-lab.org/$a" \
			--address="/site.hueter-lab.org/9.9.9.9" --address=/www.google.com/198.51.100.10 \
			--address="/social.hueter-lab.org/9.9.9.9" \
			--log-facility=/dev/null
	done
	mkdir -p "$LAB/www"
	echo "hello from the internet" > "$LAB/www/index.html"
	(cd "$LAB/www" && setsid ip netns exec hu-internet python3 -m http.server 80 \
		> /dev/null 2>&1 < /dev/null & echo $! > "$LAB/www.pid")
	setsid ip netns exec hu-internet python3 "$HERE/stream.py" serve 198.51.100.10 \
		> /dev/null 2>&1 < /dev/null &
	echo $! > "$LAB/stream.pid"
	start_router
	;;
wait)
	for _ in $(seq "${2:-110}"); do
		if ns home curl -sk -m 2 -o /dev/null https://192.168.1.1/cgi-bin/luci/; then
			exit 0
		fi
		sleep 1
	done
	echo "the router did not answer" >&2
	exit 1
	;;
in)
	ns "${@:2}"
	;;
power-cut)
	stop_router
	start_router
	;;
console)
	printf '%s\n' "${*:2}" | socat -T2 - "unix-connect:$LAB/console.sock"
	;;
down)
	stop_router
	for f in "$LAB"/*.pid; do
		[ -s "$f" ] && kill "$(cat "$f")" 2>/dev/null || true
	done
	for n in wires home guest away internet; do
		ip netns pids "hu-$n" 2>/dev/null | xargs -r kill 2>/dev/null || true
		ip netns del "hu-$n" 2>/dev/null || true
	done
	;;
*)
	sed -n '3,23p' "$0"
	exit 2
	;;
esac
