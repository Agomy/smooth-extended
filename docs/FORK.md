# Keeping this fork next to the original

This fork follows [fursonek/smooth](https://github.com/fursonek/smooth). The less of its code we touch, the less there is to do when it moves on.

## How to add something

- New things go into files of their own: rules into `core`, Windows into `platform`, and what is done and drawn into `shell/src` and `shell/src/views`.
- The files of the original only get a short call to them. `answers.rs` in each of these places is the pattern: one variant of an enum, one arm
  of a `match` and one field in `State`, but no logic between the lines of the original.
- What is already spread over its files moves out when it is worked on anyway, not for its own sake.

## How to take over a new version

- Merge the tag of the original into the branch, in small steps: its branch `next` can be tried before there is a release.
- `git config rerere.enabled true` once per clone: Git then settles a conflict the way it was settled the last time. Look at the result all the same.
- In `Cargo.toml` and `Cargo.lock` take over changes one by one. Our dependencies have more features switched on.
- Its bug fixes come in even where our solution wins. Read what it changed there before leaving it out.

## Where ours wins

When both have changed the same thing, keep ours, unless the original can by now do all that ours does:

| What | Where |
|---|---|
| Badges as notches around the icon | `compose/src/glow.rs`, `views/bar.rs` |
| Nine fine bars for music, and the song as light around the pill | `compose/src/parts.rs`, `compose/src/glow.rs` |
| Joined and taskbar shapes, and a shape for each screen | `shell/src/layout.rs`, `shell/src/overlay.rs`, `core/src/config.rs` |
| Light under apps that make sound | `core/src/sound.rs`, `views/bar.rs` |
| Players as a deck of cards | `core/src/deck.rs`, `views/home.rs` |
| Dashboard and its recording | `core/src/dash.rs`, `shell/src/dash.rs`, `views/dash.rs` |
| One set of marks for what is too much | `core/src/strain.rs` |
| Batteries of devices, and the light while one is charged | `core/src/gear.rs`, `core/src/drain.rs`, `core/src/refill.rs`, `platform/src/gear.rs`, `compose/src/charge.rs`, `views/charging.rs` |
| Buttons of notifications, and a sound for silent ones | `answers.rs` in `core`, `shell` and `views`, `platform/src/answer.rs` |
| What takes up the space on a drive, and the way to the Recycle Bin | `space.rs` in `core`, `platform`, `shell` and `views`, `core/src/tiles.rs`, `platform/src/trash.rs` |
| Tabs of Explorer among the pictures of its windows | `tabs.rs` in `core`, `platform`, `shell` and `views` |
| The threads of a program on the dashboard | `views/threads.rs`, `Work` in `core/cores.rs` |
| Bars, sliders and rings that glow | `views/light.rs` |
| Updates come from this fork | `core/src/release.rs` |

In everything else the original wins.
