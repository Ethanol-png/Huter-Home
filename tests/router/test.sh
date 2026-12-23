#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Hüter Router from start to finish, on a real OpenWrt in QEMU: set up a fresh
# router, change settings, lose the connection, pull the plug, update the
# firmware. Takes about five minutes. Needs root, Docker (to build the
# packages), QEMU, dnsmasq, busybox (for udhcpc), jq, dig, openssl and wg.
#
#   sudo tests/router/test.sh [all | settings | firmware]
#
# With a part, only that one is run. Both start with a fresh router.
#
#   HUETER_ROUTER   the command-line tool      (target/debug/hueter-router)
#   OPENWRT_MIRROR  a folder with OpenWrt's layout, instead of its server
#   PACKAGES        built packages, instead of building them now
set -euo pipefail
cd "$(dirname "$0")/../.."

PART=${1:-all}
case $PART in all | settings | firmware) ;; *)
	sed -n '3,20p' "$0"
	exit 2
	;;
esac
VERSION=25.12.7
IMAGE=openwrt-$VERSION-x86-64-generic-squashfs-combined.img.gz
SERVER=https://downloads.openwrt.org
FOLDER=releases/$VERSION/targets/x86/64
PASSWORD="only for this test"
TOOL=$(realpath "${HUETER_ROUTER:-target/debug/hueter-router}")

work=$(mktemp -d)
export HUETER_LAB=$work/lab HUETER_CONFIG_DIR=$work/config
lab=tests/router/lab.sh
passed=0

finish() {
	local code=$?
	if [ $code != 0 ]; then
		# What the router itself knows, asked on its console.
		$lab console "" > /dev/null 2>&1 || true
		sleep 3 # the shell needs a moment
		$lab console "logread | grep -E 'dnsmasq|procd|netifd|hueter' | grep -v rebind | tail -n 70" \
			> /dev/null 2>&1 || true
		sleep 2
		$lab console "ps w | grep '[d]nsmasq'; netstat -lnup | grep ':53 '; ip -4 addr" > /dev/null 2>&1 || true
		sleep 2
		$lab console "grep -E '^(server|no-resolv|resolv-file|stop-dns)' /var/etc/dnsmasq.conf.*; uci -q get dhcp.@dnsmasq[0].server; uci -q get dhcp.@dnsmasq[0].noresolv; ls -l --full-time /var/etc/dnsmasq.conf.* /etc/config/dhcp /var/run/config.md5; ls -ld /proc/\$(pidof dnsmasq); date" \
			> /dev/null 2>&1 || true
		sleep 2
		# Keys are public ones here; the private keys are never printed.
		$lab console "wg show all peers; wg show all latest-handshakes; uci -q show network | grep -E 'public_key|allowed_ips'" \
			> /dev/null 2>&1 || true
		sleep 5
		echo "--- the end of the router's console" >&2
		tail -c 20000 "$HUETER_LAB/console.log" 2> /dev/null | tr -d '\r' >&2 || true
	fi
	$lab down
	rm -rf "$work"
	exit $code
}
trap finish EXIT

section() { printf '\n%s\n' "$1"; }
ok() {
	passed=$((passed + 1))
	echo "  ok  $1"
}
fail() {
	echo "  FAILED  $1" >&2
	exit 1
}
# check <what> <command...>: the command has to work.
check() {
	local what=$1
	shift
	if "$@" > "$work/out" 2>&1; then ok "$what"; else
		cat "$work/out" >&2
		fail "$what"
	fi
}
# refuse <what> <words> <command...>: the command has to fail and say why.
refuse() {
	local what=$1 words=$2
	shift 2
	if ! "$@" > "$work/out" 2>&1 && grep -qF -- "$words" "$work/out"; then ok "$what"; else
		cat "$work/out" >&2
		fail "$what"
	fi
}
is() { if [ "$2" = "$3" ]; then ok "$1"; else fail "$1: wanted '$3', got '$2'"; fi; }
# soon <seconds> <command...>: tries until it works.
soon() {
	local end=$((SECONDS + $1))
	shift
	until "$@"; do
		[ $SECONDS -lt $end ] || return 1
		sleep 1
	done
}

