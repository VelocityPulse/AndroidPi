"""Build a header v1 image for the RECOVERY partition.

Kernel and ramdisk come from one boot image, the header fields (name,
os_version, addresses) and the recovery_dtbo blob from another (e.g. TWRP).
Usage: python make-recovery-img.py OUT --payload-from IMG --header-from IMG
"""
import argparse
import struct


def parse(path):
    data = open(path, "rb").read()
    assert data[:8] == b"ANDROID!", path
    ks, ka, rs, ra, ss, sa, ta, ps, hv, osv = struct.unpack_from("<10I", data, 8)
    pad = lambda n: (n + ps - 1) // ps * ps
    kernel = data[ps:ps + ks]
    roff = ps + pad(ks)
    ramdisk = data[roff:roff + rs]
    dtbo = b""
    if hv >= 1:
        dsize, doff = struct.unpack_from("<IQ", data, 1632)
        dtbo = data[doff:doff + dsize] if dsize else b""
    return dict(data=data, kernel=kernel, ramdisk=ramdisk, dtbo=dtbo, ka=ka, ra=ra, sa=sa, ta=ta,
                ps=ps, osv=osv, cmdline=data[64:576].rstrip(b"\0") + data[608:1632].rstrip(b"\0"))


p = argparse.ArgumentParser()
p.add_argument("out")
p.add_argument("--payload-from", required=True)
p.add_argument("--header-from", required=True)
a = p.parse_args()
pl, hd = parse(a.payload_from), parse(a.header_from)
ps = hd["ps"]
padded = lambda b: b + b"\0" * ((-len(b)) % ps)
kernel, ramdisk, dtbo, cmd = pl["kernel"], pl["ramdisk"], hd["dtbo"], pl["cmdline"]
dtbo_off = ps + len(padded(kernel)) + len(padded(ramdisk))
header = bytearray(1648)
struct.pack_into("<8s10I", header, 0, b"ANDROID!", len(kernel), hd["ka"], len(ramdisk), hd["ra"],
                 0, hd["sa"], hd["ta"], ps, 1, hd["osv"])
header[48:64] = hd["data"][48:64]
header[64:64 + min(len(cmd), 511)] = cmd[:511]
header[608:608 + len(cmd[511:1534])] = cmd[511:1534]
struct.pack_into("<IQI", header, 1632, len(dtbo), dtbo_off if dtbo else 0, 1648)
with open(a.out, "wb") as f:
    f.write(padded(bytes(header)) + padded(kernel) + padded(ramdisk) + padded(dtbo))
print(f"{a.out}: kernel={len(kernel)} ramdisk={len(ramdisk)} dtbo={len(dtbo)} total={dtbo_off + len(padded(dtbo))}")
