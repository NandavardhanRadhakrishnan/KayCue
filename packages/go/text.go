package kaycue

import (
	"unicode/utf16"
	"unicode/utf8"
)

// UTF16Offset converts a byte offset in a text to a UTF-16 offset, which is how JavaScript and
// most editors count. An offset inside a character moves to the end of that character, and an
// offset outside the text moves to the nearest end.
func UTF16Offset(text string, byteOffset int) int {
	units := 0
	for i, char := range text {
		if i >= byteOffset {
			break
		}
		units += utf16.RuneLen(char)
	}
	return units
}

// ByteOffset converts a UTF-16 offset in a text, such as a cursor position from an editor in a
// browser, to a byte offset. It treats unusual offsets in the same way as [UTF16Offset].
func ByteOffset(text string, utf16Offset int) int {
	units := 0
	for i, char := range text {
		if units >= utf16Offset {
			return i
		}
		units += utf16.RuneLen(char)
	}
	return len(text)
}

// wellFormed replaces each invalid byte with U+FFFD. That is one UTF-16 unit for each byte, as
// in the functions above, so all offsets stay correct.
func wellFormed(text string) string {
	if utf8.ValidString(text) {
		return text
	}
	return string([]rune(text))
}
