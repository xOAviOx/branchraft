"""Meaningful negative checks for the private ZIP writer's export boundary."""
import importlib.util
from pathlib import Path
import tempfile
import unittest
from zipfile import ZipFile

MODULE = Path(__file__).resolve().parents[2] / "scripts/package/build.py"
spec = importlib.util.spec_from_file_location("branchraft_local_package", MODULE)
package = importlib.util.module_from_spec(spec)
spec.loader.exec_module(package)


class PackageBoundary(unittest.TestCase):
    def test_private_material_prevents_export(self):
        for private in [b"/Users/fixture/project/file.rs", b"/private/tmp/br-pkg.example/source",
                        b"-----BEGIN OPENSSH PRIVATE KEY-----", b"ghp_" + b"x" * 36,
                        b"sk-" + b"x" * 36]:
            with self.subTest(private=private[:10]), tempfile.TemporaryDirectory() as directory:
                with self.assertRaises(ValueError):
                    package.write_zip(Path(directory) / "unsafe.vsix", {"extension/dist/host.cjs": private})

    def test_only_binary_entries_are_executable_and_existing_output_is_preserved(self):
        with tempfile.TemporaryDirectory() as directory:
            target = Path(directory) / "bundle.vsix"
            files = {"extension/dist/bin/branchraft": b"fixture-binary",
                     "extension/package.json": b'{"name":"fixture"}'}
            package.write_zip(target, files)
            with ZipFile(target) as archive:
                self.assertIsNone(archive.testzip())
                self.assertEqual(set(archive.namelist()), set(files))
                self.assertEqual(archive.getinfo("extension/dist/bin/branchraft").external_attr >> 16, 0o100755)
                self.assertEqual(archive.getinfo("extension/package.json").external_attr >> 16, 0o100644)
            original = target.read_bytes()
            with self.assertRaises(FileExistsError):
                package.write_zip(target, files)
            self.assertEqual(target.read_bytes(), original)


if __name__ == "__main__":
    unittest.main()
