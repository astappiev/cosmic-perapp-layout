# cosmic-perapp-layout

Per-application keyboard layout memory for the COSMIC desktop, in ~300 lines.

## Build

Requires Rust 1.86+ (MSRV of the `wayland-protocols` dependency).

**Fedora**

```sh
sudo dnf install cargo rust wayland-devel libxkbcommon-devel
```

**Arch**

```sh
sudo pacman -S --needed base-devel rust wayland libxkbcommon
```

**Pop!_OS / Debian / Ubuntu**

```sh
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev
```

The packaged `rustc` on these distros is usually too old — install Rust via
[rustup](https://rustup.rs) instead.

Then, on any distro:

```sh
cargo build --release
install -Dm755 target/release/cosmic-perapp-layout ~/.local/bin/cosmic-perapp-layout
```

libxkbcommon is only needed to build the toolkit's keyboard handling.

## Check your compositor first

```sh
wayland-info | grep -E 'keyboard_layout|toplevel'
```

You should see `zcosmic_keyboard_layout_manager_v1`, `ext_foreign_toplevel_list_v1`
and `zcosmic_toplevel_info_v1` (needs cosmic-comp >= 1.3). If the
keyboard-layout global is missing, the daemon will exit with a message saying so.

## How it behaves

Each session starts with whatever layout COSMIC is already on.
The first time you switch layout by hand while an app is focused,
that becomes the app's remembered layout for the rest of the
session — switch focus away and back and it's restored automatically.

## Run

```sh
systemctl --user enable --now cosmic-perapp-layout.service
journalctl --user -fu cosmic-perapp-layout
```

`cosmic-perapp-layout.service`:

```ini
[Unit]
Description=Per-application keyboard layout for COSMIC
PartOf=graphical-session.target
After=graphical-session.target

[Service]
Type=simple
ExecStart=%h/.local/bin/cosmic-perapp-layout
Restart=on-failure
RestartSec=2

[Install]
WantedBy=graphical-session.target
```

Save it to `~/.config/systemd/user/` and `systemctl --user daemon-reload`.

## Known limits

- Memory is per `app_id`, not per window. For per-window behaviour, key
  `memory` on `ToplevelInfo::identifier` instead of `app_id`.
- Memory is not persisted across logins. To persist, serialise `memory` to a
  file on change and load it in `main`.
- X11 apps under Xwayland report `app_id` derived from WM_CLASS; it may differ
  from the Wayland-native id for the same program.
- Switching layout while no window is focused (empty workspace, overview) is
  recorded against nothing and simply becomes the new current group.

## License

MIT — see [LICENSE](LICENSE).
