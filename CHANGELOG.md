# Changelog

## unreleased

### Added

- **Shut down or hibernate the PC when a freeze finishes.** Choose it while the freeze runs. You get a minute to stop it, and a freeze that fails leaves the PC on. Suggested by bigdaddy12inches.

### Changed

- **Setups are monochrome by default.** Mono is the first accent and the one a setup falls back to; the two blue accents are gone.

### Fixed

- **A freeze stays within the memory you give it.** Data read ahead and the settings tried for each block were not counted, so large games, or the highest memory and threads, could take all of the PC's memory and close the app. The most you can choose now leaves some for the PC, and blocks wait while memory is short. Reported by Survivor Slugcat.K// and [paranoid.K//](https://kryo.to/user/paranoid.kryo.to).
- **Permafrost says so when a freeze was cut off.** If the app was closed in the middle of one, the next start names the game, the stage and the settings. A fault during a freeze shows as an error instead of a bar that stops moving.

## [0.1.0] - 2026-11-05

### Added

- **Freeze a game folder.** Pick a folder and get one small setup, or a setup with `.kryo` files beside it. Three modes: Frost, Deep Freeze and Absolute Zero.
- **Size and ratio, all the way through.** An estimate before you start, the ratio and projected size while it runs, and a breakdown of where the size went when it finishes.
- **Find on Kryoto.** Fills in a game's title, version, program and cover.
- **A setup of its own.** Your cover art frozen in ASCII ice that melts as the game installs, with its own music and the game's icon.
- **Optional parts.** Languages and bonus content go in their own files, so players can skip the download.
- **Checked twice.** Every byte is compared with the original after a freeze, and the setup checks the data again as it installs.
- **Stop and carry on.** A stopped freeze or install picks up from where it left off.
- **Uninstaller.** The game shows up in Windows' list of programs, and removing it leaves saves alone.
