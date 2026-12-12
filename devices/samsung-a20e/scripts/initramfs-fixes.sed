# Applied to postmarketos-initramfs' init_functions.sh by build-boot.sh
# (a device package cannot override that file reliably: mkinitfs picks one of
# two file lists mapped to the same destination at random).
#
# 1. The generic USB gadget setup writes the UDC before the Samsung composite
#    driver has a function selected, fails with -EINVAL and leaves the gadget
#    unusable. Skip it: the hook (initfs-hook.sh) builds the gadget instead.
/^setup_usb_network() {$/a\
	info "a20e: generic usb setup skipped"; return
# 2. The 4.4 downstream kernel's loop driver has no direct I/O support.
s/--direct-io=on/--direct-io=off/
