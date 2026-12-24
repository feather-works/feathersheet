## Highlights: right results, faster, and the AI shows what it changed

- **Right results, faster:** SUMIF, COUNTIF, SUMIFS, column totals, running sums and RANK on large tables recalculate in milliseconds (1,000 COUNTIF with a wildcard over 20,000 rows: 1.9 s → 15 ms).
- **Works like Excel:** SUMIF and AVERAGEIF with a shorter sum range follow the size of the criteria range (they silently left rows out); INDEX, CHOOSE, IF, OFFSET and INDIRECT work in place of a range; a LET variable can hold a range; SUMIFS with ranges of different sizes gives #VALUE!.
- **`.xlsx`:** a whole column or row of a sheet whose name has spaces or starts with a number, like `'São Paulo'!A:A`, is saved correctly (it reopened as #NAME?).
- **See what the AI changed (#9):** the grid outlines the cells for a few seconds, the ribbon button it used is highlighted, *Review ▸ Show Changes* lists what it did, and the formula bar follows it.
- **Small windows:** ribbon tabs that do not fit go to the *More* button, and dialog buttons stay in view.
- **Also:** recent files and command search ignore accents, writing cells one by one is 4 times faster, and *Help ▸ Send feedback* opens a draft (nothing is sent by itself).

## Download

| System | File |
|---|---|
| Windows 10/11 | `FeatherSheet-windows-x64.exe` |
| Linux (Ubuntu, Debian, Mint…) | `feathersheet-linux-amd64.deb` |
| Linux (any distribution) | `feathersheet-linux-x86_64.tar.gz` |
| macOS | `FeatherSheet-0.5.5-macos-*.dmg` (added by CI) |

Checksums in `SHA256SUMS`.
