// SPDX-License-Identifier: GPL-3.0-or-later
//
// Backups and the "keep this change?" timer.
//
// A change is written down as pending before the first setting is touched. It
// only becomes permanent when somebody who can still reach the router says so.
// If nobody does in time, or the router restarts first, the backup goes back.
// The pending file lives in flash, not in /tmp, because pulling the plug is
// the first thing people do when the internet stops working.

'use strict';

import { cursor } from 'uci';
import { readfile, writefile, lsdir, mkdir, unlink, rmdir, rename, access, chmod, stat } from 'fs';

const ROOT = '/etc/hueter';
const BACKUPS = `${ROOT}/backups`;
const PENDING = `${ROOT}/pending.json`;
const ROLLING = `${ROOT}/rolling-back.json`;
const BUNDLE = `${ROOT}/bundle.json`;
const LAST = `${ROOT}/last-change.json`;
const KEEP_BACKUPS = 10;
const SETTLE_SECONDS = 5;

const CONFIGS = [ 'network', 'wireless', 'firewall', 'dhcp', 'system', 'dropbear', 'uhttpd', 'upnpd', 'https-dns-proxy', 'hueter_block', 'hueter_family' ];

function read_json(path) {
	const text = readfile(path);
	if (!length(text))
		return null;
	try { return json(text); }
	catch (e) { return null; }
}

// Bundles and backups hold the Wi-Fi password, so nothing here is world-readable.
function write_private(path, text) {
	const tmp = `${path}.new`;
	if (writefile(tmp, text) == null || !chmod(tmp, 0o600) || !rename(tmp, path))
		die(`cannot write ${path}`);
}

function write_json(path, value) {
	write_private(path, sprintf('%J\n', value));
}

function prepare() {
	for (let dir in [ ROOT, BACKUPS ])
		if (!access(dir)) {
			mkdir(dir);
			chmod(dir, 0o700);
		}
}

function uptime() {
	return +split(readfile('/proc/uptime'), ' ')[0];
}

function boot_id() {
	return trim(readfile('/proc/sys/kernel/random/boot_id'));
}

function backup_ids() {
	return sort(filter(map(lsdir(BACKUPS) ?? [], (n) => +n), (n) => n > 0), (a, b) => a - b);
}

function remove_backup(id) {
	const dir = `${BACKUPS}/${id}`;
	for (let name in (lsdir(dir) ?? []))
		unlink(`${dir}/${name}`);
	rmdir(dir);
}

function backup(reason, topics) {
	prepare();
	const ids = backup_ids();
	const id = (length(ids) ? ids[-1] : 0) + 1;
	const dir = `${BACKUPS}/${id}`;

	if (!mkdir(dir))
		die('cannot create a backup');
	chmod(dir, 0o700);

	const saved = [];
	for (let name in CONFIGS) {
		const text = readfile(`/etc/config/${name}`);
		if (text == null)
			continue;
		write_private(`${dir}/${name}`, text);
		push(saved, name);
	}
	const bundle = readfile(BUNDLE);
	if (bundle != null)
		write_private(`${dir}/bundle.json`, bundle);
	write_json(`${dir}/about.json`, { id, at: time(), reason, topics, configs: saved, bundle: bundle != null });

	while (length(ids) >= KEEP_BACKUPS)
		remove_backup(shift(ids));
	return id;
}

function backup_info(id) {
	return type(id) == 'int' && id > 0 ? read_json(`${BACKUPS}/${id}/about.json`) : null;
}

function backups() {
	return reverse(filter(map(backup_ids(), backup_info), (b) => b != null));
}

function put_back(id) {
	const about = backup_info(id);
	if (!about)
		return false;
	for (let name in about.configs) {
		const text = readfile(`${BACKUPS}/${id}/${name}`);
		const mode = stat(`/etc/config/${name}`)?.mode ?? 0o600;
		if (text == null)
			return false;
		write_private(`/etc/config/${name}`, text);
		chmod(`/etc/config/${name}`, mode);
	}
	if (about.bundle)
		write_private(BUNDLE, readfile(`${BACKUPS}/${id}/bundle.json`));
	else
		unlink(BUNDLE);
	system('sync');
	return true;
}

function pending() {
	return read_json(PENDING);
}

function start_pending(backup_id, seconds, bundle) {
	const change = {
		id: backup_id,
		boot: boot_id(),
		deadline: uptime() + seconds,
		seconds,
		// The timer leaves the new settings alone until all of them are saved.
		saved: false,
		in_use_since: null,
		bundle
	};
	write_json(PENDING, change);
	system('sync');
	return change;
}

function update_pending(change) {
	// Never bring back a change that was confirmed in the meantime.
	if (access(PENDING))
		write_json(PENDING, change);
}

function seconds_left(change) {
	const left = change.deadline - uptime();
	return left > 0 ? int(left) : 0;
}

// rename() decides who wins when "keep" and the timer happen at the same time.
//
// "Keep" only counts once the new settings have been in use for a moment. An
// answer that arrives before that proves nothing about them.
function keep(id) {
	const change = pending();
	if (!change || change.id != id)
		return 'gone';
	if (change.in_use_since == null || uptime() - change.in_use_since < SETTLE_SECONDS)
		return 'too-early';
	if (!rename(PENDING, `${ROOT}/kept.json`))
		return 'gone';
	if (change.bundle)
		write_json(BUNDLE, change.bundle);
	write_json(LAST, { id, result: 'kept', at: time() });
	unlink(`${ROOT}/kept.json`);
	system('sync');
	return 'kept';
}

function roll_back(why) {
	if (!access(ROLLING) && !rename(PENDING, ROLLING))
		return false;
	const change = read_json(ROLLING);
	const ok = change ? put_back(change.id) : false;
	write_json(LAST, { id: change?.id, result: ok ? 'went-back' : 'failed', why, at: time() });
	unlink(ROLLING);
	system('sync');
	return ok;
}

function interrupted() {
	const change = pending();
	return !!access(ROLLING) || (change != null && change.boot != boot_id());
}

function current_bundle() {
	return read_json(BUNDLE);
}

// OpenWrt runs and removes this script on every start, so it has to be put
// there again each time. It only does something after a firmware update.
function prepare_return() {
	const script = '/etc/uci-defaults/99-hueter-return';
	if (access(script) || !access(`${ROOT}/packages/hueter-agent.apk`))
		return;
	writefile(script, readfile('/usr/share/hueter/return.sh'));
	chmod(script, 0o755);
}

function last_change() {
	return read_json(LAST);
}

export {
	CONFIGS, ROOT, prepare, prepare_return, backup, backups, backup_info, put_back, pending, start_pending,
	update_pending, seconds_left, keep, roll_back, interrupted, current_bundle, last_change, uptime, read_json
};
