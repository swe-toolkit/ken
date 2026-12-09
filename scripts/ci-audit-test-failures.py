#!/usr/bin/env python3
"""Extract failed test identities from Nextest and Cargo/libtest job logs."""
import re
import sys
from pathlib import Path

ANSI = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]")
NEXTEST = re.compile(r"\s*(?:FAIL|TIMEOUT|SIG[A-Z0-9]+|LEAK)\s+\[[^\]]+\]\s+(?:\(\d+/\d+\)\s+)?(\S+ .+)")
LIBTEST = re.compile(r"test (.+) \.\.\. FAILED")
CARGO_BINARY = re.compile(r"\s*Running (.+) \(.+\)")
DOCTEST = re.compile(r"\s*Doc-tests (\S+)")


def failures(log):
    suite = "unattributed"
    for line in log.splitlines():
        line = ANSI.sub("", line)
        if match := NEXTEST.fullmatch(line):
            yield match[1]
        elif match := LIBTEST.fullmatch(line):
            yield f"{suite} {match[1]}"
        elif match := CARGO_BINARY.fullmatch(line) or DOCTEST.fullmatch(line):
            suite = match[1]


if __name__ == "__main__":
    for raw in sys.argv[1:]:
        path = Path(raw)
        if path.is_file():
            for failed in sorted(set(failures(path.read_text(encoding="utf-8", errors="replace")))):
                print(f"{path.name}\t{failed}")
