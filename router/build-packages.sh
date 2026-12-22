#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds Hüter's OpenWrt packages with OpenWrt's own SDK and signs them.
#
#   router/build-packages.sh <output folder> <signing key.pem>
#
# The agent carries the router's web page, so that has to be built first:
# pnpm --filter @huter/router-ui build
#
# The key is an EC P-256 private key. Releases use the maintainer's key; tests
# make a throwaway one. The packages contain scripts only, so the x86-64 SDK
# builds packages for every router.
set -euo pipefail

out=${1:?usage: build-packages.sh <output folder> <signing key.pem>}
key=${2:?usage: build-packages.sh <output folder> <signing key.pem>}
sdk=${OPENWRT_SDK_IMAGE:-openwrt/sdk:x86-64-25.12.7}
here=$(cd "$(dirname "$0")" && pwd)

page=$here/../web/router-ui/dist
if [ ! -f "$page/index.html" ]; then
	echo "build the router's web page first: pnpm --filter @huter/router-ui build" >&2
	exit 1
fi

mkdir -p "$out"
out=$(cd "$out" && pwd)

box=$(docker create --user root --entrypoint /bin/bash "$sdk" -c '
	set -e
	cd /builder
	echo "src-link hueter /router/feed" > feeds.conf
	./scripts/feeds update hueter
	./scripts/feeds install -a -p hueter
	make defconfig
	for pkg in /router/feed/*/; do
		FORCE_UNSAFE_CONFIGURE=1 make "package/$(basename "$pkg")/compile"
	done
	mkdir -p /out
	find bin/packages -name "hueter-*.apk" -exec cp {} /out/ \;
	for f in /out/*.apk; do
		staging_dir/host/bin/apk adbsign --allow-untrusted --reset-signatures --sign-key /key.pem "$f"
	done
')
stage=$(mktemp -d)
trap 'rm -rf "$stage"; docker rm -fv "$box" >/dev/null' EXIT

# The page is built outside this folder, so it is put in place in a copy.
cp -r "$here" "$stage/router"
mkdir -p "$stage/router/feed/hueter-agent/files/www"
cp -r "$page" "$stage/router/feed/hueter-agent/files/www/hueter"

docker cp -q "$stage/router" "$box:/router"
docker cp -q "$key" "$box:/key.pem"
if ! docker start -a "$box" > "$out/build.log" 2>&1; then
	tail -n 40 "$out/build.log" >&2
	exit 1
fi
docker cp -q "$box:/out/." "$out/"
ls -l "$out"/*.apk
