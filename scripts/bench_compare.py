# /// script
# requires-python = ">=3.10"
# ///
"""Compare `bench` binaries. The first NAME=PATH is the baseline."""

import argparse
import collections
import fcntl
import os
import statistics
import subprocess
import sys
from pathlib import Path

LOCK = "/tmp/connect4-engine-bench.lock"
SUITES = ["easy_end", "easy_middle", "easy_early", "medium_middle"]
AA = "A/A"


def positive(text: str) -> int:
    value = int(text)
    if value < 1:
        raise argparse.ArgumentTypeError("must be at least 1")
    return value


def binary(text: str) -> tuple[str, str]:
    name, sep, path = text.partition("=")
    if not sep or not name or name == AA:
        raise argparse.ArgumentTypeError(f"expected NAME=PATH, got {text}")
    path = Path(path).resolve()
    if not path.is_file():
        raise argparse.ArgumentTypeError(f"no such binary: {path}")
    return name, str(path)


def measure(path: str, suite: str, args: argparse.Namespace) -> tuple[float, set[int]]:
    command = [path, "--tsv", "--suite", suite, "--repeat", str(args.repeat)]
    if args.limit:
        command += ["--limit", str(args.limit)]
    if args.book:
        command.append("--book")

    output = subprocess.run(
        command, capture_output=True, text=True, check=True, timeout=args.timeout
    ).stdout
    rows = [line.split("\t") for line in output.splitlines()[1:]]
    time_ns = statistics.median(int(row[3]) for row in rows)
    return time_ns, {int(row[4]) for row in rows}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binaries", nargs="+", type=binary, metavar="NAME=PATH")
    parser.add_argument("--suite", action="append", help=f"default: {SUITES}")
    parser.add_argument("--limit", type=positive, help="positions per suite")
    parser.add_argument("--repeat", type=positive, default=1, help="passes per process")
    parser.add_argument("--rounds", type=positive, default=7)
    parser.add_argument("--cpu", type=int, default=2)
    parser.add_argument("--timeout", type=float, default=300, help="seconds per process")
    parser.add_argument("--book", action="store_true")
    args = parser.parse_args()

    baseline_name, baseline_path = args.binaries[0]
    bins = dict(args.binaries)
    if len(bins) != len(args.binaries):
        parser.error("binary names must be unique")
    bins[AA] = baseline_path

    lock = open(LOCK, "a")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        print("waiting for another benchmark to finish...", file=sys.stderr)
        fcntl.flock(lock, fcntl.LOCK_EX)

    # Child processes inherit the affinity.
    os.sched_setaffinity(0, {args.cpu})
    governor = Path(f"/sys/devices/system/cpu/cpu{args.cpu}/cpufreq/scaling_governor")
    print(
        f"cpu {args.cpu}, governor "
        f"{governor.read_text().strip() if governor.exists() else 'unknown'}, "
        f"load {os.getloadavg()[0]:.1f}, {args.rounds} rounds"
    )

    suites = args.suite or SUITES
    times = collections.defaultdict(list)
    nodes = collections.defaultdict(set)
    order = list(bins)

    for round_ in range(args.rounds):
        print(f"round {round_ + 1}/{args.rounds}", file=sys.stderr)
        for suite in suites:
            # Rotate and reverse so that no binary always runs first or last.
            shift = round_ % len(order)
            rotated = order[shift:] + order[:shift]
            for name in rotated if round_ % 2 == 0 else reversed(rotated):
                time_ns, seen = measure(bins[name], suite, args)
                times[suite, name].append(time_ns)
                nodes[suite, name] |= seen

    print("\n| suite | binary | median ms | time delta | delta range | nodes delta | verdict |")
    print("|---|---|---:|---:|---:|---:|---|")
    for suite in suites:
        base = times[suite, baseline_name]
        base_nodes = min(nodes[suite, baseline_name])
        deltas = {
            name: [(t / b - 1) * 100 for t, b in zip(times[suite, name], base)]
            for name in bins
        }
        noise = max(abs(delta) for delta in deltas[AA])

        for name in bins:
            delta = statistics.median(deltas[name])
            if name == baseline_name:
                verdict = "baseline"
            elif name == AA:
                verdict = f"noise ±{noise:.1f}%"
            elif abs(delta) <= noise:
                verdict = "no result"
            else:
                verdict = "faster" if delta < 0 else "slower"
            if len(nodes[suite, name]) > 1:
                verdict += " (node count varies between runs)"

            print(
                f"| {suite} | {name} "
                f"| {statistics.median(times[suite, name]) / 1e6:.3f} "
                f"| {delta:+.1f}% "
                f"| {min(deltas[name]):+.1f}..{max(deltas[name]):+.1f}% "
                f"| {(min(nodes[suite, name]) / base_nodes - 1) * 100:+.3f}% "
                f"| {verdict} |"
            )


if __name__ == "__main__":
    main()
