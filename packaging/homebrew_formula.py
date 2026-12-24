"""Render the Homebrew formula from the verified release archives.

legra-ai/homebrew-tap copies the formula from the latest release, after
checking it against the archives and their manifests."""
import argparse
import json
from pathlib import Path

from native_packages import NAME, REPOSITORY, digest, version

FORMULA = '''class OwlProfileValidator < Formula
  desc "Find out which OWL 2 profiles an ontology fits"
  homepage "https://legra-ai.github.io/owl-profile-validator/command-line/"
  version "{version}"
  license "Apache-2.0"

  on_macos do
    depends_on arch: :arm64
    on_arm do
      {darwin_arm}
    end
  end

  on_linux do
    on_arm do
      {linux_arm}
    end
    on_intel do
      {linux_intel}
    end
  end

  def install
    bin.install "owl-profile-validator"
  end

  test do
    assert_match version.to_s, shell_output("#{{bin}}/owl-profile-validator --version")
    (testpath/"o.ofn").write "Ontology(<http://example.org/o>)"
    assert_match "The ontology fits OWL 2 DL.", shell_output("#{{bin}}/owl-profile-validator o.ofn")
  end
end
'''


def source(assets, target, revision):
    manifest = json.loads((assets / f'{NAME}-{target}.json').read_text())
    archive = assets / f'{NAME}-{target}.zip'
    expected = (version(), revision, target, archive.name, digest(archive))
    actual = tuple(manifest[key] for key in
                   ('version', 'revision', 'target', 'archive', 'archive_sha256'))
    if actual != expected:
        raise ValueError(f'The manifest does not describe {archive.name}: {manifest}')
    url = f'{REPOSITORY}/releases/download/v{version()}/{archive.name}'
    return f'url "{url}"\n      sha256 "{expected[-1]}"'


def render(assets, revision):
    text = FORMULA.format(
        version=version(),
        darwin_arm=source(assets, 'aarch64-apple-darwin', revision),
        linux_arm=source(assets, 'aarch64-unknown-linux-gnu', revision),
        linux_intel=source(assets, 'x86_64-unknown-linux-gnu', revision),
    )
    path = assets / f'{NAME}.rb'
    path.write_text(text)
    return path


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--assets', type=Path, required=True)
    parser.add_argument('--revision', required=True)
    args = parser.parse_args()
    print(render(args.assets, args.revision))
