## 0.13.0

### Minor Changes

- Browse the Files sidebar with clickable folder paths, distinguish similar filenames, and see which file will open before reading.

### Patch Changes

- The toolbar now shows only icons for Single page, Two pages, and Continuous at every window width. Hover over an icon to see the mode name.

## 0.12.0

### Minor Changes

- In fullscreen, move the pointer to the bottom edge to show the reading controls without moving the page. The toolbar stays visible and the side panels keep their current state.

- Give comics more room with a compact thumbnail strip and a single toolbar. Expand the strip for files and recent books, or use the main menu for all commands. Reading tools start hidden unless you saved them as visible. The bottom bar shows the book title and the page range of a spread. Click once to select the page number. Editing it hides the second number. Press Enter to jump or leave the field to cancel. A line connects the two selected thumbnails. A bookmark icon marks the saved page number. When a bookmark exists, the toolbar button opens a menu instead of replacing it. Turn the page to restore the title after a confirmation. Page information lists both pages of a spread. The zoom button emphasizes the mode, and the slider shows just the percentage. The page buttons and progress slider now follow the reading direction. Hover over either edge to see if you can turn a page there. Preview pages on the slider without losing your place. Release to jump or press Escape to cancel.

## 0.11.0

### Minor Changes

- Resume the most recent comic at its saved page when starting the app without a file or folder. This is on by default and can be turned off in Preferences.

## 0.10.1

### Patch Changes

- Update changenote release automation and preserve validation and retry support for existing release batches.

## 0.10.0

### Minor Changes

- Add a saved File browser preference to keep the scroll anchor, return to the top, or keep the scroll offset after manual sorting.

- Add an opt-in developer mode with native UI feedback and project-local Pi log tools.

- Discover local developer-mode instances from Pi and pair them with explicit approval in the application.

## 0.9.0

### Minor Changes

- Use clickable parent folders in the browser path bar. A second row keeps search and Open visible, with sort direction and Folders first in the sort menu.

### Patch Changes

- Show ordinary Windows drive and UNC paths in Recent tooltips, opening messages, and settings-reset messages. Keep native paths unchanged for file access and saved history.

## 0.8.0

### Minor Changes

- Add notifications for newer stable releases, with one check per application launch, a dismissible reader banner, and a separate Preferences section for the installed version, check status, and manual checks. Help and native app-menu checks open Preferences. Startup checks are enabled by default and can be disabled without disabling manual checks. Network errors do not interrupt reading.
  
  Store the startup preference separately in `release-notifications.json`; book data and the `settings.json` schema are unchanged. Open the fixed GitHub Releases page only at the user's request for manual download and installation. The application never downloads or installs release payloads; the first version with notifications also requires manual installation. Package signing is unchanged, and updater SDK research remains deferred.

### Patch Changes

- Restore readable browser titles and compact controls, explain cover states, and safely load covers from large classic ZIP archives.

## 0.7.0

### Minor Changes

- Add an independent Files sidebar with expandable folders, separate selection and reading, location history, current-book location, loaded-folder search, and a session-only hidden-items view.

### Patch Changes

- Keep folder bookmarks on the same image when subfolder inclusion or page order changes, and report unavailable images without opening another page.

## 0.6.0

### Minor Changes

- Browse a cover grid in the reader canvas with Backspace, stable sorting and search, retained reading state, and bounded background covers.

## 0.5.0

### Minor Changes

- Open Preferences in one independent, nonmodal window while keeping image and playback tools in the reader. Changes apply immediately and save automatically.

## 0.4.1

### Patch Changes

- Restore reader icons and align desktop controls, panels, typography, and page navigation with the desktop design.

## 0.4.0

### Minor Changes

- Add a grouped toolbar with direct Single/Spread/Continuous selection that preserves fit and custom zoom. Add independently resizable side panels with saved widths and visibility, and Image, Reading, and Playback tool tabs. Keep page navigation, reading progress, and page information at the bottom. Move subfolder inclusion to File → Open options for the next open only.
  
  Before downgrading, back up `settings.json`. For builds with language support but without panel layout support, remove only `preferences.panel_layout` from the working copy. For older builds without language support, also remove `preferences.language`. Keep reading data and all other preferences.

## 0.3.0

### Minor Changes

- Add English, Japanese, and Traditional Chinese reader interfaces with an immediately applied, saved language choice in Preferences. Localize menus, controls, accessibility labels, and reader messages without changing comic files or reading data.

### Patch Changes

- Keep single-page and spread scrolling within the page bounds. Fitted pages no longer scroll into empty space, and zoomed pages remain scrollable.

- Retry macOS DMG verification when a newly created image is temporarily unavailable. Limit verification to three attempts, preserve other failures, and keep package integrity checks required.

- Combine fit selection and manual zoom in one toolbar control and popover. Show the current page's effective percentage in every fit mode. Start manual zoom from the displayed scale instead of jumping from 100%, and keep keyboard shortcuts and input focus behavior consistent.

## 0.2.1

### Patch Changes

- Publish Windows x64 installers and Apple Silicon / Intel macOS packages through verified GitHub Releases. Keep the About dialog version in sync with the Cargo package version. Windows installers are unsigned; macOS packages have only an ad-hoc signature and are not notarized.

