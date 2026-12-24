"""Install the ZIP and the npm packages offline and run the program from each."""
import argparse
import json
import subprocess
import tempfile
import zipfile
from pathlib import Path

from native_packages import NAME, executable, npm_command, platform, version

ONTOLOGY = '''Prefix(:=<http://example.org/o#>)
Ontology(<http://example.org/o>
Declaration(ObjectProperty(:p)) FunctionalObjectProperty(:p))
'''


class Program:
    """One way to start the installed program."""

    def __init__(self, label, command, directory):
        self.label = label
        self.command = command
        self.directory = directory

    def run(self, *arguments):
        return subprocess.run([*self.command, *arguments], cwd=self.directory,
                              capture_output=True, text=True, encoding='utf-8')

    def check(self):
        actual = self.run('--version').stdout.strip()
        if actual != f'{NAME} {version()}':
            raise ValueError(f'{self.label}: version mismatch: {actual}')
        for arguments, code, words in (
                ((), 0, 'The ontology fits OWL 2 DL.'),
                (('--target', 'el'), 1, 'FunctionalObjectProperty(p)')):
            ended = self.run('o.ofn', *arguments)
            if ended.returncode != code or words not in ended.stdout:
                raise ValueError(f'{self.label}: {arguments} ended with {ended.returncode}:\n'
                                 f'{ended.stdout}{ended.stderr}')
        print(f'{self.label}: ok')


def smoke(output, target, main):
    item = platform(target)
    npm = npm_command()
    with tempfile.TemporaryDirectory(prefix='native smoke ') as directory:
        root = Path(directory)
        (root / 'o.ofn').write_text(ONTOLOGY)
        with zipfile.ZipFile(output / f'{NAME}-{target}.zip') as archive:
            binary = root / executable(item)
            binary.write_bytes(archive.read(binary.name))
            binary.chmod(0o755)
        Program('ZIP', [str(binary)], root).check()
        (root / 'package.json').write_text(json.dumps({'private': True}))
        tarballs = [output / f"legra-ai-{NAME}-{item['key']}-{version()}.tgz",
                    main / f'legra-ai-{NAME}-{version()}.tgz']
        subprocess.run(npm + ['install', '--offline', '--ignore-scripts', '--no-audit', '--no-fund',
                              '--package-lock=false', *map(str, tarballs)], cwd=root, check=True)
        launcher = root / 'node_modules/@legra-ai' / NAME / f'bin/{NAME}.cjs'
        Program('npm', ['node', str(launcher)], root).check()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--target', required=True)
    parser.add_argument('--main', type=Path, required=True)
    args = parser.parse_args()
    smoke(args.output.resolve(), args.target, args.main.resolve())
