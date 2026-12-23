// SPDX-License-Identifier: GPL-3.0-or-later
//
// Turns a checked router config bundle into a list of uci edits.
// Pure function: the same bundle and the same facts always give the same
// edits, which is what the golden tests in tests/golden rely on.
//
// Rules this file keeps:
//  - Sections Hüter creates are always named hueter_*. The apply step removes
//    old hueter_* sections and never deletes a section it didn't make.
//  - A part that is missing from the bundle is left alone, apart from Hüter's
//    own sections for that part, which go away.
//  - Guests and smart devices can't reach the home network, the router's own
//    pages, or a private network in front of the router.

'use strict';

import { parse_cidr } from 'hueter.validate';

const RESOLVERS = {
	'quad9':               { ips: [ '9.9.9.9', '149.112.112.112' ],      url: 'https://dns.quad9.net/dns-query' },
	'cloudflare-security': { ips: [ '1.1.1.2', '1.0.0.2' ],              url: 'https://security.cloudflare-dns.com/dns-query' },
	'cloudflare-family':   { ips: [ '1.1.1.3', '1.0.0.3' ],              url: 'https://family.cloudflare-dns.com/dns-query' },
	'adguard':             { ips: [ '94.140.14.14', '94.140.15.15' ],    url: 'https://dns.adguard-dns.com/dns-query' },
	'adguard-family':      { ips: [ '94.140.14.15', '94.140.15.16' ],    url: 'https://family.adguard-dns.com/dns-query' }
};

const PRIVATE_RANGES = [ '10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16' ];
const SAFE_SEARCH_HOSTS = '/usr/share/hueter/safesearch.hosts';
const DOH_PORT = 5453;
// Each person with blocked sites has a small name server of their own.
const FAMILY_PORT = 5361;

function wifi_security(mode, band) {
	// 6 GHz only allows WPA3.
	if (band == '6g' || mode == 'wpa3')
		return { encryption: 'sae', ieee80211w: '2' };
	if (mode == 'wpa2')
		return { encryption: 'psk2+ccmp', ieee80211w: '1' };
	return { encryption: 'sae-mixed', ieee80211w: '1' };
}

function dhcp_pool(cidr) {
	const size = cidr.last - cidr.first + 1;
	return size >= 64
		? { start: '10', limit: `${size > 250 ? 200 : size - 12}` }
		: { start: '2', limit: `${size - 4}` };
}

