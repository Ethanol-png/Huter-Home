// SPDX-License-Identifier: GPL-3.0-or-later
//
// Addresses and networks written as text, for the blocking of criminal
// networks. Pure functions, tested in tests/run.uc.

'use strict';

const MOST_ENTRIES = 20000;

// "203.0.113.0/24" or "2001:db8::1" -> { bytes, prefix, text }, or null.
function parse_net(text) {
	const found = type(text) == 'string' ? match(text, /^([0-9A-Fa-f:.]+)(\/([0-9]{1,3}))?$/) : null;
	const bytes = found ? iptoarr(found[1]) : null;
	if (!bytes)
		return null;
	const bits = length(bytes) * 8;
	const prefix = found[2] ? +found[3] : bits;
	return prefix <= bits ? { bytes, prefix, text } : null;
}

// Do two networks have an address in common?
function overlaps(a, b) {
	if (length(a.bytes) != length(b.bytes))
		return false;
	let bits = min(a.prefix, b.prefix);
	for (let i = 0; bits > 0; i++, bits -= 8) {
		const mask = bits >= 8 ? 0xff : (0xff << (8 - bits)) & 0xff;
		if ((a.bytes[i] & mask) != (b.bytes[i] & mask))
			return false;
	}
	return true;
}

// Home networks, the router itself, link-local, multicast and reserved space.
const NEVER = map([
	'0.0.0.0/8', '10.0.0.0/8', '100.64.0.0/10', '127.0.0.0/8', '169.254.0.0/16',
	'172.16.0.0/12', '192.168.0.0/16', '224.0.0.0/3'
], parse_net);

// May a listed network be blocked at all? Very wide ones are left out, and in
// IPv6 everything outside 2000::/3, which is all there is on the internet.
function blockable(net) {
	if (length(net.bytes) == 4)
		return net.prefix >= 8 && !length(filter(NEVER, (n) => overlaps(n, net)));
	return net.prefix >= 16 && (net.bytes[0] & 0xe0) == 0x20;
}

// An address or network the person may name as an exception.
function exception(text) {
	const net = parse_net(text);
	return net && net.prefix >= (length(net.bytes) == 4 ? 8 : 16) ? net : null;
}

// One of Spamhaus's DROP files: a JSON object per line, the last one about the
// file itself. Returns the networks to block, or null when anything is not as
// expected, so that a broken or cut-off download is never used.
function parse_drop(text, family) {
	const nets = [];
	let ended = false;
	for (let line in split(trim(text ?? ''), '\n')) {
		let entry;
		try {
			entry = json(line);
		}
		catch (e) {
			return null;
		}
		if (ended || type(entry) != 'object')
			return null;
		if (entry.type == 'metadata') {
			ended = true;
			continue;
		}
		const net = parse_net(entry.cidr);
		if (!net || length(net.bytes) != (family == 6 ? 16 : 4))
			return null;
		if (blockable(net))
			push(nets, net.text);
	}
	return ended && length(nets) && length(nets) <= MOST_ENTRIES ? nets : null;
}

// Leaves out whatever touches an address that the home or its way to the
// internet needs.
function without(list, needed) {
	const keep = filter(map(needed, parse_net), (n) => n);
	return filter(list, (text) => {
		const net = parse_net(text);
		return net && !length(filter(keep, (n) => overlaps(n, net)));
	});
}

export { parse_net, overlaps, blockable, exception, parse_drop, without };
