# The bridge: Spotify's DJ

This adds to [the bridge](../bridge.md), and its rules hold here too.

DJ is `spotify:playlist:37i9dQZF1EYkqdzj48dyYq`. It comes as a card on Home
("Made For You"), in search and by a link. It is no list of songs: Spotify
makes the next few while it plays, and a voice speaks between them.

## Playing it

`open` with its address opens its page **and** plays it. `play_uri` plays it
without the page, `play_page` from its page. When it plays already, all three
leave it alone, and when it is paused they go on with it. `go` to its page
only shows it.

All of it goes for whatever the engine says plays, not only for what was
pressed here: DJ started from Spotify's own app on this computer is DJ here
as well, and a song shown as from another page moves to DJ once the engine
says so.

It starts with a set of its own choosing each time: Spotify does not let one
pick the first song.

## Shared state

| Key | Field | |
| --- | --- | --- |
| `page` | `is_dj: boolean?` | `true` on DJ's page. Draw no song list and no empty one, no search, sort or shuffle: the header, the play button, and "Let DJ pick". `loading` is false from the start, `total` stays 0 and `error` is never set. `title` is there at once; `description`, `image` and `color` as far as they are known |
| `player` | `is_dj: boolean?` | `true` while DJ plays, a song the listener queued in between included |
| `player` | `dj: string?` | set while the voice speaks: its words, or `""` while they are not known. Take `""` as "DJ is talking". The words can come a moment after it |
| `player` | `dj_asked: boolean?` | `true` from the press until the first song is known, and while DJ picks another mood. The song in `player` is still the old one: show "DJ" and "Picking your music" in its place. With nothing on before, `player` is a stand-in with DJ's address, the name "DJ" and no duration |

While `player.dj` is set the song stands still: `position.running` is false
and `player.playing` stays true. `toggle` pauses the voice too, `next` skips
it with its song, and `seek` cuts it short.

While `player.is_dj`, `shuffle` is false and `repeat` is `"off"`, and their
actions do nothing: draw both disabled. What the listener had set before
comes back with the next thing they play. Smart Shuffle is off as well.

`queue` holds the songs of this set, as far as Spotify has made it. It grows
while DJ plays. Songs the listener adds play in between, and DJ goes on after.

## Action

| Action | Argument | |
| --- | --- | --- |
| `dj_next` | | "Let DJ pick", the button with the DJ's sign: another mood, artist or time. The voice says which. Only while `player.is_dj`; starts DJ when it does not play |

## What needs no action

DJ goes on where it stopped, after a restart of the app as well, with the
song at its second. When Spotify has dropped that set by then, DJ starts a new
one instead, from the beginning of its first song and without the voice's
first line.

When DJ is started while the music rests on another device, it starts here.
When nothing comes of a press for 15 seconds after the player got it,
`notice` says so and the old song is back.

Crossfade and Mix pause while DJ plays: the voice belongs between two songs.

## Looking into it

With `RUST_LOG=info,spotium=debug,spotium_engine=debug` the log says, without
any names or words: `DJ is asked for`, `playing from DJ: 4 songs next, 5 with
a line for the DJ`, `shown as from Liked Songs, but plays from DJ`,
`DJ goes on with a new set`, `DJ did not start in time` and `DJ was not
started: another device plays`.

## What is not possible

- **Asking for something.** Spotify's own app takes a spoken or typed wish
  ("play something for the gym"). What Spotium plays through has no way to
  send one, so there is no text field: `dj_next` is the only way to steer.
- **Choosing the mood.** Spotify picks where `dj_next` goes, and does not
  say beforehand.
- **Another device.** Spotify's own app on a phone or computer runs its own
  DJ. From here it can be paused, skipped and moved in its volume, and
  `player.is_dj` is set as far as Spotify says so. `player.dj` stays `nil`,
  and starting DJ or `dj_next` while that device plays is refused with a
  notice that names it.
- **The DJ's voice off, or in another language.** Spotify decides both by
  the account.
- DJ needs Premium and a country Spotify offers it in. Without either it
  does not start, and a notice says so.
