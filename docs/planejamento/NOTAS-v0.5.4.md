## Highlights: much faster recalculation, and damaged files open

- **Much faster recalculation on large tables.** Exact VLOOKUP, HLOOKUP and MATCH use the column index that XLOOKUP already had, and the approximate ones (sorted lists, ascending or descending, from the start or from the end) use binary search. Measured with 2,000 formulas over 200,000 rows: approximate VLOOKUP 533 ms → 7 ms, XLOOKUP "next larger, from the end" 85 s → 13 ms, exact XLOOKUP from the end 80 s → 19 ms (57bef7e, 7258288, 0f6c065, c7afe6a, #142).
- **SUMIFS, COUNTIFS and AVERAGEIFS with `">x"`.** A number comparison (`">10"`, `"<=5"`) no longer scans the column in every formula: 2,000 SUMIFS over 200,000 rows went from 4.5 s to 22 ms, with the same results (fff7203, #142).
- **Slicers on regular tables.** *Table Design ▸ Insert Slicer* puts a slicer card on a table; its buttons set that column's own filter, with Ctrl+Z. Excel files with table slicers open and save without losing them, instead of being listed as "not converted" (eb2b3dd, fff7203, #145).
- **Damaged files open.** An `.xlsx` with a broken sheet opens the other sheets; a cut-off `.xlsx` or `.fshz` (also with a password) opens the sheets that came through whole. The status bar names what was lost and Ctrl+S asks for another name, so the original is not overwritten (486d60b, 47da402, 57bef7e).
- **More Excel macros convert.** `Evaluate` (also as a range and `[A1:B2]`), `Cells.Find("*", …, xlPrevious)` for the last row, `Split(...)(n)`, reading `Range.Formula` back, Find with wildcards and MatchCase, `WorksheetFunction.Subtotal`, and `Rows(n).Hidden` after an `AutoFilter` (c7afe6a, 438df1b, 26787dc, #143).

## Works like Excel

- SUBTOTAL 1–11 counts rows you hid by hand and skips only rows hidden by a filter; 101–111 skip both (26787dc).
- A name that does not exist in place of a range (COUNTIF, SUMIF, VLOOKUP, XLOOKUP…) gives #NAME? (or #REF!), not #VALUE! (c47bbcc).

## Closer to `.xlsx`

- Borders with a different line on each side come back the same (486d60b).
- Each sheet's default row height, zoom and hidden row/column headings round-trip (47da402).

## Download

| System | File |
|---|---|
| Windows 10/11 | `FeatherSheet-windows-x64.exe` |
| Linux (Ubuntu, Debian, Mint…) | `feathersheet-linux-amd64.deb` |
| Linux (any distribution) | `feathersheet-linux-x86_64.tar.gz` |
| macOS | `FeatherSheet-0.5.4-macos-*.dmg` (added by CI) |

Checksums in `SHA256SUMS`.
