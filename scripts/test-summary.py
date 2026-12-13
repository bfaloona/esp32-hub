#!/usr/bin/env python3
"""Print a Markdown summary of a JUnit test report, for the GitHub Actions run page.

Usage: scripts/test-summary.py target/nextest/default/junit.xml >> "$GITHUB_STEP_SUMMARY"
"""

import sys
import xml.etree.ElementTree as ET


def problem_of(case):
    """The failure or error element of a test case, or None for a test that passed."""
    for tag in ("failure", "error"):
        problem = case.find(tag)
        if problem is not None:
            return problem
    return None


def main(path):
    try:
        root = ET.parse(path).getroot()
    except (OSError, ET.ParseError) as error:
        # The tests did not run, for example because an earlier check failed.
        print(f"## Tests\n\nNo test report: {error}")
        return

    rows = []
    failures = []
    for suite in root.findall("testsuite"):
        cases = suite.findall("testcase")
        failed = [case for case in cases if problem_of(case) is not None]
        skipped = [case for case in cases if case.find("skipped") is not None]
        seconds = sum(float(case.get("time", 0)) for case in cases)
        rows.append((suite.get("name"), len(cases), len(failed), len(skipped), seconds))
        for case in failed:
            problem = problem_of(case)
            text = problem.text or problem.get("message") or ""
            failures.append((suite.get("name"), case.get("name"), text.strip()))

    total = sum(row[1] for row in rows)
    failed = sum(row[2] for row in rows)
    skipped = sum(row[3] for row in rows)
    print("## Tests\n")
    print(f"{total} tests: {total - failed - skipped} passed, {failed} failed, {skipped} skipped.\n")
    print("| Test program | Tests | Failed | Skipped | Seconds |")
    print("|---|---:|---:|---:|---:|")
    for name, count, bad, skip, seconds in rows:
        print(f"| `{name}` | {count} | {bad} | {skip} | {seconds:.2f} |")

    if failures:
        print("\n### Failed tests")
        for suite, name, text in failures:
            # A fence of four backticks holds text that has a fence of three in it.
            print(f"\n`{suite}` `{name}`\n\n````text\n{text}\n````")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
