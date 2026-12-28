# Spotium

A small, fast, native Spotify player for the Mac. It needs Spotify Premium.

**Spotium is built on two other projects:**

- **[Spotifast](https://github.com/crmne/spotifast)** by Carmine Paolino. The engine in `crates/engine`, which does
  the signing in, the requests and the playback, comes from there.
- **[Zeron](https://github.com/zeronsh)**. The window and every screen run on [zgx](https://github.com/zeronsh/zgx),
  and parts of the interface kit in `ui/ds` come from Zeron.

Both are MIT, and their notices are in [`licenses/`](licenses). Playback itself is
[librespot](https://github.com/librespot-org/librespot), with Spotifast's fixes.

> Spotium is unofficial. It isn't made, approved or supported by Spotify, and using an unofficial player may be against
> Spotify's terms. Use it at your own risk. "Spotify" is a trademark of Spotify AB.

## What it does

- Streams up to 320 kbps, without gaps, with an equaliser, normalisation and a choice of output device
- Your library, folders, playlists and Liked Songs, with filtering and sorting
- Home, search, artists, albums, podcasts, lyrics, friend activity and listening history
- Queue, radio, a mini player, full screen, a menu bar item, media keys and Now Playing
- Plays on other devices with Spotify Connect and Google Cast
- Local files from a folder on your Mac
- Themes, your own background picture, and Cmd+K to find anything

Some features copy what Spotify's own app does and may not work on every account: the DJ, Smart Shuffle, chips over a
playlist, shared pins, Jam, Blend, and importing files to your account.

It can't do downloads for offline listening, lossless, music videos or audiobooks, because Spotify only gives those to
its own app.

## Build it

You need a Mac with Xcode's command line tools and [Rust](https://rustup.rs). The right Rust version is picked up from
`rust-toolchain.toml`.

```sh
cargo build --release
packaging/macos/bundle.sh target/release/spotium Spotium.app 0.1.0
open Spotium.app
```

The app is signed for your own Mac only. macOS sees each new build as a different app, so it asks again for access to
the keychain, where your sign-in is kept. To avoid that, set `SPOTIUM_SIGN` to one of your own signing identities
before running `bundle.sh`.

## Try the interface without an account

The demo uses invented songs, so it needs no sign-in. Install [zgx](https://github.com/zeronsh/zgx) first:

```sh
cargo install zgx-script --version 0.4.1 --bin zgx
cargo install zgx-run --version 0.4.1
cd ui && zgx run demo.luau
```

## How it's put together

| Folder | What's in it |
| --- | --- |
| `crates/engine` | Playback, sign-in and Spotify requests. No interface code |
| `crates/app` | Opens the window, turns engine events into shared state and carries out the interface's actions |
| `ui/` | Every screen, in Luau |
| `docs/bridge.md` | The contract between `ui/` and `crates/app` |

## Tests

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets
cargo test --workspace
cd ui && zgx check . && zgx lint . && zgx test
```

`zgx check` needs [luau-lsp](https://github.com/JohnnyMorganz/luau-lsp/releases) 1.70.1 on your `PATH`; 1.71.0 cannot read the types of zgx 0.4.1.

## Licence

MIT, see [LICENSE](LICENSE). The code from Spotifast and Zeron keeps its own notices in [`licenses/`](licenses), and so
does the Chromecast test data from Chromium's Open Screen (BSD 3-Clause).
