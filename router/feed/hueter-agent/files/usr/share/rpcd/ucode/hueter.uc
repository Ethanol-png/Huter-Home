// SPDX-License-Identifier: GPL-3.0-or-later
//
// The Hüter agent's ubus object. Thin on purpose: a fixed list of named
// actions with checked input, and no way to run a command.
// The API is described in docs/formats/router-agent-api.md.

'use strict';

import { cursor } from 'uci';
import { connect } from 'ubus';
import { access, popen, mkdir, unlink, readfile, writefile, stat } from 'fs';
import * as store from 'hueter.store';
import * as changes from 'hueter.change';
import * as devices from 'hueter.devices';
import * as blocklist from 'hueter.blocklist';
import * as family from 'hueter.family';
import { audit } from 'hueter.audit';
import { collect } from 'hueter.facts';

const API = 1;
const PACKAGES = [ 'hueter-agent', 'hueter-webui' ];
const ADD_VPN = '/tmp/hueter-add-vpn';
// Longer than this and the installation is not coming back.
const ADD_VPN_SECONDS = 600;

function describe_pending() {
	const change = store.pending();
	return change ? { id: change.id, seconds_left: store.seconds_left(change) } : null;
}

function logins() {
	const found = [];
	cursor().foreach('rpcd', 'login', (l) => {
		if (index(l['.name'], 'hueter_') == 0)
			push(found, { username: l.username, label: l.hueter_label ?? '' });
	});
	return found;
}

// 'running', 'failed' or null when nothing is being installed.
function vpn_install() {
	const state = trim(readfile(ADD_VPN) ?? '');
	if (!length(state))
		return null;
	return state == 'running' && time() - stat(ADD_VPN).mtime < ADD_VPN_SECONDS ? 'running' : 'failed';
}

// Where the internet reaches this router, for the home VPN.
function internet_side() {
	const wan = connect().call('network.interface.wan', 'status');
	return { up: !!wan?.up, address: wan?.['ipv4-address']?.[0]?.address };
}

function vpn_public_key() {
	const p = popen('uci -q get network.hueter_vpn.private_key | wg pubkey 2>/dev/null', 'r');
	const key = trim(p?.read('all') ?? '');
	p?.close();
	return length(key) ? key : null;
}

