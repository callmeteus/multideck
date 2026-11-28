<p align="center">
  <img src="assets/brand/logo-mark.svg" alt="MultiDeck" width="96" height="96">
</p>

<h1 align="center">MultiDeck</h1>

<p align="center">
  <strong>One deck, any device.</strong><br>
  Stream deck software for Windows and Linux, built around a single device adapter layer.
</p>

<p align="center">
  <a href="https://github.com/callmeteus/multideck/actions/workflows/ci.yml"><img src="https://github.com/callmeteus/multideck/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-5c8bff.svg" alt="License: MIT"></a>
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/rust-1.99-5c8bff.svg" alt="Rust 1.99"></a>
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20Linux-5c8bff.svg" alt="Windows and Linux">
</p>

MultiDeck hosts several kinds of stream deck behind one architecture: one profile format, one action set, and one adapter contract for every device. A virtual deck is built in, so layouts can be edited and actions tested without hardware.

## Features

- **Device adapters**: every deck implements the same `DeviceAdapter` trait and reports its own grid, encoders, touch strip and image format.
- **Virtual deck**: a 5x3 in process deck that follows the same command and input path as hardware.
- **USB decks**: Elgato Stream Deck detection, key images, encoders and touch through the same adapter contract.
- **Tray icon** on Windows: bring the window back or quit without hunting for the taskbar.
- **Stream Deck Mobile**: the default device. MultiDeck hosts the VSD2 server, advertises it over mDNS and pairs the official phone app, with a code confirmation card on the desktop. Use `MULTIDECK_DEVICE=virtual` or `usb` to pick another deck.
- **Profiles, pages and keys**: plain JSON profiles with multiple pages and per-profile brightness.
- **Drag and drop**: pull an action from the palette onto any key, or press Delete on a selected key; removal always asks for confirmation.
- **Ten native actions**: hotkey, open, text, media, command, delay, multi action, page jump, profile switch and brightness.
- **Auto-discovered actions**: actions register at compile time with `inventory`; there is no central list to edit.
- **Native rendering**: key images are composed with resvg and a system font, icons are rasterised from SVG, and the result is encoded to the format the device expects.
- **Two languages**: English and Brazilian Portuguese through Fluent, with system locale detection.
- **OBS control**: connect to obs-websocket v5 from Settings to switch program scenes and start or stop the stream and recording, on Windows and Linux.

## Screenshots

<p align="center">
  <img src="assets/screenshots/editor.png" alt="MultiDeck editor with a profile, key grid and action inspector" width="880">
</p>

<p align="center"><em>Editor: pages, the 5x3 key grid and the action inspector.</em></p>

<p align="center">
  <img src="assets/screenshots/settings.png" alt="MultiDeck settings with language, brightness and data folder" width="880">
</p>

<p align="center"><em>Settings: interface language, brightness and the data folder shortcut.</em></p>

## Supported devices

| Device | Transport | State |
| --- | --- | --- |
| Virtual deck | In process | Available |
| Elgato Stream Deck (USB) | USB HID | Implemented, awaiting hardware validation |
| Stream Deck Mobile | Network | Implemented, experimental |
| Mirabox and Ajazz | USB HID | Planned |

The [devices guide](docs/guide/devices.md) explains the contract and what each adapter still needs.

## Architecture

```mermaid
flowchart LR
  subgraph devices [Device adapters]
    virtual[Virtual deck]
    elgato[Elgato USB]
    mobile[Stream Deck Mobile]
    mirabox[Mirabox and Ajazz]
  end

  api[DeviceAdapter trait]
  events[Supervisor and event bus]
  app[Desktop app]
  core[Profiles, actions, render]
  os[Operating system]

  virtual --> api
  elgato --> api
  mobile --> api
  mirabox --> api
  api --> events
  events --> app
  app --> core
  core --> os
```

The adapter layer only translates images, commands and input. Profiles, actions and rendering live above it, which is why adding a device does not touch the editor, and adding an action does not touch device code.

The workspace is split into small crates: `core` (model), `store` (files), `render` (key images), `actions`, `platform` (OS side effects), `events` (bus and supervisor), `ui` (theme) and `devices/{api,virtual}`. See [docs/architecture.md](docs/architecture.md) for the dependency graph and the key press flow.

