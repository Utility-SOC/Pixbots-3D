# Share codes (2026-11-23)

A build as one line of text: `PXB1-...` (about 1.4 to 1.8 thousand characters for the shipped builds). Made by `pixbots_build::share`.

- **Format:** the saved loadout JSON, minified, packed with a small LZ77 coder, URL-safe base64, a CRC-32 on the packed bytes. Line breaks and spaces inside a pasted code are ignored.
- **Never trusted:** a bad checksum, a cut-off or foreign code, a non-build payload and a decompression bomb (4 MB cap) are refused with a plain message. The code carries no energy numbers; the garage works the energy out again on load (`Shared::weapon_energy`), so a code cannot claim a stronger bot than its grid makes. Same spirit as swappable mob AI: share the design, never the result.
- **Use:** saving in the garage (S) also prints the code and writes `<name>.code.txt` beside the loadout; `--share` prints the code of the loaded build; `--build PXB1-...` (or `--build file.txt` holding one) starts from a code.
- **Not yet:** paste and copy inside the garage (needs a clipboard crate or an on-screen text box), a code for War Room AI profiles, loot parts and paint in the code.
