#!/bin/sh

# USB networking for the Samsung composite gadget driver
# (CONFIG_USB_ANDROID_SAMSUNG_COMPOSITE).
#
# That driver only binds functions that were selected through
# /sys/class/android_usb/android0/functions before the UDC is written. The
# generic pmOS setup writes the UDC first, fails with -EINVAL and leaves the
# gadget in a state that can't be recovered, so the generic setup is skipped
# (see the patched setup_usb_network) and this hook builds the gadget from
# scratch, in the same order as the Android/TWRP init scripts:
# create and link the function, select it, write the UDC, then enable.

# The MFC video codec driver asks for a firmware that does not exist every
# time udev's v4l_id opens /dev/video6..9 on the real system, and each request
# waits for the userspace firmware helper for 60 s (three rounds: about 180 s
# of the boot). Nothing answers that helper, so shorten the wait. The setting
# is global and survives switch_root.
echo 1 > /sys/class/firmware/timeout 2>/dev/null

CONFIGFS=/sys/kernel/config/usb_gadget/g1
ANDROID=/sys/class/android_usb/android0
FUNC=ncm.usb0
HOST_IP=172.16.42.1
CLIENT_IP=172.16.42.2

log() { echo "initfs-hook: $*"; echo "initfs-hook: $*" > /dev/kmsg; }

mkdir -p "$CONFIGFS" "$CONFIGFS/strings/0x409" "$CONFIGFS/configs/c.1/strings/0x409"
[ -d "$ANDROID" ] || { log "no android_usb after creating the gadget, skipping"; exit 0; }
echo 0 > "$ANDROID/enable"

echo 0x04E8 > "$CONFIGFS/idVendor"
echo 0x6860 > "$CONFIGFS/idProduct"
echo "postmarketOS" > "$CONFIGFS/strings/0x409/manufacturer"
echo "A20e" > "$CONFIGFS/strings/0x409/product"
echo "POSTMARKETOS" > "$CONFIGFS/strings/0x409/serialnumber"
echo "Conf 1" > "$CONFIGFS/configs/c.1/strings/0x409/configuration"
echo 0x3f > "$CONFIGFS/configs/c.1/MaxPower"

# Keep only the network function linked in the configuration
for link in "$CONFIGFS"/configs/c.1/*; do
	[ -L "$link" ] && rm "$link"
done
mkdir -p "$CONFIGFS/functions/$FUNC" || log "couldn't create $FUNC"
ln -s "$CONFIGFS/functions/$FUNC" "$CONFIGFS/configs/c.1/$FUNC" ||
	log "couldn't link $FUNC"

echo "ncm" > "$ANDROID/functions" || log "couldn't select ncm"
echo 0 > "$CONFIGFS/bDeviceClass"
echo "$(ls /sys/class/udc | head -n 1)" > "$CONFIGFS/UDC" || log "couldn't write UDC"
echo 1 > "$ANDROID/enable" || log "couldn't enable gadget"

iface="$(cat "$CONFIGFS/functions/$FUNC/ifname" 2>/dev/null)"
[ -n "$iface" ] || iface=usb0
log "usb network on $iface, functions=$(cat "$ANDROID/functions" 2>/dev/null)"
ifconfig "$iface" "$HOST_IP" netmask 255.255.255.0 up || log "couldn't configure $iface"

killall unudhcpd 2>/dev/null
unudhcpd -i "$iface" -s "$HOST_IP" -c "$CLIENT_IP" > /dev/null 2>&1 &
