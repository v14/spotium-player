# The account

Pins, folders, hidden artists, suggested songs, Jam, Smart Shuffle, shared
playlists, Blend, podcast ratings and comments, and prompted playlists. In
the style of [`../bridge.md`](../bridge.md), whose rules hold here too.

These use the requests of Spotify's own app, and none of them could be tried
yet. So **a control is drawn only when its value is there**. A key or a field
that is `nil` means "not known, or not for this account": draw nothing, not a
disabled button and not an error.

Whatever changes the account or reaches somebody else is sent once, on the
press, and never again by itself. When it fails the old state comes back with
a `notice`. The app asks no questions: the interface confirms what is hard to
undo (ending a Jam, deleting a folder, posting or deleting a comment).

## Shared state

| Key | Value |
| --- | --- |
| `account` | what can be done, and the account's lists, see below |
| `suggested` | songs that would suit the open playlist, see below. `nil` when it is not the listener's own, or when nothing came |
| `shuffling` | `{ page?, place? }`, the shuffle buttons of the open page and the open place, each `{ uri, mode, smart }`: `mode` is `"off"`, `"on"` or `"smart"`, `smart` whether Smart Shuffle is one of the button's states. `nil` where nothing is shuffled: a show, DJ |
| `mixed` | `{ uri }`: the songs Smart Shuffle put into what plays now, whatever page is open, empty without it. Mark them in `queue` and the player bar, and offer to keep one with `playlist_add` |
| `sharing` | `{ uri, pending, link? }` for an open playlist of the listener's own: an invitation to edit it can be made. `nil` otherwise |
| `jam` | the Jam the listener is in, see below. `nil` when in none |
| `blend` | `{ pending, link?, invitation? }`, see below. There once the engine is ready |
| `rating` | for an open show: `{ uri, average?, total, mine?, can_rate, pending }`. `average` is 0 to 5, `mine` 1 to 5 |
| `comments` | the comments of one episode, see below. `nil` until `comments_shown` |
| `prompted` | making a playlist from words, see below |
| `heard` | the last 50 songs that were heard, here or on another device, the newest first: `{ id, uri, name, artists, artist_uri?, by?, album_uri?, image?, explicit?, duration_ms, liked }`, `by` as in `rows`. One that played several times in a row is there once. `home_shown` freshens it |
| `local` | the songs on this Mac and the files in the account, see [local files](local.md) |

`account`:

```luau
{
	pins: { string }?,           -- uris, as they show: in the order they were pinned, a new one last. A folder is "folder:…", its `id` in `playlists`
	hidden_artists: { string }?, -- artists whose songs are not to play
	left_out: { string }?,       -- playlists left out of the listener's taste
	finished: { string }?,       -- episodes marked as finished
	folders: boolean?,           -- folders can be changed
	jam: boolean?,               -- a Jam can be started or joined
	prompted: boolean?,          -- playlists can be made from words
}
```

Pins can be: a playlist, folder, album, artist, show, `spotify:collection`
(Liked Songs). Spotify takes no pin for a playlist inside a folder, and has a
limit it does not tell: past it the pin goes back with a notice.

A song by a hidden artist that comes up by itself is skipped. One the
listener presses plays, and an album they play plays whole. This works while
the music comes from this computer.

Shuffle has three states where Spotify offers Smart Shuffle, which is in
playlists and Liked Songs, and two elsewhere. `shuffle_step` of
[bridge.md](../bridge.md) goes through them. A page keeps its own while
something else plays. With Smart Shuffle on, `play_page` starts with any of the
listener's own songs and `play_row` with that row. The state shows at once: until
Spotify's list is in, the page plays shuffled. If it cannot be had, plain
shuffle stays on and a notice says so. `play_page` with `shuffle` sets the state
as well. The engine never hears of Smart Shuffle: it gets a plain list in an
order made here.

`suggested`:

```luau
{
	uri: string,          -- the playlist
	loading: boolean,     -- the first ones, or fresh ones, are on their way
	songs: { row },       -- as in `search.songs`
}
```

`jam`:

```luau
{
	host: boolean,        -- the listener started it
	pending: boolean,     -- starting, joining or leaving
	people: { { id: string, name: string, image: string?, me: boolean, host: boolean } },
	link: string?,        -- the invitation
	qr: { size: number, runs: { { x: number, y: number, w: number } } }?,
	device: string?,      -- where the music plays
	here: boolean,        -- it plays on this computer
	queue_only: boolean?, -- guests only add to the queue
	guest_volume: boolean?, -- guests change the volume
	can_remove: boolean,  -- the listener may remove guests
}
```

`qr` is the link as a QR code: a square `size` modules wide, `runs` its dark
modules, each `w` wide and 1 high. Draw them black on white, in both themes,
with 4 modules of white around.

What Spotium can do in a Jam:

- **Host.** The music plays on this computer or on the device chosen in
  `devices`, as always. Guests see it in their Spotify app, add songs, and
  pause or skip unless `queue_only` is on. Their changes arrive in `queue` and
  `player` like changes from the listener's own phone.
