// SPDX-License-Identifier: GPL-3.0-or-later
//
// Reads what this router looks like right now. Everything the checks and the
// translator need to know comes from here, so both of them can stay pure.

'use strict';

import { cursor } from 'uci';
import { access, readfile, lsdir, stat, glob } from 'fs';
import timezones from 'luci.zoneinfo';

const REMOTE_PORTS = [ 22, 23, 80, 443, 8080, 8443 ];

function as_list(v) {
	return type(v) == 'array' ? v : (v == null || v === '' ? [] : split(`${v}`, /[ \t]+/));
}

function zone_has_wan(zone) {
	for (let net in as_list(zone.network))
		if (net in [ 'wan', 'wan6' ])
			return true;
	return zone.name == 'wan';
}

function port_matches(spec, wanted) {
	if (spec == null)
		return true;
	for (let part in as_list(spec)) {
		const m = match(part, /^([0-9]+)([-:]([0-9]+))?$/);
		if (!m)
			continue;
		const from = +m[1], to = m[3] ? +m[3] : from;
		for (let port in wanted)
			if (port >= from && port <= to)
				return true;
	}
	return false;
}

// Rules and zones that let the internet reach this router's own pages.
function open_doors(uci) {
	const doors = [];
	const wan = {};

	uci.foreach('firewall', 'zone', (z) => {
		if (!zone_has_wan(z))
			return;
		wan[z.name] = true;
		if (uc(z.input ?? '') == 'ACCEPT')
			push(doors, { kind: 'zone', section: z['.name'], name: z.name });
	});
	uci.foreach('firewall', 'rule', (r) => {
		if (!(wan[r.src] || r.src == '*') || r.dest || uc(r.target ?? '') != 'ACCEPT' || r.enabled === '0')
			return;
		const proto = as_list(r.proto ?? 'tcp udp');
		if (!('tcp' in proto || 'all' in proto || 'any' in proto || '6' in proto))
			return;
		if (port_matches(r.dest_port, REMOTE_PORTS))
			push(doors, { kind: 'rule', section: r['.name'], name: r.name ?? r['.name'] });
	});
	return doors;
}

function lan_address(uci) {
	const lan = uci.get_all('network', 'lan') ?? {};
	const first = as_list(lan.ipaddr)[0];
	if (!first)
		return null;
	if (index(first, '/') > 0)
		return first;

	let bits = 0;
	for (let part in split(lan.netmask ?? '255.255.255.0', '.'))
		for (let n = +part; n > 0; n = (n << 1) & 255)
			bits++;
	return `${first}/${bits}`;
}

function free_ports(uci, taken) {
	const used = { ...taken };
	uci.foreach('network', 'interface', (i) => {
		for (let dev in as_list(i.device))
			used[split(dev, '.')[0]] = true;
	});
	uci.foreach('network', 'device', (d) => {
		for (let dev in as_list(d.ports))
			used[split(dev, '.')[0]] = true;
	});

	const found = [];
	for (let dev in sort(lsdir('/sys/class/net') ?? [])) {
		const base = `/sys/class/net/${dev}`;
		if (used[dev] || trim(readfile(`${base}/type`) ?? '') != '1')
			continue;
		// Real sockets only: no bridges, no Wi-Fi, no switch uplinks.
		if (!stat(`${base}/device`) || stat(`${base}/phy80211`) || stat(`${base}/dsa/tagging`))
			continue;
		push(found, dev);
	}
	return found;
}

function has_wireguard() {
	return !!access('/lib/netifd/proto/wireguard.sh') && !!access('/usr/bin/wg');
}

function collect(last_bundle) {
	const uci = cursor();
	const facts = {
		timezones,
		lan: lan_address(uci),
		radios: [],
		other_wifi: [],
		home_ports: [],
		our_ports: [],
		sections: { dropbear: [] },
		our_blocks: map(last_bundle?.dns?.block ?? [], (d) => `/${d}/`),
		dns_address: [],
		dns_hosts: [],
		open_doors: open_doors(uci),
		ssh_keys: length(filter(split(readfile('/etc/dropbear/authorized_keys') ?? '', '\n'),
			(l) => length(trim(l)) && substr(trim(l), 0, 1) != '#')),
		capabilities: {
			wireguard: has_wireguard(),
			encrypted_dns: !!access('/etc/init.d/https-dns-proxy'),
			upnp: !!access('/etc/init.d/miniupnpd')
		}
	};

	uci.foreach('system', 'system', (s) => { facts.sections.system ??= s['.name']; });
	uci.foreach('dhcp', 'dnsmasq', (s) => {
		if (facts.sections.dnsmasq)
			return;
		facts.sections.dnsmasq = s['.name'];
		facts.dns_address = as_list(s.address);
		facts.dns_hosts = as_list(s.addnhosts);
	});
	uci.foreach('dropbear', 'dropbear', (s) => { push(facts.sections.dropbear, s['.name']); });

	const lan_device = uci.get('network', 'lan', 'device');
	const taken = {};
	uci.foreach('network', 'device', (d) => {
		if (d.name == lan_device && d.type == 'bridge') {
			facts.sections.bridge = d['.name'];
			facts.home_ports = as_list(d.ports);
		}
		else if (index(d['.name'], 'hueter_br_') == 0) {
			push(facts.our_ports, ...as_list(d.ports));
		}
	});
	for (let port in [ ...facts.home_ports, ...facts.our_ports ])
		taken[port] = true;
	facts.ports = facts.sections.bridge ? [ ...facts.home_ports, ...facts.our_ports, ...free_ports(uci, taken) ] : [];

	uci.foreach('wireless', 'wifi-device', (r) => {
		const band = r.band ?? (match(r.hwmode ?? '', /a/) ? '5g' : '2g');
		push(facts.radios, { name: r['.name'], band });
	});
	uci.foreach('wireless', 'wifi-iface', (i) => {
		if ((i.mode ?? 'ap') == 'ap' && index(i['.name'], 'hueter_') != 0)
			push(facts.other_wifi, i['.name']);
	});

	return facts;
}

export { collect, lan_address, as_list, zone_has_wan, REMOTE_PORTS };