function translate(bundle, facts) {
	const edits = [];
	const set = (topic, config, section, sectype, values) =>
		push(edits, { topic, config, section, type: sectype, values });

	const extra = filter([ 'guest', 'smart' ], (z) => bundle.networks?.[z] != null);

	if (bundle.router) {
		const values = {};
		if (bundle.router.hostname)
			values.hostname = bundle.router.hostname;
		if (bundle.router.timezone) {
			values.zonename = bundle.router.timezone;
			values.timezone = facts.timezones[bundle.router.timezone];
		}
		set('router', 'system', facts.sections.system, null, values);
	}

	if (bundle.networks?.lan)
		set('networks.lan', 'network', 'lan', null, {
			ipaddr: [ bundle.networks.lan.address ],
			netmask: null
		});

	const moved = [];
	for (let zone in extra) {
		const net = bundle.networks[zone];
		const topic = `networks.${zone}`;
		const id = `hueter_${zone}`;
		const fwzone = `h${zone}`;

		for (let port in (net.ports ?? []))
			push(moved, port);

		set(topic, 'network', `hueter_br_${zone}`, 'device', {
			name: `br-h${zone}`,
			type: 'bridge',
			bridge_empty: '1',
			ports: length(net.ports) ? net.ports : null
		});
		set(topic, 'network', id, 'interface', {
			proto: 'static',
			device: `br-h${zone}`,
			ipaddr: [ net.address ]
		});
		set(topic, 'dhcp', id, 'dhcp', {
			interface: id,
			...dhcp_pool(parse_cidr(net.address)),
			leasetime: zone == 'guest' ? '2h' : '12h',
			dhcpv4: 'server'
		});
		set(topic, 'firewall', id, 'zone', {
			name: fwzone,
			network: [ id ],
			input: 'REJECT',
			output: 'ACCEPT',
			forward: 'REJECT'
		});
		set(topic, 'firewall', `${id}_dhcp`, 'rule', {
			name: `Hueter: ${zone} may ask for an address`,
			src: fwzone,
			family: 'ipv4',
			proto: [ 'udp' ],
			dest_port: '67',
			target: 'ACCEPT'
		});
		set(topic, 'firewall', `${id}_dns`, 'rule', {
			name: `Hueter: ${zone} may look up names`,
			src: fwzone,
			proto: [ 'tcp', 'udp' ],
			dest_port: '53',
			target: 'ACCEPT'
		});
		if (net.internet !== false) {
			// Behind another router, "the internet side" is somebody's home
			// network too. Guests don't get to see it.
			set(topic, 'firewall', `${id}_private`, 'rule', {
				name: `Hueter: ${zone} stays out of private networks`,
				src: fwzone,
				dest: 'wan',
				family: 'ipv4',
				proto: [ 'all' ],
				dest_ip: PRIVATE_RANGES,
				target: 'REJECT'
			});
			set(topic, 'firewall', `${id}_wan`, 'forwarding', { src: fwzone, dest: 'wan' });
		}
		if (zone == 'smart')
			set(topic, 'firewall', 'hueter_home_smart', 'forwarding', { src: 'lan', dest: fwzone });
	}

	// A socket can only be in one network. Give back what an older bundle took.
	const home_ports = filter(facts.ports, (p) => !(p in moved) && (p in facts.home_ports || p in facts.our_ports));
	if (facts.sections.bridge && join(' ', home_ports) != join(' ', facts.home_ports))
		set('networks', 'network', facts.sections.bridge, null, { ports: home_ports });

	if (bundle.wifi) {
		for (let radio in facts.radios) {
			const values = { disabled: '0' };
			if (bundle.wifi.country)
				values.country = bundle.wifi.country;
			set('wifi', 'wireless', radio.name, null, values);
		}
		// Hüter's Wi-Fi names replace the ones that were there.
		for (let section in facts.other_wifi)
			set('wifi', 'wireless', section, null, { disabled: '1' });

		const has_2g = length(filter(facts.radios, (r) => r.band == '2g')) > 0;
		for (let zone in [ 'main', 'guest', 'smart' ]) {
			const w = bundle.wifi[zone];
			if (!w)
				continue;
			for (let radio in facts.radios) {
				// Nearly every smart plug and bulb only knows 2.4 GHz.
				if (zone == 'smart' && has_2g && radio.band != '2g')
					continue;
				set(`wifi.${zone}`, 'wireless', `hueter_${zone}_${radio.name}`, 'wifi-iface', {
					device: radio.name,
					mode: 'ap',
					network: zone == 'main' ? 'lan' : `hueter_${zone}`,
					ssid: w.name,
					key: w.password,
					...wifi_security(w.security, radio.band),
					isolate: zone == 'main' ? null : '1'
				});
			}
		}
	}

	// Before the rules below that send all name lookups to the router: the first
	// rule that fits is the one the firewall uses.
	for (let i, p in (bundle.family?.profiles ?? [])) {
		if (!length(p.devices) || !length(p.blocked))
			continue;
		const port = `${FAMILY_PORT + i}`;
		set('family', 'hueter_family', `hueter_family_${i}`, 'profile', {
			port,
			blocked: p.blocked
		});
		for (let zone in [ 'lan', ...map(extra, (z) => `h${z}`) ]) {
			set('family', 'firewall', `hueter_family_${i}_${zone}`, 'redirect', {
				name: `Hueter: blocked sites ${i + 1} (${zone})`,
				src: zone,
				src_mac: p.devices,
				proto: [ 'tcp', 'udp' ],
				src_dport: '53',
				dest_port: port,
				target: 'DNAT'
			});
			set('family', 'firewall', `hueter_family_dot_${i}_${zone}`, 'rule', {
				name: `Hueter: blocked sites ${i + 1} can't be bypassed (${zone})`,
				src: zone,
				dest: 'wan',
				src_mac: p.devices,
				proto: [ 'tcp', 'udp' ],
				dest_port: '853',
				target: 'REJECT'
			});
			// The guest and smart zones don't take connections to the router.
			if (zone != 'lan')
				set('family', 'firewall', `hueter_family_in_${i}_${zone}`, 'rule', {
					name: `Hueter: blocked sites ${i + 1} can ask (${zone})`,
					src: zone,
					proto: [ 'tcp', 'udp' ],
					dest_port: port,
					target: 'ACCEPT'
				});
		}
	}

	if (bundle.dns) {
		const provider = bundle.dns.provider ?? 'quad9';
		const resolver = RESOLVERS[provider];
		const ours = facts.our_blocks;
		const address = [
			...filter(facts.dns_address, (a) => !(a in ours)),
			...map(bundle.dns.block ?? [], (d) => `/${d}/`)
		];
		const hosts = filter(facts.dns_hosts, (h) => h != SAFE_SEARCH_HOSTS);
		if (bundle.dns.safe_search)
			push(hosts, SAFE_SEARCH_HOSTS);

		set('dns', 'dhcp', facts.sections.dnsmasq, null, {
			noresolv: resolver ? '1' : null,
			server: !resolver ? null : (bundle.dns.encrypted ? [ `127.0.0.1#${DOH_PORT}` ] : resolver.ips),
			rebind_protection: '1',
			address: length(address) ? address : null,
			addnhosts: length(hosts) ? hosts : null
		});

		if (bundle.dns.encrypted) {
			set('dns', 'https-dns-proxy', 'config', 'main', {
				dnsmasq_config_update: '-',
				force_dns: '0'
			});
			set('dns', 'https-dns-proxy', 'hueter_doh', 'https-dns-proxy', {
				resolver_url: resolver.url,
				bootstrap_dns: join(',', resolver.ips),
				listen_addr: '127.0.0.1',
				listen_port: `${DOH_PORT}`
			});
		}

		if (bundle.dns.force)
			for (let zone in [ 'lan', ...map(extra, (z) => `h${z}`) ]) {
				set('dns.force', 'firewall', `hueter_dns_${zone}`, 'redirect', {
					name: `Hueter: ${zone} uses the safe DNS`,
					src: zone,
					proto: [ 'tcp', 'udp' ],
					src_dport: '53',
					dest_port: '53',
					target: 'DNAT'
				});
				set('dns.force', 'firewall', `hueter_dot_${zone}`, 'rule', {
					name: `Hueter: ${zone} can't bypass the safe DNS`,
					src: zone,
					dest: 'wan',
					proto: [ 'tcp', 'udp' ],
					dest_port: '853',
					target: 'REJECT'
				});
			}
	}

	for (let i, f in (bundle.firewall?.forwards ?? []))
		set('firewall.forwards', 'firewall', `hueter_fwd_${i}`, 'redirect', {
			name: `Hueter: ${f.name}`,
			src: 'wan',
			proto: f.proto == 'tcpudp' ? [ 'tcp', 'udp' ] : [ f.proto ],
			src_dport: `${f.port}`,
			dest: 'lan',
			dest_ip: f.to,
			dest_port: `${f.to_port}`,
			target: 'DNAT'
		});

	if (bundle.vpn) {
		set('vpn', 'network', 'hueter_vpn', 'interface', {
			proto: 'wireguard',
			private_key: facts.vpn_private_key,
			listen_port: `${bundle.vpn.port}`,
			addresses: [ bundle.vpn.address ]
		});
		for (let i, p in bundle.vpn.peers)
			set('vpn', 'network', `hueter_peer_${i}`, 'wireguard_hueter_vpn', {
				description: p.name,
				public_key: p.public_key,
				preshared_key: p.preshared_key,
				allowed_ips: [ `${p.address}/32` ]
			});
		set('vpn', 'firewall', 'hueter_vpn', 'zone', {
			name: 'hvpn',
			network: [ 'hueter_vpn' ],
			input: 'ACCEPT',
			output: 'ACCEPT',
			forward: 'REJECT'
		});
		set('vpn', 'firewall', 'hueter_vpn_lan', 'forwarding', { src: 'hvpn', dest: 'lan' });
		set('vpn', 'firewall', 'hueter_vpn_wan', 'forwarding', { src: 'hvpn', dest: 'wan' });
		set('vpn', 'firewall', 'hueter_vpn_in', 'rule', {
			name: 'Hueter: home VPN',
			src: 'wan',
			proto: [ 'udp' ],
			dest_port: `${bundle.vpn.port}`,
			target: 'ACCEPT'
		});
	}

	if (bundle.security) {
		const s = bundle.security;
		if ('https_only' in s)
			set('security.https_only', 'uhttpd', 'main', null, { redirect_https: s.https_only ? '1' : '0' });
		if ('ssh' in s)
			for (let section in facts.sections.dropbear)
				set('security.ssh', 'dropbear', section, null, s.ssh == 'off' ? { enable: '0' } : {
					enable: '1',
					Interface: 'lan',
					PasswordAuth: s.ssh == 'password' ? 'on' : 'off',
					RootPasswordAuth: s.ssh == 'password' ? 'on' : 'off'
				});
		if ('upnp' in s && facts.capabilities.upnp)
			set('security.upnp', 'upnpd', 'config', null, { enabled: s.upnp ? '1' : '0' });
		if ('block_bad_addresses' in s || 'allow_addresses' in s) {
			const values = {};
			if ('block_bad_addresses' in s)
				values.enabled = s.block_bad_addresses ? '1' : '0';
			if ('allow_addresses' in s)
				values.allow = length(s.allow_addresses) ? s.allow_addresses : null;
			set('security.block_bad_addresses', 'hueter_block', 'main', null, values);
		}
		if (s.close_open_doors)
			for (let door in facts.open_doors)
				set('security.close_open_doors', 'firewall', door.section, null,
					door.kind == 'zone' ? { input: 'REJECT' } : { enabled: '0' });
	}

	return edits;
}

export { translate, SAFE_SEARCH_HOSTS };
