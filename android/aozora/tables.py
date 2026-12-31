"""Builds the tables of `src/main/assets/characters`.

`jisx0213.tsv` has the character for each number of JIS X 0213, and `accents.tsv`
the one for each Western letter that a file of Aozora Bunko writes with a mark
after it. This takes the two files that `README.md` names.
"""

import argparse
import hashlib
import re
from pathlib import Path

ASSETS = Path(__file__).resolve().parent / "src" / "main" / "assets" / "characters"
DIGESTS = {
    "euc-jis-2004-std.txt": "efcf5545f25abc359796ecebededdfb13b44d3cfe4f9c82aa42e3b9aae80c281",
    "accent_table.yml": "4f214be0dca8ed6d3b983a29821b8290c1fad42d9546a02b277cadea8505226c",
}


def read(source: Path, name: str) -> list[str]:
    content = source.read_bytes()
    digest = hashlib.sha256(content).hexdigest()
    if digest != DIGESTS[name]:
        raise SystemExit(f"{source} is not the expected {name}: {digest}")
    return content.decode("utf-8").splitlines()


def read_characters(lines: list[str]) -> dict[tuple[int, int, int], str]:
    """Returns the characters by their plane, row, and cell."""
    characters = {}
    for line in lines:
        entry = re.match(r"0x(8F)?([A-F][0-9A-F])([A-F][0-9A-F])\s+U\+([0-9A-F+]+)", line)
        if entry:
            plane = 2 if entry[1] else 1
            text = "".join(chr(int(code, 16)) for code in entry[4].split("+"))
            if text.isprintable():
                characters[plane, int(entry[2], 16) - 0xA0, int(entry[3], 16) - 0xA0] = text
    return characters


def read_accents(lines: list[str], characters: dict[tuple[int, int, int], str]) -> dict[str, str]:
    """Returns the letters by their forms in the files. Each level of the source has one more character of a form."""
    accents = {}
    form = []
    for line in lines:
        key = re.match(r"""^( *)(["']?)(\S)\2:\s*$""", line)
        value = re.match(r"^\s*- \d-\d+/(\d)-(\d+)-(\d+)", line)
        if key:
            form = [*form[: len(key[1]) // 2], key[3]]
        elif value:
            accents["".join(form)] = characters[int(value[1]), int(value[2]), int(value[3])]
    return accents


def write(name: str, rows: list[tuple[str, str]]) -> None:
    text = "".join(f"{key}\t{value}\n" for key, value in rows)
    (ASSETS / name).write_text(text, "utf-8", newline="\n")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("characters", type=Path, help="euc-jis-2004-std.txt")
    parser.add_argument("accents", type=Path, help="accent_table.yml")
    arguments = parser.parse_args()
    characters = read_characters(read(arguments.characters, "euc-jis-2004-std.txt"))
    accents = read_accents(read(arguments.accents, "accent_table.yml"), characters)
    write("jisx0213.tsv", [("-".join(map(str, number)), text) for number, text in sorted(characters.items())])
    write("accents.tsv", sorted(accents.items()))


if __name__ == "__main__":
    main()
