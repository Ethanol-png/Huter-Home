// SPDX-License-Identifier: GPL-3.0-or-later
//
// The devices on the home network: who is new, who is online, who is paused.
//
// Pausing uses one nftables set that sits in front of the rule for existing
// connections, so a running video stops too, and nobody else on the network
// notices anything: the firewall is not reloaded.
//
// That stops what a device sends. A stream that needs no answer would still
// arrive, so the router also forgets the device's open connections.

'use strict';

import { cursor } from 'uci';
import { popen, readfile, writefile, access } from 'fs';
import { as_list } from 'hueter.facts';

const MAX_DEVICES = 300;
const DAYS = [ 'sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat' ];

let last_paused = null;     // the addresses in the set, or null if unsure

function clean_mac(mac) {
	const m = type(mac) == 'string' ? lc(mac) : '';
	return match(m, /^([0-9a-f]{2}:){5}[0-9a-f]{2}$/) ? m : null;
}

function section_for(mac) {
	return `d_${replace(mac, ':', '')}`;
}

function minutes(clock) {
	const m = type(clock) == 'string' ? match(clock, /^([01][0-9]|2[0-3]):([0-5][0-9])$/) : null;
	return m ? +m[1] * 60 + +m[2] : null;
}

// A bedtime belongs to the day it starts on: "Sunday 21:00 to 07:00" ends on
// Monday morning.
function in_bedtime(device, now) {
	const from = minutes(device.bed_from), to = minutes(device.bed_to);
	if (from == null || to == null || from == to)
		return false;

	const days = as_list(device.bed_days);
	const today = DAYS[now.wday % 7], yesterday = DAYS[(now.wday + 6) % 7];
	const at = now.hour * 60 + now.min;

	if (from < to)
		return today in days && at >= from && at < to;
	return (today in days && at >= from) || (yesterday in days && at < to);
}

function known(uci) {
	const all = {};
	uci.foreach('hueter', 'device', (d) => {
		const mac = clean_mac(d.mac);
		if (mac)
			all[mac] = d;
	});
	return all;
}

function paused_now(now) {
	const paused = [];
	for (let mac, d in known(cursor()))
		if (d.paused == '1' || in_bedtime(d, now))
			push(paused, mac);
	return sort(paused);
}

// Writing an address to this file ends its connections. OpenWrt adds that to
// the kernel.
function end_connections(macs) {
	const p = popen('/sbin/ip -4 -o neigh show 2>/dev/null; /sbin/ip -6 -o neigh show 2>/dev/null', 'r');
	for (let line = p?.read('line'); length(line); line = p.read('line')) {
		const m = match(line, /^([0-9a-f.:]+) dev .*lladdr ([0-9a-f:]{17})/);
		if (m && m[2] in macs)
			writefile('/proc/net/nf_conntrack', m[1]);
	}
	p?.close();
}

function sync(force) {
	const paused = paused_now(localtime());
	if (!force && last_paused && join(' ', paused) == join(' ', last_paused))
		return true;

	const p = popen('/usr/sbin/nft -f - 2>/dev/null', 'w');
	p.write('flush set inet fw4 hueter_paused\n');
	if (length(paused))
		p.write(`add element inet fw4 hueter_paused { ${join(', ', paused)} }\n`);
	const ok = p.close() == 0;
	const before = force ? [] : last_paused ?? [];
	const added = filter(paused, (mac) => !(mac in before));
	if (ok && length(added))
		end_connections(added);
	// The firewall may still be starting. Try again on the next round.
	last_paused = ok ? paused : null;
	return ok;
}

function neighbours() {
	const found = {};
	const p = popen('/sbin/ip -4 -o neigh show 2>/dev/null; /sbin/ip -6 -o neigh show 2>/dev/null', 'r');
	for (let line = p?.read('line'); length(line); line = p.read('line')) {
		const m = match(line, /^([0-9a-f.:]+) dev ([^ ]+) .*lladdr ([0-9a-f:]{17}) .*(REACHABLE|DELAY|PROBE|STALE|PERMANENT)/);
		if (m && !found[m[3]]?.online)
			found[m[3]] = { ip: m[1], dev: m[2], online: m[4] != 'STALE' };
	}
	p?.close();
	return found;
}

function leases() {
	const found = {};
	for (let line in split(readfile('/tmp/dhcp.leases') ?? '', '\n')) {
		const f = split(line, ' ');
		const mac = clean_mac(f[1]);
		if (mac)
			found[mac] = { ip: f[2], host: f[3] == '*' ? null : f[3] };
	}
	return found;
}

