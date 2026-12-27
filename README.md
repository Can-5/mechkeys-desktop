# MechKeys

*Feel Every Keystroke.* Mechanical keyboard sounds for any keyboard, on Linux.

- Eight original switch profiles, synthesised rather than sampled
- Level, pitch, release, variation and stereo width per profile
- On-screen keyboard in full, TKL, 75%, 65% and 60% layouts
- No telemetry, no network access, no record of what you type

## Install

Download a package from [Releases](https://github.com/Can-5/mechkeys-desktop/releases), then:

```sh
sudo dnf install ./mechkeys-desktop-*.rpm    # Fedora
sudo apt install ./mechkeys-desktop_*.deb    # Debian
```

## Build

Needs Rust, Node.js with pnpm, `tauri-cli` 2, and:

| Distribution | Packages |
| --- | --- |
| Fedora | `webkit2gtk4.1-devel alsa-lib-devel dbus-devel libayatana-appindicator-gtk3-devel` |
| Debian | `libwebkit2gtk-4.1-dev libasound2-dev libdbus-1-dev libayatana-appindicator3-dev` |
| Arch | `webkit2gtk-4.1 alsa-lib dbus libayatana-appindicator` |

```sh
pnpm --dir ui install
cargo tauri dev      # develop
cargo tauri build    # .rpm and .deb in target/release/bundle
cargo test
```

Without the ALSA package, see `.cargo/config.toml.example`.

## Sound in every app

X11 works immediately. On Wayland, MechKeys only hears its own window until you
grant access to your keyboards: choose **Play in every app**. Read
[docs/LINUX_INPUT.md](docs/LINUX_INPUT.md) first, as the grant affects every
program you run.

Settings are in `~/.config/mechkeys-desktop/settings.toml`.

See also [architecture](docs/ARCHITECTURE.md) and [roadmap](docs/ROADMAP.md).

## License

[MIT](LICENSE)