## Install

There are no prebuilt packages yet. Build from source with Rust 1.99 or newer.

### Windows

Install [Rust](https://rustup.rs) and the Visual Studio Build Tools with the C++ workload, then:

```powershell
git clone https://github.com/callmeteus/multideck.git
cd multideck
cargo run -p multideck-desktop
```

### Linux

Install a toolchain and the graphical development headers. On Debian or Ubuntu:

```sh
sudo apt install build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
git clone https://github.com/callmeteus/multideck.git
cd multideck
cargo run -p multideck-desktop
```

A release build uses thin LTO and strips symbols:

```sh
cargo build --release -p multideck-desktop
```

To produce a Windows installer with the icon set, Start menu entry and uninstaller:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-installer.ps1
```

The result lands in `dist/`. Inno Setup 6 is required for that step only. Linux distribution packages are still on the roadmap.

The binary is `multideck`.

## Quickstart

1. Start the app. The editor opens with a default profile sized for the virtual deck.
2. Select a key, choose an action from the palette, fill its settings and press **Apply**.
3. Click a key to select it, then use **Test press** in the inspector. Hotkeys, opens, typed text and media keys go to the focused window.
4. Add pages with **New page**, and use the **Page** action to jump between them.
5. Switch the interface language in **Settings**; the choice is saved immediately.
6. In **Settings**, enable OBS control, set the host and port, then pick a scene to switch OBS.

State lives in `%APPDATA%\multideck` on Windows and `~/.config/multideck` on Linux. Set `MULTIDECK_DATA_DIR` to use another directory. Back up the folder to move a setup between machines.

## OBS control

The Settings screen has an OBS Studio card. It uses the obs-websocket v5 protocol, so the same steps work on Windows and Linux:

1. In OBS, open **Tools > WebSocket Server Settings** and enable the WebSocket server.
2. In MultiDeck, open **Settings**, enable OBS control and confirm the host (`127.0.0.1` for local OBS) and port (`4455` by default). Fill the password only if OBS requires authentication.
3. The scene list appears within a couple of seconds. Click a scene to make it the active program scene. The Stream and Record buttons start or stop those outputs.

MultiDeck polls OBS every two seconds, so scene changes made inside OBS also show up in the panel. The host may be a remote address, including a Tailscale IP, as long as the obs-websocket port is reachable. Connection details are saved in `settings.toml` next to the other settings.

## Documentation

The full documentation is a VitePress site in [`docs/`](docs/):

- [Getting started](docs/guide/getting-started.md)
- [Devices](docs/guide/devices.md)
- [Profiles and pages](docs/guide/profiles.md)
- [Actions](docs/guide/actions.md)
- [OBS control](docs/guide/obs.md)
- [Language](docs/guide/language.md)
- [Architecture](docs/architecture.md)
- [Development](docs/development.md)
- [Roadmap](docs/roadmap.md)

Run it locally:

```sh
cd docs
pnpm install --no-frozen-lockfile
pnpm run dev
```

## Development

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

Icons are generated from the brand mark with a dependency free script:

```sh
node assets/icons/build-icons.mjs
```

The workspace layout, the recipe for a new action, the checklist for a new adapter and the CI steps are in [docs/development.md](docs/development.md).

## Roadmap

- Validate the Elgato USB adapter on real MK.2, XL and Plus hardware, including replug.
- Add a visual multi action editor for the `multi` action.
- Validate the Stream Deck Mobile adapter with a phone and replace the auto-trust default with a pairing confirmation dialog.
- Add the Mirabox and Ajazz adapter with a shared model table.
- Publish Windows and Linux packages.

Details and acceptance checks are in [docs/roadmap.md](docs/roadmap.md).

## Contributing

Issues and pull requests are welcome. For a large change, open an issue first so the scope is agreed before code is written.

- Keep the test suite green: `cargo test --workspace`.
- Fix every warning: the lint command treats warnings as errors.
- Add the translation keys for both languages when adding user visible text.
- Write documentation and commit messages in English.
- Keep changes focused: one action, one adapter or one documentation pass per pull request.

## License

MultiDeck is released under the MIT License. See [LICENSE](LICENSE).
