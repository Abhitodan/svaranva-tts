"""Reads the tables in data/. After dizione by Muhammed Nazeem, Apache-2.0; only what the number rules need."""

import re
from pathlib import Path

DATA = Path(__file__).parent / "data"
_COLUMNS = re.compile(r"\t+| {2,}")


def rows(name):
    for number, line in enumerate((DATA / name).read_text(encoding="utf-8").splitlines(), 1):
        line = line.strip()
        if line and not line.startswith("#"):
            yield number, [column.strip() for column in _COLUMNS.split(line)]


def mapping(name):
    return {columns[0]: (columns[1] if len(columns) > 1 else "") for _, columns in rows(name)}
