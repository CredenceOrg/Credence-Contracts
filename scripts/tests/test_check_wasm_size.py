import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "check_wasm_size.sh"


class CheckWasmSizeTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.write_script()

    def write_script(self):
        target = self.root / "scripts" / "check_wasm_size.sh"
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(SCRIPT, target)
        target.chmod(0o755)

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        return path

    def package(self, directory, name, crate_types=None, lib_name=None):
        text = f"[package]\nname = {json.dumps(name)}\nversion = \"0.1.0\"\n"
        if crate_types is not None or lib_name is not None:
            text += "[lib]\n"
            if crate_types is not None:
                text += f"crate-type = {json.dumps(crate_types)}\n"
            if lib_name is not None:
                text += f"name = {json.dumps(lib_name)}\n"
        self.write(f"{directory}/Cargo.toml", text)

    def run_script(self, gated, wasm_dir):
        gated_path = self.write("scripts/ci-gated-packages.txt", gated)
        env = {
            **os.environ,
            "GATED_FILE": str(gated_path),
            "WASM_DIR": str(wasm_dir),
            "PATH": os.environ.get("PATH", ""),
        }
        return subprocess.run(
            ["bash", str(self.root / "scripts" / "check_wasm_size.sh")],
            cwd=self.root,
            text=True,
            capture_output=True,
            env=env,
        )

    def test_renamed_crate_is_checked_not_skipped(self):
        self.package("contracts/arbitration", "credence_arbitration", ["cdylib", "lib"])
        wasm_dir = self.root / "empty-wasm"
        wasm_dir.mkdir()

        result = self.run_script("credence_arbitration\n", wasm_dir)

        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("[MISSING] credence_arbitration", result.stdout)
        self.assertNotIn("[SKIP] credence_arbitration", result.stdout)

    def test_explicit_lib_name_is_used_for_artifact(self):
        self.package("contracts/arbitration", "credence_arbitration", ["cdylib"], "custom_wasm")
        wasm_dir = self.root / "wasm"
        wasm_dir.mkdir()
        (wasm_dir / "custom_wasm.wasm").write_bytes(b"\0" * 16)

        result = self.run_script("credence_arbitration\n", wasm_dir)

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("[FOUND]   credence_arbitration", result.stdout)
        self.assertIn("custom_wasm.wasm", result.stdout)

    def test_missing_explicit_lib_name_reports_that_name(self):
        self.package("contracts/arbitration", "credence_arbitration", ["cdylib"], "custom_wasm")
        wasm_dir = self.root / "empty-wasm"
        wasm_dir.mkdir()

        result = self.run_script("credence_arbitration\n", wasm_dir)

        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("[MISSING] credence_arbitration", result.stdout)
        self.assertIn("custom_wasm.wasm", result.stdout)

    def test_non_cdylib_package_is_skipped(self):
        self.package("crates/testutils", "testutils", ["rlib"])
        wasm_dir = self.root / "empty-wasm"
        wasm_dir.mkdir()

        result = self.run_script("testutils\n", wasm_dir)

        self.assertIn("[SKIP] testutils", result.stdout)
        self.assertNotIn("[MISSING] testutils", result.stdout)

    def test_hyphenated_package_uses_underscore_artifact_name(self):
        self.package("contracts/bounty-escrow", "bounty-escrow", ["cdylib"])
        wasm_dir = self.root / "wasm"
        wasm_dir.mkdir()
        (wasm_dir / "bounty_escrow.wasm").write_bytes(b"\0" * 16)

        result = self.run_script("bounty-escrow\n", wasm_dir)

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("[FOUND]   bounty-escrow", result.stdout)


if __name__ == "__main__":
    unittest.main()
