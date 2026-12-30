"""Build a drag-to-Applications disk image from an existing Ferry.app."""

import argparse
import plistlib
import subprocess
import tempfile
from pathlib import Path

import dmgbuild


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path, nargs="?", default=Path("dist/Ferry.app"))
    args = parser.parse_args()
    app = args.app.resolve()
    if app.name != "Ferry.app" or not app.is_dir():
        parser.error("Run scripts/package.sh first, then pass the path to Ferry.app.")
    subprocess.run(["codesign", "--verify", "--deep", "--strict", str(app)], check=True)
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    version = info["CFBundleShortVersionString"]
    arch = subprocess.check_output(
        ["lipo", "-archs", str(app / "Contents/MacOS/Ferry")], text=True
    ).strip().replace(" ", "-")
    output = app.with_name(f"Ferry-{version}-{arch}.dmg")
    if output.exists():
        parser.error(f"Refusing to replace {output}. Use a new build directory.")
    with tempfile.TemporaryDirectory(prefix="ferry-dmg-") as tmp:
        temp = Path(tmp)
        renderer = Path(__file__).resolve().with_name("installer.m")
        subprocess.run(
            ["clang", "-fobjc-arc", "-framework", "Cocoa", str(renderer), "-o", "renderer"],
            check=True, cwd=temp,
        )
        subprocess.run(["./renderer"], check=True, cwd=temp)
        subprocess.run(
            ["tiffutil", "-cathidpicheck", "install.png", "install@2x.png",
             "-out", "installer.tiff"], check=True, cwd=temp,
        )
        dmgbuild.build_dmg(
            str(output), "Ferry", lookForHiDPI=False,
            settings={
                "format": "UDZO", "compression_level": 9, "size": "32M",
                "files": [str(app)], "symlinks": {"Applications": "/Applications"},
                "icon": str(app / "Contents/Resources/Ferry.icns"),
                "background": str(temp / "installer.tiff"),
                "window_rect": ((205, 145), (600, 380)), "icon_size": 108,
                "text_size": 14,
                "icon_locations": {"Ferry.app": (154, 200), "Applications": (446, 200)},
            },
        )
    subprocess.run(["hdiutil", "verify", str(output)], check=True)
    print(output)


if __name__ == "__main__":
    main()
