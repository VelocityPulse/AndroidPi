"""Write an unsigned AVB vbmeta image with verification disabled (flags=2).

Equivalent to: avbtool make_vbmeta_image --flags 2 --padding_size 4096
"""
import struct
import sys

out = sys.argv[1] if len(sys.argv) > 1 else "vbmeta_disabled.img"
header = struct.pack(
    ">4sII QQ I QQQQQQQQQQ Q II 48s 80s",
    b"AVB0", 1, 0,      # magic, required libavb version major/minor
    0, 0,               # authentication / auxiliary block sizes
    0,                  # algorithm: NONE
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0,  # hash, signature, key, key metadata, descriptors
    0,                  # rollback index
    2, 0,               # flags: VERIFICATION_DISABLED, rollback index location
    b"avbtool 1.1.0".ljust(48, b"\0"),
    b"\0" * 80,
)
assert len(header) == 256
with open(out, "wb") as f:
    f.write(header.ljust(4096, b"\0"))
print(out, "written")
