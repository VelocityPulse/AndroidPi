"""Build an Android boot image (header v1) for the Galaxy A20e test boots.

Usage:
  python make-bootimg.py OUT --kernel-from IMG|--kernel-file FILE --ramdisk-from IMG|--ramdisk-file FILE
                         --cmdline-from IMG [--header-from IMG]

Kernel and ramdisk can be taken from existing boot images. Header fields
(name, os_version, addresses, page size) are those of the stock Samsung
image (or copied from --header-from), so the bootloader sees a familiar one.
"""
import argparse
import struct

# Header fields of the stock Samsung A202F boot image
STOCK_HEADER = {
    "name": b"SRPSA16A009RU".ljust(16, b"\0"), "os_version": 0x2004063C, "page_size": 2048,
    "kernel_addr": 0x10008000, "ramdisk_addr": 0x11000000,
    "second_addr": 0x10F00000, "tags_addr": 0x10000100,
}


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
p.add_argument("--kernel-from")
p.add_argument("--kernel-file", help="raw kernel image instead of --kernel-from")
p.add_argument("--ramdisk-from")
p.add_argument("--ramdisk-file", help="raw (already compressed) ramdisk instead of --ramdisk-from")
p.add_argument("--header-from", help="copy the header fields of this image (default: STOCK_HEADER)")
p.add_argument("--cmdline-from", required=True)
a = p.parse_args()
ramdisk = open(a.ramdisk_file, "rb").read() if a.ramdisk_file else read_img(a.ramdisk_from)["ramdisk"]
kernel = open(a.kernel_file, "rb").read() if a.kernel_file else read_img(a.kernel_from)["kernel"]
header = read_img(a.header_from) if a.header_from else STOCK_HEADER
build(a.out, kernel, ramdisk, header, read_img(a.cmdline_from)["cmdline"])
