# API gaps

Checked against Horizon `11cd443`. Horizon's source was not modified. Each item lists the smallest change
that would close it.

| Missing | Effect | Smallest upstream change |
| --- | --- | --- |
| Which file a sound event picked, or a way to play one file of an event | Arbitrary pack tracks need an import step; packs that replace files show vanilla titles | A client host call listing an event's files and playing one (the client already has `MusicManager::play_track` and a track registry) |
| Opening a mod screen on the title screen | No settings or import from the title screen | Let `mod_screen_open` work over title screens |
| Reading Music volume and Music Frequency options | The game's frequency option is ignored | Add them to `audio_options` |
| A mod toast | The popup is drawn by the mod | A host call to show a toast |
| Which resource pack supplied a resource | Source shows a namespace | Return the pack ID with `resource` |

## Native alternative

A native mixin on `MusicManager::start_playing_with` could reach per-file selection without upstream
changes. It was not used: it ties the mod to the game's internals and would need checking against each
Nightly.
