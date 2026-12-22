// SPDX-License-Identifier: GPL-3.0-or-later
//
// Blocks known criminal networks: Spamhaus's DROP list, in two sets of the
// firewall that /usr/share/nftables.d/table-pre/10-hueter.nft defines and uses.
// Off until the person turns it on.
//
// The list comes from outside. Every line is checked, nothing the home needs is
// ever loaded, and when anything is wrong the last good list stays. A download
// that fails never touches the firewall.

'use strict';

import { cursor } from 'uci';
import { connect } from 'ubus';
import { mkdir, popen, readfile, rename, rmdir, stat, unlink, writefile } from 'fs';
import { exception, parse_drop, without } from 'hueter.nets';

const SOURCE = 'https://www.spamhaus.org/drop';
const KEPT = '/etc/hueter/blocklist';	// flash: survives a restart
const STATE = `${KEPT}/state.json`;
const WORK = '/var/run/hueter-blocklist';	// memory; only root can write there
const DAY = 86400, RETRY = 3600, MOST_BYTES = 4 * 1024 * 1024;

let loaded = null;

function settings() {
	const all = cursor().get_all('hueter_block', 'main') ?? {};
	return {
		on: all.enabled == '1',
		allow: filter(map(type(all.allow) == 'array' ? all.allow : [], exception), (n) => n),
		// Only the tests change where the list comes from.
		source: all.source ?? SOURCE
	};
}

function read_state() {
	try {
		return json(readfile(STATE) ?? '{}');
	}
	catch (e) {
		return {};
	}
}

// Written next to the file and then moved over it, so that it is never half there.
function save(path, text) {
	mkdir('/etc/hueter', 0o700);
	mkdir(KEPT, 0o700);
	return writefile(`${path}.new`, text) == length(text) && rename(`${path}.new`, path);
}

function kept(family) {
	const text = readfile(`${KEPT}/v${family}`);
	return text == null ? null : filter(split(text, '\n'), (line) => length(line));
}

// The addresses the home and its way to the internet need.
function needed() {
	const out = [];
	for (let i in connect()?.call('network.interface', 'dump')?.interface ?? []) {
		for (let list in [ 'ipv4-address', 'ipv6-address', 'ipv6-prefix', 'ipv6-prefix-assignment' ])
			for (let a in i[list] ?? [])
				push(out, `${a.address}/${a.mask}`);
		for (let route in i.route ?? [])
			if (route.nexthop && !(route.nexthop in [ '0.0.0.0', '::' ]))
				push(out, route.nexthop);
		for (let server in i['dns-server'] ?? [])
			push(out, server);
	}
	// Name servers that settings put in by hand, like "127.0.0.1#5453".
	cursor().foreach('dhcp', 'dnsmasq', (s) => {
		for (let server in (type(s.server) == 'array' ? s.server : []))
			push(out, replace(replace(server, /^.*\//, ''), /#.*$/, ''));
	});
	return out;
}

// Commands that replace what is in one set.
function fill(set, elements) {
	return `flush set inet fw4 ${set}\n` +
		(length(elements) ? `add element inet fw4 ${set} { ${join(', ', elements)} }\n` : '');
}

// Puts into the firewall what should be there now. Cheap when nothing changed.
// Everything is replaced in one step, so there is no moment without the list.
function sync(force) {
	const s = settings();
	const mine = s.on ? needed() : [];
	const allow = s.on ? map(s.allow, (n) => n.text) : [];
	const key = sprintf('%J', [ s.on, allow, mine, stat(`${KEPT}/v4`)?.mtime, stat(`${KEPT}/v6`)?.mtime ]);
	if (!force && key == loaded)
		return;

	const nets = s.on ? without([ ...(kept(4) ?? []), ...(kept(6) ?? []) ], mine) : [];
	const of = (family, list) => filter(list, (text) => (index(text, ':') >= 0) == (family == 6));
	const nft = popen('/usr/sbin/nft -f - 2>/dev/null', 'w');
	nft?.write(fill('hueter_bad4', of(4, nets)) + fill('hueter_bad6', of(6, nets)) +
		fill('hueter_allow4', of(4, allow)) + fill('hueter_allow6', of(6, allow)));
	// If the firewall isn't ready yet, the timer tries again.
	loaded = nft?.close() == 0 ? key : null;
}

// Is it time to ask for a new list? Spamhaus asks for no more than once a day.
function due() {
	if (!settings().on || time() < 1700000000)
		return false;
	// After a download that didn't get through, wait before the next try.
	if ((stat(`${WORK}/failed`)?.mtime ?? 0) > time() - RETRY)
		return false;
	const state = read_state();
	return length(filter([ 'v4', 'v6' ], (v) => {
		const next = state[v]?.next ?? 0;
		return next <= time() || next > time() + 2 * DAY;
	})) > 0;
}

function fetch_family(s, state, family) {
	const name = `v${family}`;
	const next = state[name]?.next ?? 0;
	if (next > time() && next <= time() + 2 * DAY)
		return;

	const path = `${WORK}/drop_${name}.json`;
	unlink(path);
	// uclient-fetch checks the server's certificate.
	if (system([ '/bin/uclient-fetch', '-q', '-T', '30', '-O', path, `${s.source}/drop_${name}.json` ], 120000) != 0) {
		writefile(`${WORK}/failed`, '');
		return;
	}
	const size = stat(path)?.size ?? 0;
	const nets = size > 0 && size <= MOST_BYTES ? parse_drop(readfile(path), family) : null;
	unlink(path);

	// The list was fetched, good or not: not again before tomorrow.
	state[name] ??= {};
	state[name].next = time() + DAY + clock()[1] % 7200;

	// A list that lost more than half of its lines is not believed.
	if (nets && length(nets) * 2 >= length(kept(family) ?? [])) {
		const text = join('\n', nets) + '\n';
		if (text == readfile(`${KEPT}/${name}`) || save(`${KEPT}/${name}`, text))
			state[name].checked_at = time();
	}
	save(STATE, sprintf('%J', state));
}

// Gets the lists, if it is time for that. Runs on its own, not in the timer:
// it can take a while.
function fetch() {
	if (!due())
		return;
	mkdir(WORK, 0o700);
	const lock = `${WORK}/lock`;
	if ((stat(lock)?.mtime ?? time()) < time() - 600)
		rmdir(lock);
	if (!mkdir(lock, 0o700))
		return;

	const s = settings(), state = read_state();
	fetch_family(s, state, 4);
	fetch_family(s, state, 6);
	rmdir(lock);
}

// What the app shows.
function status() {
	const s = settings(), state = read_state();
	const v4 = kept(4), v6 = kept(6);

	let blocked = null;
	const counter = popen('/usr/sbin/nft -j list counter inet fw4 hueter_blocked 2>/dev/null', 'r');
	try {
		for (let item in json(counter.read('all')).nftables)
			if (item.counter)
				blocked = item.counter.packets;
	}
	catch (e) {}
	counter?.close();

	return {
		on: s.on,
		// Not just "switched on": is there really something in the firewall?
		active: s.on && system('/usr/sbin/nft list set inet fw4 hueter_bad4 2>/dev/null | grep -q elements') == 0,
		entries: v4 || v6 ? length(v4 ?? []) + length(v6 ?? []) : null,
		checked_at: state.v4?.checked_at ?? null,
		blocked: s.on ? blocked : null
	};
}

export { sync, due, fetch, status };
