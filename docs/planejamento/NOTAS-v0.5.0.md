## Highlights: formulas as in Excel 365

- **Functions spill over ranges.** `=LEN(A2:A10)` or `=ROUND(B2:B10,1)` return one answer per row, as in Excel 365 (4babab7).
- **Named LAMBDA.** Save `=LAMBDA(x,x*15%)` as the name `TAX` and use `=TAX(A2)` in any cell; `=TAX(A2:A9)` spills, and named LAMBDAs show up in the formula bar autocomplete (66891a3, 7944e68).
- **Macro functions in formulas.** `sheet.defineFunction("DOUBLE", …)` or a converted VBA `Function` works in `=DOUBLE(A2)` while macros are enabled (89ccddf).
- **`=FEATHERQUERY("Sales")`** spills the result of a saved FeatherQuery query, header included, and refreshes when the query is saved or on *Update all* (706e772).
- **`A1#` and `@`.** `=SUM(A1#)` uses the whole spilled array; `=@A2:A10` takes the value on the same row. Both round-trip with `.xlsx` as Excel writes them (3c226d8, 73d59c8).
- **Web data works.** `IMPORTDATA`, `IMPORTJSON` and `FETCHTEXT` bring their answer instead of staying at `#CALCULATING!`, fetched off the window thread; a file received from elsewhere fetches nothing until you click *Enable content*, as in Excel. Fixes #187 (c1a5763).

## Faster

- **`[@Column]` over 1 million rows:** `=[@Price]*[@Qty]` down the whole column fills instantly (was 3.4 s), calculates in 1 s (was 6.1 s) and uses 285 MB instead of 924 MB (c8df9d9).
- **Typing in big workbooks:** 60,000 single-cell writes in a sheet with 3,000 formula patterns take 0.77 s, down from 10.3 s (fb8485b, 69c08fc, a6c7cca, 92ad987).
- **Heavy Spreadsheet** (1 million rows, 7 million formulas, everything calculated on open): ready in about 5 s as in v0.4.2, with about 8% less peak memory (774 MB vs 843 MB, median of 3 runs) and identical results.
- Two slowdowns found after v0.4.2 are gone: function names are looked up in a map, and `IFERROR(HLOOKUP(…))` no longer treats its table as a possible array (d2229f6).

## Works like Excel

- **About 80 Excel keyboard shortcuts**, all changeable in *Settings ▸ Shortcuts*: Ctrl+; (date), Ctrl+9/0 (hide), Ctrl+K (link), Ctrl+Shift+! # $ % (formats), Ctrl+[ (precedents)… (49f9760)
- **KeyTips:** press and release Alt and every tab and button gets a letter.
- **Cleaner sidebar:** alignment as icons, font size and zoom as sliders, freeze as buttons; the formula bar sits above the grid and the sheet tabs are back at the bottom.
- **Lock a reference without the keyboard:** `$A$1`, `$A1` and `A$1` are three buttons next to fx.
- **Filters and sorting:** date filters *Before*, *After* and *Between…*, *Is between…* in number filters (eef7807); *Sort by list* also offers your own custom lists (b9b8d71).
- **Numbers stored as text** get Excel's green triangle; right-click converts them (622cd7a).
- **Go To Special** also selects comments, precedents, dependents and the current array (25f000d).
- **Data validation:** *Custom* (a formula decides, e.g. `=COUNTIF($A:$A,A2)=1` blocks repeats) and *Text length* (9fbf1f7, 1e842fc).
- **Printing:** print titles repeat header rows on every page (1766533); black and white (ec4fb22); cell errors as blank, `--` or `#N/A` (70f40dd); `&[Page]`, `&[Pages]`, `&[Date]`, `&[Time]` and `&[Tab]` in header and footer (cc6901f).
- **F12 ▸ Metrics** shows each sheet's cells, formulas and last cell, like Excel's Workbook Statistics (d5f3d4e).
- With a limited grid, scrolling down grows the grid to the bottom of the screen.

## Your Excel files, kept

- Checked against a battery of **956 `.xlsx` files** written by Excel: 954 open, save and reopen with every cell equal (f1f1a5b).
- Now read from and written to `.xlsx` instead of being dropped: AutoFilter on a plain range with its criteria (bcffeae), custom AutoFilters (b182206), chart trendlines including Excel's own (f963df8), chart error bars (bb531db), *A date occurring* and *Top %* conditional formatting (77dfbc8).
- Excel chart sheets open with their chart instead of losing it (4386ed9).
- Text like `"12:00"` or `"00123"` stays text, a picture in a cell stays a picture, and the table total row works in Excel.
- Error literals typed in Portuguese (`#N/D`, `#VALOR!`) are saved in English. Fixes #190 (3c226d8).

## Export

- **Save a sheet as `.parquet`**, with each column's type (integer, decimal, date, boolean, text), ready for Python, pandas and DuckDB (49f9760).

## VBA macros

The VBA → JavaScript converter now handles: line numbers (a325412), `Transpose` (03e5e10), public constants qualified by module name (2a23b4c), `GoSub`/`Return` (9e42f65), sheets passed to procedures (48957be), `Workbooks(1)` and untyped variables holding sheets (4a06741), and types prefixed with `Excel.` or `VBA.` (6798473).

## AI assistants (MCP)

- Ready-made prompts: report, budget, form-based register and dashboard (1a86f90).
- `sheet_ver` renders a range to PNG without the app (6796547).
- `sheet_dividir` splits text to columns (cd7521d); `sheet_tabela_dados` runs a one- or two-variable data table (016af4c); `sheet_cenario` runs scenarios in the app's format (76cf76b).
- Queries can read a table from another `.csv`, `.xlsx` or `.fshz` file (e77db94).
- Live in the app: recent files, a new workbook from a template (340a887), and `sheet_abrir` answers when the file has finished opening (d76809f).

## Safer files

- Ctrl+S no longer overwrites a file someone else saved after you opened it (ff3e473).
- A password-protected `.fshz` is encrypted (AES-256, like `.xlsx`) and asks for the password on open (0550600); password-protected workbooks get an encrypted recovery copy (ff3e473).
- The status bar sum and average use your language's separators; `XLOOKUP` with several return columns spills when typed in English too (ff3e473).

## Download

| System | File |
|---|---|
| Windows 10/11 | `FeatherSheet-windows-x64.exe` |
| Linux (Ubuntu, Debian, Mint…) | `feathersheet-linux-amd64.deb` |
| Linux (any distribution) | `feathersheet-linux-x86_64.tar.gz` |
| macOS | `FeatherSheet-0.5.0-macos-*.dmg` (added by CI) |

Checksums in `SHA256SUMS`.
