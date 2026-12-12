RustyPapers 0.35.2 for Windows (x86_64)
=======================================

A minimal single-window tabbed viewer for PDF, Markdown (.md) and
plain-text (.txt) files.

How to run
----------
1. Unzip this archive anywhere (for example your Desktop or
   Documents folder). Keep every file together: rustypapers.exe
   needs the .dll files and the etc\ and share\ folders next to it.
2. Double-click rustypapers.exe, or drag a PDF onto it. You can
   also pass files on the command line:

       rustypapers.exe notes.pdf chapter.md

3. This build is not code-signed, so Windows SmartScreen will
   probably warn the first time you run it ("Windows protected
   your PC"). Click "More info", then "Run anyway". That warning
   appears for unsigned programs in general; it does not mean
   this one was flagged as malware.

A console window opens alongside the app in this build. That is
expected for now: it is where command-line output such as
`rustypapers.exe --pages file.pdf` is printed. Closing the
console window closes RustyPapers too.

Your bookmarks, session and notes are stored in
%APPDATA%\rustypapers\data, not in this folder, so you can
replace this folder with a newer build without losing them.

Known limitations of the Windows build
--------------------------------------
- No single-instance handoff yet: launching RustyPapers again
  opens a second window instead of adding a tab to the first.
- Printing is not available yet (the print button says so).
- OCR needs the external `ocrmypdf` tool installed and on PATH.
- There is no installer yet; this zip is the whole package.
  To uninstall, delete the folder.

Bundled libraries
-----------------
The .dll files are the MSYS2 mingw64 builds of Poppler, Cairo,
GLib and their dependencies. Their license texts are in
share\licenses\. RustyPapers itself is GPL-2.0-or-later.