# Types a line on the router's serial console. The first Enter only opens it.
on_console() {
	$lab console ""
	sleep 3
	$lab console "$1"
	sleep 5
}
home() { $lab in home "$@"; }
guest() { $lab in guest "$@"; }
tool() { home "$TOOL" "$@"; }
info() { tool info --json | jq -r "$1"; }
# A name server that is just restarting doesn't answer at all; only then it is
# asked again. Any answer, right or wrong, is taken as it is.
asked() {
	local answer='' _
	for _ in $(seq 10); do
		answer=$("$1" dig +short +time=3 +tries=2 "@$2" "$3") && break
		sleep 1
	done
	printf '%s\n' "$answer"
}
# Which resolver a question ended up at. The safe one has two addresses and the
# router may ask either, so both count.
who_answers() {
	local answer
	answer=$(asked "$1" "$2" whoami.hueter-lab.org)
	case $answer in
		1.1.1.3 | 1.0.0.3) echo family-safe ;;
		*) echo "$answer" ;;
	esac
}
web() { "$1" curl -sk --noproxy '*' -m 4 -o /dev/null "$2"; }
no_web() { ! web "$@"; }

rpc() { # <session> <object> <method> <arguments>
	home curl -sk --noproxy '*' -m 40 https://192.168.1.1/ubus -d \
		"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"call\",\"params\":[\"$1\",\"$2\",\"$3\",$4]}"
}
session() { # <user> <password>
	rpc 00000000000000000000000000000000 session login \
		"$(jq -nc --arg u "$1" --arg p "$2" '{username: $u, password: $p}')" |
		jq -r '.result[1].ubus_rpc_session'
}
fetch() { # <file> <folder>
	if [ -n "${OPENWRT_MIRROR:-}" ]; then
		cp "$OPENWRT_MIRROR/$FOLDER/$1" "$2/"
	else
		curl -fsS --retry 3 -o "$2/$1" "$SERVER/$FOLDER/$1"
	fi
}

section "Getting ready"
if [ -z "${PACKAGES:-}" ]; then
	PACKAGES=$work/packages
	openssl ecparam -name prime256v1 -genkey -noout -out "$work/key.pem"
	router/build-packages.sh "$PACKAGES" "$work/key.pem" > /dev/null
	openssl ec -in "$work/key.pem" -pubout -out "$PACKAGES/hueter.pem" 2> /dev/null
fi
real=$work/openwrt/$FOLDER
mkdir -p "$real" "$work/share"
for file in "$IMAGE" sha256sums sha256sums.asc profiles.json; do fetch "$file" "$real"; done
(cd "$real" && sha256sum -c --quiet --ignore-missing sha256sums)
# The images carry extra data after the compressed part, so gzip complains.
gzip -dc "$real/$IMAGE" > "$work/router.img" 2> /dev/null || [ $? = 2 ]
$lab up "$work/router.img"
check "a fresh OpenWrt $VERSION starts" $lab wait 150

section "Setting up a fresh router"
refuse "a short password is refused" "at least 12" \
	tool claim --yes --packages "$PACKAGES" <<< "short"
