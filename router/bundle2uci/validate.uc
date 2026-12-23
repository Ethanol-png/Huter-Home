// SPDX-License-Identifier: GPL-3.0-or-later
//
// Checks a router config bundle before anything on the router is touched.
// Pure functions: no files, no ubus, no clock. The format is described in
// docs/formats/router-bundle.md, and the PC side has the same rules in
// crates/hu-router/src/bundle.rs. Both are tested against
// router/bundle2uci/tests/invalid.json so they cannot drift apart.

'use strict';

import { exception } from 'hueter.nets';

const SECTIONS = [ 'format', 'version', 'router', 'wifi', 'networks', 'dns', 'firewall', 'vpn', 'security', 'family' ];

const DNS_PROVIDERS = [ 'isp', 'quad9', 'cloudflare-security', 'cloudflare-family', 'adguard', 'adguard-family' ];

// Ports that would expose the router itself or a service that must never face
// the internet.
const NEVER_FORWARD = [ 22, 23, 53, 80, 139, 443, 445, 3389, 5900 ];

function is_object(v) { return type(v) == 'object'; }
function is_string(v) { return type(v) == 'string'; }

// uci values end up in shell-sourced and line-based files. Control characters
// have no business in any of them.
function clean_text(v, min, max) {
	return is_string(v) && length(v) >= min && length(v) <= max && !match(v, /[[:cntrl:]]/);
}

function ip_to_int(s) {
	const m = is_string(s) ? match(s, /^([0-9]{1,3})\.([0-9]{1,3})\.([0-9]{1,3})\.([0-9]{1,3})$/) : null;
	if (!m)
		return null;

	let n = 0;
	for (let i = 1; i <= 4; i++) {
		if (+m[i] > 255 || (length(m[i]) > 1 && substr(m[i], 0, 1) == '0'))
			return null;
		n = n * 256 + +m[i];
	}
	return n;
}

// "192.168.1.1/24" -> { addr, bits, first, last }
function parse_cidr(s) {
	const m = is_string(s) ? match(s, /^([0-9.]+)\/([0-9]{1,2})$/) : null;
	const addr = m ? ip_to_int(m[1]) : null;
	if (addr == null || +m[2] > 32)
		return null;

	const size = 1 << (32 - +m[2]);
	const first = addr - (addr % size);
	return { addr, bits: +m[2], first, last: first + size - 1 };
}

function is_private(net) {
	const ranges = [ [ '10.0.0.0', '10.255.255.255' ], [ '172.16.0.0', '172.31.255.255' ], [ '192.168.0.0', '192.168.255.255' ] ];
	for (let r in ranges)
		if (net.first >= ip_to_int(r[0]) && net.last <= ip_to_int(r[1]))
			return true;
	return false;
}