const methods = {
	// Who is this router, and what can it do?
	info: {
		call: function() {
			const facts = collect(null);
			const board = connect().call('system', 'board') ?? {};
			return {
				api: API,
				board: {
					name: board.board_name, model: board.model, hostname: board.hostname,
					filesystem: board.rootfs_type, efi: !!access('/sys/firmware/efi'),
					target: board.release?.target, version: board.release?.version, revision: board.release?.revision
				},
				capabilities: { ...facts.capabilities, wifi: length(facts.radios) > 0 },
				radios: facts.radios,
				ports: facts.ports,
				lan: facts.lan,
				internet: internet_side(),
				vpn_public_key: facts.capabilities.wireguard ? vpn_public_key() : null,
				vpn_install: vpn_install(),
				pending: describe_pending(),
				last_change: store.last_change(),
				blocklist: blocklist.status(),
				family: family.status()
			};
		}
	},

	// Fetches and installs WireGuard. A fixed list of packages, never a name
	// from outside.
	add_vpn: {
		call: function() {
			if (collect(null).capabilities.wireguard)
				return { installed: true };
			if (vpn_install() != 'running') {
				writefile(ADD_VPN, 'running\n');
				system('/bin/sh /usr/libexec/hueter/add-vpn </dev/null >/dev/null 2>&1 &');
			}
			return { started: true };
		}
	},

	// The bundle that was kept last, or null when Hüter has not set anything up.
	bundle: {
		call: function() {
			return { bundle: store.current_bundle() };
		}
	},

	plan: {
		args: { bundle: {} },
		call: function(request) {
			const planned = changes.plan(request.args.bundle);
			return planned.errors ? { errors: planned.errors } : { changes: planned.changes };
		}
	},

	apply: {
		args: { bundle: {}, seconds: 90 },
		call: function(request) {
			return changes.apply(request.args.bundle, request.args.seconds, 'change');
		}
	},

	// "It works, keep it." Whoever can say this can still reach the router,
	// which is exactly what the timer wants to know.
	keep: {
		args: { id: 1 },
		call: function(request) {
			return { result: store.keep(request.args.id) };
		}
	},

	// "Go back now", without waiting for the timer.
	cancel: {
		args: { id: 1 },
		call: function(request) {
			const change = store.pending();
			if (!change || change.id != request.args.id)
				return { cancelled: false };
			change.deadline = 0;
			store.update_pending(change);
			return { cancelled: true };
		}
	},

	backups: {
		call: function() {
			return { backups: store.backups() };
		}
	},

	restore: {
		args: { id: 1, seconds: 90 },
		call: function(request) {
			return changes.restore(request.args.id, request.args.seconds);
		}
	},

	audit: {
		call: function() {
			return { findings: audit() };
		}
	},

	devices: {
		call: function() {
			return { devices: devices.list() };
		}
	},

	device_set: {
		args: { mac: '', name: '', known: true, paused: true, bedtime: {} },
		call: function(request) {
			return devices.change(request.args);
		}
	},

	// Gives the Hüter app its own login, so it never has to store the router's
	// main password. Only a session that already has the main password may.
	pair: {
		args: { username: '', password_hash: '', label: '' },
		call: function(request) {
			const username = request.args.username, password_hash = request.args.password_hash, label = request.args.label;
			if (!match(username ?? '', /^hueter-[0-9a-f]{8}$/))
				return { error: 'username' };
			// SHA-512 crypt only. The app hashes the secret; it is never sent here.
			if (!match(password_hash ?? '', /^\$6\$(rounds=[0-9]{4,6}\$)?[.\/A-Za-z0-9]{8,16}\$[.\/A-Za-z0-9]{86}$/))
				return { error: 'password-hash' };
			if (type(label) != 'string' || length(label) > 40 || match(label, /[[:cntrl:]]/))
				return { error: 'text' };

			const uci = cursor();
			const id = replace(username, '-', '_');
			uci.set('rpcd', id, 'login');
			uci.set('rpcd', id, 'username', username);
			uci.set('rpcd', id, 'password', password_hash);
			uci.set('rpcd', id, 'read', [ 'hueter' ]);
			uci.set('rpcd', id, 'write', [ 'hueter' ]);
			uci.set('rpcd', id, 'hueter_label', label);
			return { paired: !!uci.commit('rpcd') };
		}
	},

	unpair: {
		args: { username: '' },
		call: function(request) {
			const uci = cursor();
			const id = replace(request.args.username ?? '', '-', '_');
			if (!match(id, /^hueter_[0-9a-f]{8}$/) || !uci.get('rpcd', id))
				return { unpaired: false };
			uci.delete('rpcd', id);
			return { unpaired: !!uci.commit('rpcd') };
		}
	},

	paired: {
		call: function() {
			return { logins: logins() };
		}
	},

	// Keeps a copy of Hüter's own package, so the agent can put itself back
	// after a firmware update replaces everything that isn't a setting.
	keep_package: {
		args: { name: '' },
		call: function(request) {
			const name = request.args.name;
			if (!(name in PACKAGES))
				return { error: 'name' };
			// apk checks the signature against the keys this router trusts.
			if (system([ '/usr/bin/apk', 'verify', '/tmp/upload.apk' ]) != 0)
				return { error: 'signature' };
			store.prepare();
			mkdir('/etc/hueter/packages');
			if (system([ '/bin/cp', '/tmp/upload.apk', `/etc/hueter/packages/${name}.apk` ]) != 0)
				return { error: 'write-failed' };
			unlink('/tmp/upload.apk');
			// At once: the firmware may be updated a moment from now.
			store.prepare_return();
			return { kept: true };
		}
	}
};

return { hueter: methods };
