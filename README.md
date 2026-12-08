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
   falls back to the generic gear. The `.deb` and the snap install one; an
   AppImage registers its own at startup (see below); the raw binary from
   `target/release` still gets the gear.
2. **Name mismatch even when installed.** `tauri-bundler` names the desktop file
   after `productName`. The config now uses `productName: "billiards"` with
   `app.enableGTKAppId: false`, whose Wayland `app_id` is the **binary name**
   `billiards`, so the generated `billiards.desktop` matches and an installed
   `.deb` resolves correctly. Earlier bundles used `productName: "Billiards"`
   with `enableGTKAppId: true` (app_id = the identifier
   `com.tailuge.billiards`), which matched neither — a `.deb` you installed from
   such a build keeps the gear until it is rebuilt from the current config.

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

### Workaround for the AppImage

The `.deb` fix above does nothing for the AppImage, because an AppImage
**installs nothing**. The bundle itself is fine — the built `billiards.AppDir`
holds `billiards.desktop` (`Icon=billiards`, `StartupWMClass=billiards`), a
512×512 `billiards.png`, and `.DirIcon` as a *relative* symlink, so
tauri#15488 does not affect this build. But no desktop entry ever reaches
`~/.local/share/applications` or `/usr/share/applications`, so the window's
`app_id` (`billiards`) matches nothing and GNOME falls back to the gear again.

### The app registers itself

Downloading the AppImage and running it is enough — no install step. On Linux,
when `$APPIMAGE` is set and no `billiards.desktop` from a package install
exists, startup writes two files:

- `~/.local/share/applications/billiards.desktop`, with `Exec=` set to the
  absolute path of the running AppImage and `NoDisplay=true`, so it adds no menu
  entry (delete that line if you would rather have an app-grid icon)
- `~/.local/share/icons/hicolor/512x512/apps/billiards.png`, so `Icon=billiards`
  resolves in the icon theme

`src-tauri/src/lib.rs` does this at the top of `run()`, before the window is
created, so the first launch already resolves; moving or renaming the AppImage
rewrites the entry on the next start. If a `.deb`, `.rpm` or snap entry already
answers to `billiards`, it backs off and leaves the package's entry alone. All
failures are ignored — the icon is cosmetic.

This only helps AppImages built from this source. One downloaded from an older
release still needs the helpers below, once.

The icon on the `.AppImage` **file** in GNOME Files is separate, and no Tauri or
`tauri.conf.json` setting touches it: file managers only render it through a
thumbnailer, and stock GNOME ships none (gnome-shell#7699). Install one —
[`appimage-thumbnailer`](https://github.com/kem-a/appimage-thumbnailer), or
`xapp-thumbnailers` which ships `xapp-appimage-thumbnailer` — and it registers a
`.thumbnailer` entry in `/usr/share/thumbnailers` so the file icon shows up.
Until then the `.AppImage` keeps the generic executable icon; the dock, alt-tab
and taskbar are unaffected.

Still seeing the gear while the app runs? Check whether the entry was actually
written on the last launch:

```bash
ls -l ~/.local/share/applications/billiards.desktop
```

No file means the running AppImage predates this change: an AppImage downloaded
from an older release writes nothing, and needs a rebuild or the helpers below.
The window's `app_id` is what the compositor looks up, and it is the binary name
`billiards` — `WAYLAND_DEBUG=1 ./billiards.AppImage 2>&1 | grep set_app_id`
confirms it.

### Doing it by hand or with a helper

- **Gear Lever** (`flatpak install flathub it.mijorus.gearlever`) is the current
  recommendation: drag the AppImage in, choose "Move to app menu", and it
  extracts the desktop entry, rewrites `Exec=` to the AppImage's real path, and
  copies the icon into the user icon theme. It also handles updates.
- **AppImageLauncher** asks "Integrate and run?" on first double-click, but its
  stable release is 2.2.0 from 2020 and its PPA has no Ubuntu 24.04 build, so
  install the `.deb` from its GitHub releases page instead.
- **appimaged** (go-appimage) watches `~/Applications` and `~/Downloads` and
  integrates automatically, with no first-run prompt.

By hand, without a helper:

```bash
APPIMAGE="$PWD/billiards_1.0.2_amd64.AppImage"
./"$APPIMAGE" --appimage-extract >/dev/null
mkdir -p ~/.local/share/applications ~/.local/share/icons/hicolor/512x512/apps
sed "s|^Exec=.*|Exec=$APPIMAGE|" squashfs-root/billiards.desktop \
  > ~/.local/share/applications/billiards.desktop
cp squashfs-root/billiards.png ~/.local/share/icons/hicolor/512x512/apps/
update-desktop-database ~/.local/share/applications
gtk-update-icon-cache -f ~/.local/share/icons/hicolor
```

Two details matter here. The extracted entry says `Exec=billiards`, which is not
on `PATH`, so it must become the absolute path to the AppImage — that is the
`sed` line. And `Icon=billiards` only resolves once `billiards.png` sits in an
icon theme directory, so re-copy it whenever the AppImage is replaced.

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
- The AppImage section above describes the current build's `billiards.AppDir` as
  inspected locally; the Gear Lever and AppImageLauncher paths were not run, and
  the manual recipe was only checked as far as `desktop-file-validate` and
  `update-desktop-database` on the resulting entry.
- The self-registration code is covered by unit tests for the generated entry
  and its `Exec=` escaping. The chain was checked on this Wayland/GNOME session
  by reading the window's `app_id` (`billiards`) and running the lookups the
  compositor runs — `Gio.DesktopAppInfo` for the id and `Gtk.IconTheme` for the
  icon name — against the files a launch writes. Nobody has watched the dock
  icon appear, and one caveat is worth knowing: GLib ignores a desktop entry
  whose `Exec=` target does not exist, so the entry only resolves while the
  AppImage is where it was at launch.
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