function is_domain(v) {
	return is_string(v) && length(v) <= 253 &&
		!!match(v, /^([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z][a-z0-9-]{0,61}[a-z0-9]$/);
}

function is_wg_key(v) {
	return is_string(v) && !!match(v, /^[A-Za-z0-9+\/]{42}[AEIMQUYcgkosw048]=$/);
}

// A typo must not silently switch off a rule.
function only(object, at, allowed, fail) {
	for (let key in object)
		if (!(key in allowed))
			fail(`${at}.${key}`, 'unknown');
}

function check_wifi(wifi, fail) {
	if ('country' in wifi && !(is_string(wifi.country) && match(wifi.country, /^[A-Z][A-Z]$/)))
		fail('wifi.country', 'country');

	const names = {};
	for (let zone in [ 'main', 'guest', 'smart' ]) {
		const w = wifi[zone];
		if (w == null)
			continue;
		if (!is_object(w)) {
			fail(`wifi.${zone}`, 'type');
			continue;
		}
		if (!clean_text(w.name, 1, 32))
			fail(`wifi.${zone}.name`, 'wifi-name');
		else if (names[w.name])
			fail(`wifi.${zone}.name`, 'wifi-name-twice');
		else
			names[w.name] = true;

		// 802.11 allows 8 to 63 printable characters. Hüter asks for 12.
		if (!clean_text(w.password, 12, 63) || match(w.password, /[^ -~]/))
			fail(`wifi.${zone}.password`, 'wifi-password');
		if (!((w.security ?? 'wpa2-wpa3') in [ 'wpa2', 'wpa2-wpa3', 'wpa3' ]))
			fail(`wifi.${zone}.security`, 'wifi-security');
		only(w, `wifi.${zone}`, [ 'name', 'password', 'security' ], fail);
	}
	only(wifi, 'wifi', [ 'country', 'main', 'guest', 'smart' ], fail);
}

function check_networks(networks, facts, fail) {
	const seen = [];
	const ports = {};

	only(networks, 'networks', [ 'lan', 'guest', 'smart' ], fail);

	// Always in this order, so the home network is never the one to blame when
	// two overlap.
	for (let zone in [ 'lan', 'guest', 'smart' ]) {
		const net = networks[zone];
		if (net == null)
			continue;
		if (!is_object(net)) {
			fail(`networks.${zone}`, 'type');
			continue;
		}
		only(net, `networks.${zone}`, [ 'address', 'ports', 'internet' ], fail);
		if ('internet' in net && type(net.internet) != 'bool')
			fail(`networks.${zone}.internet`, 'type');
		const cidr = parse_cidr(net.address);
		if (!cidr || cidr.bits < 16 || cidr.bits > 28 || !is_private(cidr) ||
		    cidr.addr == cidr.first || cidr.addr == cidr.last) {
			fail(`networks.${zone}.address`, 'address');
			continue;
		}
		for (let other in seen)
			if (cidr.first <= other.last && other.first <= cidr.last)
				fail(`networks.${zone}.address`, 'overlap');
		push(seen, cidr);

		if (net.ports != null && (type(net.ports) != 'array' || zone == 'lan'))
			fail(`networks.${zone}.ports`, 'type');
		else for (let port in (net.ports ?? [])) {
			if (!(port in facts.ports))
				fail(`networks.${zone}.ports`, 'port-missing');
			if (ports[port])
				fail(`networks.${zone}.ports`, 'port-twice');
			ports[port] = true;
		}
	}

	// The PC that sends the change usually sits on a cable. Taking every
	// socket away from the home network would cut it off for good on a router
	// without Wi-Fi.
	if (length(ports) && length(ports) >= length(facts.ports) && !length(facts.radios))
		fail('networks', 'no-home-port');

	return seen;
}

function check_dns(dns, fail) {
	if (!((dns.provider ?? 'quad9') in DNS_PROVIDERS))
		fail('dns.provider', 'dns-provider');
	for (let flag in [ 'encrypted', 'force', 'safe_search' ])
		if (flag in dns && type(dns[flag]) != 'bool')
			fail(`dns.${flag}`, 'type');
	if (dns.encrypted && dns.provider == 'isp')
		fail('dns.encrypted', 'dns-isp-encrypted');
	if ('block' in dns) {
		if (type(dns.block) != 'array' || length(dns.block) > 1000)
			fail('dns.block', 'type');
		else for (let name in dns.block)
			if (!is_domain(name))
				fail('dns.block', 'domain');
	}
	only(dns, 'dns', [ 'provider', 'encrypted', 'force', 'safe_search', 'block' ], fail);
}

function check_firewall(firewall, nets, facts, fail) {
	const taken = {};
	const lan = nets.lan ?? facts.lan;

	only(firewall, 'firewall', [ 'forwards' ], fail);

	if (firewall.forwards != null && type(firewall.forwards) != 'array') {
		fail('firewall.forwards', 'type');
		return;
	}
	for (let i, f in (firewall.forwards ?? [])) {
		const at = `firewall.forwards.${i}`;
		if (!is_object(f)) {
			fail(at, 'type');
			continue;
		}
		only(f, at, [ 'name', 'proto', 'port', 'to', 'to_port' ], fail);
		if (!clean_text(f.name, 1, 40))
			fail(`${at}.name`, 'text');
		if (!(f.proto in [ 'tcp', 'udp', 'tcpudp' ]))
			fail(`${at}.proto`, 'proto');
		for (let key in [ 'port', 'to_port' ])
			if (type(f[key]) != 'int' || f[key] < 1 || f[key] > 65535)
				fail(`${at}.${key}`, 'port');
		if (f.port in NEVER_FORWARD || f.to_port in [ 23, 139, 445, 3389 ])
			fail(`${at}.port`, 'port-dangerous');

		for (let proto in (f.proto == 'tcpudp' ? [ 'tcp', 'udp' ] : [ f.proto ])) {
			const key = `${proto}/${f.port}`;
			if (taken[key])
				fail(`${at}.port`, 'port-twice');
			taken[key] = true;
		}

		const to = ip_to_int(f.to);
		const home = parse_cidr(lan);
		if (to == null || !home || to <= home.first || to >= home.last)
			fail(`${at}.to`, 'forward-target');
		else if (to == home.addr)
			fail(`${at}.to`, 'forward-router');
	}
}

function check_vpn(vpn, nets, facts, fail) {
	const cidr = parse_cidr(vpn.address);
	if (!cidr || cidr.bits < 16 || cidr.bits > 28 || !is_private(cidr) || cidr.addr == cidr.first || cidr.addr == cidr.last) {
		fail('vpn.address', 'address');
		return;
	}
	for (let zone, address in nets) {
		const other = parse_cidr(address);
		if (other && cidr.first <= other.last && other.first <= cidr.last)
			fail('vpn.address', 'overlap');
	}
	if (type(vpn.port) != 'int' || vpn.port < 1024 || vpn.port > 65535)
		fail('vpn.port', 'port');
	if (!facts.capabilities.wireguard)
		fail('vpn', 'needs-wireguard');

	only(vpn, 'vpn', [ 'address', 'port', 'peers' ], fail);

	const used = { [cidr.addr]: true };
	const keys = {};
	if (type(vpn.peers) != 'array') {
		fail('vpn.peers', 'type');
		return;
	}
	for (let i, p in vpn.peers) {
		const at = `vpn.peers.${i}`;
		if (!is_object(p)) {
			fail(at, 'type');
			continue;
		}
		only(p, at, [ 'name', 'public_key', 'preshared_key', 'address' ], fail);
		if (!clean_text(p.name, 1, 40))
			fail(`${at}.name`, 'text');
		if (!is_wg_key(p.public_key) || keys[p.public_key])
			fail(`${at}.public_key`, 'vpn-key');
		if (!is_wg_key(p.preshared_key))
			fail(`${at}.preshared_key`, 'vpn-key');
		keys[p.public_key] = true;

		const addr = ip_to_int(p.address);
		if (addr == null || addr <= cidr.first || addr >= cidr.last || used[addr])
			fail(`${at}.address`, 'vpn-address');
		used[addr] = true;
	}
}

function check_security(security, facts, fail) {
	for (let flag in [ 'https_only', 'upnp', 'close_open_doors', 'block_bad_addresses' ])
		if (flag in security && type(security[flag]) != 'bool')
			fail(`security.${flag}`, 'type');
	if ('ssh' in security && !(security.ssh in [ 'off', 'keys-only', 'password' ]))
		fail('security.ssh', 'ssh');
	else if (security.ssh == 'keys-only' && !facts.ssh_keys)
		fail('security.ssh', 'needs-ssh-key');
	if ('allow_addresses' in security) {
		const list = security.allow_addresses;
		if (type(list) != 'array' || length(list) > 100)
			fail('security.allow_addresses', 'type');
		else for (let entry in list)
			if (!exception(entry))
				fail('security.allow_addresses', 'allow-address');
	}
	only(security, 'security', [ 'https_only', 'ssh', 'upnp', 'close_open_doors', 'block_bad_addresses', 'allow_addresses' ], fail);
}

function check_family(family, fail) {
	only(family, 'family', [ 'profiles' ], fail);
	if (type(family.profiles ?? []) != 'array' || length(family.profiles ?? []) > 4) {
		fail('family.profiles', 'type');
		return;
	}
	const taken = {};
	for (let i, p in family.profiles ?? []) {
		const at = `family.profiles.${i}`;
		if (!is_object(p)) {
			fail(at, 'type');
			continue;
		}
		only(p, at, [ 'name', 'blocked', 'devices' ], fail);
		if (!clean_text(p.name, 1, 30))
			fail(`${at}.name`, 'text');
		const kinds = p.blocked ?? [], seen = {};
		if (type(kinds) != 'array')
			fail(`${at}.blocked`, 'type');
		else
			for (let kind in kinds) {
				if (!(kind in [ 'adult', 'gambling', 'social' ]) || seen[kind])
					fail(`${at}.blocked`, 'type');
				seen[kind] = true;
			}
		const devices = p.devices ?? [];
		if (type(devices) != 'array' || length(devices) > 32) {
			fail(`${at}.devices`, 'type');
			continue;
		}
		for (let mac in devices) {
			if (!is_string(mac) || !match(mac, /^[0-9a-f]{2}(:[0-9a-f]{2}){5}$/))
				fail(`${at}.devices`, 'mac');
			else if (taken[mac])
				fail(`${at}.devices`, 'family-twice');
			taken[mac] = true;
		}
	}
}

// Returns a list of { at, code }. An empty list means the bundle is safe to
// translate. Codes are explained in docs/copy, never here.
function validate(bundle, facts) {
	const errors = [];
	const fail = (at, code) => push(errors, { at, code });

	if (!is_object(bundle)) {
		fail('', 'type');
		return errors;
	}
	if (bundle.format != 'hueter-router-bundle')
		fail('format', 'format');
	if (bundle.version !== 1)
		fail('version', 'version');

	for (let key in bundle) {
		if (!(key in SECTIONS))
			fail(key, 'unknown');
		else if (!(key in [ 'format', 'version' ]) && !is_object(bundle[key]))
			fail(key, 'type');
	}
	if (length(errors))
		return errors;

	if (bundle.router) {
		if ('hostname' in bundle.router &&
		    !(is_string(bundle.router.hostname) && match(bundle.router.hostname, /^[A-Za-z0-9]([A-Za-z0-9-]{0,61}[A-Za-z0-9])?$/)))
			fail('router.hostname', 'hostname');
		if ('timezone' in bundle.router && !facts.timezones?.[bundle.router.timezone])
			fail('router.timezone', 'timezone');
		only(bundle.router, 'router', [ 'hostname', 'timezone' ], fail);
	}

	const nets = { lan: bundle.networks?.lan?.address ?? facts.lan };
	for (let zone in [ 'guest', 'smart' ])
		if (bundle.networks?.[zone])
			nets[zone] = bundle.networks[zone].address;

	if (bundle.wifi) {
		check_wifi(bundle.wifi, fail);
		if (!length(facts.radios))
			fail('wifi', 'no-radio');
		for (let zone in [ 'guest', 'smart' ])
			if (bundle.wifi[zone] && !bundle.networks?.[zone])
				fail(`wifi.${zone}`, 'wifi-without-network');
	}
	if (bundle.networks) {
		// The home address is checked even when only the others change.
		const all = { ...bundle.networks };
		all.lan ??= { address: facts.lan };
		check_networks(all, facts, fail);
	}
	if (bundle.dns) {
		check_dns(bundle.dns, fail);
		if (bundle.dns.encrypted && !facts.capabilities.encrypted_dns)
			fail('dns.encrypted', 'needs-encrypted-dns');
	}
	if (bundle.firewall)
		check_firewall(bundle.firewall, nets, facts, fail);
	if (bundle.vpn)
		check_vpn(bundle.vpn, nets, facts, fail);
	if (bundle.security)
		check_security(bundle.security, facts, fail);

	if (bundle.family)
		check_family(bundle.family, fail);

	return errors;
}

export { validate, parse_cidr, ip_to_int, DNS_PROVIDERS };
