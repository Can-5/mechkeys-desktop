# Roadmap

## Phase 1: Foundation (this release)

MVP scope: launch, hear keys, several profiles, volume, saved settings, low
idle cost. Also included: per-profile tuning, on-screen keyboard with five
layouts, output selection, tray, start at login.

## Phase 2: Core experience

Sound Studio (import samples, layers, press/release editing), per-key sounds,
custom profiles with duplicate, import and export. Needs a versioned profile
format with strict limits on imported files.

## Phase 3: Advanced

Profiles per application, optional statistics in SQLite (counts only, off by
default), custom layouts. KWin scripting can report the active window on Plasma;
other compositors need their own support.

## Phase 4: Integrations

OpenRGB client, hardware detection, Windows input, privileged input helper.

## Phase 5: Ecosystem

Plugins and community sound packs. WebAssembly is the likely sandbox, since it
gives a plugin no access except what it is granted.
