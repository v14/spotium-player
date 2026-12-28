# The bridge: several songs at once

This adds to [the bridge](../bridge.md), and its rules hold here too. One
action is one change: one notice, one undo, and as few requests as Spotify
allows.

## Rows and songs

Where the table says **songs**, an action takes one of:

- `uris`, a list of addresses, or `uri` for a single one;
- `ids`, a list of rows of the open page, in the order they should count.

`ids` work for rows that are not loaded yet. The app then reads them first,
before anything else of that page, and does the action once they are there.
Nothing shows until then. Rows without a playable or likeable song are left
out. When they cannot be read, a notice says so and nothing happens. Leaving
the page does not stop it.

## Actions

| Action | Argument | |
| --- | --- | --- |
| `like` | songs, `on` | the ones that are so already are left alone |
| `play_songs` | songs | plays these, in this order, and nothing after them that is not of the queue. With shuffle on, in any order |
| `queue_add`, `queue_next` | songs | `queue_next` keeps their order too |
| `playlist_add` | `{ uri }` or `{ playlists: {uri} }`, songs, `before?` | to one playlist or to several. `before` is a row of the open page, when that is the playlist: the songs go in front of it, in the page's own order. Without it, last |
| `playlist_remove` | `{ ids }` or `{ id }` | rows of the open page, loaded or not |
| `playlist_move` | `{ ids, before? }` or `{ id, before? }` | the rows end up next to each other, in the order they had in the page, before that row or last. `before` may be one of them |
| `playlist_new` | `{ name, uris?, public? }` | private unless `public = true` |
| `add_shown` | songs, or nothing | writes `holding` for these songs, and keeps it right. Nothing: the list is closed |

A list of `playlists` gives one notice: "Added to 2 playlists". When one of
them has some of the songs, its question comes in `duplicate` as before, one
playlist after another, and the notice counts those that needed none.

A refused `playlist_remove` or `playlist_move` puts all of its rows back.
`playlist_remove` is also refused for a playlist that somebody changed since
the page was read. Moves go to Spotify by position, one request for every run
of neighbouring rows. Songs whose `like` Spotify refused go back to what they
were, up to 40 at once.

## Shared state

| Key | Value |
| --- | --- |
| `holding` | which playlists have these songs already, for the ticks in "Add to playlist": `{ [uri of the playlist]: number }`, how many of them. `nil` until `add_shown`. A playlist without an entry has none **as far as Spotium knows**: it looks in the playlists it read before, on this Mac, and asks Spotify for none. `{}` can come first and the rest a moment later |
