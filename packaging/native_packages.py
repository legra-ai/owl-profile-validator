"""Pack the executable of one installed wheel for GitHub Releases and npm."""
import argparse
import hashlib
import json
import os
import re
import shutil
import stat
import subprocess
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NAME = 'owl-profile-validator'
REPOSITORY = f'https://github.com/legra-ai/{NAME}'
PLATFORMS = [
    {'target': 'x86_64-unknown-linux-gnu', 'key': 'linux-x64', 'os': 'linux', 'cpu': 'x64'},
    {'target': 'aarch64-unknown-linux-gnu', 'key': 'linux-arm64', 'os': 'linux', 'cpu': 'arm64'},
    {'target': 'aarch64-apple-darwin', 'key': 'darwin-arm64', 'os': 'darwin', 'cpu': 'arm64'},
    {'target': 'x86_64-pc-windows-msvc', 'key': 'win32-x64', 'os': 'win32', 'cpu': 'x64'},
    {'target': 'aarch64-pc-windows-msvc', 'key': 'win32-arm64', 'os': 'win32', 'cpu': 'arm64'},
]


def version():
    return tomllib.loads((ROOT / 'Cargo.toml').read_text())['package']['version']


def platform(target):
    item = next((item for item in PLATFORMS if item['target'] == target), None)
    if item is None:
        raise ValueError(f'Unsupported target: {target}')
    return item


def executable(item):
    return f'{NAME}.exe' if item['os'] == 'win32' else NAME


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def archive(binary, item, output, revision):
    """The ZIP, its checksum file, and the manifest the Homebrew tap verifies."""
    if not re.fullmatch(r'[0-9a-f]{40}', revision):
        raise ValueError(f'Expected a full source revision: {revision}')
    path = output / f"{NAME}-{item['target']}.zip"
    with zipfile.ZipFile(path, 'x', zipfile.ZIP_DEFLATED) as zipped:
        info = zipfile.ZipInfo(executable(item))
        info.external_attr = (stat.S_IFREG | 0o755) << 16
        info.compress_type = zipfile.ZIP_DEFLATED
        zipped.writestr(info, binary.read_bytes())
        zipped.write(ROOT / 'LICENSE', 'LICENSE')
    checksum = digest(path)
    Path(f'{path}.sha256').write_text(f'{checksum}  {path.name}\n', newline='\n')
    manifest = {
        'version': version(), 'revision': revision, 'target': item['target'],
        'archive': path.name, 'archive_sha256': checksum, 'binary_sha256': digest(binary),
    }
    path.with_suffix('.json').write_text(json.dumps(manifest, indent=2) + '\n', newline='\n')


def npm_package(binary, item, output):
    package = output / 'npm' / f"{NAME}-{item['key']}"
    (package / 'bin').mkdir(parents=True)
    shutil.copy2(binary, package / 'bin' / executable(item))
    shutil.copyfile(ROOT / 'LICENSE', package / 'LICENSE')
    metadata = {
        'name': f"@legra-ai/{NAME}-{item['key']}", 'version': version(),
        'description': f"The {NAME} program for {item['key']}",
        'license': 'Apache-2.0', 'os': [item['os']], 'cpu': [item['cpu']],
        'repository': {'type': 'git', 'url': f'git+{REPOSITORY}.git'},
        'files': ['bin/', 'LICENSE'], 'publishConfig': {'access': 'public'},
    }
    if item['os'] == 'linux':
        metadata['libc'] = ['glibc']
    (package / 'package.json').write_text(json.dumps(metadata, indent=2) + '\n')
    return package


def build(binary, target, output, revision):
    item = platform(target)
    binary = binary.resolve(strict=True)
    if binary.name != executable(item) or not binary.is_file():
        raise ValueError(f'Expected the executable {executable(item)}: {binary}')
    output.mkdir(parents=True, exist_ok=False)
    archive(binary, item, output, revision)
    return npm_package(binary, item, output)


def build_main(output):
    output.mkdir(parents=True, exist_ok=False)
    package = output / 'npm' / NAME
    shutil.copytree(ROOT / 'npm', package, ignore=shutil.ignore_patterns('tests', 'node_modules'))
    path = package / 'package.json'
    metadata = json.loads(path.read_text())
    metadata['version'] = version()
    metadata['optionalDependencies'] = {
        f"@legra-ai/{NAME}-{item['key']}": version() for item in PLATFORMS
    }
    path.write_text(json.dumps(metadata, indent=2) + '\n')
    return package


def npm_command():
    npm = shutil.which('npm')
    if npm is None:
        raise RuntimeError('npm is required to pack the npm packages')
    return ['cmd', '/d', '/s', '/c', npm] if os.name == 'nt' else [npm]


def pack(package, output):
    subprocess.run(npm_command() + ['pack', '--ignore-scripts', '--pack-destination',
                                    str(output.resolve())], cwd=package, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path)
    parser.add_argument('--target', choices=[item['target'] for item in PLATFORMS])
    parser.add_argument('--revision')
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    native = (args.binary, args.target, args.revision)
    if all(value is None for value in native):
        package = build_main(args.output)
    elif None not in native:
        package = build(args.binary, args.target, args.output, args.revision)
    else:
        parser.error('--binary, --target and --revision must be supplied together')
    pack(package, args.output)


if __name__ == '__main__':
    main()
