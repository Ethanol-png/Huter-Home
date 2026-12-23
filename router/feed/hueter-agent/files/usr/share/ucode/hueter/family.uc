// SPDX-License-Identifier: GPL-3.0-or-later
//
// The kinds of sites that some people at home can't open. Each of them has a
// small name server of their own, which asks the router's main one and refuses
// the names on the lists. The firewall sends their devices to it.
//
// The lists come from outside. Only well-formed names are used, and when a
// download is wrong the last good list stays.

'use strict';

import { cursor } from 'uci';
import { connect } from 'ubus';
import { mkdir, readfile, rename, rmdir, stat, unlink, writefile } from 'fs';

// Only the tests change where the lists come from.
const SOURCE = 'https://raw.githubusercontent.com';
const LISTS = {
	adult: '/StevenBlack/hosts/master/alternates/porn-only/hosts',
	gambling: '/hagezi/dns-blocklists/main/dnsmasq/gambling.mini.txt',
	social: '/hagezi/dns-blocklists/main/dnsmasq/social.txt',
	// Goes with the others, so a browser can't look names up somewhere else.
	bypass: '/hagezi/dns-blocklists/main/dnsmasq/doh.txt'
};
const KEPT = '/etc/hueter/family';	// flash: survives a restart
const STATE = `${KEPT}/state.json`;
const WORK = '/var/run/hueter-family';	// memory
const DAY = 86400, RETRY = 3600, MOST_BYTES = 8 * 1024 * 1024;
// About what one name costs in memory, and what is left for everything else.
const BYTES_PER_NAME = 100, SPARE = 24 * 1024 * 1024;

// One for each name server: people with the same choices share theirs.
function servers() {
	const out = {};
	cursor().foreach('hueter_family', 'profile', (s) => {
		out[s.port] = type(s.blocked) == 'array' ? s.blocked : [ s.blocked ];
	});
	return out;
}

// The lists that are needed now.
function wanted(all) {
	const kinds = {};
	for (let port, blocked in all)
		for (let kind in blocked)
			if (kind in LISTS)
				kinds[kind] = kinds.bypass = true;
	return keys(kinds);
}

function read_state() {
	try {
		return json(readfile(STATE) ?? '{}');
	}
	catch (e) {
		return {};
	}
}

