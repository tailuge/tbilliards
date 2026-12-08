# Billiards — Tauri Desktop Wrapper

A minimal Tauri v2 desktop app that wraps the hosted billiards web game at
`https://billiards.tailuge.workers.dev/lobby` in a desktop window.

No game assets are bundled — the app loads the remote URL directly.

## Prerequisites (Ubuntu)

```bash
sudo apt-get update && sudo apt-get install -y \
    libwebkit2gtk-4.1-dev \
    libgtk-3-dev \
    libayatana-appindicator3-dev \
    librsvg2-dev \
    libxdo-dev \
    libssl-dev \
    patchelf \
    xdg-utils \
    build-essential \
    pkg-config \
    curl \
    wget \
    file
```

Install Rust (if not already installed), and keep it current:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
rustup update stable
```

This project requires **Rust 1.94 or newer** (`rust-version` in
`src-tauri/Cargo.toml`), which is the floor the current Tauri 2.x dependencies
need. Any newer stable release works fine.

Install the Tauri CLI. The `^2` requirement resolves to the newest 2.x release
and is deliberately not pinned tighter, so it never holds you back:

```bash
cargo install tauri-cli --version "^2" --force
```

`--force` matters: without it, `cargo install` leaves an older 2.x you already
have in place, even though `^2` is satisfied. Alternatively, skip installing the
CLI altogether and always run the latest release via Node:

```bash
npx -y @tauri-apps/cli@latest build
```

## Run in development

```bash
cargo tauri dev
```

This opens a 1024×768 window titled "Billiards" that loads the remote game.

If you are using the `npx` route instead of `cargo tauri`, the equivalent is
`npx -y @tauri-apps/cli@latest dev`.

## Build locally (Linux)

```bash
cargo tauri build
```

The compiled binary will be in `src-tauri/target/release/`.

## Keeping dependencies current

`Cargo.toml` uses caret requirements (e.g. `tauri = "2.13.0"` means
`>=2.13.0, <3.0.0`), so anything in the 2.x line is allowed and nothing is
pinned to an old release. To pull the newest compatible versions and refresh
the lockfile:

```bash
cd src-tauri
cargo update
```

`cargo update` rewrites `Cargo.lock` to the latest versions allowed by the
requirements. The only thing intentionally out of reach is a future Tauri 3.x,
which is a breaking major and should be adopted deliberately.

Updating to that newest set moved the Rust floor: the current Tauri 2.x line
requires Rust 1.92 through 1.94 depending on the crate, hence the 1.94 minimum
above.

## Configuration

The remote URL is set in one place:

**`src-tauri/tauri.conf.json`** → `build.frontendDist`

To later bundle local assets instead, change this to a relative path (e.g. `"../dist"`)
and remove the `devUrl` entry.

## Troubleshooting: app icon shows a generic gear on Linux

**Symptom.** The window opens and the game works, but the dock, alt-tab switcher
and app grid show a generic gear/cog instead of the billiards icon — even though
`src-tauri/icons/` holds the correct artwork and the `.deb` installs
`billiards.png` into `hicolor/apps/` at 32×32, 128×128, 256×256@2 and 512×512.

**This is not an icon problem.** The assets are correct and the packaged desktop
entry correctly says `Icon=billiards`, matching the installed filename. The
problem is that the window never gets associated with that desktop entry.

### Why it happens

Wayland has no per-window icon protocol. Instead the compositor takes the
window's `app_id`, looks for an applications entry named `<app_id>.desktop`, and
follows its `Icon=`. That lookup is **exact and case-sensitive** — no fuzzy
matching, and `StartupWMClass` is ignored on Wayland (it only helps on X11).

Two mismatches break that chain in this project:

1. **Nothing installed.** Running `src-tauri/target/release/billiards` directly
   installs no desktop entry, so GNOME has no identity for the window at all and
   falls back to the generic gear. The icon only resolves once the app is
   installed (`.deb`, or the snap).
2. **Name mismatch even when installed.** `tauri-bundler` names the desktop file
   after `productName`, so this project ships **`Billiards.desktop`** (capital B).
   But the Wayland `app_id` is the **binary name** `billiards` when
   `app.enableGTKAppId` is `false`, or the **identifier** `com.tailuge.billiards`
   when it is `true` — and `tauri.conf.json` currently sets it to `true`.
   `Billiards.desktop` matches neither, so the gear persists after installing.

### Upstream status

This is [tauri#16669](https://github.com/tauri-apps/tauri/issues/16669). A fix is
committed on the `dev` branch (5c715e4, 996b4a1 — naming the desktop file after
`mainBinaryName` instead of `productName`) but **is not in any release**; the
tauri-bundler shipped with Tauri 2.13 still names it after `productName`, which
the contents of the built `.deb` confirm. Until that lands, use one of the
workarounds below.

### Workaround for an installed `.deb`

Add an applications entry whose name matches the `app_id`, pointing at the
generated one:

```bash
sudo apt install ./src-tauri/target/release/bundle/deb/Billiards_0.1.0_amd64.deb
sudo ln -sf /usr/share/applications/Billiards.desktop \
  /usr/share/applications/com.tailuge.billiards.desktop
sudo update-desktop-database && sudo gtk-update-icon-cache -f /usr/share/icons/hicolor
```

Then launch from the app grid rather than the terminal, and the icon should
appear in the dock and alt-tab. If `enableGTKAppId` is ever turned off, the
`app_id` becomes `billiards` instead, and the symlink target should be
`/usr/share/applications/billiards.desktop`.

### Making the bundle ship the fix

The bundler gives no way to rename the desktop file — `deb.desktopTemplate` only
replaces its *contents*, not its name. Instead, add a second entry under the name
the compositor looks for, using `bundle.linux.deb.files` in
`src-tauri/tauri.conf.json`:

```json
{
  "bundle": {
    "linux": {
      "deb": {
        "files": {
          "/usr/share/applications/com.tailuge.billiards.desktop": "linux/com.tailuge.billiards.desktop"
        }
      }
    }
  }
}
```

The added file is a copy of the generated entry:

```ini
[Desktop Entry]
Type=Application
Name=Billiards
Comment=Desktop wrapper for the billiards game
Exec=billiards
Icon=billiards
Terminal=false
Categories=Game;
```

### Alternative: drop the GTK app id

Set `"enableGTKAppId": false` and lowercase `productName` to `"billiards"`, so
the `app_id` (`billiards`, from the binary name) equals the desktop file basename
and no extra file is needed. The trade-off is a lowercase label in the app grid;
the window title stays "Billiards" because `app.windows[].title` is set
explicitly. Note that `mainBinaryName` does not help here until the upstream fix
reaches a release.

### Not yet verified

- The snap has the same class of risk: `snap/gui/billiards.desktop` sets
  `StartupWMClass=billiards`, which is X11-only, and snapd installs the entry
  under its own name, so the snap needs an independent Wayland check.
- X11 sessions resolve icons via `StartupWMClass` and generally behave
differently from Wayland; the above was diagnosed on Wayland + GNOME.

## Project structure

```
src-tauri/
├── tauri.conf.json        # Main config (URL, window, app metadata)
├── Cargo.toml             # Rust dependencies (caret ranges, tracks latest 2.x)
├── build.rs               # Tauri build script
├── src/
│   ├── main.rs            # Entry point
│   └── lib.rs             # Minimal Tauri builder
├── capabilities/
│   └── default.json       # Permissions for remote URL access
└── icons/                 # App icons (replace with your own)
```
