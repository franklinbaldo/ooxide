#!/usr/bin/env python3
"""Compare end-to-end CLI conversion times for Ooxide and LibreOffice."""

import argparse
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
import zipfile
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
CORPUS = ROOT / "corpus"
OOXIDE = ROOT / "target" / "release" / "ooxide"
DEFAULT_SOFFICE = "/Applications/LibreOffice.app/Contents/MacOS/soffice"


def executable(value: str) -> str:
    resolved = shutil.which(value) if os.sep not in value else value
    if resolved is None or not Path(resolved).is_file():
        raise FileNotFoundError(f"executable not found: {value}")
    return resolved


def render_ooxide(source: Path, output: Path) -> list[str]:
    return [str(OOXIDE), "render", str(source), "-o", str(output)]


def render_libreoffice(
    source: Path, output_dir: Path, profile: Path, soffice: str
) -> list[str]:
    return [
        soffice,
        "--headless",
        f"-env:UserInstallation={profile.as_uri()}",
        "--convert-to",
        "docx:Office Open XML Text",
        "--outdir",
        str(output_dir),
        str(source),
    ]


def timed_run(command: list[str], output: Path) -> tuple[float, str]:
    output.unlink(missing_ok=True)
    started = time.perf_counter()
    result = subprocess.run(command, text=True, capture_output=True)
    elapsed = time.perf_counter() - started
    if result.returncode:
        raise RuntimeError(
            f"command failed ({result.returncode}): {' '.join(command)}\n"
            f"{result.stdout}{result.stderr}"
        )
    if not output.is_file():
        raise RuntimeError(f"converter succeeded but did not create {output}")
    if not zipfile.is_zipfile(output):
        raise RuntimeError(f"converter output is not a valid DOCX archive: {output}")
    with zipfile.ZipFile(output) as archive:
        if "word/document.xml" not in archive.namelist():
            raise RuntimeError(f"DOCX is missing word/document.xml: {output}")
    return elapsed, result.stderr.strip()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--samples",
        type=int,
        default=7,
        help="measured runs per converter and document (default: 7)",
    )
    args = parser.parse_args()
    if args.samples < 1:
        parser.error("--samples must be at least 1")
    if not OOXIDE.is_file():
        raise FileNotFoundError(
            f"{OOXIDE} not found; build it first with `cargo build --release`"
        )

    default_soffice = DEFAULT_SOFFICE if Path(DEFAULT_SOFFICE).is_file() else "soffice"
    soffice = executable(os.environ.get("SOFFICE", default_soffice))
    sources = sorted(CORPUS.glob("*/input.html"))
    if not sources:
        raise FileNotFoundError(f"no corpus documents found in {CORPUS}")

    print(f"Ooxide: {subprocess.check_output([OOXIDE, '--version'], text=True).strip()}")
    print(f"LibreOffice: {subprocess.check_output([soffice, '--version'], text=True).strip()}")
    print(f"Samples per converter/document: {args.samples} (plus one warm-up)")
    print()
    print("| Document | HTML | Ooxide CLI | LibreOffice CLI | LO / Ooxide |")
    print("| --- | ---: | ---: | ---: | ---: |")

    with tempfile.TemporaryDirectory(prefix="ooxide-benchmark-") as temporary:
        temporary = Path(temporary)
        profile = temporary / "lo-profile"

        for source in sources:
            name = source.parent.name
            oxide_dir = temporary / name / "ooxide"
            libreoffice_dir = temporary / name / "libreoffice"
            oxide_dir.mkdir(parents=True)
            libreoffice_dir.mkdir(parents=True)
            oxide_output = oxide_dir / "output.docx"
            libreoffice_output = libreoffice_dir / f"{source.stem}.docx"
            commands = {
                "ooxide": (render_ooxide(source, oxide_output), oxide_output),
                "libreoffice": (
                    render_libreoffice(source, libreoffice_dir, profile, soffice),
                    libreoffice_output,
                ),
            }

            for command, output in commands.values():
                timed_run(command, output)

            timings = {"ooxide": [], "libreoffice": []}
            for sample in range(args.samples):
                order = ("ooxide", "libreoffice")
                if sample % 2:
                    order = tuple(reversed(order))
                for converter in order:
                    command, output = commands[converter]
                    elapsed, stderr = timed_run(command, output)
                    timings[converter].append(elapsed)
                    if stderr and sample == 0:
                        print(
                            f"{name}/{converter}: {stderr}",
                            file=sys.stderr,
                        )

            oxide_median = statistics.median(timings["ooxide"])
            libreoffice_median = statistics.median(timings["libreoffice"])
            ratio = libreoffice_median / oxide_median
            size_kb = source.stat().st_size / 1000
            print(
                f"| `{name}` | {size_kb:.1f} kB | {oxide_median * 1000:.1f} ms "
                f"| {libreoffice_median * 1000:.1f} ms | {ratio:.1f}× |"
            )


if __name__ == "__main__":
    main()
