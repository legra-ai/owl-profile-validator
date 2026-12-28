"""Native tests must not inherit a damaged toolchain from the runner."""
from pathlib import Path
import unittest


class NativeToolchain(unittest.TestCase):
    def test_end_to_end_uses_a_clean_rustup_home(self):
        workflow = Path(__file__).resolve().parents[2] / ".github/workflows/ci.yml"
        step = workflow.read_text().split("- name: End-to-end tests on this platform", 1)[1]
        step = step.split("      - uses:", 1)[0]
        self.assertIn("RUSTUP_HOME: ${{ runner.temp }}/native-rustup", step)
        self.assertIn("rustup toolchain install 1.99.1 --profile minimal", step)
        self.assertIn("cargo +1.99.1 test --locked --features cli --bins --test cli", step)
