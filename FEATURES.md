# Design

## Strategy

Hooks only, no mixins, so the mod keeps working across Nightlies.

While a soundtrack profile is active, the mod answers the `music` hook with nothing and plays its own pick
on the Music channel. It holds a handle to that sound, so it knows exactly which song is playing.
`play_sound` refuses any other Music-channel sound. In the Vanilla profile the mod changes nothing.

Vanilla events pick a random file, so the mod's `sounds.json` declares one event per file. It references
Minecraft's own audio and contains none.

## Modules

| Path | Role |
| --- | --- |
| `src/lib.rs` | Hooks; connects the game to the parts below |
| `src/music/metadata.rs` | Track, collection, source |
| `src/music/registry.rs` | Discovery |
| `src/music/profiles.rs` | Eligibility, weights, delays |
| `src/music/selector.rs` | Weighted pick avoiding recent tracks |
| `src/music/manager.rs` | Playback state machine, independent of the game |
| `src/music/vanilla.rs` | Generated track table |
| `src/config.rs` | Settings and JSON |
| `src/commands.rs` | `/music` |
| `src/import.rs` | Resource pack builder |
| `src/ui/` | Screen layout (pure), drawing, popup |

## Selection

Eligible means the profile takes the track's collection, the track is on, and its weight is above 0. The
pick is weighted, and up to half of the eligible tracks (at most 12) that played most recently sit out. A
track that fails to start three times is left out until resources reload. On the title screen the pick is
limited to the eligible menu songs, if there are any.

| Frequency | Delay in a world | On the title screen |
| --- | --- | --- |
| Vanilla | 10 to 20 min | 1 to 30 s |
| Often | 1 to 3 min | 1 to 3 min |
| Nonstop | 1 s | 1 s |
| Custom | your range | your range |

## Settings file

```json
{
  "version": 1,
  "profile": "c418_xbox360",
  "frequency": "vanilla",
  "delay_min_seconds": 60,
  "delay_max_seconds": 180,
  "notifications": true,
  "tracks": {
    "horizon_soundtrack:t.game.sweden": { "weight": 8 }
  }
}
```

Only changes from the defaults are stored per track: `enabled`, `custom`, `weight`, `collection`.

## UI

One screen: Now Playing and Skip; profile, frequency and popup buttons; search and filter; a paged track
list (on/off, weight, collection, play); Import, Reset and Done. Input hooks only read the game, so clicks
are queued and applied on the next tick.
