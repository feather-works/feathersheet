## Highlights: a complete sidebar and safer files

- **The sidebar does everything the ribbon does.** The Formula panel edits the cell's formula on several lines (f94a54b); the Sheets panel is back, redesigned (48c8cc6), adds a sheet straight into a group (786952e) and deletes a group with its sheets after a warning (1b46fba); contextual tabs (Table Design, PivotTable, Sparkline, Edit Shape) appear as extra icons while one is selected (0e05431); arrows at the top step through the visible sheets (7a87456); and the commands it was missing are there: borders, font and fill color, decimal places, hide and unhide, fill, format painter, AutoSum, link, data validation, column profile (08a0f61). As drawn in #177.
- **Move a sheet to another file**, from the sheet's right-click menu or the Sheets panel: it is copied, then removed here once the destination is saved (6cc968b).
- **Conditional formatting as in Excel:** icon sets, *Stop If True*, data bars with negative values (40137e0), and *Top 10* / *Bottom 10* items (c5c4ae4).
- **Sort by color:** each level of the Sort dialog can use cell color, font color or a custom list (7fd572f).
- **Every installed font** in the Font list and drawn in the grid (48c8cc6); the box filters as you type (1d94ee0) and shows the current size even when it is not in the list (780d6b9).

## Works like Excel

- Ctrl+N (or the title bar icon) opens a blank workbook in another window (d50f9b4).
- The feather in the title bar opens the menu, Alt+Q jumps to *Search commands*, and the sidebar rail shows a name under each icon (8cc3358).
- F4 locks references; the `$A$1`/`$A1`/`A$1` buttons next to fx are gone (891db2c).
- Inserting a row in one sheet of a 3D span leaves `Jan:Mar!B5` as is (a3e0407).
- Structured references read column names with Excel's `'` escape: `Sales[Price'[USD']]` (5a662be).
- Renaming a table refuses names that look like cell addresses (`ABC1`, `R1C1`, `C`), which Excel rejects (467b34f).

## Your Excel files, kept

- `.xlsx` battery: **956 of 956** Excel files open, save and reopen with every cell equal (ff694dc).
- Saving as `.xlsx` refuses sheet names Excel rejects (over 31 characters, `[ ] * ? / \ :`, duplicates) and asks you to rename them, instead of writing a file Excel has to repair (8308f28).
- A formula over 8,192 characters is saved as its value, since Excel drops it as unreadable (a253929).
- Spilled cells keep their format; old array formulas get the metadata Excel expects; no duplicate column entry for column A; characters U+FFFE/U+FFFF are escaped; validation lists over Excel's 255 characters are skipped with a note (270b292).
- A SQLite file with a corrupt header is refused instead of crashing (2aba568).

## Macros

- A macro that deletes rows and then asks a Yes/No question no longer deletes twice, and an error after a deletion restores it; a macro that deletes rows or changes several sheets is undone with a single Ctrl+Z (18a36a5, 86f9de0).
- The macro warning also lists opening an internet address and deleting a sheet; macros can't write over the open file or escape their folder through a link; huge texts and copies are refused (df8147c, 9a3fefa).

## FeatherQuery

- SQL you type only reads: PostgreSQL and MySQL prepare the query first, SQL Server refuses `COMMIT`, `IMPLICIT_TRANSACTIONS` and `EXEC` (5f7c057).
- The database password is no longer kept with the recent sources (5f7c057).
- A large source is read in the background before loading into the sheet or refreshing a saved query; PostgreSQL rows come through a cursor so the row limit applies early (bb7b5b2).

## AI assistants (MCP)

- Inserting and deleting rows or columns live in the app gets a Ctrl+Z (8abae5d); `sheet_macro` restores a deleted row when the macro fails (86f9de0).
- Writes past column XFD are refused (they landed on the next row); `sheet_ver` is capped at 1000×200 (05609a4).

## Download

| System | File |
|---|---|
| Windows 10/11 | `FeatherSheet-windows-x64.exe` |
| Linux (Ubuntu, Debian, Mint…) | `feathersheet-linux-amd64.deb` |
| Linux (any distribution) | `feathersheet-linux-x86_64.tar.gz` |
| macOS | `FeatherSheet-0.5.1-macos-*.dmg` (added by CI) |

Checksums in `SHA256SUMS`.
