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

print(`${passed} passed, ${failed} failed\n`);
exit(failed ? 1 : 0);
