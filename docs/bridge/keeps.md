# The bridge: what a listener keeps

What Spotifast does for its listener and Spotium's first version did not.
It adds to [the bridge](../bridge.md) and changes what is written here.
Everything shows at once. A failure takes it back with a `notice`.

## Shared state

| Key | Value |
|---|---|
| `online` | boolean: whether this Mac has a network. `true` from the start |
| `duplicate` | a question before adding songs a playlist already has, `nil` when there is none: `{ uri, name, have, total, songs: { string } }`. `uri` and `name` are the playlist's, `have` of `total` songs are in it already, `songs` holds the names of those. `duplicate_answer` answers |
| `cover` | the new cover of a playlist before it is sent, `nil` when none was chosen: `{ uri, status, image?, error? }`. `status`: `choosing`, `ready`, `sending`. `image` is a picture on this Mac: draw it over the page's. Without an `image` only `error` is worth showing, and `cover_save` does nothing |

`page` gains `can_hide: boolean`: songs can be hidden in it (a playlist made
by Spotify). A row of `rows` gains `hidden: boolean?`: draw it dimmed. A
hidden song is not played from the page. Hiding one that is coming up already
does not take it out of the queue.

While a cover is sent, and until Spotify hands it out, `page.image` and the
`image` of the playlist's cards are the new one by themselves. They have an
address like any picture.

Offline while it connects, `session.message` says so. The sign-in stays, and
Spotium goes on by itself once the network is back.

Questions in `duplicate` come one after another. For a playlist that was not
read yet, Spotify looks first, so the question can come a moment later.

`rows` of Liked Songs show from the disk at once, like those of a playlist,
and change where Spotify says otherwise.

## Actions

| Action | Argument | |
|---|---|---|
| `queue_next` | `{ uri }`, `{ uris }` or `{ ids }` | plays right after this song, before the ones added earlier. A song, an episode, or an album in its order |
| `queue_add` | `{ uri }`, `{ uris }` or `{ ids }` | after the ones added earlier. An album works too |
| `queue_save` | `{ name? }` | the song that plays and all in `queue`, as a new playlist, which opens. Without a name it is called after the day |
| `playlist_add` | `{ uri, uris }`, more in [many.md](many.md) | as before, but asks in `duplicate` when the playlist has one of the songs. The others wait for the answer too |
| `duplicate_answer` | `{ add }` | `add`: `all`, `new` (only those not in it yet) or `none` |
| `song_hide` | `{ uri, on }` | a song of the open page, where `page.can_hide` |
| `cover_choose` | `{ uri, path? }` | a playlist of the listener's. Opens the Mac's file window. With `path` it takes that file, for one dropped on the cover |
| `cover_save` | | sends the chosen one, once |
| `cover_drop` | | forgets the chosen one |
| `friends_shown` | `{ on }` | while the list of friends can be seen |

The same `queue_add` or `queue_next` twice within a second and a half counts
once: that is a double click.

## What needs no action

**Where it stopped.** The song that played last is in `player` when the app
starts, paused at its second, with its queue, and `nav` is where it was. No
sound starts by itself: `toggle` goes on from there. It is kept for each
account in a file of its own and forgotten on `sign_out`. When something
plays on another device already, that is shown instead.

`toggle` also plays again after the last song or after the player stopped,
and the media keys go on with the last song like `toggle` and `next`.

**A song that cannot play** says why in a `notice`. After three of them
within 20 seconds Spotium connects to Spotify again, once a minute at most.

**The network coming back** reads again what could not be read: the open
page, the lists, Home, friends and lyrics.

**Repeat one** ends when the listener picks another song, and becomes repeat
all, as in Spotify.

**Sorting**: `page.sort` and `page.descending` are as the listener left them
the last time that page was open. A filter is not kept.

**Friends** are read every 15 seconds while the window can be seen and
`friends_shown` is on, and every three minutes otherwise. Spotium gets no
push for them.

**The queue of another device** leaves out the songs Spotify repeats to fill
it when repeat is off. "Play next" there comes after the songs added before:
Spotify takes no other place.

## Files

In the state folder: `resume.json` and `sorts.json`, each for the account
that made it. Pages, songs and seconds only. A file that cannot be read
counts as none.
