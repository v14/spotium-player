# The bridge: places, podcasts and tools

This adds to [`../bridge.md`](../bridge.md), and its rules hold here too: the
app owns the shared keys, everything is optimistic, and a missing value is
`nil`. Everything here only reads. Nothing changes the account.

## Places

Most new screens are one key, `place`, and one drawing of it: a header, some
facts and text, choices, and sections. `open` takes a place's address like any
other, `go` returns to it, and `nav.uri` names it. While a place is open,
`page` is `nil`; while a page is open, `place` is `nil`.

| Address | Kind | What |
| --- | --- | --- |
| `spotify:browse` | `browse` | Browse all: tiles for genres, moods and charts |
| `spotify:page:<id>` | `genre` | one of those tiles |
| `spotify:section:<id>` | `section` | "Show all" of a shelf in a genre |
| `spotify:home:<shelf>` | `section` | "Show all" of a Home shelf |
| `spotify:podcastcharts` | `charts` | the most played podcasts |
| `spotify:whats-new` | `whats_new` | new releases and episodes of what one follows |
| `spotify:recents` | `recents` | what was played, a section for each day |
| `spotify:top` | `top` | the listener's top artists and songs |
| `spotify:stats` | `stats` | listening stats, from this computer's history |
| `spotify:episodes` | `episodes` | saved episodes |
| `spotify:artist:<id>:discography` | `discography` | every release, with choices |
| `spotify:artist:<id>:about` | `about` | pictures, words, listeners, cities, links |
| `spotify:artist:<id>:liked` | `liked_songs` | the liked songs by that artist |
| `spotify:artist:<id>:concerts` | `concerts` | their concerts |
| `spotify:track:<id>:page` | `song` | a song's page. `spotify:track:<id>` still plays it |
| `spotify:track:<id>:credits` | `credits` | who made it |
| `spotify:episode:<id>:page` | `episode` | an episode's page, with its chapters |
| `spotify:user:<name>` | `profile` | a person |
| `spotify:user:<name>:followers`, `…:following` | `people` | |
| `spotify:concerts` | `concerts` | concerts near a town |
| `spotify:concert:<id>` | `concert` | one concert, with its ticket shops |
| `spotify:venue:<id>` | `venue` | a venue and its concerts |
| `spotify:radio:track:<id>` (or `artist`, `album`, `playlist`) | `radio` | the songs of a radio, before it plays |
| `spotify:new-songs` | `new_songs` | every song of the new releases, as one list |

`place`:

```luau
{
	uri: string, kind: string,
	title: string,        -- known at once for most, "" until read for the rest
	subtitle: string?,
	image: string?, round: boolean,
	color: string?,       -- "#rrggbb"
	text: string?,        -- a biography, a description. Plain, with line breaks
	facts: { { label: string, value: string } }, -- "Followers", "1,234,567"
	links: { { title: string, subtitle: string?, url: string } }, -- `open_link` takes the url
	pictures: { string }, -- an artist's gallery
	choices: { {          -- drawn as chips, or as a menu when there are many
		id: string, label: string?,
		options: { { id: string, label: string } },
		selected: string,
	} },
	sections: { section },
	loading: boolean,     -- nothing to show yet: draw skeletons
	error: string?,       -- the whole place could not be read: `place_retry`
	empty: string?,       -- the words for a place with nothing in it
	playable: boolean,    -- its songs play in one go: draw Play and Shuffle, `place_play`
	saveable: boolean,    -- `place_save` keeps its songs as a playlist
}
```

A `section`:

```luau
{
	id: string,           -- unique in the place
	title: string?,
	style: string,        -- "shelf": a row of cards. "grid": cards, all of them.
	                      -- "tiles": coloured genre tiles. "list": one under the other.
	                      -- "songs": `rows` instead of `items`
	items: { card },
	rows: { row }?,       -- as in `rows` of a page. `play_song` plays one
	more: string?,        -- "Show all": the address to open
	rest: boolean,        -- there is more: send `place_more` when its end comes near
	loading: boolean,     -- the rest is on its way
}
```

Cards gain some kinds and fields:

| `kind` | |
| --- | --- |
| `genre` | a tile, with `color`. `open` takes it |
| `person` | round. `open` takes it |
| `concert`, `venue` | `open` takes it. `at` is when it starts |
| `link` | has no `uri` but a `url`: a ticket shop, merchandise. `open_link` |
| `credit` | somebody in the credits. Without a `uri` they have no page |
| `chapter` | of an episode. `seek_to` is where it starts: `episode_play` |

| Field | |
| --- | --- |
| `color` | `"#rrggbb"`, of a genre tile |
| `url` | the web page a `link` card opens |
| `at` | ms since 1970: when a concert starts, a release or an episode came out, a song was played |
| `detail` | a second line: a price, "Sold out", a time |
| `progress_ms`, `duration_ms`, `finished` | of an episode, see Podcasts |
| `seek_to` | ms, of a chapter |
| `fresh` | true for a new item in What's New |

| Action | Argument | |
| --- | --- | --- |
| `open` | `{ uri }` | any address above |
| `place_retry` | | after `place.error` |
| `place_choose` | `{ id, option }` | an option of one of `place.choices`. Shown at once, the sections follow |
| `place_more` | `{ id }` | the rest of a section. Asking twice does nothing |
| `place_play` | `{ uri?, shuffle? }` | plays all songs of the place one after the other, from the row of `uri` or from the top. A double click on a row of a `playable` place sends it with the row's `uri` |
| `place_save` | | makes a new playlist with the songs of the place, once, and opens it |
| `open_link` | `{ url }` | opens the browser. Only `https://` addresses. Spotium takes no payments |

