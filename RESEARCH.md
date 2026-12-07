# Research

Audited against Horizon commit `11cd4438f756aa5ed1fb90802dfde0cf7a9e38be` (Nightly 2026-12-06), the
installed build. Source: https://gitlab.com/horizon-rust/horizon.

## Mod format

- One Rust crate implementing `mod_api::Hooks`. A `.hmod` is a zip of source and assets that the launcher
  compiles on the player's machine against a prebuilt game.
- No build scripts or Cargo features. Registry dependencies need a `Cargo.lock` that matches the game's
  versions for shared packages.
- A mod using only hooks carries forward to later Nightlies while those API items are unchanged.

## How vanilla music works

Every client tick, `tick_music` picks the situation's music, offers it to the `music` hook, and ticks
`MusicManager`. A music sound event picks a random file from its pool. No hook says which file was picked
or when a sound ends. `en_us.json` names every vanilla music file `Composer - Title`, which gives reliable
composer data: 92 tracks, 44 by C418.

## APIs used

| Need | API |
| --- | --- |
| Silence vanilla choice | `music` hook |
| Play and follow a track | `play_local_sound`, `SoundRef::state/stop` |
| Block other music | `play_sound` hook, `sound_source_stop` |
| Discovery | `sound_events`, `translate`, `resource` |
| Settings | `config_files` |
| Commands | `register_client_commands`, `command` |
| Keys | `register_key_mapping`, `consume_click` |
| Screen | `mod_screen_open/close`, `screen_render_post`, screen input hooks, `client::widgets` |
| Popup | `render_gui_post` |
| Import | `instance_dir` and `std::fs` |

## Verified in the engine source

- `play_sound` reports the sound event ID that was asked for.
- With no situational music, `MusicManager` starts nothing and leaves mod sounds alone.
- Music and UI sounds keep playing while the game is paused.
- `mod_screen_open` works only over a world.
- A level change stops all sounds, so mod handles read `Stopped`.
- Host calls are limited by phase, and a call in the wrong phase panics the game. `config_files`,
  `instance_dir`, `chat_line` and `mod_screen_open` are refused during `client_setup`. The client enters
  its runtime phase before any screen, input or tick hook.

## Tooling notes

- `horizon-launcher native-lock` resolved a `unicode-ident` newer than the prebuilt game's, and
  `native-build` refused it. Seed the lock from the game's lock (`tools/package.sh`).
- Files with the executable bit are refused in packages, which affects NTFS and exFAT drives.
- Horizon starts only through the launcher's Play with a signed-in account, so no isolated in-game run was
  possible.

## Reference projects

Used as feature references only. No code or assets were copied.

| Project | Licence as listed | Notes |
| --- | --- | --- |
| [Music Machine](https://modrinth.com/mod/music-machine) | MIT (Modrinth) | No LICENSE file seen in the root of its [repository](https://github.com/misikonik/Music-Machine) |
| [Zac's Music Control](https://www.curseforge.com/minecraft/mc-mods/zacs-music-control) | MIT (CurseForge) | No source repository linked on its page |