// Both ways of writing a list: `local=/name/` and `0.0.0.0 name`. Nothing that
// isn't a plain name gets through, so a list can't say anything else.
function names(text) {
	const out = [];
	for (let line in split(text ?? '', '\n')) {
		const found = match(line, /^local=\/([^\/]+)\/\r?$/) ?? match(line, /^0\.0\.0\.0 ([^ \t#]+)[ \t\r]*$/);
		const name = found ? lc(found[1]) : '';
		if (length(name) <= 253 && name != '0.0.0.0' && match(name, /^[a-z0-9_-]+(\.[a-z0-9_-]+)+$/))
			push(out, name);
	}
	return out;
}

function memory_available() {
	const found = match(readfile('/proc/meminfo') ?? '', /MemAvailable: +([0-9]+) kB/);
	return found ? +found[1] * 1024 : 0;
}

// Writes what the name servers read. Run by their init script, before it starts
// them.
function prepare() {
	mkdir(WORK, 0o755);
	system(`rm -f ${WORK}/*.conf ${WORK}/*.list ${WORK}/short`);
	const all = servers();
	const state = read_state();

	const have = {};
	for (let kind in wanted(all))
		if (stat(`${KEPT}/${kind}.gz`) && system(`/bin/gzip -dc ${KEPT}/${kind}.gz >${WORK}/${kind}.list`) == 0)
			have[kind] = state[kind]?.entries ?? 0;

	let room = memory_available() - SPARE;
	for (let port, blocked in all) {
		let lists = filter([ 'bypass', ...blocked ], (kind) => kind in have);
		let cost = 0;
		for (let kind in lists)
			cost += have[kind] * BYTES_PER_NAME;
		// Without room it still answers, so that nobody loses the internet, and
		// the app says that nothing is blocked.
		if (cost > room) {
			writefile(`${WORK}/short`, '1');
			lists = [];
		}
		else
			room -= cost;
		writefile(`${WORK}/${+port}.conf`, join('\n', [
			`port=${+port}`,
			'no-resolv',
			'no-hosts',
			'server=127.0.0.1#53',
			'local-service',
			'pid-file',
			'cache-size=150',
			...map(lists, (kind) => `conf-file=${WORK}/${kind}.list`),
			''
		]));
	}
}

function restart() {
	system('/etc/init.d/hueter-family restart >/dev/null 2>&1');
}

// Is it time to ask for new lists? Once a day, and only for lists in use.
function due() {
	if (time() < 1700000000 || (stat(`${WORK}/failed`)?.mtime ?? 0) > time() - RETRY)
		return false;
	const state = read_state();
	return length(filter(wanted(servers()), (kind) => {
		const next = state[kind]?.next ?? 0;
		return next <= time() || next > time() + 2 * DAY || !stat(`${KEPT}/${kind}.gz`);
	})) > 0;
}

function fetch_list(source, state, kind) {
	const next = state[kind]?.next ?? 0;
	if (next > time() && next <= time() + 2 * DAY && stat(`${KEPT}/${kind}.gz`))
		return false;

	const path = `${WORK}/${kind}.new`;
	unlink(path);
	// uclient-fetch checks the server's certificate.
	if (system([ '/bin/uclient-fetch', '-q', '-T', '30', '-O', path, `${source}${LISTS[kind]}` ], 120000) != 0) {
		writefile(`${WORK}/failed`, '');
		return false;
	}
	const size = stat(path)?.size ?? 0;
	const found = size > 0 && size <= MOST_BYTES ? names(readfile(path)) : [];

	state[kind] ??= {};
	state[kind].next = time() + DAY + clock()[1] % 7200;

	// A list that is empty, or lost more than half of its names, is not believed.
	let changed = false;
	if (length(found) && length(found) * 2 >= (state[kind].entries ?? 0)) {
		const text = join('', map(found, (name) => `local=/${name}/\n`));
		if (writefile(path, text) == length(text) &&
		    system(`/bin/gzip -c ${path} >${KEPT}/${kind}.gz.new`) == 0 &&
		    rename(`${KEPT}/${kind}.gz.new`, `${KEPT}/${kind}.gz`)) {
			state[kind].entries = length(found);
			state[kind].checked_at = time();
			changed = true;
		}
	}
	unlink(path);
	writefile(STATE, sprintf('%J', state));
	return changed;
}

// Gets the lists, if it is time for that. Runs on its own, not in the timer: it
// can take a while.
function fetch() {
	if (!due())
		return;
	mkdir(WORK, 0o755);
	mkdir('/etc/hueter', 0o700);
	mkdir(KEPT, 0o700);
	const lock = `${WORK}/lock`;
	if ((stat(lock)?.mtime ?? time()) < time() - 600)
		rmdir(lock);
	if (!mkdir(lock, 0o700))
		return;

	const source = cursor().get('hueter_family', 'main', 'source') ?? SOURCE;
	const state = read_state();
	let changed = false;
	for (let kind in wanted(servers()))
		changed = fetch_list(source, state, kind) || changed;
	rmdir(lock);
	if (changed)
		restart();
}

// What the app shows. Null when nobody has anything blocked.
function status() {
	const all = servers();
	if (!length(keys(all)))
		return null;
	const state = read_state();
	const kinds = wanted(all);
	const missing = filter(kinds, (kind) => kind != 'bypass' && !stat(`${KEPT}/${kind}.gz`));
	const running = connect()?.call('service', 'list', { name: 'hueter-family' })?.['hueter-family']?.instances ?? {};
	const up = length(filter(values(running), (i) => i.running)) >= length(keys(all));
	const short = !!stat(`${WORK}/short`);
	let checked_at = null;
	for (let kind in kinds) {
		const at = state[kind]?.checked_at;
		if (at != null && (checked_at == null || at < checked_at))
			checked_at = at;
	}
	return {
		// Not just "chosen": is it really in force?
		active: up && !short && !length(missing),
		waiting: missing,
		short_of_memory: short,
		checked_at
	};
}

export { names, prepare, due, fetch, restart, status };