is "and the router still has none" "$(session root "" | tr -d '0-9a-f\n')" ""
check "the router is claimed" tool claim --yes --packages "$PACKAGES" <<< "$PASSWORD"
is "nobody gets in without a password now" "$(session root "")" null
is "the tool knows the version" "$(info .board.version)" $VERSION
check "the router serves Hüter's own page" grep -q "Hüter Router" \
	<(home curl -fsk --noproxy '*' https://192.168.1.1/hueter/)
is "only this user can read the saved login" "$(stat -c %a "$HUETER_CONFIG_DIR/router.json")" 600

login=$HUETER_CONFIG_DIR/router.json
paired=$(session "$(jq -r .username "$login")" "$(jq -r .secret "$login")")
for call in 'hueter pair {"username":"hueter-00000000","password_hash":"x","label":"x"}' \
	'hueter add_vpn {}' \
	'file read {"path":"/etc/shadow"}' 'file write {"path":"/etc/passwd","data":"x"}' \
	'file exec {"command":"/sbin/sysupgrade","params":["/tmp/firmware.bin"]}' \
	'uci get {"config":"wireless"}' 'luci setPassword {"username":"root","password":"x"}'; do
	read -r object method arguments <<< "$call"
	is "this PC's login can't use $object $method" \
		"$(rpc "$paired" "$object" "$method" "$arguments" | jq -r '.error.message // .result[0]')" \
		"Access denied"
done

section "Changing settings"
jq -n '{
	format: "hueter-router-bundle", version: 1,
	router: {hostname: "lab-router", timezone: "Europe/Berlin"},
	networks: {guest: {address: "192.168.50.1/24", ports: ["eth2"]}},
	dns: {provider: "cloudflare-family", force: true, safe_search: true, block: ["blocked.hueter-lab.org"]},
	security: {https_only: true, close_open_doors: true}
}' > "$work/home.json"
jq '.networks.guest.address = "192.168.1.129/25"' "$work/home.json" > "$work/bad.json"
refuse "settings that can't work are refused" "networks.guest.address: overlap" \
	tool apply --yes "$work/bad.json"
is "and leave no backup behind" "$(tool backups --json | jq length)" 0
check "good settings are used and kept" tool apply --yes "$work/home.json"
is "there is a backup" "$(tool backups --json | jq length)" 1
refuse "the same settings again change nothing" "already has these settings" \
	tool apply --yes "$work/home.json"

# The name server restarts a few times while new settings settle.
names_work() {
	local _
	for _ in 1 2 3 4 5; do
		[ -n "$(home dig +short +time=1 +tries=1 @192.168.1.1 whoami.hueter-lab.org)" ] || return 1
		sleep 1
	done
}
check "names work again after the change" soon 60 names_work
is "a device that asks another resolver gets the safe one" \
	"$(who_answers home 9.9.9.9)" family-safe
is "safe search is on" "$(asked home 192.168.1.1 www.google.com)" 216.239.38.120
is "a blocked name has no address" "$(asked home 192.168.1.1 blocked.hueter-lab.org)" ""
is "other names still work" "$(asked home 192.168.1.1 site.hueter-lab.org)" 9.9.9.9

