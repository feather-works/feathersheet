# FeatherSheet

[![Discord](https://img.shields.io/badge/Discord-Maragon.Dev-5865F2?logo=discord&logoColor=white)](https://discord.gg/b4Epb4eSSH)

**The spreadsheet of the FeatherWorks suite, written in Rust with a native pelicano interface.**
It opens huge files, calculates in parallel, takes formulas in Portuguese or English,
and runs entirely on your machine: no account, no login, no telemetry (the only network call is the daily update check, which you can turn off).

> **Status:** under active development. Latest release: **[v0.4.2](https://github.com/feather-works/feathersheet/releases/latest)** (2026-11-30).

![FeatherSheet with the Cash flow template and an income/expenses chart, with the mouse tooltip open on June](docs/imagens/planilha-e-grafico.png)

## Download

[![Get it from the Snap Store](https://snapcraft.io/static/images/badges/en/snap-store-black.svg)](https://snapcraft.io/feathersheet)

[![Download for Windows](https://img.shields.io/badge/Windows-download-0078D6?style=for-the-badge&logo=windows11&logoColor=white)](https://github.com/feather-works/feathersheet/releases/latest/download/FeatherSheet-windows-x64.exe)
[![Download for Linux (.deb)](https://img.shields.io/badge/Linux%20.deb-download-E95420?style=for-the-badge&logo=ubuntu&logoColor=white)](https://github.com/feather-works/feathersheet/releases/latest/download/feathersheet-linux-amd64.deb)
[![Download for Linux (.tar.gz)](https://img.shields.io/badge/Linux%20.tar.gz-download-333333?style=for-the-badge&logo=linux&logoColor=white)](https://github.com/feather-works/feathersheet/releases/latest/download/feathersheet-linux-x86_64.tar.gz)
[![Download for macOS](https://img.shields.io/badge/macOS-download-000000?style=for-the-badge&logo=apple&logoColor=white)](https://github.com/feather-works/feathersheet/releases/latest)
[![Download from SourceForge](https://img.shields.io/badge/SourceForge-download-FF6600?style=for-the-badge&logo=sourceforge&logoColor=white)](https://sourceforge.net/projects/feathersheet/)

| System | File | How to install |
|---|---|---|
| **Windows 10/11** | [FeatherSheet-windows-x64.exe](https://github.com/feather-works/feathersheet/releases/latest/download/FeatherSheet-windows-x64.exe) | run the installer (no administrator rights needed) |
| **Linux** (Ubuntu, Debian, Mint…) | [feathersheet-linux-amd64.deb](https://github.com/feather-works/feathersheet/releases/latest/download/feathersheet-linux-amd64.deb) | `sudo apt install ./feathersheet-linux-amd64.deb` |
| **Linux** (Snap Store) | [snapcraft.io/feathersheet](https://snapcraft.io/feathersheet) | `sudo snap install feathersheet` (updates by itself) |
| **Linux** (any distribution) | [feathersheet-linux-x86_64.tar.gz](https://github.com/feather-works/feathersheet/releases/latest/download/feathersheet-linux-x86_64.tar.gz) | extract it and run `./instalar.sh` |
| **macOS** (Apple Silicon) | `FeatherSheet-<version>-macos-apple-silicon.dmg`, on the [releases page](https://github.com/feather-works/feathersheet/releases/latest) | open the `.dmg` and drag it to Applications |
| **Any system** (mirror) | [sourceforge.net/projects/feathersheet](https://sourceforge.net/projects/feathersheet/) | the same files, from SourceForge |

All versions and their checksums (`SHA256SUMS`) are on the
[releases page](https://github.com/feather-works/feathersheet/releases).
To update, download the new file and install over the old one: `apt` and
the Windows installer replace the previous version. FeatherSheet also checks
for a new version on startup (at most once a day, by reading the public
releases list on GitHub; nothing about you or your files is sent) and offers
*Update and restart*. Turn it off in Settings → About.

> Linux: since v0.3.0 the `.deb` and `.tar.gz` run on Ubuntu 22.04 or newer, Debian 12 and
> Mint 21 (glibc 2.35). Versions up to v0.2.9 need Ubuntu 26.04 or newer (glibc 2.43).

---

## What's new

![The "What's new" window for version 0.5.3: more databases in FeatherQuery, DBF files, safer, copy and paste without freezing, math as in Excel and Calibri by default](docs/imagens/novidades-0.5.3.png)

The same window opens by itself the first time after an update (and in the
Help menu, under *What's new*).

### New in v0.5.5

Right results, faster, and the AI shows what it changed.

- **Right results, faster:** SUMIF, COUNTIF, SUMIFS, column totals, running sums and RANK on large tables recalculate in milliseconds (1,000 COUNTIF with a wildcard over 20,000 rows: 1.9 s → 15 ms).
- **Works like Excel:** SUMIF and AVERAGEIF with a shorter sum range follow the size of the criteria range (they silently left rows out); INDEX, CHOOSE, IF, OFFSET and INDIRECT work in place of a range; a LET variable can hold a range; SUMIFS with ranges of different sizes gives #VALUE!.
- **`.xlsx`:** a whole column or row of a sheet whose name has spaces or starts with a number, like `'São Paulo'!A:A`, is saved correctly (it reopened as #NAME?).
- **See what the AI changed (#9):** the grid outlines the cells for a few seconds, the ribbon button it used is highlighted, *Review ▸ Show Changes* lists what it did, and the formula bar follows it.
- **Small windows:** ribbon tabs that do not fit go to the *More* button, and dialog buttons stay in view.
- **Also:** recent files and command search ignore accents, writing cells one by one is 4 times faster, and *Help ▸ Send feedback* opens a draft (nothing is sent by itself).

### New in v0.5.4

Much faster recalculation, and damaged files open.

- **Much faster recalculation:** VLOOKUP, XLOOKUP, MATCH and SUMIFS with `">x"` on large tables recalculate in milliseconds instead of seconds (#142).
- **Slicers on tables:** *Table Design ▸ Insert Slicer* filters a table with one click, with Ctrl+Z; Excel files with table slicers open and save without losing them (#145).
- **Damaged files open:** a cut-off `.xlsx` or `.fshz`, or one with a broken sheet, opens the sheets that came through whole, and Ctrl+S asks for another name.
- **More Excel macros convert:** Evaluate, Find for the last row, `Split(...)(n)`, Subtotal and `Rows(n).Hidden` after AutoFilter (#143).
- **Works like Excel:** SUBTOTAL 1–11 counts rows hidden by hand; a name that does not exist in place of a range gives #NAME?.
- **Closer to `.xlsx`:** borders with a different line on each side, default row height, zoom and hidden headings come back the same.

### New in v0.5.3

More databases and safer.

- **More databases in FeatherQuery:** read from MongoDB (collections, nested fields as columns), Firebird (the database behind many ERPs) and any ODBC driver (Oracle, Access and others), always read only (#70).
- **DBF files:** dBase, FoxPro and DATASUS files open in FeatherQuery, long text (memo) columns included (#70).
- **Safer:** links opened by a macro and SQL saved in a file ask before running; SQL typed in FeatherQuery must start with SELECT or WITH (#202).
- **Your work, kept:** opening the recovery copy no longer deletes it, and renaming a file with changes asks you to save first (#203).
- **No freezes:** copying and pasting hundreds of thousands of cells and opening an `.xlsm` no longer stop the window (#204).
- **Math as in Excel:** INDIRECT across sheets recalculates, and FLOOR, CEILING, RANDBETWEEN, `SUM("x")` and `ATAN2(0,0)` give Excel's results (#205).
- **Calibri by default:** the default cell font is Calibri (Carlito on Linux, same metrics).

### New in v0.5.2

Faster and closer to Excel.

- **Faster recalculation:** on 1 million rows a full recalculation takes half the time and changing one value a quarter, with the same memory (#142).
- **Tables as in Excel:** a table grows as you type next to it, with a button to undo the expansion; the Create table dialog has an editable range and the table name shows in Properties (#195, #198).
- **Whole columns in array math:** `FILTER(A:A;…)`, `SORT(A:C)`, `UNIQUE(A:A)` and `SUMPRODUCT(…*ROW(A:A))` work, up to the last used row.
- **VBA macros closer to Excel:** 63 everyday macros give Excel's results, `Cells` loops are 6× faster, and division by zero, `Resume` and `On Error` behave as in Excel (#143, #199, #200).
- **Regex on long text:** the REGEX functions take a whole cell and are up to 10× faster.
- **Works like Excel:** choose where Enter moves the selection (#196), approximate lookups return the last repeated value, `DATE(24;1;1)` is 1924, blanks sort last.
- **More robust:** no freeze after the window stays minimized (#197), and a formula fuzzer found and fixed 12 formulas that crashed the app or asked for gigabytes.

### New in v0.5.1

A complete sidebar and safer files.

- **The sidebar does everything the ribbon does:** a Formula panel that edits on several lines, a redesigned Sheets panel with groups, contextual tabs as extra icons, arrows that step through the sheets, and the commands it was missing (borders, colors, decimal places, AutoSum, validation…) (#177).
- **Move a sheet to another file** from its right-click menu: copied, then removed here once the destination is saved.
- **Conditional formatting as in Excel:** icon sets, *Stop If True*, data bars with negative values, *Top 10* and *Bottom 10*.
- **Sort by color:** each sort level can use cell color, font color or a custom list.
- **Every installed font** in the Font list, filtering as you type.
- **Works like Excel:** Ctrl+N opens a blank workbook in a new window, Alt+Q jumps to *Search commands*, F4 locks references, and `Jan:Mar!B5` stays put when a row is inserted.
- **Your `.xlsx` files:** 956 of 956 Excel files in the test battery round-trip with every cell equal; sheet names Excel rejects are caught before saving; very long formulas and spilled cells are saved the way Excel reads them.
- **More robust:** a macro that deletes rows no longer deletes twice after a Yes/No question and undoes with one Ctrl+Z; SQL typed in FeatherQuery only reads; the database password is no longer kept with recent sources; large sources load in the background.

### New in v0.5.0

Formulas as in Excel 365.

- **Single-cell functions spill over ranges:** `=LEN(A2:A10)` or `=ROUND(B2:B10,1)` return one answer per row.
- **Named LAMBDA:** save `=LAMBDA(x,x*15%)` as the name `TAX` and use `=TAX(A2)` in any cell; `=TAX(A2:A9)` spills, and it shows up in the formula bar autocomplete.
- **Web data:** `IMPORTDATA`, `IMPORTJSON` and `FETCHTEXT` fetch off the window thread and bring the answer instead of staying at `#CALCULATING!`; a file received from elsewhere waits for *Enable content* (#187).
- **Macro functions in formulas:** `sheet.defineFunction` or a converted VBA `Function` works in `=DOUBLE(A2)` while macros are enabled.
- **`[@Column]` over 1 million rows:** fills instantly, calculates in 1 s, uses a third of the memory.
- **`=FEATHERQUERY("Sales")`** spills the result of a saved FeatherQuery query, with its header, and refreshes with *Update all*.
- **Excel 365 references:** `A1#` uses the whole spilled array (`=SUM(A1#)`), `@` takes the value on the same row (`=@A2:A10`); both round-trip with `.xlsx`.
- **Filters and sorting:** date filters *Before*, *After* and *Between…*, *Is between…* in number filters, and *Sort by list* with your own custom lists.
- **Printing as in Excel:** print titles, black and white, cell errors as blank/`--`/`#N/A`, and `&[Page]`, `&[Pages]`, `&[Date]`, `&[Time]`, `&[Tab]` in header and footer.
- **More from `.xlsx`:** custom and text-length validation, AutoFilter on a plain range, chart trendlines and error bars, Excel chart sheets; text like `"12:00"` stays text; error literals typed in Portuguese are saved in English (#190).
- **Safer files:** Ctrl+S no longer overwrites someone who saved the file after you opened it; a password-protected `.fshz` is encrypted (AES-256) and password-protected workbooks get an encrypted recovery copy.
- **Works like Excel:** about 80 Excel shortcuts you can change in *Settings ▸ Shortcuts*, KeyTips on Alt, a cleaner sidebar and `$A$1`/`$A1`/`A$1` buttons next to fx; save a sheet as `.parquet` with its column types.
- **Smaller things:** numbers stored as text get the green triangle and *Convert to Number*; *Go To Special* selects comments, precedents, dependents and the current array; F12 ▸ Metrics shows each sheet's cells, formulas and last cell.

### New in v0.4.2

- **Tables saved to `.xlsx` as Excel tables:** name, style, banding and filter, so formulas like `Sales[Price]` keep working in Excel. Before, a table left only a filter behind.
- **`=SQL` joins tables** with standard SQL: `FROM Sales s JOIN Customers c ON s.Customer = c.Code`, `LEFT JOIN`, aliases and qualified columns (`s.Price`) (#186).
- **`[@Column]`, this table row, as in Excel:** `=[@Price]*15%` works on every row of a calculated column, even after inserting columns or sorting, and is saved to `.xlsx` the way Excel expects (#185).
- **Data ▸ Group alike** puts rows with the same value together; **Pseudo-merge** shows equal neighbours as one cell while the cells stay separate. During a temporary sort the fill handle waits for *Original order* or *Keep order* (#182).
- **Limited grid your size:** *Settings ▸ Sheet* sets the starting size (A–E × 10 up to A–Z × 50), and deleting columns or rows shrinks it (#164).
- **More robust:** `SEARCH` and SQL `LIKE` no longer hang on many wildcards; the recovery copy comes back when autosave fails (read-only folder, full disk); faster `=SQL` `GROUP BY`; live links over large areas no longer weigh on the window.

### New in v0.4.1

- **Sidebar interface** (*Settings ▸ Appearance ▸ Interface*): formula, sheets and commands in a bar on the left or right, freeing height for data. The formula panel expands into a multi-line editor and shows nested formulas indented (#177).
- **`=SQL()`**: `SELECT … FROM … WHERE … GROUP BY … ORDER BY … LIMIT` over a range, another sheet or a table, inside the workbook with no server. A short form also works: `sum Amount from A1:C100 where Account = 'Cash'` (#183).
- **Several named lists in one dropdown**: the arrow shows the list names, then the items, with Back and search; `=CATEGORY(B8)` tells which list a value came from (#176).
- **Multi-level X axis** on charts: group the axis by more than one column (*Data ▸ X axis ▸ Add level*).
- **Tables as grids**: `Table1.dr`, `Table1.dr.Price`, `Table1.header`/`.last`/`.footer` in formulas; *Freeze header* with a column-type row; columns linked to another table with a jump to the source row (#182).
- **Sort & filter in tabs**, with a **Filter range** tab: down to the last row, N rows before it (to leave a footer out) or a fixed row (#175).
- **Fixed-reference button** beside fx, the F4 for mouse users (`$A$1`, `$A1`, `A$1`) (#178); right-click the fill handle ▸ **Pull to** a typed cell (#181).
- **Sheet groups** in the sidebar (Sales/2026), group by letter, and the list of open workbooks with each one's memory (#179).
- **Several shapes at once**: Ctrl+click to drag, delete or group them together.
- **FeatherQuery with large sources**: CSV, Parquet and database tables read in chunks (database filters become `WHERE` on the server), sorting on disk (20 million rows with 233 MB), Cancel while loading, Power Query-style column filter and context menu; *Data ▸ Refresh All* refreshes every saved query.
- **F1 Help with screenshots** of the program in every *How to use* topic, in the chosen language.
- **Privacy:** "Notify me of new versions" is off by default; without it the app never goes online by itself.
- Also: *Data ▸ Original order* puts rows back where they were before sorting; typing in an open dropdown filters it; a simpler Insert menu (#180).

### New in v0.4.0

- **Macro recorder** (*Macros ▸ Run ▸ Record macro*): what you do becomes a macro, like Excel's recorder. Typing, pasting, formatting, widths and inserting or deleting rows are written as code; with *Relative references* the macro works from whatever cell is active when it runs. The status bar shows "● Recording" with Stop.
- **PivotTable slicers saved to `.xlsx`** (#145): Excel opens them with the same items chosen.
- **Collapsed ribbon like Excel:** the tabs keep their names and places; clicking one opens the ribbon over the sheet (#170).
- **Workbook themes** (*Page Layout ▸ Themes, Colors, Fonts*): change the colors and fonts of everything at once, with one undo; the theme opens from and saves to `.xlsx` (#80).
- **Windows** (*View ▸ Window*): split into four panes, **New window** (the same workbook in a second window, for another monitor), **Arrange all** and **Switch windows** (#83).
- **PivotTable timeline:** filter by years, quarters, months or days; **slicers linked to several PivotTables** (*Report Connections*), with millions of rows; **pivot charts** keep their link when saved to `.xlsx`.
- **Shapes in a group** stretch and rotate as a whole (#79).
- **VBA conversion, tested on 54 public `.xlsm` files:** class modules, `Type`, `Enum`, `#If` conditional compilation, objects returned by the project's own functions (the VBA-JSON pattern), Excel tables (`ListObjects`), `GoTo` to the error handler, and projects written in any Windows code page (Chinese, Turkish…). 87% of the statements convert; the rest is mostly automation of other programs. A **conversion report** lists what did not convert.
- **FeatherQuery:** merge or append straight from a file, and Currency and Percentage types that read values written in any language.
- **Macros back to Excel:** saving as `.xlsm` takes macros edited or created in FeatherSheet back into VBA (edited ones replace only their procedure; new ones become modules). `Workbook_Open` and `Workbook_BeforeSave` run, and "Run on open" modules now run. Saving as `.xlsx`/`.xlsm` warns how many JavaScript macros are left out.
- **Word documents from a template** (`docs.fill`), and VBA mail merge converts to it.
- **Opens `.xlsb`** (Excel binary workbook): values, dates, formulas and defined names.
- **Name Manager:** names with a value or formula, names for one sheet only (Scope column), and choosing the sheet when creating a name.
- **AI integration (MCP):** protect sheets and workbooks (Excel-format password, locked cells), links, tables, pictures, page setup and PDF, zoom and gridlines; every tool honors sheet and workbook protection.
- **Faster:** PivotTable with 1 million rows twice as fast; the heavy sample sheet opens from `.fshz` in 1.5 s (was 2.4 s); deleting visible rows of a large filtered list and Recalculate All run off the window thread.
- Fixed: `.fshz` files from the first versions open again (#168); the marching ants around a copied range move again; the macOS update downloads the right `.dmg` (#167); right-click on a PivotTable field opens its menu (#165).
- More fixes: old `.xlsx` formulas intersect ranges inside `IF`/`YEAR`/`MONTH`/`DAY`/`WEEKDAY` as pre-365 Excel did; copying with a filter pastes formulas and links from their own rows; `INT` of big numbers; `Vendas2024!A1` no longer breaks; a truncated `.xlsb` no longer hangs; inserting that would push cells off the sheet is refused; `NOW()`/`TODAY()` follow daylight saving time on the Mac; names scoped to a deleted sheet leave with it and come back if it is restored; PivotTable requests over live MCP no longer hold the window.

### New in v0.3.5

- **Limited grid** (*View ▸ Limited grid*): the sheet shows only your working area and grows with **+** buttons (#164).
- **Insert several rows or columns at once**, in one undo step (#164).
- **Copy with a filter, as in Excel:** only the visible rows are copied.
- **Older Excel files calculate as in Excel:** implicit intersection for formulas saved before Excel 365, and `@` no longer opens as `#NAME?`.

### New in v0.3.4

- **Split window** (View → Window → Split or Side by side, #83): two panes, one above the other or next to each other, each with its own sheet and scrolling, pictures, shapes, charts and buttons included. Click a pane to work in it.
- **Sheet tab colors** now open from and save to `.xlsx`.
- **Click to copy** a sum, average or count in the status bar, like Excel.
- **Sorting a million rows is ~80× faster** when cells have their own format (dates, currency): 27 s → 0.3 s to move the rows.
- **Charts from separate columns:** select column A, hold Ctrl and select column D, and the chart uses A as categories and D as the series, like Excel.
- **Unnamed chart series are called Series1, Series2…** in chart order, like Excel and LibreOffice (they were named by column position, "Series 3").
- **Fixed: a named range with a Portuguese function name** (like `Taxa`) was saved to `.xlsx` as the function (`RATE`), breaking the formula in Excel.
- **Fixed: chains across sheets now update when you edit** (a value on Sheet1 → Sheet2 → back to Sheet1 kept the old result until the file was reopened).
- **Workbooks with many linked sheets calculate ~3× faster.**
- **Sheets named like a cell** (`S1`, `ABA1`) referenced without quotes, as some programs write them, now calculate instead of showing #NAME?.
- **Smaller `.xlsx` files:** saved workbooks are about 40% smaller (a million-row sheet went from 71 MB to 44 MB).
- **Normal distribution exact to Excel:** NORM.DIST, NORM.S.DIST, NORM.INV and the old NORMDIST/NORMINV were off from the 7th digit (a rough erf); and NORM.S.DIST from an `.xlsx` no longer reopens as the one-argument NORMSDIST.
- **Fill handle like Excel:** the pointer turns into a thin cross over the handle, and dragging the handle of an empty cell clears the cells it covers (one Ctrl+Z).
- **Alt text on images:** Format image panel (or right-click an imported image → Alt text…) to describe it for screen readers; it is saved in the `.xlsx` (`descr`) and read back from Excel files.
- **Inspect document** (☰ Menu ▸ Info): before sending a workbook, see what goes along without being visible (comments, your name, hidden sheets, rows and columns, header and footer text, hidden shapes, names, links to other files, macros) and remove comments and personal data.
- **Advanced Filter** (Data ▸ Advanced): AND/OR criteria range on the sheet, filter in place or copy the result, unique records only.
- **Paste link, comments and validation** (Paste ▾ or Paste special): paste formulas that point to the copied cells, or only their comments or data validation, like Excel.
- **View → Zeros:** leave cells with a zero value blank on one sheet, like Excel; the setting opens from and saves to `.xlsx`.
- **Shrink to fit, vertical text, superscript and subscript** from Format Cells now open from and save to `.xlsx` (Excel's vertical text used to come in rotated); Excel's Center Across Selection, Fill, Justify and Distributed alignments are no longer lost when you open and save an `.xlsx`.
- **Group shapes** (Page Layout → Arrange → Group, #79): Shift+click to select several shapes, Group to move them together, Ungroup to release them. Groups in an Excel `.xlsx` open grouped.

### New in v0.3.3

- **FeatherQuery on databases:** read tables from SQLite, PostgreSQL, MySQL/MariaDB and SQL Server; the connection opens in its own window. Also: rename queries, organize them in folders, name and describe steps, and open Excel web queries (`.iqy`).
- **A complete Review tab:** Spelling (F7), Show Changes and Allow Edit Ranges on a protected sheet.
- **Arrange and Selection Pane** in Page Layout: bring forward, align and rotate objects; the pane lists, hides and reorders them.
- **Autocomplete in macros:** typing `sheet.` opens the list of methods with how to use each one and an example.
- **Micro mode:** with the ribbon collapsed, the menus and command search move to the title bar (*View ▸ Window*).
- **Formulas closer to Excel:** an empty cell counts as 0, wildcards and criterion 0 in `COUNTIF`/`SUMIF`, `INDEX` with row 0, `TEXT` with sections, `XLOOKUP` returning whole rows, whole-column references (`B:B`) shift when copied.
- **Files:** waterfall and histogram charts are saved in the `.xlsx` the way Excel saves them; Ctrl+S on an `.xlsx` keeps column formats, frozen panes and gridlines.
- The macOS installer is back (Intel and Apple Silicon).

### New in v0.3.2

- **Opens on old graphics cards:** on a card with no usable Vulkan or OpenGL (Intel HD 4000 / Ivy Bridge) the app no longer closes at startup; the window is drawn by the processor. If the card fails while the app is open, the windows switch to the processor too.
- **Iterative calculation:** a formula that depends on itself repeats the calculation instead of showing `#CIRCULAR!` (*Settings ▸ Sheet*).
- **Thousands separator like in Excel:** `1,234` typed or pasted in English and `1.234` in Portuguese or Spanish are one thousand two hundred thirty-four. Pasted data and CSV files in American (`1,234.50`) or Brazilian (`1.234,50`) format are read column by column, in any app language.
- **Everything in the app's language:** error messages, error codes (`#VALOR!`, `#¡VALOR!`, `#VALEUR!`), `TRUE`/`FALSE`, month and weekday names, PivotTable and Subtotal labels, charts and filter lists.
- **Feather Sans**, the new interface typeface.
- **Fixes:** the formula bar shows the number with the language's decimal separator; `15.5%` typed is 15.5%, not 155%.

### New in v0.3.1

- **Password-protected Excel files:** open an encrypted `.xlsx` (Excel or LibreOffice) and save it encrypted with *Review ▸ Encrypt with password* (AES-256, like Excel).
- **A fuller PivotTable:** group items by hand, calculated items, subtotals at the top or bottom, one sheet per filter item, collapse and expand by level, defer update, the same field in Filters and in Rows or Columns, a source in another sheet or table.
- **Consolidate and 3D references:** *Data ▸ Consolidate* joins ranges from several sheets; `=SUM(Jan:Dec!B5)` reads the same cell across sheets and follows a renamed sheet.
- **French interface** (the fourth language), a catalog of world currencies in the cell format and Indian-style number grouping.
- **FeatherQuery:** the query editor (the Power Query equivalent) is now called FeatherQuery everywhere.
- **Everyday touches:** your own lists for the fill handle (S, M, L, XL), *Zoom to Selection*, copy a sheet to another file, the ribbon collapses groups that don't fit, the 1904 date system when opening `.xlsx`.
- **Lighter:** a formula dragged to row 100 million takes 43 KB per column instead of 403 MB; a formula over the whole sheet fits in 714 MB.
- **Fixes:** a code like `01 310` no longer becomes a number in Portuguese; a workbook with a password is not saved as `.fshz` without warning; updating on Windows no longer opens a PowerShell window.

### New in v0.3.0

- **Power Query in FeatherQuery:** paste Excel's M code and the steps appear; *Copy as Power Query* takes them back to Excel. Queries that Excel saved inside an `.xlsx` open too. FeatherQuery also gained the missing Power Query steps (replace, fill, format text, remove rows, transpose, split by position, custom column with a formula, group with several aggregations), undo on steps, duplicate/reference and combining a folder.
- **A smarter PivotTable:** Recommended PivotTables suggest ready summaries with one click; distinct count, median and quartiles; date fields show as dates.
- **Gantt with today's date:** a today line and tasks colored as done, in progress or upcoming, worked out from today's date.
- **Page setup and properties in the file:** margins, paper, print area, titles and header/footer are saved and read from Excel's `.xlsx`; title, subject, author, company, keywords and comments in Menu → Info.
- **Excel habits:** Ctrl+Z undoes inserting and deleting rows and columns; AutoComplete in the column; Ctrl while dragging the fill handle counts; a centered cell edits centered.
- **Faster and lighter:** saving to `.xlsx` up to 3× faster; saving a large workbook uses ~470 MB less memory; IFS formulas with a blank or zero criterion no longer scan the column for each cell.
- **Excel macros:** SpecialCells, AutoFilter with two conditions, Advanced Filter, InputBox with a text box, CopyPicture; a faulty macro no longer closes the app.

### New in v0.2.9

- **Sparklines:** Insert → Sparklines draws a line, column or win/loss chart inside the cell, with a Sparkline tab to change type, markers and colors. They are read from and saved to `.xlsx`.
- **Exact undo:** Ctrl+Z brings back the full number (not the rounded formatted text) and text that looks like a number or formula ("00123", "=abc").
- **Help as Markdown:** the F1 help can be exported to a `.md` file.
- **Table totals with filters fixed:** totals and SUBTOTAL count only the visible rows again when a filter changes.
- **More faithful files:** text with leading/trailing spaces and formatted numbers survive `.fshz` and `.xlsx`; dates, times and percentages from `.xlsx` keep their exact value.
- **Safer:** event macros from imported VBA start blocked; the updater works in a private folder; huge or deeply nested XML in an `.xlsx` is refused instead of freezing; interrupted saves leave no partial file; saving to `.xlsx` reports cells cut at Excel's 32,767-character limit.

### New in v0.2.8

- **Excel form controls work:** spin buttons, check boxes, option buttons, list and combo boxes, scroll bars, labels, group boxes and buttons from `.xlsx`/`.xlsm` files. Click them and the linked cell changes; drag the scroll bar's box.
- **Format Control…** on the control's right-click menu, with the same tabs as Excel (Font, Alignment, Colors and Lines, Size, Protection, Properties, Alt Text, Control). Everything is saved back to the file.
- **Create new controls** from the **Macros** tab (Controls group).
- **Long text spills over the empty cells next to it**, as in Excel.
- **F12 lists what an `.xlsx` contains that was not converted** (ActiveX, slicers, chart sheets…); Ctrl+S on such a file asks where to save, so those parts are not removed from the original.
- **Safer saving:** more than 1,048,576 rows in `.xlsx` shows an error instead of losing rows; a semicolon CSV keeps its separator and decimal comma.
- **Closer to Excel:** `=(0.1+0.2)=0.3` is TRUE, blank arguments count as 0 (`MIN(,5)`), COUNTA counts empty text.
- **Faster:** VLOOKUP and MATCH on whole columns, PERCENTILE/MEDIAN/LARGE/SMALL and COUNTIF with a growing range.

### New in v0.2.7

- **Save as `.xlsm` keeping the original VBA project**; `.xlsx` and `.xlsm` open as the working file (Ctrl+S saves to them).
- **Excel form controls** are read from `.xlsx` and written back when saving.
- **Lighter on Windows without GPU painting**, and a Windows installer for all users.

### New in v0.2.6

- **Big `.fshz` files open without a memory spike:** number and text columns are compacted block by block while the file is read. 4 million rows × 131 columns: peak 2.2 GB → 1.1 GB, open 12.7 s → 7.5 s.
- **Formulas on screen are always calculated:** cells no longer stay as "…" with a filter on or with the view scrolled far to the right (#140).
- **Heavy `.xlsx` with external links opens in 4.4 s** (was 37.8 s) and the window no longer freezes while scrolling or resizing columns; selecting columns by their letters no longer lags.
- **VBA macros, closer to Excel:** `ByRef` parameters return the new value to the caller; `MsgBox` with every button set (Abort/Retry/Ignore, Yes/No/Cancel…), icons and default button; `Range.AutoFilter` with criteria, `ShowAllData` and `AutoFilterMode = False` on the sheet's real AutoFilter; shapes and buttons with `.Visible`, `.OnAction`, `.Left`/`.Top`/`.Width`/`.Height`; `CreateObject("WScript.Shell").Run` (asks before running); `Collection` and `Scripting.Dictionary` (`Add`, `Item`, `Count`, `Exists`, `Keys`, `Remove`, `For Each`); `Range.Find`/`FindNext`; `Rnd`/`Randomize` giving the same sequence as Excel; `CallByName`.
- **Macro that runs when you click a cell:** the *On selecting cells* event (VBA `Worksheet_SelectionChange`) gets the selected address, like Excel's `Target`.
- **New macro API:** `sheet.autoFilter`, `sheet.showAllData`, `sheet.autoFilterOff`, `shape.visible`/`onAction`/`move`, `range.getFormat()` and `app.choose` (a question with up to three buttons).
- **FeatherQuery with no size limit**, with a ▾ menu on each column, multi-column selection (Ctrl/Shift), steps editable through the ⚙ gear and *Split column* into columns, like Power Query.
- **FeatherQuery script:** each query is a short editable script: `let fonte = lerCsv("sales.csv");` and then one line per step, such as `fonte.renomearColuna("DT", "date");`, with columns referenced by name.
- **Power Query in both directions:** paste the M from Excel's Advanced Editor into the FeatherQuery Advanced editor and its steps become FeatherQuery steps (what has no equivalent stays as a comment); *Copy as Power Query* writes the M back for Excel; *Get data ▸ Power Query queries in this file* opens the queries Excel saved inside an .xlsx.
- **Data › Get & Transform Data:** from Text/CSV, from the Web, from Table/Range, recent sources and existing connections.
- **CSV in any encoding:** UTF-8, UTF-16 (Excel's "Unicode Text") and Windows-1252 ("ANSI", common in government data); dates and times come in already formatted; saving writes UTF-8 with a BOM, which Excel reads without mangling accents.
- **Page Layout:** *Scale to Fit* (width and height in pages) and cell size.
- **Review:** *Protect Workbook*, with a password in the same format as Excel.

## What it does

| Area | Highlights |
|---|---|
| **Formulas** | all 520 Excel functions, with Portuguese or English names following the interface language; step-by-step formula evaluation; dynamic arrays, `LAMBDA`, volatile functions |
| **Big files** | up to 100 million rows; opens `.parquet` and large `.csv`; parallel calculation with selective invalidation; instant sum and count in the status bar; pasting a value into all 100 million rows of a column in 0.3 s; a formula over a whole 13.7-million-row column in milliseconds; pivot tables computed in the background, without freezing the window |
| **Excel** | opens and saves `.xlsx` with theme colors, shapes, images, gradients, charts in the right place, pivot tables and links to other files; opens `.xlsm`, converts the VBA macros to JavaScript and runs them, with buttons, shapes and UserForms |
| **Charts** | 25 types (combo, waterfall, radar, Gantt, heat map…), mouse tooltip and clickable legend; sparklines (line, column, win/loss) inside the cell; charts editable through the *Format chart* panel (themes, per-point color, axes, labels), using the shared [`feather-charts`](https://github.com/feather-works/feather-charts) engine |
| **Data** | FeatherQuery (the Power Query equivalent: get data from a file, the Web or a table and transform it in editable steps), tables, pivot tables (show values as, pivot charts, slicers, drill-down on double click), conditional formatting, data validation, group/subtotal, sheet protection, Text to columns |
| **Links** | references to another file (`=[Sales.fshz]Data!A1`) that stay live while both are open; point to a cell by clicking in the other window |
| **Macros** | Alt+F11 editor with JavaScript macros (local [Falcão](https://github.com/feather-works/falcao) engine) stored inside the file itself; forms like VBA UserForms |
| **Local AI** | MCP server (`feathersheet --mcp`) so an AI can read, write, sort, filter and check spreadsheets over stdio; turned on and off in Settings |
| **Drawing** | pen with pressure (graphics tablet) over the sheet |

### Charts

![Four FeatherSheet charts: a combo chart (sales columns with target and industry-average lines), a radar comparing two products, a waterfall of revenue and costs down to the total, and a heat map by day and hour](docs/imagens/galeria-graficos.png)

| | |
|---|---|
| ![Format chart panel with the analytical elements: linear trend with equation and R², average line](docs/imagens/formatar-grafico.png) | ![Chart with the Expenses series turned off from the legend, the item hatched and the tooltip showing the percentage](docs/imagens/legenda-clicavel.png) |
| **Format chart:** trendlines (linear, exponential, logarithmic, polynomial, power, moving average) with equation and R², error bars and max, min and average lines | **Clickable legend and mouse tooltip:** click an item to hide the series (it becomes hatched); the tooltip shows category, series, value and percentage, and can be customized |

## Performance: the Heavy Spreadsheet

Every number in this section is for **one specific file**: `Planilha_Pesada.xlsx`,
generated by [`scripts/gerar_xlsx_pesado.py`](scripts/gerar_xlsx_pesado.py), which is
in this repository. It looks like a large sales spreadsheet. Anyone can generate the
same file and repeat the test (Python 3, no external libraries; the optional second
argument is the number of rows):

```sh
python3 scripts/gerar_xlsx_pesado.py Planilha_Pesada.xlsx 1000000
```

What the file contains:

| Sheet | Contents | Formulas |
|---|---|---|
| **Data** | 1,000,000 rows × 13 columns: date, region, product, quantity, price and 7 computed columns (multiplication, nested `IF`, `MONTH`, `XLOOKUP` on a product table and a chain where each row adds the previous one) | 7,000,000 |
| **Products** | 200 products with `SUMIFS`, `COUNTIFS` and average ticket over the million rows | 600 |
| **Summary** | net amount and orders by region and month (`SUMIFS`/`COUNTIFS` over 1 million rows), `SUMPRODUCT`, `AVERAGEIFS` | 207 |
| **Total** | **13 million cells** | **7,000,807** |

The file carries no stored results (`fullCalcOnLoad`): everything is
calculated on open.

| `Planilha_Pesada.xlsx`, AMD Ryzen 7 5700G, 16 threads, 32 GB | v0.0.4 | v0.0.5 | v0.1.0 | v0.2.0 | v0.2.1 | v0.4.0 | v0.5.0 |
|---|---|---|---|---|---|---|---|
| Read the `.xlsx` | 27.8 s | 7.4 s | 5.8 s | 5.2 s | 3.7 s | **3.4 s** | 3.8 s |
| Calculate the 7 million formulas | 6.3 s | 2.4 s | 2.4 s | 2.3 s | 1.9 s | **1.5 s** | **1.5 s** |
| Until the sheet is ready | ~34 s | 9.7 s | 8.2 s | 7.4 s | 5.7 s | **4.9 s** | 5.3 s |
| RAM once ready | | | | 362 MB | 336 MB | **312 MB** | |

The v0.5.0 column is the same bench on 04/12/2026, run alternately with v0.4.2 on that day: v0.4.2 took 5.2 s (peak 843 MB), v0.5.0 5.3 s (peak 774 MB), same results; the gap to the v0.4.0 column is the machine on that day, not the code.
The v0.4.0 column is the `medir_abrir_calcular` bench (median of 3 runs, peak 0.82 GB);
in the app the same file is ready in about 5 s and holds 312 MB once ready.
The v0.0.4 and v0.2.1 columns come from the app console (F12; v0.2.1 in a build
without link-time optimization, so the released app is, if anything, a bit faster);
the others from the `medir_abrir_calcular` bench (the same open-and-calculate code,
without the window; median of 3 runs). v0.2.1 reads the rows of the `.xlsx` with its
own reader instead of a generic XML parser, unpacks the XML on a separate thread and
splits the cores by sheet size. In v0.1.0 a formula repeated row by row
(`E2*F2`, `E3*F3`…) is translated from Excel only once; on a 2-core
computer, reading this `.xlsx` dropped from 33.7 s to 8.4 s.

**The same file saved as `.fshz`**, FeatherSheet's own format:

| Same machine and bench | v0.2.0 `.xlsx` | v0.2.0 `.fshz` | v0.4.0 `.xlsx` | v0.4.0 `.fshz` |
|---|---|---|---|---|
| File size | 93.6 MB | 29.8 MB | 93.6 MB | **31.3 MB** |
| Read the file | 5.2 s | 0.4 s | 3.4 s | **1.1 s** |
| Calculate on open | 2.3 s (7,000,807 formulas) | 0.5 s (807 formulas) | 1.5 s (7,000,807 formulas) | **0.4 s** (807 formulas) |
| Until the sheet is ready | 7.4 s | 0.9 s ¹ | 4.9 s | **1.5 s** |
| Peak RAM (bench) | 0.78 GB | 0.42 GB | 0.82 GB | **0.49 GB** |

¹ Since v0.2.9 the `.fshz` also stores the text a cell shows whenever the number
alone might not give it back: `"TOTAL "` with its trailing space, `16,9%` that came
from the `.xlsx` as text, `007`. Before that, saving as `.fshz` could silently lose
those details (#138). The guarantee made loading this file slower, from about 1 s
to about 2 s here: the million dates keep their text (`06/05/2026`, what the
formula bar shows) and, until v0.3.5, the million prices did too (`157.99`, the
number itself). v0.4.0 no longer stores text that is just the number.
All 13 million cells of the `.fshz` match the `.xlsx`.

The `.fshz` stores the columns already split by type, along with the formula
results: on open, only the 807 summaries over the million rows (`SUMIFS`,
`COUNTIFS`) are recalculated. The `.xlsx` in this test carries no results at
all, so everything is calculated again.

**Compared with other programs** (same `Planilha_Pesada.xlsx`; FeatherSheet from v0.4.0):

| | FeatherSheet (`.fshz`) | FeatherSheet (`.xlsx`) | Microsoft Excel ² | LibreOffice Calc 26.2 | OnlyOffice 9.4 | WPS Office 12.1 |
|---|---|---|---|---|---|---|
| Machine | Ryzen 7 5700G, 32 GB | Ryzen 7 5700G, 32 GB | Core Ultra 7 155H, 64 GB (laptop) | Ryzen 7 5700G | Ryzen 7 5700G | Ryzen 7 5700G |
| Ready to use | **1.5 s** | **~5 s** | 1 min 36.8 s | ~3 min 40 s | did not open in 10 min | hung: shows the sheet in ~50 s, but it can't be used and doesn't calculate |
| Peak RAM | 0.49 GB ⁴ | ~0.54 GB | 4.5 GB | 3.5 GB | 5.1 GB ¹ | 2.5 GB |
| RAM once ready | **257 MB** | **312 MB** | 4.5 GB ³ | 3.5 GB | | |

¹ Built on Chromium, with several processes; adding up each one's RAM counts
the memory they share twice, so the real peak is somewhat lower.
² Timed by hand on another machine: it loaded in 1 min 24.9 s and finished
calculating the formulas at 1 min 36.8 s. A reference, not an exact
measurement.
³ Assumed equal to the peak (not measured once ready).
⁴ From the `medir_abrir_calcular` bench (the `.fshz` time too; the `.xlsx` column is the app).

FeatherSheet's times are those shown in the app's status bar; LibreOffice's
was read off the screen; the other programs' RAM is the sum of all their
processes. One measurement per program, not repeated.

**Pivot table and paste on the Data sheet** (1 million rows, v0.1.0,
times from the F12 console):

| Operation | Time |
|---|---|
| Create the pivot table (starts empty, like in Excel) | instant |
| Change a field (1 field in Rows + 1 in Values) | 130–205 ms |
| Change a field (2 fields in Rows + 1 in Values)¹ | ~350 ms |
| Double-click a value with 124 thousand source rows (drill-down) | 353 ms |
| Paste a value into A2:A100000000 (undo: 0.07 s) | 0.33 s |

¹ From the `medir_etapas_da_troca` bench (the same code, without the window); the other rows from F12.

For comparison, **Microsoft Excel** opening the same file on a laptop with an
Intel Core Ultra 7 155H and 64 GB took **1 min 24.9 s** to load and finished
calculating the formulas at **1 min 36.8 s** (timed by hand). The machines
are different, so the comparison is a reference, not an exact measurement.

The generator command is at the top of this section.

## Excel parity

| What is compared | Score | Details |
|---|---|---|
| **Features** (ribbon commands, button by button) | **251 / 290** (86.6%) | [`PARIDADE-EXCEL.md`](docs/planejamento/PARIDADE-EXCEL.md) · [overall assessment](docs/planejamento/PARIDADE-AVALIACAO.md) |
| **Worksheet functions** | **520 / 520** | [function catalog](docs/funcionalidades/FUNCOES.md) · [known limits](docs/planejamento/FUNCOES-FALTANTES.md) |
| **VBA functions** (VBA → JavaScript converter) | **116** covered and **1** partial (`CDec`), out of **117** that apply (141 listed; 24 are files, registry or printer) | [`PARIDADE-VBA-FUNCOES.md`](docs/planejamento/PARIDADE-VBA-FUNCOES.md) |

The scores measure breadth (the command or function exists and works), not
visual fidelity; each document explains its criteria. The linked documents
are in Portuguese.

## The `.fshz` format

The native file is a compressed container with **embedded Git history**
(built with [`gix`](https://github.com/Byron/gitoxide), pure Rust): each save
can become a browsable version, with no server at all.

## Structure

| Crate | Role |
|---|---|
| [`feathersheet-core`](crates/feathersheet-core) | the engine: references, values, formulas and recalculation |
| [`feathersheet-io`](crates/feathersheet-io) | `.fshz`, `.xlsx`, `.xlsm`, `.csv` and `.parquet` |
| [`feathersheet`](crates/feathersheet) | the application: the native interface (pelicano) |
| [`feathersheet-macros`](crates/feathersheet-macros) | JavaScript macros on the Falcão engine |
| [`feathersheet-vba`](crates/feathersheet-vba) | VBA to JavaScript macro converter |
| [`feathersheet-mcp`](crates/feathersheet-mcp) | MCP server for local AI |

Shared suite libraries used here:
[`feather-io`](https://github.com/feather-works/feather-io) (files, tables, images and macros),
[`feather-ui`](https://github.com/feather-works/feather-ui) (theme, icons and components),
[`feather-charts`](https://github.com/feather-works/feather-charts) (charts),
[`feather-draw`](https://github.com/feather-works/feather-draw) (vector drawing, SVG and PDF) and
[`feather-shapes`](https://github.com/feather-works/feather-shapes) (shapes and icons).

## Building

The suite libraries come from GitHub by tag, through Cargo itself: just
clone this repository.

```sh
git clone https://github.com/feather-works/feathersheet
cd feathersheet/crates/feathersheet
cargo run --release
```

On Linux, the window needs the system libraries (`libxkbcommon`,
`libwayland` or `libx11`, `libfontconfig`). Commands, tests and pending
interface work are in [Interface Pelicano](docs/INTERFACE-PELICANO.md).

## Privacy

Everything runs locally. No spreadsheet content leaves the machine; there is
no account, login, telemetry or server. Connectors that fetch outside data
only act on explicit request, and one way only.

*Settings ▸ About ▸ Send feedback…* (or the Help menu) only opens a draft (email or GitHub issue) with what you typed, the app version and
the system; you review it and send it yourself. It asks by itself once, on the tenth opening.

## Documentation

- [Roadmap to 1.0](ROADMAP.md) — what is left to be 100% functional
- [Documentation index](docs/README.md)
- [Task log](docs/REGISTRO-DE-TAREFAS.md) — history of deliveries up to the repository split

## License

[GPL-3.0](LICENSE).
