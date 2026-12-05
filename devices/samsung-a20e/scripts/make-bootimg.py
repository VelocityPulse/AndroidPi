"""Build an Android boot image (header v1) for the Galaxy A20e test boots.

Usage:
  python make-bootimg.py OUT --kernel-from IMG|--kernel FILE --ramdisk-from IMG
                         --header-from IMG [--cmdline-from IMG]

Kernel and ramdisk can be taken from existing boot images. Header fields
(name, os_version, addresses, page size) are copied from --header-from,
so the result looks like the stock Samsung image to the bootloader.
"""
import argparse
import struct


def read_img(path):
    with open(path, "rb") as f:
        data = f.read()
    assert data[:8] == b"ANDROID!", path
    (ks, ka, rs, ra, ss, sa, ta, ps, hv, osv) = struct.unpack_from("<10I", data, 8)

    def pad(n):
        return (n + ps - 1) // ps * ps

    kernel = data[ps:ps + ks]
    roff = ps + pad(ks)
    ramdisk = data[roff:roff + rs]
    return {
        "kernel": kernel, "ramdisk": ramdisk, "kernel_addr": ka, "ramdisk_addr": ra,
        "second_addr": sa, "tags_addr": ta, "page_size": ps, "os_version": osv,
        "name": data[48:64], "cmdline": data[64:576].rstrip(b"\0") + data[608:1632].rstrip(b"\0"),
    }


def build(out, kernel, ramdisk, hdr, cmdline):
    ps = hdr["page_size"]
    ramdisk_addr = hdr["ramdisk_addr"] or (hdr["kernel_addr"] - 0x8000 + 0x01000000)
    cmd_main, cmd_extra = cmdline[:511], cmdline[511:511 + 1023]
    header = bytearray(1648)
    struct.pack_into("<8s10I", header, 0, b"ANDROID!", len(kernel), hdr["kernel_addr"],
                     len(ramdisk), ramdisk_addr, 0, hdr["second_addr"], hdr["tags_addr"],
                     ps, 1, hdr["os_version"])
    header[48:64] = hdr["name"]
    header[64:64 + len(cmd_main)] = cmd_main
    header[608:608 + len(cmd_extra)] = cmd_extra
    struct.pack_into("<IQI", header, 1632, 0, 0, 1648)  # recovery_dtbo size/offset, header_size

    def padded(b):
        return b + b"\0" * ((-len(b)) % ps)

    with open(out, "wb") as f:
        f.write(padded(bytes(header)))
        f.write(padded(kernel))
        f.write(padded(ramdisk))
    print(f"{out}: kernel={len(kernel)} ramdisk={len(ramdisk)} cmdline={cmdline.decode()!r}")


p = argparse.ArgumentParser()
p.add_argument("out")
p.add_argument("--kernel-from", required=True)
p.add_argument("--ramdisk-from", required=True)
p.add_argument("--header-from", required=True)
p.add_argument("--cmdline-from", required=True)
a = p.parse_args()
build(a.out, read_img(a.kernel_from)["kernel"], read_img(a.ramdisk_from)["ramdisk"],
      read_img(a.header_from), read_img(a.cmdline_from)["cmdline"])
