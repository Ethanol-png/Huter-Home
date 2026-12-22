// SPDX-License-Identifier: GPL-3.0-or-later
//
// Plans and applies a config bundle.

'use strict';

import { cursor } from 'uci';
import { connect } from 'ubus';
import { popen } from 'fs';
import { validate } from 'hueter.validate';
import { translate } from 'hueter.translate';
import { collect, lan_address } from 'hueter.facts';
import * as store from 'hueter.store';

const SECRET = [ 'key', 'private_key', 'preshared_key' ];
const MIN_SECONDS = 30, MAX_SECONDS = 600;

function same(a, b) {
	return sprintf('%J', a) == sprintf('%J', b);
}

function shown(option, value) {
	return value != null && option in SECRET ? '(hidden)' : value;
}

// What would change, compared with the settings on the router now.
function compare(uci, edits) {
	const changes = [];
	const wanted = {};

	for (let e in edits) {
		wanted[`${e.config}.${e.section}`] = true;
		const now = uci.get_all(e.config, e.section);
		if (!now && e.type) {
			push(changes, { topic: e.topic, config: e.config, section: e.section, action: 'add' });
			continue;
		}
		for (let option, value in e.values)
			if (!same(now?.[option], value))
				push(changes, {
					topic: e.topic, config: e.config, section: e.section, action: 'change', option,
					from: shown(option, now?.[option]), to: shown(option, value)
				});
	}
	for (let config in store.CONFIGS)
		for (let name in (uci.get_all(config) ?? {}))
			if (index(name, 'hueter_') == 0 && !wanted[`${config}.${name}`])
				push(changes, { topic: 'removed', config, section: name, action: 'remove' });
	return changes;
}

function vpn_key(uci) {
	const existing = uci.get('network', 'hueter_vpn', 'private_key');
	if (existing)
		return existing;
	const p = popen('/usr/bin/wg genkey', 'r');
	const key = trim(p?.read('all') ?? '');
	p?.close();
	return key;
}

function plan(bundle) {
	const facts = collect(store.current_bundle());
	const errors = validate(bundle, facts);
	if (length(errors))
		return { errors };

	const uci = cursor();
	facts.vpn_private_key = bundle.vpn ? vpn_key(uci) : null;
	const edits = translate(bundle, facts);
	return { edits, changes: compare(uci, edits) };
}

function write_edits(edits) {
	const uci = cursor();
	const wanted = {};
	const touched = {};

	for (let e in edits)
		wanted[`${e.config}.${e.section}`] = true;

	for (let config in store.CONFIGS)
		for (let name in (uci.get_all(config) ?? {}))
			if (index(name, 'hueter_') == 0 && !wanted[`${config}.${name}`]) {
				uci.delete(config, name);
				touched[config] = true;
			}

	for (let e in edits) {
		if (e.type) {
			// Start clean, so an option that is no longer wanted doesn't linger.
			if (index(e.section, 'hueter_') == 0 && uci.get_all(e.config, e.section))
				uci.delete(e.config, e.section);
			uci.set(e.config, e.section, e.type);
		}
		for (let option, value in e.values) {
			if (value != null)
				uci.set(e.config, e.section, option, value);
			else if (uci.get(e.config, e.section, option) != null)
				uci.delete(e.config, e.section, option);
		}
		touched[e.config] = true;
	}
	for (let config in touched)
		if (!uci.commit(config))
			die(`cannot save ${config}`);
}

// Without the timer nobody would put the old settings back, so no timer means
// no change.
function timer_running() {
	const service = connect()?.call('service', 'list', { name: 'hueter' })?.hueter;
	for (let name, instance in (service?.instances ?? {}))
		if (instance.running)
			return true;
	return false;
}

function clamp(seconds) {
	return min(max(type(seconds) == 'int' ? seconds : 90, MIN_SECONDS), MAX_SECONDS);
}

// Where the router answers once the settings that were just written are used.
function new_address() {
	return split(lan_address(cursor()) ?? '', '/')[0];
}

function apply(bundle, seconds, reason) {
	if (store.pending())
		return { error: 'busy' };

	if (!timer_running())
		return { error: 'no-timer' };

	const planned = plan(bundle);
	if (planned.errors)
		return { error: 'invalid', errors: planned.errors };
	if (!length(planned.changes))
		return { error: 'no-change' };

	const id = store.backup(reason ?? 'change', uniq(map(planned.changes, (c) => c.topic)));
	const change = store.start_pending(id, clamp(seconds), bundle);
	try {
		write_edits(planned.edits);
	}
	catch (e) {
		store.roll_back('error');
		return { error: 'write-failed' };
	}
	change.saved = true;
	store.update_pending(change);
	return { id, seconds: change.seconds, address: new_address(), changes: planned.changes };
}

// "Go back" is a change like any other: it gets its own backup and its own
// timer, in case the old settings no longer work either.
function restore(id, seconds) {
	if (store.pending())
		return { error: 'busy' };
	if (!timer_running())
		return { error: 'no-timer' };
	if (!store.backup_info(id))
		return { error: 'no-backup' };

	const safety = store.backup('before-going-back', []);
	if (!store.backup_info(id))
		return { error: 'no-backup' };
	const change = store.start_pending(safety, clamp(seconds), null);
	if (!store.put_back(id)) {
		store.roll_back('error');
		return { error: 'write-failed' };
	}
	change.saved = true;
	store.update_pending(change);
	return { id: safety, seconds: change.seconds, address: new_address() };
}

export { plan, apply, restore };
