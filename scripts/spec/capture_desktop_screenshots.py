#!/usr/bin/env python3
"""
Attempt genuine headless capture of ZapFast Desktop Reference screenshots via
`/tmp/upstream/zapfast/target/debug/zapfast --demo --demo-shot` under xvfb-run.
Records exact dimensions and SHA-256 of any captured PNGs in SCREENSHOT-MANIFEST.json,
or records the exact verified stderr blocker if headless GL/Vulkan fails.
NEVER fabricates screenshots.
"""

import hashlib
import json
import os
import pathlib
import struct
import subprocess

REPO = pathlib.Path(__file__).resolve().parent.parent.parent
BIN = pathlib.Path(os.environ.get("ZAPFAST_BIN", "/tmp/upstream/zapfast/target/debug/zapfast"))
OUT_DIR = REPO / "spec/reference-screenshots"
MANIFEST_PATH = REPO / "SCREENSHOT-MANIFEST.json"
VDR_PATH = REPO / "VISUAL-DIFF-REPORT.json"


def png_dims_and_nonblank(data: bytes):
    import zlib
    if len(data) < 33 or data[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    w, h = struct.unpack(">II", data[16:24])
    if w == 0 or h == 0:
        return None
    # Parse IDAT chunks using pure stdlib zlib to verify non-blank pixel variation
    pos = 8
    idat = bytearray()
    while pos + 8 <= len(data):
        ln, ctype = struct.unpack(">I4s", data[pos:pos + 8])
        if pos + 12 + ln > len(data):
            break
        if ctype == b"IDAT":
            idat.extend(data[pos + 8:pos + 8 + ln])
        elif ctype == b"IEND":
            break
        pos += 12 + ln
    sample_diversity = 0
    if idat:
        try:
            raw_pixels = zlib.decompress(bytes(idat))
            # Count distinct bytes / 4-byte quads across sampled stride to verify non-blank frame
            step = max(4, len(raw_pixels) // 4096)
            samples = {raw_pixels[i:i + 4] for i in range(0, max(0, len(raw_pixels) - 4), step)}
            sample_diversity = len(samples)
        except Exception:
            sample_diversity = 0
    return w, h, sample_diversity


def main():
    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    vdr = json.loads(VDR_PATH.read_text(encoding="utf-8"))

    if not BIN.is_file():
        manifest["desktop_capture_status"] = "BLOCKED_BINARY_NOT_BUILT"
        manifest["desktop_capture_blocker"] = f"Binary not found at {BIN}"
        MANIFEST_PATH.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        print("BLOCKED: binary missing")
        return

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env["LIBGL_ALWAYS_SOFTWARE"] = "1"
    env["GALLIUM_DRIVER"] = "llvmpipe"
    env["MESA_LOADER_DRIVER_OVERRIDE"] = "llvmpipe"

    captures = []
    errors = []

    for sc in manifest["planned_reference_scenarios"]:
        shot_id = sc["id"]
        flags = sc["flags"]
        out_png = OUT_DIR / f"{shot_id}_{flags.replace(',', '_')}.png"
        if out_png.exists():
            out_png.unlink()

        cmd = [
            "xvfb-run",
            "-a",
            "-s",
            "-screen 0 1280x800x24 +extension GLX +render -noreset",
            str(BIN),
            "--demo",
            "--demo-size",
            "1280x800",
            "--demo-page",
            flags,
            "--demo-shot",
            str(out_png),
        ]
        try:
            proc = subprocess.run(
                cmd,
                env=env,
                capture_output=True,
                text=True,
                timeout=45,
            )
            if proc.returncode == 0 and out_png.is_file() and out_png.stat().st_size > 0:
                raw = out_png.read_bytes()
                parsed = png_dims_and_nonblank(raw)
                if parsed:
                    w, h, diversity = parsed
                    captures.append({
                        "id": shot_id,
                        "flags": flags,
                        "theme": sc["theme"],
                        "covers": sc["covers"],
                        "file": str(out_png.relative_to(REPO)),
                        "size_bytes": len(raw),
                        "width": w,
                        "height": h,
                        "sampled_pixel_diversity": diversity,
                        "non_blank_verified": diversity > 8,
                        "sha256": hashlib.sha256(raw).hexdigest(),
                    })
                    print(f"CAPTURED {shot_id} ({flags}): {w}x{h}, {len(raw)} bytes, diversity={diversity}")
                    continue
            err_msg = (proc.stderr or proc.stdout or f"exit={proc.returncode}").strip()[-400:]
            errors.append({"id": shot_id, "flags": flags, "returncode": proc.returncode, "stderr_tail": err_msg})
            print(f"FAILED {shot_id} ({flags}): exit={proc.returncode} {err_msg[:140]}")
            # Stop early if environment lacks GL/display driver altogether
            if len(errors) >= 2 and not captures:
                break
        except subprocess.TimeoutExpired:
            errors.append({"id": shot_id, "flags": flags, "returncode": -1, "stderr_tail": "timeout after 45s"})
            print(f"TIMEOUT {shot_id} ({flags})")
            if len(errors) >= 2 and not captures:
                break

    manifest["reference_captures"] = captures
    if captures:
        manifest["desktop_capture_status"] = (
            f"CAPTURED_PARTIAL ({len(captures)}/{len(manifest['planned_reference_scenarios'])})"
            if len(captures) < len(manifest["planned_reference_scenarios"])
            else "CAPTURED_COMPLETE"
        )
        vdr["automated_screenshot_comparison_status"] = (
            "PARTIAL_DESKTOP_REFERENCE_CAPTURED_LEGACY_DEVICE_PENDING"
        )
    else:
        manifest["desktop_capture_status"] = "BLOCKED_HEADLESS_RENDERER"
        manifest["desktop_capture_blocker"] = errors
        vdr["automated_screenshot_comparison_status"] = (
            "BLOCKED_HEADLESS_DESKTOP_RENDERER_AND_NO_PHYSICAL_IPAD2_OR_XCODE"
        )

    MANIFEST_PATH.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    VDR_PATH.write_text(json.dumps(vdr, indent=2) + "\n", encoding="utf-8")
    print(f"Done. Captured={len(captures)}, Errors={len(errors)}")


if __name__ == "__main__":
    main()
