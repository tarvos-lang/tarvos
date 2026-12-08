#!/usr/bin/env python3
"""Static checks for installer safeguards; never downloads or installs Tarvos."""

from __future__ import annotations

import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class InstallerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.shell = (ROOT / "install.sh").read_text(encoding="utf-8")
        cls.powershell = (ROOT / "install.ps1").read_text(encoding="utf-8")

    def test_shell_installer_uses_https_and_checks_download_checksum(self) -> None:
        curl_commands = [
            line.strip() for line in self.shell.splitlines() if line.strip().startswith("curl ")
        ]
        self.assertEqual(len(curl_commands), 2)
        for command in curl_commands:
            self.assertTrue(command.startswith("curl --proto '=https' --tlsv1.2"))
            self.assertIn("--fail", command)
            self.assertNotIn("--tl1v1.2", command)
        verify_at = self.shell.index('if [[ -z "$expected" || "$expected" != "$actual" ]]')
        install_at = self.shell.index('install -m 0755 "$temporary" "$destination"')
        self.assertLess(verify_at, install_at)

    def test_windows_installer_verifies_checksum_before_replacing_binary(self) -> None:
        verify_at = self.powershell.index("if ($expected -ne $actual)")
        replace_at = self.powershell.index("Move-Item -LiteralPath $temporary")
        self.assertLess(verify_at, replace_at)
        self.assertIn("Get-FileHash -LiteralPath $temporary -Algorithm SHA256", self.powershell)
        self.assertIn("and -not $Force", self.powershell)
        self.assertIn('SetEnvironmentVariable("Path",', self.powershell)


if __name__ == "__main__":
    unittest.main()
