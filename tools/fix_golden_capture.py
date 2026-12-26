#!/usr/bin/env python3
"""Reject conversion of legacy raw packet captures.

The old converter could turn raw Java-agent output into a commit-ready golden
file. That output may include authentication and identity material and does not
meet the trace-v2 artifact policy.
"""

import sys


def main() -> int:
    print(
        "disabled: legacy raw captures cannot become CI goldens; "
        "see crates/geyserite-debug/README.md",
        file=sys.stderr,
    )
    return 78


if __name__ == "__main__":
    raise SystemExit(main())
