"""Record restore checks from the same release toolchain without copying raw logs."""
import json
from pathlib import Path
import re
import subprocess
import sys

filters = ["restore", "migration_failure_rolls_back_and_preserves_verified_backup"]
passed = []
for name in filters:
    result = subprocess.run(["cargo", "test", "-p", "branchraft-store", "--release", "--locked", "--offline",
                             "--lib", name], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE, text=True, timeout=240)
    match = re.search(r"test result: ok\. (\d+) passed; 0 failed", result.stdout)
    if result.returncode or not match or int(match[1]) < 1:
        raise RuntimeError("Release backup and restore checks failed. Run the named Cargo checks locally.")
    tests = re.findall(r"^test (\S+) \.\.\. ok$", result.stdout, re.M)
    if len(tests) != int(match[1]):
        raise RuntimeError("Expected one named result for each storage test.")
    passed.extend(tests)
Path(sys.argv[1]).write_text(json.dumps({"package": "branchraft-store", "profile": "release",
    "filters": filters, "passed": len(passed), "failed": 0, "tests": passed}, indent=2) + "\n")
print("Release backup, restore and migration rollback checks passed.", flush=True)
