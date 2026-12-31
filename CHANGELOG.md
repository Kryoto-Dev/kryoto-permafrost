# Changelog

## [Unreleased]

### Added — Unreleased

- **Hardware calibration.** Permafrost can benchmark a repeatable synthetic workload, save a hardware profile shared by the desktop app and CLI, and use its verified thread recommendation. Run it again from the Benchmark page or with `permafrost benchmark`.
- **Continue an interrupted freeze from the home screen.** The app saves the original job settings and offers a one-click continuation. Completed blocks are checked against the existing output before they are reused.

### Changed — Unreleased

- **Benchmarking does not choose the compression level.** It compares thread counts using a fixed Deep Freeze workload; Frost, Deep Freeze and Absolute Zero remain independent user choices.
- **Freeze and thaw no longer raise the whole process to High priority.** Windows process priority affects the entire app, including its UI; Permafrost leaves the process priority unchanged.
- **The benchmark reports the current limits honestly.** It records CPU and RAM information; GPU acceleration and storage benchmarking are not claimed or used by the current compression pipeline.

### Fixed — Unreleased

- **Archive metadata is bounded and validated before use.** Decompressed metadata sizes, trailer ranges, offsets, overflow and overlapping sections are checked.
- **Extraction rejects unsafe destination paths.** Absolute paths, traversal, alternate-drive syntax, symlink ancestors and Windows reparse-point ancestors are rejected.
- **Resume markers are treated as hints, not proof.** Existing output for a completed block is decoded and compared before the block is trusted, so modified output is repaired on continuation.
- **Codec selection trials use the selected compression effort.** Trial encoders now receive the actual effort and Zstandard level instead of always using fixed quick settings.
- **An interrupted freeze can be continued without repeating preparation.** The saved job retains its source, destination and compression settings; discarding the saved job removes its resume prompt but does not delete partial output.

## [0.2.0] - 2026-12-29

### Added

- **Shut down or hibernate the PC when a freeze finishes.** Choose it while the freeze runs. You get a minute to stop it, and a freeze that fails leaves the PC on. Suggested by bigdaddy12inches.

### Changed

- **A new logo.** Permafrost and the setups it makes wear the new kryo.to logo, in plain black and white. The blue ice is gone from the icons, the banner, the default cover and the setup.
- **Setups are monochrome by default.** Mono is the first accent and the one a setup falls back to; the two blue accents are gone.

### Fixed

- **A freeze stays within the memory you give it.** Data read ahead and the settings tried for each block were not counted, so large games, or the highest memory and threads, could take all of the PC's memory and close the app. The most you can choose now leaves some for the PC, and blocks wait while memory is short. Reported by Survivor Slugcat.K// and [paranoid.K//](https://kryo.to/user/paranoid.kryo.to).
- **Permafrost says so when a freeze was cut off.** If the app was closed in the middle of one, the next start names the game, the stage and the settings. A fault during a freeze shows as an error instead of a bar that stops moving.
- **Permafrost no longer starts more work than the PC has memory for**, and the terminal version follows the same rule. Thanks Survivor Slugcat.K// and paranoid.K//.

## [0.1.0] - 2026-11-05

### Added — 0.1.0

- **Freeze a game folder.** Pick a folder and get one small setup, or a setup with `.kryo` files beside it. Three modes: Frost, Deep Freeze and Absolute Zero.
- **Size and ratio, all the way through.** An estimate before you start, the ratio and projected size while it runs, and a breakdown of where the size went when it finishes.
- **Find on Kryoto.** Fills in a game's title, version, program and cover.
- **A setup of its own.** Your cover art frozen in ASCII ice that melts as the game installs, with its own music and the game's icon.
- **Optional parts.** Languages and bonus content go in their own files, so players can skip the download.
- **Checked twice.** Every byte is compared with the original after a freeze, and the setup checks the data again as it installs.
- **Resume interrupted work.** A freeze or install can pick up from previously completed blocks after an interruption.
- **Uninstaller.** The game shows up in Windows' list of programs, and removing it leaves saves alone.
