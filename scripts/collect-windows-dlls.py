#!/usr/bin/env python3
"""Collect recursive DLL dependencies of a PE file via objdump -p.

Usage: collect-dlls.py <exe> <search-dir> [<search-dir> ...]
Prints one DLL filename per line (the ones found in search dirs).
System DLLs not found in any search dir are listed on stderr.
"""
import os
import re
import subprocess
import sys


def dll_names(path):
    out = subprocess.run(
        ["objdump", "-p", path], capture_output=True, text=True, check=True
    ).stdout
    return re.findall(r"DLL Name:\s*(\S+)", out)


def main():
    exe, search_dirs = sys.argv[1], sys.argv[2:]
    index = {}
    for d in search_dirs:
        for name in os.listdir(d):
            if name.lower().endswith(".dll"):
                index.setdefault(name.lower(), os.path.join(d, name))
    found, missing, queue = {}, set(), [exe]
    seen_files = set()
    while queue:
        current = queue.pop()
        if current in seen_files:
            continue
        seen_files.add(current)
        for dll in dll_names(current):
            hit = index.get(dll.lower())
            if hit is None:
                missing.add(dll)
            elif dll.lower() not in found:
                found[dll.lower()] = hit
                queue.append(hit)
    for name in sorted(found):
        print(found[name])
    print("--- not found in search dirs (assumed Windows system DLLs):",
          file=sys.stderr)
    for name in sorted(missing):
        print(name, file=sys.stderr)


if __name__ == "__main__":
    main()
