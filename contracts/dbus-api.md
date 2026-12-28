# D-Bus API: org.lutrisconsole.Overlay1

> **Not used now.** This was the D-Bus API of the former Python overlay; the overlay of today has none (see `README.md` in this folder).

Bus: the user's **session bus**. Well-known name `org.lutrisconsole.Overlay1`, object `/org/lutrisconsole/Overlay1`, interface `org.lutrisconsole.Overlay1`. Machine-readable form: `org.lutrisconsole.Overlay1.xml`.

## Members

| Member | Signature | Meaning |
|---|---|---|
| property `ApiVersion` | `u`, read | Always `1` in this interface. Clients compare it before relying on anything else. |
| `GetState()` | `-> s` | JSON snapshot, see below. |
| `OpenOverlay()` | | Show the overlay (no focus grab). No-op if already visible. |
| `CloseOverlay()` | | Hide the overlay. No-op if hidden. |
| `ShowLibrary()` | | Bring up the console UI library (the overlay service launches or raises it). |
| `StopGame(s game_key) -> b` | | Ask the service to stop the game with that key (SIGTERM to the game's own PIDs, then escalate). `true` if a matching running game was found and the stop was started; `false` for an unknown key or a game that cannot be stopped. |
| `ApplyProfile(s profile_id) -> b` | | Apply a controller profile. `true` on success, `false` for an unknown profile or when the input backend is unavailable. |
| signal `GameStarted(s game_json)` | | A game started (however it was launched). `game_json` is a game object. |
| signal `GameStopped(s game_key)` | | A game ended. |
| signal `OverlayVisibilityChanged(b visible)` | | The overlay was shown or hidden. |

### JSON shapes

Game object (`game_json`, and the `game` field below): `{"key": "<stable id, e.g. lutris:12 or steam:1234>", "name": "...", "runner": "linux|wine|steam|...", "pids": [int], "started_at": <unix seconds>}`. Unknown fields must be ignored.

`GetState()` returns `{"api_version": 1, "overlay_visible": bool, "game": <game object> | null, "profile": "<profile id>" | null}`. Further running games, if any, may appear in an added `games` array.

## Versioning rule

- Inside `Overlay1` changes are **add-only**: new methods, signals, properties, and new JSON fields. Existing members never change signature or meaning.
- A breaking change means a new name, `org.lutrisconsole.Overlay2` (new interface, object path `/org/lutrisconsole/Overlay2`). The service may export both for a while.
- Clients read `ApiVersion` first. If it is higher than they know, they still use only members they know; a version mismatch shows a notice, never an error.
- JSON consumers ignore unknown fields.

## Clients must treat the service as optional

The console UI works without the overlay service. A client connects lazily, treats `ServiceUnknown`, `NameHasNoOwner`, timeouts and a vanished name as "service absent", hides overlay-only UI, and reconnects on `NameOwnerChanged`. Calls never block the UI thread; use a short timeout (about 2 s).
