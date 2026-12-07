<img src="icon.png" width="128" alt="A spinning record and a music note">

# Horizon Soundtrack Control

*Your soundtrack, your rules.* Version 1.0.0, by **Agentpuggles**.

A client-side music manager for [Horizon](https://gitlab.com/horizon-rust/horizon), the Rust rewrite of
Minecraft Java Edition 26.3. By default it plays only C418 and Xbox 360 Edition music, everywhere, and
shows which song is playing.

This is an independent project. It is not an official port of, or endorsed by, Zac's Music Control, Music
Machine, Horizon, Mojang or Microsoft. It contains no music. The artwork is original.

> **Status:** runs in Horizon Nightly 2026-12-06. Not every feature has been checked in game, see
> [Testing status](#testing-status).

## Features

- Profiles: **C418 + Xbox 360** (default), **C418 Only**, **Custom**, **Vanilla**.
- The same rules in every game mode, dimension, biome, weather and time of day, and on the title screen.
  When nothing is eligible you get silence, never a fallback to other music.
- The title screen plays the menu songs (Beginning 2, Floating Trees, Moog City 2, Mutation). If your
  profile allows none of them, it picks from everything else the profile allows. They can also play in a
  world.
- An animated Now Playing popup with a spinning record, and a Now Playing card in the settings screen.
- Colour-coded collections: teal for C418, green for Xbox 360, orange for other, grey for unknown.
- Track library with search, filters, on/off, weights 0 to 10, collection classification and "play now".
- Frequency: Never, Vanilla, Often, Nonstop, or your own delay range.
- Import your own `.ogg` files as tracks.

Music discs by C418 are listed but off until you turn them on. Jukeboxes, note blocks, ambient sounds and
sound effects are not touched.

## Requirements

- Horizon Nightly 2026-12-06 (`11cd443`) or a later build that still fits the mod API it uses.
- The Horizon launcher, which compiles the mod on your machine. Native mods are **not sandboxed**: the
  launcher asks you to allow native code. The build also compiles the `serde_json` crate and its
  dependencies, and the launcher lists their build scripts.
- Servers do not need the mod.

## Install

**From GitHub:** give the Horizon launcher this link, either on its Mods page or on the command line, then
**Build** and **Play**. Read the native code notice first. If you have never allowed native mods, the
command stops and says so: allow them in the launcher under Settings, Storage.

```sh
horizon-launcher mods add-github https://github.com/Agentpuggles/horizon-soundtrack-control
```

**By hand:** the launcher's file drop does not accept `.hmod` files, so:

1. Download `horizon_soundtrack.hmod` from the [latest release](https://github.com/Agentpuggles/horizon-soundtrack-control/releases/latest) and copy it into `<game folder>/horizon-native-mods/` (create the folder if it
   is missing). The default instance's game folder on Linux is `~/.local/share/horizon/`.
2. Reopen the launcher's Mods page and switch the mod on. Read the native code notice.
3. Choose **Build**, then press **Play**.

To remove it, switch it off or delete the file and build again. For vanilla music without removing it, use
`/music off`.

## Using it

| Command | Effect |
| --- | --- |
| `/music` | Open the settings screen (also the **M** key) |
| `/music now` | Say what is playing |
| `/music skip` | Next song now (also ends the wait between songs) |
| `/music c418` | C418 Only |
| `/music xbox360` | C418 + Xbox 360 |
| `/music custom` | Custom |
| `/music off` | Vanilla music |
| `/music import` | Build the pack from your own files |

Keys are rebindable under Options > Controls. "Skip Song" has no key by default.

With the **Vanilla** frequency, songs in a world are 10 to 20 minutes apart, as in the game. Pick
**Often** or **Nonstop** to hear more.

In the settings screen, **On/Off** switches a track. In the Custom profile it picks the tracks Custom
plays. A weight of 0 means never. The collection button reclassifies a track.

## Xbox 360 Edition music

Minecraft Java does not include the Xbox 360 exclusive tracks, and this mod does not ship them. Use files
you have the right to use. Much of the console soundtrack is C418 music that Java already has, so those
songs play without any setup.

**Your own files:**

1. Join a world and run `/music import` once. It creates `config/horizon_soundtrack/import/` in your game
   folder, with `xbox360/`, `c418/` and `other/` inside.
2. Put Ogg **Vorbis** `.ogg` files in `xbox360/`. Titles come from the file's tags, else from a
   `Composer - Title.ogg` file name.
3. Run `/music import` again.
4. In Options > Resource Packs, turn on **HSC Imported Music**. If it is already on, press F3+T.

The pack is rebuilt from the import folder each time, so keep your originals there.

**An existing resource pack:**

- Sound events in the pack's own namespace are listed if the namespace or path is clearly music. Set their
  collection to Xbox 360 on the screen, unless the name already says `xbox360`.
- If the pack adds new files to Minecraft's own music pools, `/music import` makes each one a track under
  "Unknown". Classify them on the screen.
- If the pack replaces vanilla files, the new audio plays under the vanilla title.

## Configuration

Settings are saved to `config/horizon_soundtrack/settings.json`. An unreadable file is copied to
`settings.broken.json`, and defaults are used. **Reset** (press twice) restores the defaults.

## Known limitations

- The settings screen and `/music import` work only inside a world.
- The game's own Music Frequency option and music toast do not apply to this mod's songs. Music and Master
  volume do.
- The pack a track comes from is shown by namespace, not pack name.
- After `/music off`, vanilla music may take its usual delay before starting again.
- Per-song conditions (biome, weather and so on) from Zac's Music Control are not included: your rules are
  global.

[API_GAPS.md](API_GAPS.md) explains which of these need changes in Horizon.

## Building

```sh
cargo test                  # unit tests (needs .horizon/sdk, fetched by `cargo horizon-mod`)
bash tools/package.sh       # dist/horizon_soundtrack.hmod
python3 tools/gen_vanilla.py <prepared assets/minecraft folder>   # after a Minecraft update
python3 tools/make_art.py   # redraw the icon and record
```

## Testing status

**Tested** (37 unit tests): profile filtering, excluded music never chosen, Custom, empty lists, missing
tracks, weighting, repeat avoidance, the title screen pick, the playback state machine, settings round trip
and bad files, discovery of pack and imported tracks, the import pack and Ogg tags, command parsing, and
that screen controls fit without overlap from 320x240 up. `cargo clippy` is clean and
`horizon-launcher native-build` builds the mod against the Nightly.

**Seen in game:** the mod loads and saves its settings, and the settings screen opens.

**Not yet confirmed in game:** the 1.0.0 artwork and animations, every command, the imported pack, and that
no other music ever slips through over long play. Errors are logged with the prefix `horizon_soundtrack:`.

**Blocked by Horizon:** see [API_GAPS.md](API_GAPS.md).

The equaliser bars are decoration: Horizon gives mods no access to the audio itself.

## Licence

MIT, see [LICENSE](LICENSE).