A radio is looked at first with `open` and `spotify:radio:` in place of
`spotify:` before the address of a song, artist, album or playlist. It plays
nothing until `place_play`, and then plays the songs that are shown. The action
`radio` still starts one at once.

`spotify:new-songs` reads the releases one after the other. Its rows arrive as
they are read, the newest release first, and `place_play` plays those that are
there.

## Home and Search

`home` gains `filters: { { id, label } }` and `filter: string` (`all`,
`music`, `podcasts`). `home_filter { id }` changes it: the shelves that are
known are narrowed at once, and Spotify's own shelves for it follow. A shelf
of `home` with more to see has `more`, the address to open.

| Key | Value |
| --- | --- |
| `searches` | the recent searches, newest first: cards that were opened or played from a search. Kept on this computer, per account. Draw them while `search.text` is empty |

| Action | Argument | |
| --- | --- | --- |
| `home_filter` | `{ id }` | |
| `search_forget` | `{ uri }` | takes one out of `searches` |
| `searches_clear` | | |

`search` gains `rest: { songs, artists, albums, playlists, shows, episodes }`,
each `true` while there is more of that kind, and `more: string?`, the kind
whose next answers are on their way. They land at the end of the lists that
are there already.

| Action | Argument | |
| --- | --- | --- |
| `search_more` | `{ kind }` | one of the names in `rest`, when the end of that list comes near. Asking twice does nothing |

## The end of a page

`more` holds what comes under the songs of the open album or artist. It is
read by `more_shown`, sent when the end of the page comes near.

| Key | Value |
| --- | --- |
| `more` | `{ uri, sections: { section }, loading }`. `uri` is the page's. A section that could not be read is left out |

- An artist: "Featuring", "Their playlists", "Discovered on", "Appears on",
  "Concerts", "Merch".
- An album: "More by …", "You might also like" (similar albums), "Merch".
- A podcast: "More like this".

## Podcasts

A row of a podcast's page, a row or a card of an episode gains
`progress_ms: number?` (where the listener stopped) and `finished: boolean?`.
Episodes go on where they were left, on this computer or on another one. When
an episode plays, both follow it. An episode that comes up by itself, after
another one, starts at its beginning.

`page` of a podcast gains `unplayed: boolean`. `sort` also takes `date` there;
`filter` finds in the whole podcast.

| Key | Value |
| --- | --- |
| `transcript` | the words on an episode's page: `{ uri, status, language?, lines: { { ms: number?, text, heading: boolean } } }`. `status`: `loading`, `ready`, `none` |
| `spoken` | the same, for the player: the words of the episode that plays. Both can show at once |
| `chapters` | of the episode that plays: `{ uri, items: { { ms, title, image? } } }`, `nil` when it has none |

| Action | Argument | |
| --- | --- | --- |
| `episode_play` | `{ uri, ms? }` | from `ms`, or from where it was left |
| `unplayed` | `{ on }` | only episodes not finished, in the open podcast |
| `transcript_shown` | `{ uri?, on }` | with `uri`, that episode's in `transcript`. Without, those of whatever plays in `spoken` |

## Now Playing

What the panel can say about the song that plays. Read only while it is open,
a moment after the song came on, so songs that are skipped are not read about.

| Key | Value |
| --- | --- |
| `about` | `{ uri, loading, artist?, credits: { { title, people: { { name, roles?, uri? } } } }, source? }`, `nil` before the panel was open, and for an episode |

`uri` is the song's: draw nothing of an `about` whose `uri` is not
`player.uri`. `artist` is `{ uri, name, image?, text?, listeners? }`: the
first artist, with the start of the biography (one paragraph, no more than 300
letters) and the monthly listeners as words (`"1,234,567"`). Parts arrive one
by one while `loading`. What could not be read is left out, and read again
when the panel opens again. `spotify:artist:<id>:about` and
`spotify:track:<id>:credits` have all of it. A person with a `uri` has a page.

| Action | Argument | |
| --- | --- | --- |
| `now_shown` | `{ on }` | the panel opened or closed |

## Lyrics

`lyrics` gains `languages: { { id, label } }`, the translations there are, and
`language: string?`, the one that shows. A line gains `translation: string?`,
drawn under its text.

| Action | Argument | |
| --- | --- | --- |
| `lyrics_language` | `{ id? }` | none turns it off. Kept for the next songs |

## Concerts

`place` of `spotify:concerts` has the choice `radius` and the key `towns`.

| Key | Value |
| --- | --- |
| `towns` | `{ text, loading, selected?: string, items: { { id, name } } }`: towns that match, for picking where. The choice stays on this computer |

| Action | Argument | |
| --- | --- | --- |
| `towns_search` | `{ text }` | at each keystroke: the app waits for a pause |
| `town_use` | `{ id }` | one of `towns.items` |

## Tools

| Key | Value |
| --- | --- |
| `check` | what is wrong in the open playlist: `{ uri, loading, read, total, twice: { row }, missing: { row } }`. `twice` holds each copy after the first, `missing` the songs that can no longer be played. The `id` of a row is its `id` in `rows`, so `playlist_remove { id }` takes it out, and it then leaves this list too |

| Action | Argument | |
| --- | --- | --- |
| `check_shown` | `{ on }` | looks through the whole open playlist while on |

For sorting the library: a card's `played` and `added` are there for every
playlist, album, artist and podcast, from this computer's whole history.
`playlists` gains both as well.

`spotify:stats` has the choice `span` (`week`, `month`, `year`, `all`), facts
(songs played, time, days in a row) and sections with the top songs, artists
and albums. The `plays` of its rows are the listener's own, the cards say theirs
in `subtitle` or `detail`. It counts what was played in Spotium on this computer:
the place's `text` says so.

`spotify:recents`: its rows have `at`, when the song was played, in
milliseconds since 1970.
