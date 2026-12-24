"""Every channel must carry the exact executable, named by its version."""
import hashlib
import json
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'packaging'))
import homebrew_formula
import native_packages

REVISION = 'a' * 40


class NativePackagesTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)

    def build(self, item):
        binary = self.root / native_packages.executable(item)
        binary.write_bytes(b'native fixture\x00\xff' + item['key'].encode())
        binary.chmod(0o755)
        output = self.root / item['target']
        native_packages.build(binary, item['target'], output, REVISION)
        return binary, output

    def test_every_target_carries_the_executable(self):
        for item in native_packages.PLATFORMS:
            with self.subTest(target=item['target']):
                binary, output = self.build(item)
                archive = output / f"owl-profile-validator-{item['target']}.zip"
                with zipfile.ZipFile(archive) as zipped:
                    self.assertEqual(zipped.read(binary.name), binary.read_bytes())
                    self.assertTrue(zipped.getinfo(binary.name).external_attr >> 16 & 0o111)
                checksum = hashlib.sha256(archive.read_bytes()).hexdigest()
                self.assertEqual(Path(f'{archive}.sha256').read_text(),
                                 f'{checksum}  {archive.name}\n')
                manifest = json.loads(archive.with_suffix('.json').read_text())
                self.assertEqual(manifest['archive_sha256'], checksum)
                self.assertEqual(manifest['revision'], REVISION)
                package = output / 'npm' / f"owl-profile-validator-{item['key']}"
                metadata = json.loads((package / 'package.json').read_text())
                self.assertEqual(metadata['version'], native_packages.version())
                self.assertEqual((package / 'bin' / binary.name).read_bytes(), binary.read_bytes())

    def test_the_npm_package_pins_every_platform(self):
        package = native_packages.build_main(self.root / 'main')
        manifest = json.loads((package / 'package.json').read_text())
        self.assertEqual(manifest['optionalDependencies'], {
            f"@legra-ai/owl-profile-validator-{item['key']}": native_packages.version()
            for item in native_packages.PLATFORMS})
        self.assertEqual((ROOT / 'npm/LICENSE').read_bytes(), (ROOT / 'LICENSE').read_bytes())

    def test_the_formula_names_the_archives_and_rejects_a_changed_one(self):
        assets = self.root / 'assets'
        assets.mkdir()
        for item in native_packages.PLATFORMS:
            _, output = self.build(item)
            for path in output.iterdir():
                if path.is_file():
                    path.rename(assets / path.name)
        text = homebrew_formula.render(assets, REVISION).read_text()
        self.assertTrue(text.startswith('class OwlProfileValidator < Formula\n'))
        self.assertIn(f'  version "{native_packages.version()}"\n', text)
        self.assertEqual(text.count('sha256 "'), 3)
        self.assertIn('#{bin}/owl-profile-validator --version', text)
        (assets / 'owl-profile-validator-aarch64-apple-darwin.zip').write_bytes(b'other')
        with self.assertRaises(ValueError):
            homebrew_formula.render(assets, REVISION)

    def test_an_unknown_target_or_revision_is_refused(self):
        with self.assertRaises(ValueError):
            native_packages.build(Path('missing'), 'unsupported', self.root / 'x', REVISION)
        binary = self.root / 'owl-profile-validator'
        binary.write_bytes(b'x')
        with self.assertRaises(ValueError):
            native_packages.build(binary, 'aarch64-apple-darwin', self.root / 'y', 'main')


if __name__ == '__main__':
    unittest.main()
