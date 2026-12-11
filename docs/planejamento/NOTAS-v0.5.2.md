## Highlights: faster and closer to Excel

- **Faster recalculation.** On 1 million rows a full recalculation went from 8.5 s to 4.1 s and changing one price from 13.2 s to 3.5 s, with the same memory: SUMIF/COUNTIF over `A:A` stop at the last used row, and VLOOKUP/HLOOKUP/MATCH read the search column once (a389a13, 8d107b0, #142).
- **Tables as in Excel.** A table grows as you type next to it, a lightning button undoes the expansion, and growing to the right writes the `ColumnN` header (b58c4ca, #195); the Create table dialog has an editable range and Table Design ▸ Properties shows the table name (4758b28, #198).
- **Whole columns in array math.** `FILTER(A:A;A:A>=x)`, `SORT(A:C)`, `UNIQUE(A:A)` and `SUMPRODUCT((A:A=0)*ROW(A:A))` work, cut at the last row with content in the columns read, instead of failing with #NUM! (0270157, 9f3e8a1, 19d6c10).
- **VBA macros closer to Excel.** A battery of 63 everyday macros gives Excel's results (e82bf9c, #143); `Cells(i, j)` loops are 6× faster (b97c4cd); division by zero raises error 11 and `Resume` works in an `On Error GoTo` handler (f90117c, #199, #200); `On Error GoTo 0`, `Resume` to an earlier label, `Address(0, 0)`, `WorksheetFunction.Round` and defined names in `Sum`/`Find` behave as in Excel (6d159de).
- **Regex on long text.** The REGEX functions take a whole cell (32,767 characters), are up to 10× faster on common patterns, and REGEXTEST with case-insensitive matching handles accented and special letters correctly (499671e, 357292c, 420f227, 7d2e722).

## Works like Excel

- Settings ▸ Sheet ▸ *Move selection after Enter*: down, right, up or left (702860e, #196).
- With the sidebar on, the filter, totals and pivot field menus open under the arrow you clicked, and AutoFilter extends to the filled rows right below the data (6afade2, #194).
- Approximate VLOOKUP, HLOOKUP and MATCH return the last of repeated equal values (3aa5655).
- `DATE(24;1;1)` is 1924 (years 0–1899 add 1900) (1c77832); `DAY(2958465.5)` is 31 (d0afd92).
- `SORT` with `-1` sorts descending (it sorted ascending); `ROWS` and `COLUMNS` count a computed array; `FILTER` of a single cell works (0270157, 19d6c10).
- Sort menu: blanks always go last, even descending, and errors have a fixed place; a column mixing numbers, blanks, `""` and FALSE no longer crashes the app (f8dc4cc).
- Percent formats never group thousands (`12345%`), and a macro's `NumberFormat "0"` has no thousands separator (3e49914, 061cb32).

## Your Excel files, kept

- PivotTable timelines go to and come back from `.xlsx` (98f37f6, bbc7413, #145).
- Opening a large `.xlsx` does less work per cell (3.86 → 3.76 s on 1 million rows, every cell identical) (d672a2a).

## More robust

- The window no longer freezes after staying minimized (593a9a7, #197).
- A deterministic formula fuzzer in the engine found 12 formulas that crashed the app, hung it or asked for gigabytes; all fixed (bba7cde).
- Every change in this version went through an independent review that proved each bug with a failing test before it was fixed.

## Download

| System | File |
|---|---|
| Windows 10/11 | `FeatherSheet-windows-x64.exe` |
| Linux (Ubuntu, Debian, Mint…) | `feathersheet-linux-amd64.deb` |
| Linux (any distribution) | `feathersheet-linux-x86_64.tar.gz` |
| macOS | `FeatherSheet-0.5.2-macos-*.dmg` (added by CI) |

Checksums in `SHA256SUMS`.
