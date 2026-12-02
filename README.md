<p align="center">
  <img src="assets/Omatunes Logo Transparent.png" alt="Omatunes Logo" width="400">
</p>

# Omatunes

Omatunes is a native Wayland music player and library manager built in Rust for Hyprland and Omarchy systems. Omatunes is built to be as lightweight as possible while matching Omarchy's opinionated UI style — it picks up your system theme automatically, so your player always matches the rest of your desktop. Omatunes is 100% offline, has wide support for most popular music codecs, and is designed to manage very large libraries with robust playlist and library management tools.

Built and maintained by [prof.dog](https://github.com/habdelrahman510-tech). `omatunes` is a fork of
[sheep-farm/lavanda](https://github.com/sheep-farm/lavanda) by Flavio de Vasconcellos, carried forward by
[Balthazzahr](https://github.com/Balthazzahr) — this build adds the equalizer, Arabic/RTL shaping and the
lyrics fixes described below. The original MIT notices are retained in [LICENSE](LICENSE).

## Why "Deluxe"

This build carries upstream Omatunes 1.2.1 and adds these things:

- **A real DSP equalizer** — ten ISO bands of RBJ peaking biquads running inside the audio callback, sixteen presets, automatic headroom, and click-free bit-exact bypass.
- **Proper Arabic and right-to-left support** — Noto Sans Arabic bundled, advanced shaping so letters join correctly, and a per-line direction guard, so Arabic metadata and lyrics read properly instead of scrambling.
- **Lyrics fixes** — unsynchronized lyrics wrap at the panel width, and every RTL line keeps the correct margin, not just the first.
- **Open with Omatunes** — double-click a song in your file manager and *that* song plays. The old behaviour resumed whatever was last playing, which made picking a track from outside the player useless. Ships `omatunes-open` as the `audio/*` handler, plays files from outside your library too, and adds a `play <path>` verb to the local control socket.
- **A rebuilt playback engine** — two decks, so the next track is preloaded and spliced in at the exact sample: gapless by default, with an optional 0–12 s equal-power crossfade. ReplayGain follows your tags, or measures untagged files with a built-in EBU R128 analyser, and the repeat button now has a *repeat this song only* state. Double-clicking Next within a quarter second jumps back one track from where the pair started, with no interim playback; a single Next waits that quarter second before switching.
- **A library that keeps up** — several music folders instead of one, incremental rescans that only re-open changed files, and an optional watcher that picks up new or removed tracks within a second. A **Duplicates** auto-playlist groups the same recording across formats.
- **Drag and drop** — drop songs or a folder on the window and they play; drop an `.m3u`/`.m3u8` and it becomes a playlist; drop an image on the tag editor and it becomes the cover. Cover art can be extracted to the album folder or embedded from it.


<p align="center">
  <img src="assets/Main UI.png" alt="Omatunes Main UI Screenshot" width="800">
</p>

---

## Key Features

- **Wide Format Support.** MP3, FLAC, OGG, Opus, WAV, AAC, M4A, AIFF — all decoded natively through [Symphonia](https://github.com/pdeljanov/Symphonia), no plugins or codecs to hunt down.
- **Private Local Library.** No telemetry and no accounts. Your local play counts, likes, and playlists live in plain JSON on disk, fully yours. Local playback never needs the internet.
- **Webby.** The main area is a large result list; the far-right panel is the launcher, with shortcuts below the left navigation and beside Settings. It searches public YouTube Music and YouTube results (up to 200 at once), painting the first page immediately and filling the rest in the background, and answers a repeat query from a ten-minute cache. It browses songs/albums/playlists/artists, follows radios, imports URLs, caches audio through `yt-dlp`, and plays it through Omatunes' own engine, queue and MPRIS; artwork and lyrics load alongside the audio download rather than before it. Move with ↑/↓, press Enter or double-click to play, and use the ⋮ menu on each row for every other action. Next/Previous cycle the whole visible Webby result set; the queue panel cycles the full play queue. **Download** saves a lasting, fully tagged copy into a scanned music folder (default `~/Music/Online`) with embedded artwork and lyrics, then adds it to the local library so shuffle, likes, play counts, queue and MPRIS work exactly like any other track. Cookies, DRM and authenticated/private media are deliberately out of scope.
- **Smart Playlists.** Build iTunes-style rule-based playlists — mix criteria like artist, genre, play count, liked status, or "last played within 2 weeks" — and let them keep themselves up to date as your library changes. No manual curation required.
- **Customizable Library View.** Sort, filter, and browse by Artist, Album, or Genre. Drag columns into whatever order makes sense to you, group tracks dynamically by Album, Artist, Genre, or Year via a sleek fold-out capsule control, and let the table gracefully shrink its own columns as you resize the window instead of turning into a wall of wrapped text.
- **Playlist Management.** Drag songs into the order you want, drag whole playlists around in the sidebar to prioritize your favorites, and add a song to any playlist right from the player controls — no need to dig through menus mid-listen.
- **Synced Lyrics.** Synced LRC lyrics glide into place and crossfade the highlight between lines in time with the track, and you can click any line to jump straight to that moment in the song. The expand button opens them in a resizable rounded popup with larger type.
- **Listening Statistics & Leaderboards.** Complete rewrite of listening stats — a toolbar button opens a dashboard modal with Day, Week, Month, and All-Time tabs. View three-column leaderboards (Artists, Albums, Genres) ranking your top 10 by minutes played, complete with gold, silver, and bronze highlights and custom tier icons. Drill down into any leaderboard item to open a sub-window displaying the top 100 songs by play count, and receive persistent milestone toasts for daily listening counts (25/50/100 tracks), artist plays (50/100/500/1000), and genre milestones.
- **Audio Visualizer 2.0 & Motion Trails.** Real-time FFT spectrum analysis with 9 visually distinct canvas rendering modes (Mirrored Spectrograph with gravity-bouncing peak limiters, Radial Pulse, Liquid Ribbon, Particle Constellation web, Hyperdrive Depth Tunnel flight, Rolling Plains, Kaleidoscope Mirror, Cosmic Aurora plasma curtains, and Retro Synthwave Horizon). Features customizable visualizer background modes (Theme Default, Custom RGB with interactive sliders, Muted Reactive Pulse), mode-specific customization settings, random mode dice selector button (`\ue270`), decaying ghost motion trails, audio sensitivity, and spectrum color shifting via Settings.
- **10-Band Parametric Equalizer.** A real DSP engine inside the playback callback — ten ISO bands (31.5 Hz – 16 kHz, one octave each) built from RBJ peaking biquads with independent per-channel state. Gains ramp over 20 ms and bypass crossfades dry/wet, so nothing clicks; bypass is bit-exact when the EQ is off or flat. Includes 16 built-in presets (Flat, Loudness, Bass boost, Vocal, Rock, Jazz, Night and more), a −12…0 dB preamp with automatic headroom, a soft-clip knee so boosts stay clean, and a live frequency-response curve. Runs *before* the volume slider, and the visualizer taps what you actually hear.
- **Arabic & Full RTL Support.** Arabic, Hebrew, Syriac and other right-to-left scripts are shaped correctly everywhere in the UI — artist, album, title, genre and playlist names, not just lyrics. Ships Noto Sans Arabic (regular + bold), shapes with `Shaping::Advanced` so letters join properly, and applies a per-line direction guard so mixed Arabic/English text keeps the correct margin and reading order.
- **Theming System.** Follow your Omarchy system theme live, pick from built-in presets (Nord, Catppuccin, Dracula, Gruvbox, Everforest, Monokai), or build your own — Omatunes derives the supporting shades automatically using proper WCAG contrast math, so your custom theme never ends up with unreadable text.
- **Bulk Metadata Editing.** Select a stack of tracks, check only the fields you want to change, and apply edits across an entire album in one go — with autocomplete pulled straight from your existing library tags. Saving diffs the values against the file and only rewrites tracks that actually changed.
- **Gapless Playback & Crossfade.** Two decks run in the same callback; the next track is preloaded and spliced in sample-exact, or equal-power crossfaded over 0–12 s. Repeat can loop the queue or a single track.
- **ReplayGain.** Track or album gain from your tags, with an EBU R128 fallback that measures untagged files once and caches the result.
- **Multiple Library Folders.** Point Omatunes at as many folders as you like, with incremental rescans, an optional live folder watcher, and a Duplicates auto-playlist.
- **Desktop & Quickshell Integration.** Full MPRIS2 D-Bus support, a ready-to-go Waybar module, and a native **Quickshell Player Module** featuring an interactive mini-player pop-up window with live timeline scrubbing, volume controls, liked status tracking, and active shuffle/repeat highlights.
- **Non-Destructive Library Handling.** No forced re-organization, no renaming your folders, no importing into some walled-off library format. Omatunes reads your music exactly where it already lives.
- **It Opens What You Clicked.** Install `omatunes-open` as your `audio/*` handler and a double-click in your file manager starts *that* track — not the one that was last playing. Files from outside your library work too (their tags are read on the spot), `omatunes /path/to/song.mp3` does the same from a terminal, and the local control socket gained a `play <path>` verb for scripts and widgets.

---

## User Manual

The [USER_MANUAL.md](USER_MANUAL.md) covers everything in detail — every keybinding, every menu, how the database is structured, and how to get the Waybar integration looking sharp.

---

## System Requirements

| Requirement | Notes |
|---|---|
| Rust ≥ 1.75 | `rustup` is the easiest way to get it |
| A Nerd Font | Ships configured for `JetBrainsMono Nerd Font Mono`, but any Nerd Font works |
| PipeWire or PulseAudio | Audio output runs through cpal |
| D-Bus session bus | Needed for MPRIS2 — make sure `DBUS_SESSION_BUS_ADDRESS` is set |
| Wayland or X11 | Built and tested on Hyprland, but plays nicely on GNOME, KDE, and standard X11 window managers too |
| `yt-dlp` | Optional; required only for Webby's YouTube results and audio caching |

---

## Install Instructions

### Arch Linux (binary repository)

The prebuilt package is served from a pacman repository, so `pacman` — and `yay`/`paru`, which wrap it — install and update it like any other package. Add this to `/etc/pacman.conf`, above the Arch mirrors:

```ini
[omatunes-bin]
SigLevel = Optional TrustAll
Server = https://habdelrahman510-tech.github.io/omatunes-repo/x86_64
```

Then:

```bash
sudo pacman -Sy omatunes-bin
```

From that point `sudo pacman -Syu` (or `yay -Syu`) carries new releases. The packages are not GPG-signed, which is what `TrustAll` acknowledges — see [the repository's README](https://github.com/habdelrahman510-tech/omatunes-repo) if you would rather build from source instead.

### Arch Linux (PKGBUILD)

Two packages ship in [`packaging/`](packaging/):

```bash
git clone https://github.com/habdelrahman510-tech/Omatunes-Deluxe
cd Omatunes-Deluxe/packaging/omatunes-bin   # prebuilt, fast
# or: cd Omatunes-Deluxe/packaging/omatunes  # builds from source, runs tests
makepkg -si
```

`omatunes-bin` installs the release binary; `omatunes` compiles it locally and runs the test suite. Both install `/usr/bin/omatunes`, the desktop entry, the icon and the licence, and both declare `provides=omatunes`, so `pacman` treats either as satisfying a dependency on `omatunes`.

An AUR submission is prepared but not yet published — new AUR account registration is currently paused, so the packages live here until that reopens.

### 1. Install the binary

**Easiest: grab a pre-built release.**
```bash
mkdir -p ~/.local/bin
curl -L -o ~/.local/bin/omatunes https://github.com/habdelrahman510-tech/Omatunes-Deluxe/releases/latest/download/omatunes
chmod +x ~/.local/bin/omatunes
```

**Prefer to build it yourself?**
```bash
git clone https://github.com/habdelrahman510-tech/Omatunes-Deluxe
cd Omatunes-Deluxe
cargo build --release
mkdir -p ~/.local/bin
cp target/release/omatunes ~/.local/bin/omatunes
```

**On Omarchy, keep a local build permanently in front of the package.**
`pacman -Syu` overwrites `/usr/bin/omatunes` with the packaged build, which can be older than this
checkout and lose the MPRIS progress/seek fixes. Omarchy's PATH puts `/usr/local/bin` first, so:

```bash
./scripts/install-shadow.sh
```

rebuilds this checkout and installs it as `/usr/local/bin/omatunes`. The plugin, the launcher and
the keybinding all resolve `omatunes` through PATH, so they pick up the shadow automatically. It
asks for privileges through `pkexec` when you are not root. Re-run it after pulling new fixes here.

**Closing the window does not kill the player.** Omatunes is a daemon, so the bar companion keeps
playing with no window on screen. Stop it cleanly when you actually want the engine gone:

```bash
# with the Omarchy companion installed
omatunes-ctl quit
# or, without the companion
printf quit > /dev/udp/127.0.0.1/18888
```

That flushes state and removes the pid file; no `kill -9` required.

### 2. Install the Waybar module (optional)

If you want the Waybar integration — playback controls, track info, and listening stats right in your bar — copy the scripts over and make them executable:

```bash
mkdir -p ~/.local/bin/omatunes_scripts
cp scripts/omatunes_text.py ~/.local/bin/omatunes_scripts/omatunes_text.py
cp scripts/omatunes_volume.sh ~/.local/bin/omatunes_scripts/omatunes_volume.sh
chmod +x ~/.local/bin/omatunes_scripts/omatunes_text.py
chmod +x ~/.local/bin/omatunes_scripts/omatunes_volume.sh
```

Full Waybar config below, and CSS styling details in the [User Manual](USER_MANUAL.md#waybar-integration).

### 3. Install the Quickshell widget (optional)

On **Omarchy**, the bar widget ships as its own plugin repository, so the shell manages it:

```bash
omarchy plugin add https://github.com/habdelrahman510-tech/omarchy-omatunes --enable --yes
```

It installs as plugin id `omatunes` and keeps updating with `omarchy plugin update omatunes`.

If you use **standalone Quickshell**, run the bundled installer script to copy the widget and pop-up card files into place:

```bash
git clone https://github.com/habdelrahman510-tech/Omatunes-Deluxe.git
cd Omatunes-Deluxe
bash scripts/quickshell/install.sh
```

For full details on enabling the plugin in Omarchy's `shell.json` or standalone Quickshell's `shell.qml`, see the [Quickshell Player Module section](#quickshell-player-module--omarchy-v4-bar-plugin) below.

### 4. Add Omatunes to your app launcher (optional)

Drop in a desktop entry and its icon, and Omatunes shows up in your launcher — `Super + Space` on Omarchy, or the app grid on GNOME/KDE:

```bash
mkdir -p ~/.local/share/applications ~/.local/share/icons/hicolor/256x256/apps

# From a clone
cp scripts/omatunes.desktop ~/.local/share/applications/omatunes.desktop
cp assets/omatunes.png ~/.local/share/icons/hicolor/256x256/apps/omatunes.png

# Or straight from GitHub, if you installed the pre-built binary
curl -L -o ~/.local/share/applications/omatunes.desktop https://raw.githubusercontent.com/prof.dog/omatunes/master/scripts/omatunes.desktop
curl -L -o ~/.local/share/icons/hicolor/256x256/apps/omatunes.png https://raw.githubusercontent.com/prof.dog/omatunes/master/assets/omatunes.png
```

If the entry doesn't appear right away, log out and back in — some launchers only rescan `applications/` at session start.

The entry assumes `omatunes` is on your `PATH`. If you put the binary somewhere unusual, change `Exec=` to the full path.

---


## Waybar Integration

The Waybar setup uses a single `custom/omatunes` module that shows a music note icon, artist, and
track name in the bar, with a tooltip summarising the track and your available mouse controls.

Add this to `~/.config/waybar/config.jsonc`:

```jsonc
  "modules-left": [
    ...
    "custom/omatunes"
  ],

  "custom/omatunes": {
    "exec": "/home/yourname/.local/bin/omatunes_scripts/omatunes_text.py",
    "interval": 1,
    "return-type": "json",
    "format": "{}",
    "markup": "pango",
    "tooltip": true,
    "on-click": "/home/yourname/.local/bin/omatunes_scripts/omatunes_text.py --click play",
    "on-click-middle": "/home/yourname/.local/bin/omatunes_scripts/omatunes_text.py --click like",
    "on-click-right": "/home/yourname/.local/bin/omatunes_scripts/omatunes_text.py --click next",
    "on-scroll-up": "/home/yourname/.local/bin/omatunes_scripts/omatunes_volume.sh up",
    "on-scroll-down": "/home/yourname/.local/bin/omatunes_scripts/omatunes_volume.sh down"
  }
```

> Replace `/home/yourname/` with your actual home path — Waybar requires fully expanded paths.

For CSS styling, see the [Waybar Integration section](USER_MANUAL.md#waybar-integration) in the User Manual.

---

## Quickshell Player Module & Omarchy v4 Bar Plugin

Omatunes includes a native **Quickshell Player Module** and an **Omarchy v4 Bar Plugin** with an interactive pop-up control card.

> **FYI for Omarchy v4 Users**: `install.sh` automatically copies the required `BarWidget.qml` & `manifest.json` files directly into `~/.config/omarchy/plugins/omatunes/`.

### Quick Install

```bash
# Clone or navigate to the repository
git clone https://github.com/habdelrahman510-tech/Omatunes-Deluxe.git
cd omatunes

# Run the automated installer for Quickshell & Omarchy v4
bash scripts/quickshell/install.sh
```
Then add "omatunes" to your bar layout configuration (~/.config/omarchy/shell.json or ~/.config/quickshell/shell.qml).

### Enabling the Module

#### For Omarchy v4 / Omarchy Shell Users (`~/.config/omarchy/shell.json`)
Open your `~/.config/omarchy/shell.json` configuration file and add `"omatunes"` to your desired panel bar section (e.g. `modules`, `modules-left`, `modules-center`, or `modules-right` depending on your layout style, such as Pure or Default):

```json
{
  "panel": {
    "modules-center": [
      "omatunes"
    ]
  }
}
```

> **Note**: Omarchy v4 plugin manifests auto-register the plugin named `omatunes` when installed via `install.sh`. Adding `"omatunes"` to any module array in your `shell.json` renders the bar widget.

#### For Standalone Quickshell Users (`~/.config/quickshell/shell.qml`)
If you use standard Quickshell without Omarchy, import the module directory and place `OmatunesWidget {}` into your bar layout:

```qml
import "./modules/omatunes"

// Inside your Bar / Panel component:
OmatunesWidget {}
```

### Module Features & Mouse Controls

- **Bar Widget Display**:
  - **Offline (Omatunes closed)**: Automatically hides from your bar (`visible: false`) to keep your panel clean.
  - **Playing / Open**: Appears on your bar with play state (`󰐊`/`󰏤`), `Artist - Song Title`, and a red heart icon (``) if liked.
  - **Left Click**: Play / Pause track.
  - **Right Click**: Toggle interactive mini-player pop-up window.
  - **Middle Click**: Toggle Like / Unlike for the current track.
  - **Scroll Wheel Up / Down**: Adjust volume smoothly.

- **Pop-up Mini-Player**:
  - **Album Cover**: High-res album art (75% width). Click artwork or title to bring the main Omatunes window to the foreground.
  - **Transport Controls**: Shuffle (``), Previous (``), Play/Pause (``/``), Next (``), and Repeat (``). Active mode buttons illuminate in your system accent color.
  - **Volume Slider**: Interactive volume control bar.

---

## Keybindings

These fire whenever the Omatunes window has focus:

| Key | Action |
|---|---|
| `Space` | Play / Pause |
| `→` / `←` | Seek +5s / −5s |
| `n` / `p` | Next / Previous track. Double-click `n` within 250 ms to jump back one track |
| `s` | Toggle Shuffle |
| `r` | Toggle Repeat |
| `+` or `=` | Volume +5% |
| `-` | Volume −5% |
| `E` | Edit metadata for the selected track(s) |

The full list — including focus navigation and dialog shortcuts — is in the [Keybinding Reference](USER_MANUAL.md#keybinding-reference) in the User Manual.

---

## License

MIT — see [LICENSE](LICENSE).

Copyright (c) 2026 prof.dog
Copyright (c) 2026 Balthazzahr and Omatunes contributors
Copyright (c) 2026 Flavio de Vasconcellos
