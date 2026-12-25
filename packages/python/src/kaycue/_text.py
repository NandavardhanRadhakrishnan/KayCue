"""Converts positions. Python counts code points, but the core and web browsers count UTF-16 units."""

import re
from bisect import bisect_left

_SURROGATE = re.compile("[\ud800-\udfff]")


class Positions:
    """Converts UTF-16 offsets to indexes in one text.

    A query can have thousands of errors, so this reads the text only once.
    """

    def __init__(self, text: str) -> None:
        self._length = len(text)
        # The UTF-16 offset of each character that needs two units.
        indexes = (index for index, char in enumerate(text) if char > "\uffff")
        self._pairs = [index + earlier for earlier, index in enumerate(indexes)]

    def index(self, offset: int) -> int:
        return min(offset - bisect_left(self._pairs, offset), self._length)


def to_utf16(text: str, index: int) -> int:
    """Converts an index in a Python string to an offset in UTF-16 units, as JavaScript uses.

    An index past the end becomes the end of the text.
    """
    if index < 0:
        raise ValueError("The index must not be negative.")
    before = text[:index]
    return len(before) + sum(char > "\uffff" for char in before)


def from_utf16(text: str, offset: int) -> int:
    """Converts an offset in UTF-16 units, as JavaScript uses, to an index in a Python string.

    An offset in the middle of a character becomes the index of that character, and an offset past
    the end becomes the end of the text.
    """
    if offset < 0:
        raise ValueError("The offset must not be negative.")
    return Positions(text).index(offset)


def replace_surrogates(text: str) -> str:
    """Replaces code points that are not valid text. This keeps all indexes the same."""
    return _SURROGATE.sub("\ufffd", text)