if [ "$PART" != firmware ]; then
	section "Guests"
	# shellcheck disable=SC2016 # udhcpc fills these in
	printf '%s\n' '#!/bin/sh' '[ "$1" = bound ] || exit 0' 'ip addr flush dev "$interface"' \
		'ip addr add "$ip/$mask" dev "$interface"' 'ip route replace default via "$router"' > "$work/lease"
	chmod +x "$work/lease"
	check "a guest gets an address" soon 40 guest busybox udhcpc -i eth0 -n -q -t 4 -s "$work/lease"
	(cd "$work/share" && setsid ip netns exec hu-home python3 -m http.server 8000 \
		> /dev/null 2>&1 < /dev/null & echo $! > "$HUETER_LAB/share.pid")
	check "guests reach the internet" web guest http://198.51.100.10/
	check "a PC at home shares something" soon 10 web home http://192.168.1.50:8000/
	check "guests can't reach it" no_web guest http://192.168.1.50:8000/
	check "guests can't reach the router's page" no_web guest https://192.168.1.1/
	check "not on their own side either" no_web guest https://192.168.50.1/
	is "guests get the safe names too" "$(who_answers guest 9.9.9.9)" family-safe

	section "Pausing a device"
	mac=$(tool devices --json | jq -r '.[] | select(.ip == "192.168.1.50").mac')
	streams=()
	for kind in tcp udp; do
		home python3 tests/router/stream.py watch $kind 198.51.100.10 "$work/$kind" &
		streams+=($!)
	done
	check "a download is running" soon 10 test -s "$work/tcp"
	check "a call is running" soon 10 test -s "$work/udp"
	check "pause" tool device "$mac" --name "Test PC" --known true --pause
	check "a paused device has no internet" no_web home http://198.51.100.10/
	before=$(stat -c %s "$work/tcp" "$work/udp")
	sleep 3
	is "the running download and call have stopped" "$(stat -c %s "$work/tcp" "$work/udp")" "$before"
	kill "${streams[@]}" 2> /dev/null || true
	is "the device can still reach the router" \
		"$(tool devices --json | jq -r '.[] | select(.name == "Test PC").paused')" true
	check "resume" tool device "$mac" --resume
	check "a resumed device is back" soon 5 web home http://198.51.100.10/
	check "bedtime now" tool device "$mac" --bedtime 00:00-23:59
	check "takes the internet away" soon 5 no_web home http://198.51.100.10/
	check "no bedtime" tool device "$mac" --bedtime off
	check "gives it back" soon 5 web home http://198.51.100.10/

	section "Known criminal networks"
	# The list names a home network and the provider's resolver too. Neither may
	# ever be blocked.
	printf '%s\n' '{"cidr":"198.51.100.64/28"}' '{"cidr":"192.168.0.0/16"}' '{"cidr":"198.51.100.10/32"}' \
		'{"type":"metadata","records":3}' > "$HUETER_LAB/www/drop_v4.json"
	printf '%s\n' '{"cidr":"2001:db8::/32"}' '{"type":"metadata","records":1}' > "$HUETER_LAB/www/drop_v6.json"
	# The lab has no way out, so the router is told to ask the pretend internet.
	on_console "uci set hueter_block.main.source=http://198.51.100.10; uci commit hueter_block"
	check "a listed address is reachable before" web home http://198.51.100.66/
	jq '.security.block_bad_addresses = true' "$work/home.json" > "$work/blocked.json"
	check "blocking is turned on and kept" tool apply --yes "$work/blocked.json"
	check "a listed network can't be reached any more" soon 40 no_web home http://198.51.100.66/
	is "the firewall really has the list" "$(info .blocklist.active)" true
	is "what stopped is counted" "$(info '.blocklist.blocked > 0')" true
	check "everything else still can be reached" web home http://198.51.100.10/
	check "names still work" soon 30 names_work
	on_console "/etc/init.d/firewall restart"
	check "still blocked after the firewall restarts" soon 20 no_web home http://198.51.100.66/
	jq '.security.allow_addresses = ["198.51.100.66"]' "$work/blocked.json" > "$work/allowed.json"
	check "an exception is added" tool apply --yes "$work/allowed.json"
	check "and can be reached again" soon 20 web home http://198.51.100.66/
	jq '.security.allow_addresses = []' "$work/blocked.json" > "$work/again.json"
	check "without the exception" tool apply --yes "$work/again.json"
	check "it is blocked once more" soon 20 no_web home http://198.51.100.66/
	jq '.security.block_bad_addresses = false' "$work/again.json" > "$work/unblocked.json"
	check "blocking is turned off" tool apply --yes "$work/unblocked.json"
	check "and nothing is blocked" soon 20 web home http://198.51.100.66/

	section "Sites some people can't open"
	# The pretend internet has lists with one name each.
	lists=$HUETER_LAB/www/hagezi/dns-blocklists/main/dnsmasq
	mkdir -p "$lists"
	echo 'local=/social.hueter-lab.org/' > "$lists/social.txt"
	echo 'local=/dns.hueter-lab.org/' > "$lists/doh.txt"
	on_console "uci set hueter_family.main=family; uci set hueter_family.main.source=http://198.51.100.10; uci commit hueter_family"
	name=social.hueter-lab.org
	# <who> <server>: the name is found, or the answer is that there is none.
	found() { "$1" dig +short +time=2 +tries=1 "@$2" "$name" | grep -q .; }
	refused() { "$1" dig +time=2 +tries=1 "@$2" "$name" | grep -q 'status: NXDOMAIN'; }
	check "the name works before" soon 20 found home 192.168.1.1
	tool settings > "$work/now.json"
	jq --arg mac "$mac" '.family = {profiles: [{name: "Kid", blocked: ["social"], devices: [$mac]}]}' \
		"$work/now.json" > "$work/kid.json"
	check "social networks are blocked for one person" tool apply --yes "$work/kid.json"
	in_force() { [ "$(info .family.active)" = true ]; }
	check "the router gets the list and uses it" soon 90 in_force
	check "their device is told there is no such name" soon 20 refused home 192.168.1.1
	check "whichever server it asks" refused home 9.9.9.9
	check "other names still work for them" soon 20 names_work
	check "and nobody else is affected" soon 20 found guest 192.168.50.1
	jq 'del(.family)' "$work/kid.json" > "$work/free.json"
	check "the block is taken off again" tool apply --yes "$work/free.json"
	check "and the name works again" soon 30 found home 192.168.1.1

	section "Going back"
	jq '.networks.lan = {address: "192.168.77.1/24"}' "$work/home.json" > "$work/away.json"
	refuse "a change that cuts off this PC is taken back" "went back to the old settings" \
		tool apply --yes "$work/away.json" --seconds 30
	is "by the router itself" "$(info '.last_change.result + " " + .last_change.why')" "went-back no-answer"
	home ip addr add 192.168.77.50/24 dev eth0
	check "the router moves when this PC can follow" tool apply --yes "$work/away.json" --seconds 60
	is "and the tool knows the new address" "$(info .lan)" 192.168.77.1/24
	check "undo" tool undo --yes
	is "brings the old address back" "$(info .lan)" 192.168.1.1/24
	home ip addr del 192.168.77.50/24 dev eth0

	(home timeout 12 "$TOOL" apply --yes "$work/away.json" --seconds 600 > /dev/null 2>&1 || true) &
	moving=$!
	gone() { ! home ping -c 1 -W 1 192.168.1.1 > /dev/null; }
	check "a new address nobody has confirmed is in use" soon 11 gone
	$lab power-cut
	wait $moving
	check "after a power cut the router starts" $lab wait 150
	check "its agent answers" soon 30 tool info
	is "and it never used the new address again" \
		"$(info '.lan + " " + .last_change.why')" "192.168.1.1/24 restart"

	# With a mirror there is no package server to fetch WireGuard from.
	if [ -z "${OPENWRT_MIRROR:-}" ]; then
		section "Home VPN"
		# OpenWrt doesn't come with WireGuard. The lab router has no way to
		# OpenWrt's package server, so this PC copies what it needs from there,
		# signed lists and all, and the router installs it the way the app
		# has it do.
		mkdir "$work/wg"
		# shellcheck disable=SC2016 # expanded in the container
		docker run --rm -v "$work/wg:/out" "openwrt/rootfs:x86-64-$VERSION" sh -c '
			mkdir -p /var/lock && apk update && apk fetch --recursive -o /tmp kmod-wireguard wireguard-tools || exit 1
			for url in $(grep ^https /etc/apk/repositories.d/distfeeds.list); do
				dir=/out/${url#https://downloads.openwrt.org/}
				mkdir -p "${dir%/*}" && wget -q -O "$dir" "$url" && cp /tmp/*.apk "${dir%/*}/" || exit 1
			done' > "$work/fetch.log" 2>&1 || { cat "$work/fetch.log" >&2; fail "fetching WireGuard"; }
		cp -r "$work/wg/releases" "$work/share/"
		on_console "sed -i 's|https://downloads.openwrt.org|http://192.168.1.50:8000|' /etc/apk/repositories.d/distfeeds.list"
		check "WireGuard is installed with the main password" tool add-vpn --yes <<< "$PASSWORD"
		has_wireguard() { [ "$(info '.capabilities.wireguard and .internet.address != null')" = true ]; }
		check "the router can run a VPN now" soon 180 has_wireguard
		add_phone() { tool add-phone phone --yes > "$work/phone.txt"; }
		check "a phone is added" add_phone
		sed -n '/^\[Interface\]/,$p' "$work/phone.txt" > "$work/phone.conf"
		grep -vE '^(Address|DNS) ' "$work/phone.conf" > "$work/phone.wg"
		# The phone is somewhere on the internet. Its tunnel is made there and
		# then moved away, so only the tunnel's own packets use that network.
		ip netns add hu-away
		ip -n hu-internet link add wg0 type wireguard
		ip -n hu-internet link set wg0 netns hu-away
		away() { ip netns exec hu-away "$@"; }
		away wg setconf wg0 "$work/phone.wg"
		away ip addr add "$(sed -n 's/^Address = //p' "$work/phone.conf")" dev wg0
		away ip link set lo up
		away ip link set wg0 up
		away ip route add default dev wg0

		check "away from home, a PC at home can be reached" soon 30 web away http://192.168.1.50:8000/
		check "and the internet, through the router" web away http://198.51.100.10/
		is "with the router's safe names" \
			"$(who_answers away "$(sed -n 's/^DNS = //p' "$work/phone.conf")")" family-safe

		# A phone that is lost or sold has to stop working once it is taken off.
		tool settings > "$work/with-phone.json"
		jq '.vpn.peers = []' "$work/with-phone.json" > "$work/no-phone.json"
		check "a phone is taken off the VPN" tool apply --yes "$work/no-phone.json"
		check "and can't get in any more" soon 60 no_web away http://192.168.1.50:8000/
	fi
fi

if [ "$PART" != settings ]; then
	if [ -z "${OPENWRT_MIRROR:-}" ]; then
		section "The first firmware, from OpenWrt's server"
		first() { "$TOOL" firmware first --version $VERSION --to "$work/first" "$@"; }
		check "a router is found by its label, and its image is checked" first "TP-Link Archer AX23 v1"
		is "the image is saved" "$(find "$work/first" -name '*archer-ax23-v1*factory*' | wc -l)" 1
		refuse "a label without the hardware version is not enough" "hardware version" \
			first "TP-Link Archer AX23"
		refuse "a router OpenWrt doesn't know gets nothing" "no router called" \
			first "TP-Link Archer AX23 v99"
	fi

	section "Firmware"
	root=$(session root "$PASSWORD")
	head -c 300000 /dev/urandom | gzip > "$work/wrong.bin"
	home curl -sk --noproxy '*' -o /dev/null https://192.168.1.1/cgi-bin/cgi-upload \
		-F "sessionid=$root" -F filename=/tmp/firmware.bin -F filemode=0600 -F "filedata=@$work/wrong.bin"
	is "the router refuses a file that is no firmware" \
		"$(rpc "$root" system validate_firmware_image '{"path":"/tmp/firmware.bin"}' | jq '.result[1].valid')" false

	# The lab has no way out, so the tool reads the files that were fetched above.
	update() { tool firmware update --version $VERSION "$@" <<< "$PASSWORD"$'\n'FLASH; }
	cp -r "$work/openwrt" "$work/mirror"
	fake=$work/mirror/$FOLDER
	printf X | dd of="$fake/$IMAGE" bs=1 seek=5000 conv=notrunc status=none
	refuse "an image with one changed byte is refused" "damaged or was changed" update --from "$work/mirror"
	sum=$(sha256sum "$fake/$IMAGE" | cut -d ' ' -f 1)
	sed -i "s/^[0-9a-f]* \*$IMAGE\$/$sum *$IMAGE/" "$fake/sha256sums"
	refuse "a changed list is refused" "signature" update --from "$work/mirror"

	check "OpenWrt's own image passes every check" update --from "$work/openwrt" --only-check
	check "and is installed" update --from "$work/openwrt"
	is "a backup is on this PC" \
		"$(find "$HUETER_CONFIG_DIR/backups" -name '*.tar.gz' -size +1k | wc -l)" 1
	is "the agent put itself back, with the settings from before" \
		"$(tool settings | jq -r .router.hostname)" lab-router
	check "names work" soon 60 names_work
	is "names are still safe" "$(who_answers home 9.9.9.9)" family-safe
fi

printf '\nAll %s checks passed.\n' "$passed"
