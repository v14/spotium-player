# The bridge: local files

The songs in the folder on this Mac, and the files the listener imported to
their Spotify account. It adds to [the bridge](../bridge.md). Both are on one
page, `spotify:local-files`, which opens like any other.

The folder works by itself. Importing depends on Spotify: it is new, and not
every account or country has it. What Spotify does not offer is left out, or
`refused` says why in one sentence.

## Shared state

`local`:

```luau
{
	-- The folder with the songs on this Mac, `nil` when none was chosen.
	folder: string?,
	-- It is being read for the first time.
	reading: boolean,
	-- Whether there is anything on the page: then the library has an entry.
	here: boolean,
	-- How many songs are on this Mac, and how many in the account.
	files: number,
	imported: number,
	-- Files of the folder that Spotium cannot play.
	skipped: number,
	-- What the page shows of the two.
	only: "all" | "account" | "mac",
	-- The hours of music the account may import, once Spotify said so.
	-- Without them, nothing about importing is drawn.
	hours: { used: number, total: number }?,
	-- Why importing does not work, for the listener. Then `hours` is nil.
	refused: string?,
	-- Files on their way, the oldest first.
	importing: { {
		id: string,
		title: string,
		-- "waiting", "sending", "processing", "failed".
		status: string,
		-- How much of it was sent, 0 to 1.
		share: number,
		error: string?,
		-- Whether trying again can help.
		again: boolean?,
	} },
	-- The files that were picked, before anything is sent.
	picked: {
		reading: boolean,
		files: { {
			id: string,
			title: string,
			artists: string?,
			image: string?,
			duration_ms: number,
		} },
		-- What was left out and why, a sentence each.
		left_out: string?,
		-- Milliseconds the account has left.
		left_ms: number,
	}?,
	-- The people one imported file was shared with.
	people: {
		uri: string,
		name: string,
		loading: boolean,
		error: string?,
		most: number?,
		items: { { id: string, name: string, image: string?, pending: boolean } },
	}?,
}
```

`page.kind` is `local` on this page. It sorts, filters and plays like a
playlist. It is sorted by when a song was added, the newest first.

A row of the page gains:

| Field | |
|---|---|
| `mac` | boolean?: the file is on this Mac |
| `account` | boolean?: it is in the account. Only these can be removed or shared |

A song that is in both has one row. Rows with a `spotify:local:` address in
playlists play too, and have their cover, when the file is in the folder.

## Actions

| Action | Argument | |
|---|---|---|
| `local_files` | `{ on }` | as in Settings: `on` opens the Mac's window to choose the folder |
| `local_refresh` | | reads the folder and the account again |
| `local_only` | `{ only }` | what the page shows |
| `local_pick` | `{ paths }` | puts files into `picked`. Nothing is sent |
| `local_pick_close` | | forgets them |
| `local_import` | `{ files: { { id, title, description, explicit } } }` | sends these of the picked ones to the account, once |
| `local_stop` | `{ id }` | takes a file back that is waiting or being sent |
| `local_again` | `{ id }` | sends a failed one again |
| `local_forget` | `{ id }` | takes a failed one off the list |
| `local_remove` | `{ uri }` | deletes it from the account. Ask first. The file on the Mac stays |
| `local_share` | `{ uri }` | makes a link that lets others play it, and copies it |
| `local_people` | `{ uri? }` | who it is shared with. Without `uri`, closes that |
| `local_take_back` | `{ uri, id }` | that person can no longer play it |

New files in the folder are noticed: when the app starts, when the page opens,
when the window comes to the front, and now and then while the page is open.

## What Spotify is asked

Read out of Spotify's Mac app 1.3.14.3042 of December 2026, which calls it
"library user customization". None of it was tried on an account.

| | Request |
|---|---|
| Hours | `GET /library-user-customization/api/v1/quota` |
| The list | the playlist `37i9dQZEVXhds8kU6ckEgw`, read like any playlist. Its rows carry `episode_uri` and `local_file_uri` |
| Cover | `POST …/v1/images`, the picture's own bytes. The answer is a protobuf with a token |
| New file | `POST …/v1/episodes`, then a `PUT` of 5 MiB each to the addresses it answers with, without Spotify's sign-in |
| Is it ready | `GET …/v1/episodes/{id}/readiness` |
| Onto the list, off it | `POST /playlist/v2/playlist/37i9dQZEVXhds8kU6ckEgw/signals` with `add-temp-…`, `delete-temp-…` or `delete-library-user-customization-item` |
| Link | `POST /playlist-permission/v1/episode/{id}/permission-grant` |
| People | `GET …/episode/{id}/permission/members`, `GET …/permission/member-limit` |
| Take back | `DELETE …/episode/{id}/permission/member/user/{name}` |

An imported file is an episode to Spotify, and plays as one.
