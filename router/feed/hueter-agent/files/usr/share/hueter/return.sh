#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# A firmware update replaces everything except settings, so Hüter's own small
# package is gone after it. This runs once on the next start and puts it back
# from the signed copy in /etc/hueter/packages. No internet needed.

[ -x /usr/libexec/hueter/agentd ] && exit 0
ls /etc/hueter/packages/*.apk >/dev/null 2>&1 || exit 0

apk add --no-network /etc/hueter/packages/*.apk >/tmp/hueter-return.log 2>&1 || {
	logger -t hueter "could not put the Hueter agent back: $(tail -n 1 /tmp/hueter-return.log)"
	exit 0
}

# This script runs in the middle of the first start. Wait for the rest.
(
	while [ ! -e /var/run/config.md5 ]; do sleep 1; done
	/etc/init.d/hueter restart
	/etc/init.d/rpcd restart
	/etc/init.d/dnsmasq restart
	/etc/init.d/firewall reload
) >/dev/null 2>&1 &
exit 0