function zone_of(ip, uci) {
	for (let zone in [ 'guest', 'smart' ]) {
		const net = as_list(uci.get('network', `hueter_${zone}`, 'ipaddr'))[0];
		if (net && index(ip ?? '', join('.', slice(split(split(net, '/')[0], '.'), 0, 3)) + '.') == 0)
			return zone;
	}
	return 'home';
}

function wan_devices(uci) {
	const devs = {};
	for (let net in [ 'wan', 'wan6' ])
		for (let dev in as_list(uci.get('network', net, 'device')))
			devs[dev] = true;
	return devs;
}

function list() {
	const uci = cursor();
	const mine = known(uci), near = neighbours(), lease = leases(), wan = wan_devices(uci);
	const paused = {};
	for (let mac in paused_now(localtime()))
		paused[mac] = true;

	const macs = {};
	for (let source in [ mine, lease ])
		for (let mac in source)
			macs[mac] = true;
	for (let mac, n in near)
		if (!wan[n.dev])
			macs[mac] = true;

	const out = [];
	for (let mac in sort(keys(macs))) {
		const d = mine[mac];
		const ip = lease[mac]?.ip ?? near[mac]?.ip;
		push(out, {
			mac, ip,
			host: lease[mac]?.host ?? d?.host,
			name: d?.name,
			zone: zone_of(ip, uci),
			online: near[mac]?.online ?? false,
			known: d?.known == '1',
			first_seen: +(d?.first_seen ?? 0),
			// Phones make up a new address per network. Worth saying, because
			// such a phone shows up as "new" again after a reset.
			private_address: !!(hex(substr(mac, 0, 2)) & 2),
			paused: !!paused[mac],
			paused_by_hand: d?.paused == '1',
			bedtime: d?.bed_from ? { from: d.bed_from, to: d.bed_to, days: as_list(d.bed_days) } : null
		});
	}
	return out;
}

function ensure(uci, mac) {
	const id = section_for(mac);
	if (uci.get('hueter', id))
		return id;

	// A device that keeps inventing addresses must not fill the flash.
	const all = known(uci);
	if (length(all) >= MAX_DEVICES) {
		const strangers = sort(filter(values(all), (d) => d.known != '1'), (a, b) => +a.first_seen - +b.first_seen);
		if (!length(strangers))
			return null;
		uci.delete('hueter', strangers[0]['.name']);
	}
	uci.set('hueter', id, 'device');
	uci.set('hueter', id, 'mac', mac);
	uci.set('hueter', id, 'first_seen', `${time()}`);
	uci.set('hueter', id, 'known', '0');
	return id;
}

// Called for every new DHCP lease. Only a device nobody has seen before leads
// to a write.
function seen(mac, host) {
	mac = clean_mac(mac);
	if (!mac)
		return;
	const uci = cursor();
	if (uci.get('hueter', section_for(mac)))
		return;
	const id = ensure(uci, mac);
	if (!id)
		return;
	if (length(host))
		uci.set('hueter', id, 'host', replace(substr(host, 0, 63), /[^A-Za-z0-9._-]/g, '?'));
	uci.commit('hueter');
}

function change(args) {
	const mac = clean_mac(args.mac);
	if (!mac)
		return { error: 'mac' };

	const edits = {};
	if (args.name != null) {
		if (type(args.name) != 'string' || length(args.name) > 40 || match(args.name, /[[:cntrl:]]/))
			return { error: 'text' };
		edits.name = args.name;
	}
	if (args.known != null)
		edits.known = args.known ? '1' : '0';
	if (args.paused != null)
		edits.paused = args.paused ? '1' : '0';
	if (args.bedtime != null) {
		const b = args.bedtime;
		if (!length(b))
			edits.bed_from = edits.bed_to = edits.bed_days = '';
		else {
			const days = type(b.days) == 'array' ? filter(DAYS, (d) => d in b.days) : [];
			if (minutes(b.from) == null || minutes(b.to) == null || b.from == b.to || !length(days))
				return { error: 'bedtime' };
			edits.bed_from = b.from;
			edits.bed_to = b.to;
			edits.bed_days = days;
		}
	}

	const uci = cursor();
	const id = ensure(uci, mac);
	if (!id)
		return { error: 'too-many-devices' };

	// What the app needs to undo this.
	const before = {};
	for (let option, value in edits) {
		before[option] = uci.get('hueter', id, option);
		if (length(value))
			uci.set('hueter', id, option, value);
		else if (before[option] != null)
			uci.delete('hueter', id, option);
	}
	uci.commit('hueter');
	return { mac, before, active: sync(true) };
}

export { list, seen, change, sync, in_bedtime, clean_mac };
