# The bridge between the interface and the app

The app (Rust) owns the truth and writes it to `ui.shared(key)`. The interface
(Luau) reads it and asks for things with `ui.invoke(name, arg)`. The interface
never talks to Spotify. It never writes a shared key except where a line below
says it may.

Everything is optimistic: the app writes the result of an action to the shared
state in the same frame, before Spotify answers. The interface needs no
guesses of its own.

Pins, folders, Jam, Blend and the rest of the account are in
[bridge/account.md](bridge/account.md), Spotify's DJ in
[bridge/dj.md](bridge/dj.md), what is done to several songs at once in
[bridge/many.md](bridge/many.md), and local files in
[bridge/local.md](bridge/local.md).

Images are `https://` URLs. The app's fetcher loads and caches them, so pass
them straight to `ui.image { src = … }`. Times are milliseconds. A missing
value is `nil`, so every field marked `?` can be absent.

## Shared state

| Key | Value |
| --- | --- |
| `session` | `{ status, name?, image?, message?, client_id?, problem? }`. `status`: `starting`, `signed_out`, `signing_in`, `connecting`, `ready`, `failed`. See [Signing in](#signing-in) |
| `playlists` | the sidebar, in order: `{ id, uri, name, image?, owner?, mine, can_edit, depth, folder }`. `mine`: the listener owns it, and may rename and delete it. `can_edit`: they may change its songs, also in one shared with them. `id` is unique per row. `folder = true` is a heading, with its playlists after it at `depth + 1` |
| `page` | the open page, see below. `nil` before the first one opens |
| `rows` | the open page's songs, one item per position, see below |
| `chips` | the chips over the songs, see below. `nil` when the page has none |
| `player` | what is playing, see below |
| `position` | `{ ms, stamp, running }`: the position at the moment it was written. `stamp` only counts the writes: it is not a time. While `running`, the interface moves the bar on by itself, counting from when the value arrived |
| `queue` | the next songs: `{ id, uri, name, artists, artist_uri?, by?, album_uri?, image?, explicit?, duration_ms, liked, queued }`. `by` as in `rows` |
| `notice` | `{ id, text, tone }`, a short message. `tone`: `info` or `error` |

`page`:

```luau
{
	uri: string,          -- "spotify:playlist:…", "spotify:collection" for Liked Songs
	kind: string,         -- "playlist", "liked", "local", "album", "artist"
	title: string,
	description: string?,
	owner: string?, owner_image: string?,
	artist_uri: string?,  -- an album's artist
	public: boolean?,     -- a playlist's, once known: for "Edit details"
	image: string?,       -- the square cover
	header_image: string?,-- a wide picture made for the header
	color: string?,       -- "#rrggbb", picked from the cover
	total: number,        -- songs in the page, loaded or not
	duration_ms: number?, -- of the whole page, once known; a filter does not change it
	loading: boolean,     -- nothing to show yet: draw skeletons
	error: string?,
	saved: boolean?,      -- in the library
	filter: string,       -- the text its songs are filtered by, "" for none
	sort: string, descending: boolean, -- "custom", "title", "artist", "album", "added", "duration"
}
```

`rows`, `total` items long from the start. A row not loaded yet is
`{ id, position, loaded = false }`:

```luau
{
	id: string,           -- unique in the page, even for a song that is in it twice
	position: number,     -- from 0, its place in the playlist
	loaded: boolean,
	uri: string, name: string,
	artists: string,      -- "A, B"
	artist_uri: string?,  -- the first artist
	by: { { name: string, uri: string? } }?, -- each artist, in order. Only when there are several: one artist is `artists` and `artist_uri`
	album: string?, album_uri: string?,
	image: string?,       -- small cover
	duration_ms: number,
	added: string?,       -- "3 days ago", "12 Mar 2024"
	explicit: boolean, playable: boolean, liked: boolean,
}
```

`chips`:

```luau
{
	kind: string,         -- "tuning" (Spotify rebuilds the playlist) or "filter" (narrows Liked Songs)
	items: { { id: string, label: string, icon: string? } }, -- icon: "video"
	selected: string?,    -- one at a time
	pending: string?,     -- asked for, not answered yet: show a spinner on it. While a chip is being cleared, its id, with `selected` nil
}
```

`player`, `nil` until a song has played:

```luau
{
	uri: string, row: string?, -- `row`: the id in `rows` it plays from, if that page is open
	context: string?,     -- the uri of the page it plays from
	name: string, artists: string, artist_uri: string?,
	by: { { name: string, uri: string? } }?, -- as in `rows`
	album: string?, album_uri: string?,
	image: string?, large_image: string?, color: string?,
	duration_ms: number,
	playing: boolean,     -- the listener's wish: true while a song is still loading
	explicit: boolean?,
	waiting: boolean,     -- slow to start: show a spinner
	shuffling: string,    -- "off", "on", "smart"
	smart: boolean,       -- a press on shuffle can lead to Smart Shuffle
	["repeat"]: string, -- "off", "all", "one"
	liked: boolean,
	volume: number,       -- 0 to 1
	device: string?,      -- set when another device is playing
	dj: string?,          -- set while the DJ talks: its words, or "" if not known
}
```

## Actions

| Action | Argument | |
| --- | --- | --- |
| `sign_in` | `{ client_id }` | see [Signing in](#signing-in) |
| `cancel_sign_in`, `sign_out` | | |
| `open` | `{ uri }` | writes `page`, `rows` and `chips` |
| `retry_page` | | after `page.error` |
| `refresh_page` | | reads the open page again, whatever it is. What shows stays until the answer is in |
| `rows_shown` | `{ first, last }` | the items of `rows` on screen, counted from 0 as they are listed now, so those load first. Send at most every 80 ms |
| `play_row` | `{ id }` | plays the page from this row |
| `play_page` | `{ shuffle? }` | |
| `toggle`, `next`, `previous` | | |
| `seek` | `{ ms }` | on release, not while dragging |
| `volume` | `{ value }` | while dragging, 0 to 1 |
| `shuffle_step` | `{ uri? }` | one press of a shuffle button: off, on, Smart Shuffle where it is offered, off. With the `uri` of a page or place it is for that one: if it plays the music follows, otherwise it counts from when it is played. Without, it is for what plays |
| `shuffle` | `{ on }` | plain shuffle, for controls that know two states |
| `repeat` | `{ mode }` | |
| `like` | `{ uri, on }` | a song. For several see [bridge/many.md](bridge/many.md), as for all actions on songs |
| `save_page` | `{ uri, on }` | |
| `queue_add` | `{ uri }` | |
| `chip` | `{ id }` | the selected one's id clears it |
| `filter` | `{ text }` | songs of the open page |
| `sort` | `{ by, descending }` | |
| `copy_link` | `{ uri }` | |

## The rest of the app

A key is `nil` until its data has been asked for, and its screen draws
skeletons meanwhile. A shelf that could not be read is left out: it never
shows an error in the middle of a page.

An item on a shelf, in the library or in a search result is a **card**:

```luau
{
	id: string,           -- unique in its list
	uri: string,          -- `open` takes it, whatever it is; a song's plays
	kind: string,         -- "playlist", "album", "artist", "show", "episode", "song", "liked", "local"
	title: string,
	subtitle: string?,    -- "Album · 2024", "Artist", "Playlist · Robin"
	image: string?, round: boolean, -- artists are round
	saved: boolean?,      -- in the library
	added: number?, played: number?, -- ms since 1970, for sorting the library
}
```

| Key | Value |
| --- | --- |
| `library` | `{ playlists?, albums?, artists?, shows?, failed? }`: lists of cards, each `nil` until read. `failed` names the lists that could not be read, `{ albums = true }`; `library_shown` tries again. Folders stay in `playlists`, the key above |
| `nav` | `{ back: boolean, forward: boolean, uri: string }`: whether there is somewhere to go, and where one is. Besides pages there are two places: `spotify:home` and `spotify:search`. `open` takes them, `go` returns to them, and `page` is `nil` there |
| `home` | `{ greeting, recent: {card}, shelves: { { id, title, items: {card} } }, loading, error? }` |
| `search` | `{ text, loading, error?, top?: card, songs: {row}, artists, albums, playlists, shows, episodes: {card} }`. A row is as in `rows`. Results of older text never replace newer ones |
| `artist` | for `page.kind == "artist"`: `{ uri, following: boolean?, listeners: number?, releases: { { id, title, items: {card} } }, related: {card} }`. Its popular songs are `rows` |
| `lyrics` | `{ uri, status, synced, lines: { { ms: number?, text } } }`. `status`: `loading`, `ready`, `none` (the song has none), `failed` (they could not be looked for: offer `lyrics_retry`). Read only while a view of it is open |
| `devices` | `{ { id, name, kind, active, here, volume? } }`. `kind`: `computer`, `phone`, `speaker`, `tv`, `cast`, `other` |
| `friends` | `{ { id, name, image?, song, artists, uri, playing, context?, context_name?, at } }`. `at` is in milliseconds since 1970. `playing`: right now, as far as Spotify says |

`rows` gains `plays: number?` (album and artist pages), `disc: number?`
(albums with several) and `added_by: { name, image? }?` (shared playlists).
`page` gains `can_edit: boolean`, `mine: boolean`, `year: string?` and `kind_label: string?`
("Album", "EP", "Single", "Public Playlist"). `kind` may also be `show`,
whose `rows` are its episodes.

An `id` in `queue` stays with its song while it moves up.

| Action | Argument | |
| --- | --- | --- |
| `go` | `{ by }` | `-1` back, `1` forward. The page comes back at once, from memory |
| `library_shown` | `{ kind }` | `albums`, `artists` or `shows`: reads that list. The sidebar mixes them all, so each is asked for as the listener comes in |
| `home_shown` | | reads Home, or freshens it when it is old |
| `search` | `{ text }` | at each keystroke: the app waits for a pause. `""` clears |
| `play_uri` | `{ uri }` | plays a card without opening it |
| `play_song` | `{ uri }` | plays a song from a search result |
| `radio` | `{ uri }` | plays a station for a song, album, artist or playlist |
| `follow` | `{ uri, on }` | an artist |
| `queue_play` | `{ id }` | jumps to that song |
| `queue_remove`, `queue_clear` | `{ id }`, nothing | only songs the listener added |
| `queue_move` | `{ id, before? }` | before that id, or last |
| `lyrics_shown` | `{ on }` | |
| `lyrics_retry` | | after `status = "failed"`. The network coming back does it by itself |
| `devices_shown` | `{ on }` | looks for devices while on |
| `use_device` | `{ id }` | moves playback there |
| `playlist_new` | `{ name, uris?, public? }` | opens it. Private unless `public = true` |
| `playlist_edit` | `{ uri, name?, description?, public? }` | |
| `playlist_add` | `{ uri, uris }` | |
| `playlist_remove` | `{ id }` | the row of the open page |
| `playlist_move` | `{ id, before? }` | rows of the open page |
| `playlist_delete` | `{ uri }` | takes it out of the library |

## Signing in

Spotify wants everyone to bring their own (free) developer app, so the
sign-in screen asks for its Client ID once: 32 characters, `0-9a-f`.
`session.client_id` holds the one used last, to fill the field with. The
screen says where to get it: make an app at
`https://developer.spotify.com/dashboard`, give it the redirect address
`http://127.0.0.1:8989/login`, tick "Web API", copy its Client ID.

`sign_in` opens the browser, up to twice: once for the library, once for
playing music on this computer. `status` is `signing_in` all the while, and
`message` says what to do now. `problem` is set after a sign-in that did not
work, with `status` back at `signed_out`:

| `problem` | |
| --- | --- |
| `client_id` | the Client ID is not one, or Spotify does not know it: mark the field |
| `account` | the account may not use that app: it is another account's, or has no Premium |
| `expired` | sign in again |

`message` then has the words for it. `failed` means Spotify could not be
reached: `message` says why, and `sign_in` with `session.client_id` tries again.
