# Changelog

All notable changes to this project are documented in this file.

The format follows Keep a Changelog and the project uses Semantic Versioning.
## [0.1.11] - 2026-12-10

### Changed

- allow pushing only on explicit request
- describe updater feed behavior


### Fixed

- handle unpublished update feeds


## [0.1.10] - 2026-12-10

### Added

- save and restore the protocol handler
- check release tags against their commits


### Changed

- cover recorded links and log redaction
- document a sandbox test for the handler
- v0.1.10


### Fixed

- start the client on its home experience


## [0.1.9] - 2026-12-10

### Changed

- cover the switch knob's on-accent token
- add a dev fixture that release builds omit
- v0.1.9
- extend the debug fixture to every screenshot state
- refresh every screenshot for v0.1.9
- consolidate the v0.1.9 changelog


### Fixed

- give every setting row a meaningful icon
- show footer dots only for live states
- fill the splash lower half with download detail
- quiet dependency log noise in both profiles
- render Mica with translucent surfaces
- let Mica show through the window shell


## [0.1.8] - 2026-12-10

### Added

- time out and cancel stalled downloads
- show install progress and cancel in place


### Changed

- cover stalled downloads and partial cleanup
- cover stalled installs and rejected commands
- v0.1.8


### Fixed

- keep window work off the event thread


## [0.1.7] - 2026-12-10

### Added

- add accent and appearance settings


### Changed

- add interface screenshots
- audit WCAG contrast for every theme
- refresh portable window screenshots
- v0.1.7


## [0.1.6] - 2026-12-10

### Added

- add appearance settings
- allow cancelling an install
- read the Windows appearance
- add client state and window controls
- rebuild the interface as a Fluent shell


### Changed

- ignore reference screenshots
- add design spec
- document the interface and parity
- v0.1.6


## [0.1.5] - 2026-12-09

### Changed

- v0.1.5


### Fixed

- select the current installer


## [0.1.4] - 2026-12-09

### Added

- add portable mode


### Changed

- add build command
- v0.1.4


## [0.1.3] - 2026-12-09

### Added

- add staged self-updates


### Changed

- generate unique package names
- v0.1.3


### Fixed

- keep the pipe acknowledgement until it is read


## [0.1.2] - 2026-12-09

### Added

- add the settings window


### Changed

- v0.1.2


### Fixed

- avoid rebuilding xtask during release


## [0.1.1] - 2026-12-09

### Added

- add Windows integration
- parse client join and leave events
- add opt-in Discord presence
- add the Tauri application shell


### Changed

- v0.1.1


## [0.1.0] - 2026-12-09

### Added

- add the client deployment pipeline


### Changed

- scaffold workspace and repo tooling
- v0.1.0


### Fixed

- allow an unchanged release version


