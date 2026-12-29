# MangaMeeya Rust

[English](README.md) | [正體中文](README.tw.md) | [日本語](README.ja.md)

An offline comic reader for **Windows and macOS**, rewritten in Rust with [GPUI Kit](https://github.com/longbridge/gpui-kit).
Reading works offline. Optional checks for new versions contact GitHub.
The GPU draws the interface directly. The application does not use Tauri, WebView, TypeScript, or Node.js.

## Features

- Open images, image folders, ZIP/CBZ, and RAR/CBR, with subfolder support and natural sorting.
- English, Japanese, and Traditional Chinese interfaces. Change the language in Preferences; changes apply immediately and save automatically.
- Single-page, two-page spread, and vertical continuous layouts, with right-to-left or left-to-right reading.
- Fit to window, width, or height, original size, and 10%–800% zoom.
- EXIF orientation, 90-degree rotation, brightness, contrast, grayscale, and animated images.
- Split tall images into GPU textures without changing their original dimensions or resolution.
- A virtualized thumbnail strip, file browser, recent files, per-book reading positions, and bookmarks.
- Native open and save dialogs, keyboard controls, mouse wheel, page turns at either edge, and drag and drop across the window.
- Fullscreen, timed slideshows, and saving original images.
- One primary reader window and a separate Preferences window. Subsequent launches send new paths to the existing reader, even when Preferences is active. macOS also supports document-open events from Finder.
- Image and comic file associations in the Windows installer and macOS app bundle.

Source images are not changed. The save operation refuses to overwrite source files in the current book. This protection also covers symbolic links and hard links.
Encrypted RAR files show an error; the application does not request or store passwords.
Each page is limited to 128 MiB of source data and 32 megapixels when decoded. Animations also have limits of 256 frames and 128 MiB of total decoded data.
Rust loads image data directly, without Base64 or WebView IPC transfers.
Images load in the background. Images outside the visible area are released from the CPU cache and GPU atlas. Continuous layouts retain image dimensions to keep the scroll position stable.

## Run

Install [Rust](https://rustup.rs/). `rust-toolchain.toml` pins Rust 1.99.1. `Cargo.lock` pins GPUI Kit and its GPUI snapshot.

### Windows

Requires Windows 10 or 11, a DirectX 11-compatible GPU, and Visual Studio Build Tools with the **Desktop development with C++** workload and Windows SDK.

```powershell
cargo run --locked
cargo run --locked -- "C:\Comics\book.cbz"
```

WebView2 Runtime and Node.js are not required.

### macOS

Supports Apple Silicon and Intel Macs with macOS 12 or later. Building from source requires full Xcode with the Metal compiler, not only Command Line Tools.
If Xcode has not completed its first launch or Metal component installation, complete setup in Xcode first. The commands below do not accept licenses or open installation prompts on your behalf.

```sh
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
xcrun --sdk macosx metal --version
cargo run --locked
cargo run --locked -- /path/to/book.cbz
```

## Controls

| Action | Keys |
| --- | --- |
| Open comic / folder | `Ctrl+O` / `Ctrl+Shift+O` |
| Save original image / close comic | `Ctrl+S` / `Ctrl+W` |
| Browse files / go to parent folder | `Backspace` |
| Open selected file or folder | `Enter`, double-click |
| Refresh the file browser | `F5` |
| Next page / previous page | `Space`, `PageDown` / `PageUp` |
| Turn pages in the reading direction | `←`, `→` |
| Scroll the reading area | `↑`, `↓`, mouse wheel |
| First page / last page | `Home` / `End` |
| Single page / spread, continuous pages, reading direction | `S`, `C`, `D` |
| Fit window / width / height / original size | `F` / `W` / `H` / `1` |
| Zoom in / zoom out / 100% | `+` / `-` / `0` |
| Rotate | `[` / `]` |
| Set bookmark / go to bookmark | `B` / `Shift+B` |
| Slideshow / thumbnails / sidebar | `P` / `T` / `Tab` |
| Fullscreen / exit fullscreen | `F11` / `Escape` |

macOS also supports `Command+O`, `Command+Shift+O`, `Command+S`, `Command+W`, `Command+Q`, `Command+,`, and `Control+Command+F`.
The mouse wheel scrolls without directly turning pages. Hold `Ctrl` while using the wheel to zoom.

In single-page and two-page layouts, hover over the leftmost or rightmost 12% of the reading area. An arrow appears only if you can turn a page in that direction. Click anywhere in that edge area to turn the page.

### Bookmarks

Each book has one bookmark. Click the bookmark button in the toolbar to set it. If a bookmark exists, the button opens a menu. You can jump to the saved page, move the bookmark to the current page, or delete it. Opening the menu does not change the bookmark. The slideshow waits until you close the menu so the update target stays on the displayed page.

Press `B` to set or update the bookmark directly. Press `Shift+B` or select **Bookmarks → Go to bookmark** to return to it. **Bookmarks → Delete bookmark** removes it.

New folder bookmarks track the source image, not only its page number. They keep the same image after **Include subfolders** or natural page order changes. If the image is missing or excluded when you reopen the folder, the reader shows an error and keeps the bookmark. It does not select another image. Restore the image or subfolder setting and reopen the folder to use it again. Renamed or moved images need a new bookmark. Archive bookmarks keep their existing page-number behavior.

Old bookmarks remain readable. They keep numeric behavior until you set them again, because old settings do not identify the source image.

### Files sidebar

The **File** tab shares a compact header with the other tabs and the collapse button. Browsing the tree leaves the central browser, reader, and slideshow unchanged. A **Reading** marker identifies the open book. Its title appears in the status bar, not in a sidebar footer.

- Click an arrow to expand or collapse a folder. Guides connect items across open branches. Click a folder name to browse it. The tree highlights the current folder.
- Click a file once to select it (check mark). The outline shows keyboard focus. Double-click a file or press `Enter` on the focused row to open it.
- The bottom button acts on the **selected file**, not the focused row. **Read 02.zip** opens the archive. **Start at 03.png** opens its folder at that image. The button requires a visible selection. Filtering out the file or collapsing its branch disables it.
  - For a symbolic link, the button shows the link name. The target file determines whether to open an archive or start at an image.
- To read the current folder’s images, choose **More → Read images in this folder** when available. This follows **Include subfolders** and never combines archives.

Click an ancestor in the breadcrumb path, or use **⋯** for omitted folders. Choose **Edit folder path** to type a path (including Windows drive or UNC paths). Press `Enter` to go or `Escape` to cancel. If the path is invalid, correct it and retry without losing your place.

- The tree has one root. **Parent** selects the parent within the tree or changes the root when moving above it. At a filesystem root, Parent is disabled. **Back** restores the previous sidebar location, selection, filter, and scroll position, for up to 32 previous locations.
- **Locate current book** clears the filter, loads and expands the source's ancestors, and focuses its row. For a source outside the tree, its containing folder becomes the root. If hidden items are needed, Locate shows them and reports the change.
- **Filter names** is marked **Loaded only**. It includes loaded entries in collapsed branches but never scans unopened folders. Clear the filter to restore the previous expansion. Navigating to a different folder clears the filter. **Back** restores it.
- Long names keep the extension and the part that distinguishes similar files. Hover for the full path.
- The eye icon shows whether hidden items are visible. Click it to toggle dot-prefixed entries and, on Windows, entries with Hidden or System attributes. This setting and the tree state last only for the session.

In the tree, `↑`/`↓` and `Home`/`End` move focus without changing the selection. `Enter` on a folder browses it. `→` expands a folder or moves to its first child. `←` collapses it or focuses its parent. Branches expanded by the filter stay open until you clear it. In the Files sidebar, outside text fields, `Backspace` and `Alt+↑` go to the parent.

### File browser

Press `Backspace` while reading to replace only the central canvas with a black cover grid. The toolbar and side panels stay in place. The status bar stays visible in the file browser. Select a file, then press `Enter` or double-click it to read. Folders open in the browser; **File → Read this folder** reads the central folder's images. `Escape` closes a popup first, then returns to the current book before it exits fullscreen. Search inputs keep their normal text-editing keys.

The browser keeps the query, sort, selection, and scroll position when you return from reading. Reading retains the page, zoom, filters, and scroll position. Browsing pauses the slideshow and disables reading controls. The **Browser** tools tab controls cover size, file names, and metadata. These browser preferences are not saved between launches.

Under **Preferences → General settings → File browser**, choose **Scroll position after sorting**:

1. **Keep scroll anchor** (default): follow the same top-row item and keep its row offset. This is not necessarily the selected book.
2. **Go to top**: show the first row with no offset.
3. **Keep scroll offset**: keep the distance from the list top, within the valid scroll range.

The choice is saved for the next manual sort, direction change, folder grouping change, or shuffle. Choosing it does not move the current view. Search, refresh, resize, and return from reading keep their existing behavior. Sort, search, and grid display choices remain window-local. Non-default values are saved as `preferences.browser_sort_scroll` (`top` or `offset`); the default `anchor` is omitted. Before downgrading to a build without this field, close the application, back up `settings.json`, and remove only `preferences.browser_sort_scroll` from a working copy. Keep all other preferences and reading data.

Sort by natural or literal name, modified or created time, size, type, known page count, known reading progress, recent-open order, or a fixed random order. Folder grouping is independent of sort direction; unknown values stay last. Counts come only from opened books or visible cover reads. Sorting does not scan all archives. Recent-open order is not a last-read timestamp.

The default grid shows covers and two-line file names; metadata is off. The header puts the current folder, clickable ancestors, result count, search, sorting, and refresh on one row when space permits. Narrow views use two rows to keep controls accessible. Use **…** to jump to a parent not shown in the path bar. Change the direction or **Folders first** in the sort menu. Shuffle appears only with random sorting. Use the top reading button or `Escape` to return to the retained book.

Covers distinguish queued, loading, unsupported, and failed sources. Full names, display paths, and failure reasons remain in tooltips. Only visible and nearby rows request covers; visible items take priority, with at most two actual jobs and a 32 MiB retained-pixel cache. This is not a total process-memory limit. Dense high-DPI grids reduce cover resolution to fit that cache. Folder covers use the first image at the top level. Automatic ZIP/CBZ covers support classic single-volume Stored/Deflated archives, including files larger than 64 MiB. Reads use a bounded footer and index, at most 4096 entries and 2 MiB combined metadata, and at most 64 MiB for the selected compressed member. The existing decoded-image and 128 MiB output limits remain. RAR/CBR, ZIP64, unsupported layouts, and over-limit members show a reason instead of a cover. Manual book opening is unchanged. Press `F5` to retry and discard stale covers and counts. Source comics are never changed.

### Toolbar and panels

The reader has one always-visible toolbar. Open **Main menu** at the top left for the **File**, **View**, **Zoom**, **Navigate**, **Bookmarks**, **Tools**, and **Help** submenus. The native macOS menu bar remains available.

Click a toolbar icon to select **Single page**, **Two pages**, or **Continuous**. Hover over an icon to see the mode name. Selecting the current mode again does not change it.
Mode changes keep the current fit mode or custom zoom. `S` and `C` keep their existing toggle behavior.
Press `F11` to read in fullscreen. The toolbar stays visible and the side panels retain their current state. Move the pointer to the bottom edge, tap it, or move keyboard focus to a bottom control to show the bar over the comic. The pages do not move. The bar stays visible while you edit a page number, drag the slider, or view page information. An error also shows the bar. Press `Esc`, click the comic, or turn the page to hide it. The error is still there when you show the bar again. Exit fullscreen to restore the fixed bottom bar.
The GPUI Kit interface follows the system’s light or dark appearance. It uses ActiveTheme, neutral accents, and Lucide icons.

You can hide each panel independently. Drag the edge of the full sidebar or right panel to resize it. The reader restores both panels’ visibility and preferred widths at startup.

- With a book open, **Thumbnails** defaults to a fixed 80 logical px rail. Hover over a thumbnail for the full file name. A bookmark icon appears next to the page number only on the bookmarked page. A vertical line and a shaded background mark the current thumbnail. In two-page mode, the line connects the two thumbnails.
- Use the expand button at the top of the rail to open the full sidebar (216–320 logical px) with **File**, **Thumbnails** (page number and file name), and **Recent**. Without an open book, the sidebar stays full size.
- Use the collapse button or press `T` to return to the thumbnail rail. `Tab` hides or shows the sidebar. After a restart, **Thumbnails** opens as a rail again when a book is open.
- The right **Reading tools** panel is hidden by default unless saved as visible. It has three tabs:
  - **Browser**: cover size, file-name display and line count, and metadata display.
  - **Image**: brightness, contrast, grayscale, rotation, and **Reset filters**. Reset filters changes only brightness, contrast, and grayscale, not rotation or reading preferences.
  - **Playback**: slideshow playback and a 1–120 second interval.

Changing tool tabs does not reset values or unsubmitted input. The selected tool tab is not saved between launches.
**File → Open options** contains **Include subfolders**, using the existing `recursive_folder` preference.
Changes apply the next time you open a comic; they do not reload the current book.

### Preferences window

Open **Preferences** from the toolbar, **Tools → Preferences**, or the native Preferences entry. On macOS, `Command+,` also opens it.
Only one Preferences window can be open. Repeated requests activate that window.
It is a separate, resizable, nonmodal normal window: you can continue to use the reader while it is open.
The initial size is 560 × 520 logical px, with a 440 × 360 minimum and vertical scrolling. Its size, position, and open state are not saved.
Opening or closing it does not change reader panel visibility, widths, the selected tool tab, or the open book and reading state.

- **Reading**: reading-position memory, reading direction, and Black, Dark gray, or Paper backgrounds. The background applies only to the reading area. Direction changes in either window update both controls; selecting the current direction does not change it.
- **General settings**: language, startup reading, file browser scroll behavior, and corrupt-settings backup/reset.
- **New version notifications**: installed version, check status, **Check for updates on startup**, manual **Check for updates**, and **Open download page** when a newer stable version is available.

Changes save automatically and apply immediately. The scroll policy applies on the next manual sort; choosing it does not move the current view. There are no Save or Apply buttons. Save errors appear in Preferences.
While Preferences has focus, `Escape` or `Ctrl+W` closes only that window; macOS `Command+W` and Windows `Alt+F4` do the same. The book stays open, and the application keeps running.
Reader navigation and zoom shortcuts do not act through Preferences. **File → Close comic** still closes the book, not Preferences.
Closing the reader or choosing **Quit** closes both windows and exits the application. macOS `Command+Q` also quits.

### Resume reading on startup

When you start the app without specifying a file or folder, it opens the most recent comic at its saved page. This is on by default. To start in the browser instead, turn off **Preferences → General settings → Resume reading on startup**. **Remember reading position** must also be on for automatic resume.

A file or folder you open to start the app takes priority. If no page is saved for the most recent comic, the app starts in the browser. If the comic is missing or cannot open, the app shows an error and does not try another comic. **Clear history** cancels a pending automatic resume and stops automatic resume until you open a comic again. It does not cancel an explicit open or delete saved page positions.

Only the off setting is stored as `preferences.resume_on_startup: false`. Before using an older build that does not support this setting, close the app and back up `settings.json`. Remove only `resume_on_startup` from `preferences` in the working copy. Keep reading positions, bookmarks, and other settings.

### New version notifications

**Check for updates on startup** is enabled by default. The application checks once per full application launch, not periodically. Launches that only send paths to the running reader do not repeat the startup check. Turn off the checkbox under **Preferences → New version notifications** to disable automatic checks; manual checks still work.

Use **Check for updates** in Preferences to check manually. **Help → Check for updates** and the native app-menu command open Preferences and start a check. If a newer stable SemVer release is available, Preferences shows **Open download page** and the reader shows a nonmodal banner. You can dismiss the banner for the current check; the next application launch checks again if startup checks are enabled. Network failures do not interrupt reading; check status and errors appear in Preferences.

Checks use only `https://api.github.com/repos/narumiruna/mangameeya-rust/releases/latest`, without credentials. Requests identify the application version in `User-Agent`, validate TLS, have an approximately 10-second total timeout, and limit the JSON response size. Prereleases are not offered.

The application never downloads or installs release payloads. Only when you select **Open download page** does it open the fixed [GitHub Releases page](https://github.com/narumiruna/mangameeya-rust/releases) in your browser. Download and install the release manually. The first version with these notifications also requires manual installation. Package signing is unchanged; updater SDK research remains deferred.

### Developer mode and Pi

Enable **Developer mode** in Preferences. It is off by default and stores its flag
in `developer-mode.json` beside `settings.json`, without changing reader settings.
Logs are memory-only and start when this mode starts; disabling clears them and
closes the local listener. A saved enabled flag starts a fresh, unpaired service
on the next launch.

1. Run Pi from this repository and trust its project-local extension at
   `.pi/extensions/mangameeya-dev/index.ts`. Use `/reload` if Pi was already open.
2. Run `/mangameeya-connect` in the intended Pi session. Pi uses a bounded scan
   to discover local App instances; select one if the scan finds several.
   In the App, check the requested workspace and session, then select **Allow**.
   **Deny** or Escape cancels.
   If discovery is unavailable, use **Copy Pi connection command** in Preferences
   and paste the full command into Pi as the manual fallback.
3. Use **Select element** in Preferences, or the target icon in the reader toolbar
   after pairing. Point to highlight a supported element; click to enter feedback
   without activating it.
4. Review the safe element/context preview. Enter adds a line; Ctrl/Cmd+Enter or
   **Send to Pi** submits. Escape cancels. Text is limited to 8 KiB.
5. Pi receives the request as a literal user message. Busy agents receive a
   follow-up, not an interruption. Pi assesses the request before normal in-scope
   development and checks. Results remain in Pi.

The extension provides `mangameeya_logs` (severity/module/literal-text filters,
bounded cursor pagination) and `mangameeya_status`. Use
`/mangameeya-disconnect` or the Preferences button to disconnect. Reconnecting
requires confirmation before an existing draft can be sent.

Only `127.0.0.1` is supported. Discovery records under
`~/.mangameeya/developer/` contain endpoint metadata, not tokens or feedback.
Discovery pairing requires App approval for the requesting connection and expires
if unanswered after 60 seconds. The displayed workspace and session are supplied
by the requester; allow only the Pi session you intended. The manual fallback
uses a short-lived, single-use capability token and does not need a second approval.
Pi and the App must use the same home directory and local network namespace for
discovery; do not expose the listener to work around WSL/container separation.
Never share the manual connection command. Pairing does not protect against a
hostile process with your OS account. Session changes revoke the Pi connection.

No comic images, file names, full paths, input values, or arbitrary descendant
text enter captured diagnostics or element metadata. Explicit feedback text and
requested diagnostics can reach Pi's configured model provider. Capture is
limited to 5,000 events/8 MiB; responses and transport queues are bounded.
A handoff acknowledgment does not prove later Pi input acceptance, model execution,
or a completed change. Unknown delivery is not retried automatically; check Pi.
Disabling cannot recall a request already handed to Pi.

Coverage includes reader commands, main content regions, browser tiles and controls,
Files rows, and Preferences choices. Dynamic item IDs are anonymous. Region
fallbacks are labeled as regions; unknown occluding popups, framework scrollbar
internals, OS title bars, and native file dialogs are not exact selectable targets.

Verified integration versions: Pi 1.6.0 and Bun 1.3.14. Run
`bun test ./.pi/extensions/mangameeya-dev/` for extension tests. The noninteractive
`smoke.ts` script takes the installed Pi package directory as its final argument
and uses an in-process stub provider, not a paid model. Native API-gate instructions
are in [the production probe](crates/app/examples/support/developer_probe-production/README.md).

### Zoom and page navigation

The **Zoom** button shows the current mode first, followed by the actual percentage in a muted color. Click it to open a popover.
Select fit to window, width, height, or original size; enter a percentage; or adjust with `−` / `+`.

- The percentage refers to the current page. Pages of different sizes in a spread can have different percentages. The control shows `—` until image dimensions are available.
- Manual input, zoom in/out, and `Ctrl`+wheel switch to **Custom zoom**. Zoom in/out and the wheel use the current actual percentage; manual input applies the specified percentage. Manual zoom is limited to 10%–800%; automatic fit modes are not limited to this range.
- After you enter a percentage, press `Enter` to apply it and close the popover. Selecting a fit mode also closes it; `−` / `+` allow repeated adjustments. Press `Escape` or click outside to close it without applying unsubmitted input.

The bottom bar shows the book title on the left. A confirmation replaces the title until you change pages. Previewing a page or canceling a drag keeps the confirmation visible. Page changes do not dismiss errors.
The current page number and total page count appear between the page buttons. When two pages are visible, the reader shows a range, such as `12–13 / 24`. You can edit only the starting page. If only the last page is visible, the reader shows `24 / 24`.
When you read right to left, **Next page** is on the left and **Previous page** is on the right. Drag the progress slider to the left to move forward.
When you read left to right, the buttons switch sides and you drag to the right to move forward.
Changing direction keeps you on the same page.

Hover over the progress slider to preview a page. While you drag, the thumbnail and page number in the preview change, but the comic and your saved position stay on the original page.
Release to jump, or press `Esc` before you release to cancel. When the slider has keyboard focus, use the arrow keys to preview pages and press `Enter` to jump or `Esc` to cancel.

The bottom bar also shows reading progress and page information. Zoom and panel controls are in the toolbar.

Click **Page information** to see the page number, file name, image dimensions, and source file size. A spread lists both pages in reading order, starting with the lower page number. Single-page and continuous modes show only the current page. Hover over a long file name to see it in full.
Missing information shows **Not available**. Page changes update the information; closing or replacing the book closes the popover and clears old data.
Only the percentage appears next to the slider. It uses the starting page number divided by the total, rounded to the nearest percent. For example, `12–13 / 24` shows `50%` with the accessible label “Read 50%”.
Without an open comic, progress shows an empty state and page navigation is disabled.

The first click selects the page number. Click again to place the cursor. If you change the number in a spread, the second page number stays hidden until you confirm or cancel the edit. Press `Enter` to jump. Press `Esc` or leave the field to restore the current page number without jumping.

The slideshow interval applies when you press `Enter` or leave the field.

## Language

Under **Preferences → General settings → Language**, select
**English**, **日本語**, or **正體中文**.
The choice applies immediately and is saved in `settings.json` as `preferences.language`
(`en`, `ja`, or `zh-Hant`). English is the default, including for older settings without this field.
Both windows update immediately. Menus, controls, tooltips, accessibility labels, and reader messages use the selected language.
File names and technical error details are unchanged. Native file dialog controls use the OS language.
GPUI component text uses the matching locale; component strings not supplied by GPUI, including Japanese text-editing menus, fall back to English.

## Local data

Reading preferences, reading positions, recent files, and bookmarks are stored in the user's `settings.json`. Saves use a temporary file and atomic replacement.
Existing settings need no conversion. The default browser scroll behavior adds no JSON field.

- Windows: `%APPDATA%\MangaMeeya\MangaMeeya Rust\config\settings.json`
- macOS: `~/Library/Application Support/org.MangaMeeya.MangaMeeya-Rust/settings.json`

`directories::ProjectDirs` determines the actual path.
New version notifications save the `check_on_startup` boolean separately in `release-notifications.json` in the same config directory. Read or validation errors in this file disable automatic checks and appear under **Preferences → New version notifications**; manual checks remain available. Update checks do not change book data or `settings.json`.

If the settings file is corrupt, the application keeps the original and shows an error.
Under **Preferences → General settings**, select **Back up and reset settings** to save a `settings.json.corrupt-*` backup before resetting.
Local storage from the older WebView version is not read, deleted, or migrated automatically.
The single-instance lock and authenticated loopback endpoint are also in this directory. The endpoint is removed when the application closes.

### Bookmark metadata and downgrade

The `bookmarks` field keeps its existing numeric format. New folder bookmarks also save optional `bookmark_images` metadata. It contains the saved index and the lossless native image path. The field is omitted when empty. Existing settings load without conversion.

Before using an older build, close the application and back up `settings.json`. From a working copy, remove only the top-level `bookmark_images` field if that build does not support it. Keep `bookmarks`, `positions`, `recent`, and all preferences. Numeric bookmarks remain usable, but no longer track image identity. Do not reset settings.

### Panel settings and downgrade

Panel preferences are stored in `preferences.panel_layout`. Widths use integer logical pixels:

| Field | Default | Rule |
| --- | --- | --- |
| `sidebar_width` | `224` | Full sidebar only, limited to 216–320 logical px |
| `inspector_width` | `256` | Limited to 240–360 logical px |
| `inspector_visible` | `false` | Right reading-tools panel visibility |

Left-panel visibility still uses `preferences.sidebar`. No new settings keys are required.
Missing `panel_layout` or child fields in older settings use defaults.
A completed drag saves a width only if the visible width changes.
Narrow windows limit the right panel first, then the left panel, and keep at least 280 logical px for reading.
These limits do not overwrite preferred widths. Enlarging the window restores them.

Older builds reject the new fields. To downgrade:

1. Close the application and back up `settings.json`.
2. For builds with language support but without panel-layout support, remove only `preferences.panel_layout` from a working copy. Keep `preferences.language` and other fields.
3. Only for builds that also predate language support, remove `preferences.language` as well.

Keep recent files, reading positions, bookmarks, and other preferences. Do not reset reading data to downgrade.

## Checks

On macOS, set `DEVELOPER_DIR` as shown above before running these commands.

```sh
cargo fmt --all -- --check
cargo test --workspace --locked --all-features
cargo clippy --workspace --locked --all-targets --all-features -- -D warnings
cargo test --locked -p mangameeya-rust --test rendering
```

To test the library without building GPUI Kit, run `cargo test --locked -p mangameeya-media`.

The regular tests cover archives, sorting, safety limits, export, settings, EXIF, animation, reader state, launch IPC, and GPUI control interactions.
The `rendering` test uses the production `ReaderView` with native keyboard and mouse events. On macOS, it checks pixels with the real Metal renderer and writes images to `target/ui-smoke/`. Screen recording permission is not required.
On Windows, the same test checks interactions with the native text system. It does not claim Metal or offscreen GPU rendering coverage.

## Packaging

### Windows NSIS

Install NSIS in addition to the build tools, then run:

```powershell
pwsh -NoProfile -NonInteractive -File packaging/windows/build.ps1
```

Output: `target/release/bundle/nsis/*-setup.exe`.
Installation writes only to the current user's directory and HKCU. File associations are added to **Open With** without changing existing defaults. Uninstall keeps reading data.

### macOS app, ZIP, and DMG

```sh
DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer \
  bash packaging/macos/build.sh
# Install the target before requesting an Intel build:
rustup target add x86_64-apple-darwin
DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer \
  bash packaging/macos/build.sh x86_64-apple-darwin
```

Output: `target/release/bundle/macos/<target>/`.
Packages include an `.app`, ZIP, and DMG, with ad-hoc signing to verify local integrity. They do not have Developer ID signing or notarization. The account holder must sign and notarize them before public distribution.

## CI and verification scope

`.github/workflows/ci.yml` checks Rust formatting, tests, production UI interactions, and Clippy on Linux x64, Windows x64, macOS arm64, and macOS x86_64.
Linux uses headless layout and the native text system; it does not test GPU rendering or produce a package.
Windows and macOS also build and upload native packages. macOS verifies Metal rendering.
The Windows job also tests silent install/uninstall, all 11 file associations, and preservation of default associations.
Use actual workflow results to determine installation test status for each platform. A local cross-check is not Windows execution or installation verification.
See the [verification record](docs/verification.md) for full results and platform checks that have not yet run.

Releases use [changenote](https://github.com/narumiruna/changenote) and `.github/workflows/release.yml`.
Add a [release note](.changenote/README.md) before merging changes. After the generated Release PR is merged, the workflow verifies the specified commit, creates a GitHub Release, and attaches native packages for all three platforms.
Before enabling this workflow, allow Actions to create PRs. See the [release workflow](packaging/README.md#release-workflow) for operation, retries, and signing limits.

## Structure

- `crates/media/src/book.rs`: images, folders, ZIP/RAR, directory browsing, and safe export.
- `crates/app/src/reader.rs`: reader state, navigation, and layout calculations.
- `crates/media/src/imaging.rs`: bounded decoding, EXIF, animation, and pixel processing.
- `crates/app/src/settings.rs`: user settings, atomic saves, and protection for corrupt data.
- `crates/app/src/i18n.rs`: complete English, Japanese, and Traditional Chinese interface translations with safe parameter substitution.
- `crates/app/src/instance.rs`: single-instance control and authenticated launch forwarding.
- `crates/app/src/ui.rs`, `crates/app/src/ui/tests.rs`: GPUI Kit windows, background loading, texture tiles, and interaction tests.
- `crates/app/tests/`: native rendering tests; `crates/media/tests/`: archive fixtures.
- `packaging/`: native packages; `tests/`: release and updater checks.

## License

This project is licensed under the [GNU Affero General Public License v3.0](LICENSE).
GPUI Kit, GPUI, and Lucide icons keep their respective licenses. Rights to the MangaMeeya name and original application belong to their respective owners.
