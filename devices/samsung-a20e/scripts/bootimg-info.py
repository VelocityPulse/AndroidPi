"""Print the header of Android boot images (versions 0 to 2) to compare them."""
import struct
import sys


def info(path):
    with open(path, "rb") as f:
        data = f.read(4096)
    if data[:8] != b"ANDROID!":
        return f"{path}: not an Android boot image"
    (kernel_size, kernel_addr, ramdisk_size, ramdisk_addr, second_size,
     second_addr, tags_addr, page_size, header_version, os_version) = struct.unpack_from("<10I", data, 8)
    name = data[48:64].rstrip(b"\0").decode(errors="replace")
    cmdline = data[64:576].rstrip(b"\0").decode(errors="replace")
    extra = data[608:1632].rstrip(b"\0").decode(errors="replace")
    lines = [
        f"== {path}",
        f"header_version={header_version} page_size={page_size} name={name!r}",
        f"kernel  size={kernel_size} addr={kernel_addr:#x}",
        f"ramdisk size={ramdisk_size} addr={ramdisk_addr:#x}",
        f"second  size={second_size} addr={second_addr:#x}",
        f"tags addr={tags_addr:#x} os_version={os_version:#x}",
        f"cmdline={cmdline + extra!r}",
    ]
    if header_version >= 1:
        recovery_dtbo_size, recovery_dtbo_offset, header_size = struct.unpack_from("<IQI", data, 1632)
        lines.append(f"recovery_dtbo size={recovery_dtbo_size} header_size={header_size}")
    if header_version >= 2:
        dtb_size, dtb_addr = struct.unpack_from("<IQ", data, 1648)
        lines.append(f"dtb size={dtb_size} addr={dtb_addr:#x}")
    kernel_off = page_size
    with open(path, "rb") as f:
        f.seek(kernel_off)
        head = f.read(64)
    lines.append(f"kernel magic: {head[:4].hex()} arm64_magic={head[56:60]!r}")
    return "\n".join(lines)


for p in sys.argv[1:]:
    print(info(p))
