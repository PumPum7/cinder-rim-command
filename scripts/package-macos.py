#!/usr/bin/env python3
"""Build an arm64 playtest app. Uses Command Line Tools; no identity or network signing."""
import hashlib
import json
from pathlib import Path
import platform
import plistlib
import re
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / 'dist'
BUNDLE_ID = (ROOT / 'crates/game/bundle-id.txt').read_text().strip()


def run(*args, capture=False):
    return subprocess.run(args, cwd=ROOT, check=True, text=True, capture_output=capture).stdout


def icon(folder, resources):
    icons = folder / 'AppIcon.iconset'
    icons.mkdir()
    for points in (16, 32, 128, 256, 512):
        for scale, suffix in ((1, ''), (2, '@2x')):
            pixels = str(points * scale)
            name = icons / f'icon_{points}x{points}{suffix}.png'
            run('sips', '-z', pixels, pixels, 'art/icon.png', '--out', name, capture=True)
    run('iconutil', '-c', 'icns', icons, '-o', resources / 'AppIcon.icns')


def assets(resources):
    # Text is embedded by Rust. Only ship the runtime data, not art sources or saves.
    for kind, suffix in [('audio', '.flac'), ('models', '.glb'), ('portraits', '.png')]:
        files = sorted((ROOT / 'assets' / kind).glob('*' + suffix))
        if not files:
            raise SystemExit(f'No {kind} found')
        target = resources / 'assets' / kind
        target.mkdir(parents=True)
        for path in files:
            if path.is_symlink() or not path.stat().st_size:
                raise SystemExit(f'Invalid asset: {path}')
            shutil.copyfile(path, target / path.name)
        print(f'{len(files)} {kind}')


def package(folder, title, version, binary):
    app = folder / f'{title}.app'
    contents = app / 'Contents'
    resources = contents / 'Resources'
    exe = contents / 'MacOS' / 'game'
    exe.parent.mkdir(parents=True)
    shutil.copy(binary, exe)
    run('lipo', exe, '-verify_arch', 'arm64')
    for line in run('otool', '-L', exe, capture=True).splitlines()[1:]:
        if not line.strip().startswith(('/System/Library/', '/usr/lib/')):
            raise SystemExit(f'Non-system runtime dependency: {line}')
    info = run('vtool', '-show-build', exe, capture=True)
    minimum = re.search(r'minos\s+([0-9.]+)', info)[1]
    assets(resources)
    icon(folder, resources)
    plist = contents / 'Info.plist'
    plist.write_bytes(plistlib.dumps({
        'CFBundleName': title, 'CFBundleDisplayName': title,
        'CFBundleIdentifier': BUNDLE_ID,
        'CFBundlePackageType': 'APPL', 'CFBundleExecutable': 'game',
        'CFBundleShortVersionString': version, 'CFBundleVersion': version,
        'CFBundleIconFile': 'AppIcon.icns', 'LSMinimumSystemVersion': minimum,
        'LSApplicationCategoryType': 'public.app-category.strategy-games',
        'NSHighResolutionCapable': True,
    }))
    run('plutil', '-lint', plist)
    run('codesign', '--force', '--sign', '-', '--timestamp=none', app)
    run('codesign', '--verify', '--strict', '--deep', app)
    archive = folder / f'{title}-{version}-macOS-arm64.zip'
    run('ditto', '-c', '-k', '--keepParent', '--norsrc', app, archive)
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    # Replace only a previous build of this app, after signing and archiving succeed.
    dest = DIST / app.name
    if dest.exists():
        old = dest / 'Contents' / 'Info.plist'
        if dest.is_symlink() or not old.is_file() or plistlib.loads(old.read_bytes()).get('CFBundleIdentifier') != BUNDLE_ID:
            raise SystemExit(f'Cannot verify the existing app. Move {dest} aside before rebuilding.')
        dest.rename(folder / 'previous.app')
    app.rename(dest)
    archive.replace(DIST / archive.name)
    (DIST / (archive.name + '.sha256')).write_text(f'{digest}  {archive.name}\n')
    print(f'{dest}\n{DIST / archive.name}\nSHA-256 {digest}')


def main():
    if platform.system() != 'Darwin' or platform.machine() != 'arm64':
        raise SystemExit('Build natively on an Apple Silicon Mac.')
    title = (ROOT / 'assets/text/game.txt').read_text().split('[game.title]\n', 1)[1].splitlines()[0].strip()
    if not title or '/' in title or ':' in title:
        raise SystemExit('Invalid game title')
    meta = json.loads(run('cargo', 'metadata', '--locked', '--format-version', '1', '--no-deps', capture=True))
    version = next(p['version'] for p in meta['packages'] if p['name'] == 'game')
    target = Path(meta['target_directory']) / 'macos'
    run('cargo', 'build', '--locked', '--release', '--target-dir', target, '-p', 'game')
    DIST.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=DIST) as work:
        package(Path(work), title, version, target / 'release/game')


if __name__ == '__main__':
    main()