- **Guest.** Spotium joins as somebody **in the same room**: the music comes
  from the host's speaker. The listener sees who is there and can leave. It
  does **not** play along at a distance, and it cannot steer the host's music
  or see its queue: how Spotify's app does both could not be read. The
  interface says so before joining: "The music plays on the host's speaker."

`blend`, whose link is good for one person:

```luau
{
	pending: boolean,
	link: string?,        -- the invitation the listener made
	invitation: {         -- one they were sent, after `blend_look`
		title: string, subtitle: string?, button: string?,
		people: { { name: string, image: string? } },
		can_join: boolean,
		uri: string?,     -- the Blend, once it can be opened
	}?,
}
```

`comments`:

```luau
{
	uri: string,          -- the episode
	loading: boolean,
	total: number,
	items: {
		{
			id: string, text: string,
			name: string, image: string?, at: number?, -- ms since 1970
			mine: boolean, pinned: boolean,
			pending: boolean, -- just written, not in Spotify's list yet
			waiting: boolean, -- not public until the show accepts it
			sensitive: boolean, -- hide the words behind a press
			likes: number,
			replies: number,
			answers: { the same, without `replies` and `answers` }?, -- after `comment_replies`
		},
	},
	more: boolean,        -- `comments_more` reads on
	can_comment: boolean, can_reply: boolean,
	sending: boolean,
}
```

A comment has at most 500 characters. Spotify's app shows its community
rules once before the first one: do that too, with a link to
`https://www.spotify.com/safetyandprivacy/platform-rules`.

`prompted`:

```luau
{
	ideas: { { id: string, text: string } }, -- to fill the field with
	making: boolean,      -- takes up to half a minute
	error: string?,       -- Spotify's own words, or ours
	open: {               -- when the open playlist was made this way, by the listener
		uri: string, prompt: string, summary: string?,
		pending: boolean,
	}?,
}
```

## Actions

| Action | Argument | |
| --- | --- | --- |
| `pin` | `{ uri, on }` | a uri, or a folder's `id` |
| `hide_artist` | `{ uri, on }` | "Don't play this artist" |
| `leave_out` | `{ uri, on }` | "Exclude from my taste profile", a playlist |
| `finish` | `{ uri, on }` | "Mark as finished", an episode |
| `folder_new` | `{ name, ids? }` | on top of the sidebar, with those rows of `playlists` in it |
| `folder_rename` | `{ id, name }` | |
| `folder_delete` | `{ id }` | what is in it stays, where the folder was |
| `sidebar_move` | `{ id, before?, into? }` | a playlist or a whole folder: before that row, or else last in that folder, or else last of all |
| `suggested_shown` | | read them: send when the end of the playlist comes near |
| `suggested_refresh` | | others |
| `suggested_add` | `{ uri }` | into the open playlist, and off the list |
| `playlist_invite` | | makes `sharing.link`, good for 7 days, and copies it. While the last one is good, pressed again it copies that one |
| `playlist_join` | `{ link }` | a pasted invitation: joins and opens the playlist |
| `jam_start` | | |
| `jam_join` | `{ link }` | `https://open.spotify.com/socialsession/…`. A short `spotify.link` has to be opened in a browser first |
| `jam_leave` | | ends it for everybody when the listener is the host |
| `jam_remove` | `{ id }` | a guest |
| `jam_queue_only`, `jam_guest_volume` | `{ on }` | the host's |
| `jam_copy` | | the link |
| `blend_invite` | | makes `blend.link` and copies it |
| `blend_copy` | | copies `blend.link` again and makes no other. It is still good for one person only |
| `blend_look` | `{ link }` | reads an invitation, joins nothing. `""` closes it |
| `blend_join` | | joins the one shown and opens the Blend |
| `rate` | `{ stars }` | 1 to 5, the open show |
| `comments_shown` | `{ uri? }` | an episode; without one it closes |
| `comments_more` | | |
| `comment_replies` | `{ id }` | |
| `comment_add` | `{ text, to? }` | the listener's own words, `to` a comment's id for a reply |
| `comment_delete` | `{ id }` | one of theirs, or their reply |
| `prompted_shown` | | reads `ideas` |
| `prompted_make` | `{ text, every? }` | `every`: `"day"` or `"week"` to have it renewed. Opens the playlist |
| `prompted_edit` | `{ text }` | new words for the open one |
| `prompted_refresh` | | the open one, now |

## Not here, and why

| | |
| --- | --- |
| Messages | nothing in Spotify's app shows how they are read or sent |
| Private session | librespot tells Spotify what this device is, and has no way to say "private". It needs a small change in our fork of it first |
| The people of a shared playlist, removing one, leaving | only pieces of the addresses are known. Leaving works as `playlist_delete`; public or not is `playlist_edit` |
| Playing along with a Jam at a distance, steering it as a guest | as said above |
