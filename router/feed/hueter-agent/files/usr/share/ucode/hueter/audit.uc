// SPDX-License-Identifier: GPL-3.0-or-later
//
// Looks for open doors on this router. Reports only: every finding names the
// piece of config bundle that would fix it, and the user decides.
// The words for each id are in docs/copy.

'use strict';

import { cursor } from 'uci';
import { readfile, access } from 'fs';
import { collect, as_list } from 'hueter.facts';
import { DNS_PROVIDERS } from 'hueter.validate';
import * as store from 'hueter.store';

const KNOWN_RESOLVERS = [
	'9.9.9.9', '149.112.112.112', '1.1.1.1', '1.0.0.1', '1.1.1.2', '1.0.0.2', '1.1.1.3', '1.0.0.3',
	'8.8.8.8', '8.8.4.4', '94.140.14.14', '94.140.15.15', '94.140.14.15', '94.140.15.16'
];

function password_missing() {
	for (let line in split(readfile('/etc/shadow') ?? '', '\n')) {
		const f = split(line, ':');
		if (f[0] == 'root')
			return f[1] === '';
	}
	return false;
}

function extra_admins() {
	const names = [];
	for (let line in split(readfile('/etc/passwd') ?? '', '\n')) {
		const f = split(line, ':');
		if (length(f) > 2 && f[2] === '0' && f[0] != 'root')
			push(names, f[0]);
	}
	return names;
}

function check_wifi(uci, report) {
	const groups = { 'wifi-open': [], 'wifi-old-encryption': [], 'wifi-default-name': [], 'wps-on': [] };

	uci.foreach('wireless', 'wifi-iface', (w) => {
		if ((w.mode ?? 'ap') != 'ap' || w.disabled == '1' || uci.get('wireless', w.device, 'disabled') == '1')
			return;
		const enc = lc(w.encryption ?? 'none');
		if (enc in [ 'none', 'owe' ] || enc == '')
			push(groups['wifi-open'], w.ssid);
		else if (match(enc, /^wep/) || match(enc, /tkip/) || match(enc, /^psk($|\+)/) || match(enc, /^psk-mixed/) || match(enc, /^wpa($|\+)/))
			push(groups['wifi-old-encryption'], w.ssid);
		if (w.ssid in [ 'OpenWrt', 'LEDE' ])
			push(groups['wifi-default-name'], w.ssid);
		if (w.wps_pushbutton == '1' || w.wps_label == '1' || length(w.wps_pin))
			push(groups['wps-on'], w.ssid);
	});
	for (let id, names in groups)
		if (length(names))
			report(id, id in [ 'wifi-open', 'wifi-old-encryption' ] ? 'urgent' : 'attention', { names: uniq(names) }, null);
}

function audit() {
	const uci = cursor();
	const facts = collect(store.current_bundle());
	const findings = [];
	const report = (id, risk, details, fix) => push(findings, { id, risk, details, fix });

	if (password_missing())
		report('no-password', 'urgent', {}, null);

	const admins = extra_admins();
	if (length(admins))
		report('extra-admin', 'urgent', { names: admins }, null);

	if (length(facts.open_doors))
		report('open-door', 'urgent', { names: map(facts.open_doors, (d) => d.name) }, { security: { close_open_doors: true } });

	check_wifi(uci, report);

	if (facts.capabilities.upnp && uci.get('upnpd', 'config', 'enabled') != '0')
		report('upnp-on', 'attention', {}, { security: { upnp: false } });

	uci.foreach('dropbear', 'dropbear', (d) => {
		if (d.enable !== '0' && lc(d.PasswordAuth ?? 'on') in [ 'on', '1', 'yes', 'true' ])
			report('ssh-password', 'attention', {}, { security: { ssh: facts.ssh_keys ? 'keys-only' : 'off' } });
	});
	if (facts.ssh_keys)
		report('ssh-keys', 'info', { count: facts.ssh_keys }, null);

	if (uci.get('uhttpd', 'main', 'redirect_https') != '1')
		report('admin-not-encrypted', 'attention', {}, { security: { https_only: true } });

	const dnsmasq = uci.get_all('dhcp', facts.sections.dnsmasq) ?? {};
	const servers = filter(as_list(dnsmasq.server), (s) => index(s, '/') < 0);
	const strange = filter(servers, (s) => !(split(s, '#')[0] in KNOWN_RESOLVERS) && index(s, '127.0.0.1') != 0);
	if (length(strange))
		report('dns-unexpected', 'attention', { servers: strange }, { dns: { provider: 'quad9', force: true } });
	else if (!length(servers))
		report('dns-unfiltered', 'attention', {}, { dns: { provider: 'quad9', force: true } });
	if (dnsmasq.rebind_protection === '0')
		report('dns-rebind', 'attention', {}, { dns: { provider: 'quad9', force: true } });

	const forwards = [];
	uci.foreach('firewall', 'redirect', (r) => {
		if (r.enabled !== '0' && r.src == 'wan' && index(r['.name'], 'hueter_') != 0 && r.dest_ip)
			push(forwards, { name: r.name ?? '', port: r.src_dport ?? '', to: r.dest_ip });
	});
	if (length(forwards))
		report('port-forwards', 'info', { forwards }, null);

	if (length(facts.radios) && !uci.get('network', 'hueter_guest'))
		report('no-guest-network', 'info', {}, null);

	return findings;
}

export { audit };
