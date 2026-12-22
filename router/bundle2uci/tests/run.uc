#!/usr/bin/env ucode
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Tests for the checks and the translation. They need ucode, which
// every OpenWrt has:
//
//   docker run --rm -v "$PWD/router/bundle2uci:/usr/share/ucode/hueter" \
//     openwrt/rootfs:x86-64-25.12.7 ucode /usr/share/ucode/hueter/tests/run.uc
//
// With UPDATE=1 it rewrites the files in golden/. Read the difference before
// committing it: that is what routers will get.

'use strict';

import { readfile, writefile, lsdir } from 'fs';
import { validate } from 'hueter.validate';
import { translate } from 'hueter.translate';
import { parse_drop, without } from 'hueter.nets';

const HERE = replace(sourcepath(), /\/[^\/]*$/, '');
let passed = 0, failed = 0;

function check(name, got, wanted) {
	if (got == wanted) {
		passed++;
		return;
	}
	failed++;
	warn(`FAILED ${name}\n  wanted ${wanted}\n  got    ${got}\n`);
}

function facts_from(simple) {
	return {
		lan: simple.lan,
		ports: simple.ports,
		radios: map(simple.radios, (name) => ({ name, band: name == 'radio0' ? '2g' : '5g' })),
		timezones: { 'Europe/Berlin': 'CET-1CEST,M3.5.0,M10.5.0/3', 'Africa/Johannesburg': 'SAST-2' },
		ssh_keys: 0,
		capabilities: { wireguard: simple.wireguard, encrypted_dns: simple.encrypted_dns, upnp: true }
	};
}

const shared = json(readfile(`${HERE}/invalid.json`));
for (let test in shared.cases) {
	const bundle = { format: 'hueter-router-bundle', version: 1, ...test.bundle };
	const found = validate(bundle, facts_from({ ...shared.facts, ...(test.facts ?? {}) }));
	check(test.name, sprintf('%J', found), sprintf('%J', test.expect));
}

// A whole router, before and after.
for (let file in sort(lsdir(`${HERE}/golden`, '*.in.json') ?? [])) {
	const input = json(readfile(`${HERE}/golden/${file}`));
	const expected = `${HERE}/golden/${replace(file, '.in.json', '.out.json')}`;
	check(`${file} is valid`, sprintf('%J', validate(input.bundle, input.facts)), '[ ]');
	const result = join('\n', map(translate(input.bundle, input.facts), (e) => sprintf('%J', e))) + '\n';
	if (getenv('UPDATE'))
		writefile(expected, result);
	check(file, result, readfile(expected));
}

// The list of criminal networks comes from outside.
const END = '{"type":"metadata","records":1}';
const drop = (family, ...lines) => sprintf('%J', parse_drop(join('\n', lines) + '\n', family));
const net = (cidr) => sprintf('{"cidr":"%s","sblid":"x"}', cidr);

check('a good list', drop(4, net('203.0.113.0/24'), net('198.51.100.7/32'), END), '[ "203.0.113.0/24", "198.51.100.7/32" ]');
check('a good IPv6 list', drop(6, net('2001:db8::/32'), END), '[ "2001:db8::/32" ]');
check('home, local and very wide networks are left out', drop(4, net('192.168.0.0/16'), net('127.0.0.1/32'),
	net('224.0.0.0/4'), net('0.0.0.0/0'), net('16.0.0.0/4'), net('172.20.1.0/24'), net('203.0.113.0/24'), END), '[ "203.0.113.0/24" ]');
check('nor anything that is not on the IPv6 internet', drop(6, net('fe80::/16'), net('fd00::/16'), net('::/0'), net('2001:db8::/32'), END), '[ "2001:db8::/32" ]');
check('a cut-off list is refused', drop(4, net('203.0.113.0/24')), 'null');
check('an empty one too', drop(4, END), 'null');
check('a web page is not a list', drop(4, '<html>', END), 'null');
check('a line that is no network spoils it', drop(4, net('203.0.113.0/24; flush ruleset'), END), 'null');
check('so does the other family', drop(4, net('2001:db8::/32'), END), 'null');
check('nothing may follow the end', drop(4, net('203.0.113.0/24'), END, net('198.51.100.0/24')), 'null');
check('what the home needs is never loaded', sprintf('%J', without(
	[ '203.0.113.0/24', '198.51.100.0/24', '2001:db8:1::/48', '2001:db8:2::/48' ],
	[ '203.0.113.1', '2001:db8:2::5/64' ])), '[ "198.51.100.0/24", "2001:db8:1::/48" ]');

print(`${passed} passed, ${failed} failed\n`);
exit(failed ? 1 : 0);
