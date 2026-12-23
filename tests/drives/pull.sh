#!/bin/sh
# Pulls a pretend stick out while files are being moved into its drive, on the
# formats sticks come with. The stick is an image file behind a device that can
# be told to fail every read and write, which is what a pulled stick looks like
# to a program. Needs Linux, sudo and dmsetup. No real drive is touched.
#
# Run from the top of the repository: sh tests/drives/pull.sh
set -eu

name=huter-pull
sectors=131072 # 64 MiB
work=$(mktemp -d)
mkdir "$work/stick"
truncate -s $((sectors * 512)) "$work/stick.img"
loop=$(sudo losetup --find --show "$work/stick.img")
cleanup() {
  sudo umount "$work/stick" 2>/dev/null || true
  sudo dmsetup remove --retry "$name" 2>/dev/null || true
  sudo losetup -d "$loop" || true
  rm -rf "$work"
}
trap cleanup EXIT
device=/dev/mapper/$name
mine="uid=$(id -u),gid=$(id -g)"

for format in vfat exfat; do
  # A new device for each format: a pulled one remembers the writes that failed,
  # and the next program to flush it would be told about them.
  if sudo dmsetup info "$name" >/dev/null 2>&1; then
    sudo umount "$work/stick"
    sudo dmsetup remove --retry "$name"
  fi
  sudo dmsetup create "$name" --table "0 $sectors linear $loop 0"
  if [ "$format" = vfat ]; then
    sudo mkfs.vfat -F 32 -s 1 -n STICK "$device" >/dev/null
    options="$mine,utf8"
  else
    sudo mkfs.exfat -L STICK "$device"
    options="$mine"
  fi
  if ! sudo mount -t "$format" -o "$options" "$device" "$work/stick"; then
    echo "$format: not run, this kernel can't mount it"
    [ "$format" = vfat ] && exit 1
    continue
  fi

  broken="0 $sectors error"
  whole="0 $sectors linear $loop 0"
  table="sudo dmsetup suspend --noflush --nolockfs $name && sudo dmsetup load $name --table"
  resume="sudo dmsetup resume $name"
  echo "$format: pulling it out at four moments"
  HU_PULL_STICK="$work/stick" \
    HU_PULL="$table '$broken' && $resume" \
    HU_REPLUG="sudo umount '$work/stick' && $table '$whole' && $resume && \
      echo 3 | sudo tee /proc/sys/vm/drop_caches >/dev/null && \
      sudo mount -t $format -o $options $device '$work/stick'" \
    cargo test -p hu-vault --locked --test pulled -- --ignored
done
