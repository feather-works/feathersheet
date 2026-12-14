## Highlights: more databases and safer

- **More databases in FeatherQuery.** *Get data ▸ Database* reads from **MongoDB** (collections in the Navigator, nested fields become `a.b` columns, `find`/`aggregate` commands; 202a16e), **Firebird** (the database behind many Brazilian ERPs, server-enforced read-only transaction, filters folded into `WHERE`; 29ec900) and **ODBC** (Oracle, Access and any installed driver; the driver manager is loaded only when you connect and the password never goes into the saved connection string; fe3fddd). Everything is read only (#70).
- **DBF files.** dBase III/IV, FoxPro, Clipper and DATASUS files open in FeatherQuery with a pure-Rust reader, including long text (memo) columns from the `.dbt`/`.fpt` next to the file (31598e2, 1cc196e, #70).
- **Safer.** A link opened by a macro (`app.openUrl`) asks first, in the same dialog as `app.shell`; SQL saved in a file no longer runs by itself with your stored password; SQL typed in FeatherQuery must start with SELECT or WITH, and dangerous SQL Server and MySQL commands are refused; the AI cursor can no longer allow external links for you (823888f, #202).
- **No freezes.** Ctrl+C and Ctrl+V of 200,000 cells or more run off the window thread: at 500,000 × 8 cells the window used to stop 1.1 s on copy and up to 5.2 s on paste (3212c45). Opening an `.xlsm` converts the VBA during the background load (54619db), and exporting through the AI no longer blocks the window (#204).

## Your work, kept

- Opening the recovery copy adopts it instead of deleting it, and a cut-off index file no longer hides it (823888f, #203).
- Saving through the AI to the open file goes through the same path as Ctrl+S, with the same warnings.
- Renaming a file with unsaved changes asks you to save first.
- Opening another file closes the previous file's FeatherQuery and Scenarios, so a running query cannot land in the wrong file.
- Copying a sheet into an existing `.xlsx` keeps the gridlines and frozen panes of the sheets already there.

## Works like Excel

- INDIRECT pointing at another sheet recalculates when that sheet changes (bb5535b, #205).
- FLOOR and CEILING follow Excel's sign rules; RANDBETWEEN with huge limits returns #NUM! instead of crashing.
- `SUM("x")` gives #VALUE! (text inside cells is still ignored) and `ATAN2(0,0)` gives #DIV/0!.
- Deleting every row of a range leaves a single `#REF!` in the formula.
- Under English, text such as `"1,250.50"` reads the comma as a thousands separator.
- The default cell font is Calibri (Carlito on Linux, same metrics), and the classic menu *Ver* is now *Exibir*, like the ribbon tab (dedbbbe).

## Download

| System | File |
|---|---|
| Windows 10/11 | `FeatherSheet-windows-x64.exe` |
| Linux (Ubuntu, Debian, Mint…) | `feathersheet-linux-amd64.deb` |
| Linux (any distribution) | `feathersheet-linux-x86_64.tar.gz` |
| macOS | `FeatherSheet-0.5.3-macos-*.dmg` (added by CI) |

Checksums in `SHA256SUMS`.
