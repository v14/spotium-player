-- What can be done with several songs at once, in one place. Whatever their
-- number, that is one action (docs/bridge/many.md).

local B = require("../bridge")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local add_to = require("./add_to")
local drag = require("./drag")
local local_files = require("./local_files")
local mine = require("./mine")
local picker = require("./picker")
local songs = require("./songs")

local M = {}

local function track(item: B.Row): boolean
	return item.uri ~= nil and item.uri:find("^spotify:track:") ~= nil
end

local function playable(item: B.Row): boolean
	return item.playable ~= false and item.hidden ~= true
end

-- Your own files have no link that anyone else could open.
local function linked(item: B.Row): boolean
	return not item.account and not local_files.is_file(item.uri)
end

-- Does an action with those of the rows that fit, if there are any.
local function send(name: string, rows: { B.Row }, fits: (item: B.Row) -> boolean)
	local picked = songs.of(rows, fits)
	if picked then
		songs.send(name, picked)
	end
end

function M.play(rows: { B.Row })
	send("play_songs", rows, playable)
end

function M.queue(rows: { B.Row }, next: boolean)
	send(if next then "queue_next" else "queue_add", rows, playable)
end

-- Takes rows out of the open playlist.
function M.remove(rows: { B.Row })
	if #rows > 0 then
		B.send("playlist_remove", { ids = songs.ids(rows) })
	end
end

-- Puts what was carried before a row of the open playlist, or at its end:
-- its own rows in the order they had, and songs from elsewhere as new ones.
function M.land(song: drag.Song, before: string?)
	local page = B.page:peek()
	if song.row then
		B.send("playlist_move", { ids = song.rows or { song.row }, before = before })
	elseif page then
		songs.send("playlist_add", drag.songs(song), { uri = page.uri, before = before })
	end
end

-- Copy and paste ------------------------------------------------------------

-- As links, one a line, which Spotify takes too.
function M.copy(rows: { B.Row }): boolean
	local all = songs.of(rows, linked)
	if not all or not all.uris then
		return false
	end
	local out = {}
	for _, uri in all.uris do
		local kind, id = uri:match("^spotify:(%a+):(%w+)$")
		table.insert(out, if kind then `https://open.spotify.com/{kind}/{id}` else uri)
	end
	ui.clipboard.write(table.concat(out, "\n"))
	return true
end

-- The songs and episodes a text has links to.
function M.read(text: string): { string }
	local out = {}
	for word in text:gmatch("[^%s,]+") do
		local kind, id = word:match("^spotify:(%a+):(%w+)$")
		if not kind then
			local path = word:match("^https?://open%.spotify%.com/([^?#]+)")
			if path then
				kind, id = path:match("(%a+)/(%w+)$")
			end
		end
		if kind == "track" or kind == "episode" then
			table.insert(out, `spotify:{kind}:{id}`)
		end
	end
	return out
end

-- Puts what was copied at the end of the open playlist.
function M.paste(): boolean
	local page = B.page:peek()
	if not page or page.can_edit ~= true then
		return false
	end
	local uris = M.read(ui.clipboard.read() or "")
	if #uris == 0 then
		return false
	end
	B.send("playlist_add", { uri = page.uri, uris = uris })
	return true
end

-- The menu ------------------------------------------------------------------

export type Around = {
	-- Whether the songs can be liked, and taken out of the list.
	heart: boolean,
	edit: boolean,
}

-- The menu of several chosen rows.
function M.menu(rows: { B.Row }, around: Around): { Node }
	local out: { Node } = {
		ui.text {
			`{#rows} songs selected`,
			px = 9,
			pt = 5,
			pb = 6,
			text_size = "$type.12",
			weight = 600,
			color = "$text.secondary",
		},
	}
	local function add(label: string, icon: string, act: () -> ())
		table.insert(out, MenuItem { label = label, icon = icon, on_click = act })
	end
	local all = songs.of(rows)
	if all and all.uris then
		local page = B.page:peek()
		table.insert(out, add_to(all.uris, if around.edit and page then page.uri else nil))
	elseif all then
		add("Add to playlists…", "add-circle", function()
			picker.open(all)
		end)
	end
	if around.edit then
		add("Remove from this playlist", "trash", function()
			M.remove(rows)
		end)
	end
	local imported = 0
	for _, row in rows do
		imported += if row.account then 1 else 0
	end
	if imported > 0 then
		add("Remove from your account", "trash", function()
			local_files.remove(rows)
		end)
	end
	if around.heart then
		local new = songs.of(rows, function(item)
			return track(item) and item.liked ~= true
		end)
		local had = songs.of(rows, track)
		if new then
			add("Add to Liked Songs", "heart", function()
				songs.send("like", new, { on = true })
			end)
		elseif had then
			add("Remove from Liked Songs", "heart-solid", function()
				songs.send("like", had, { on = false })
			end)
		end
	end
	if songs.of(rows, playable) then
		table.insert(out, Menu.line())
		add("Play", "play", function()
			M.play(rows)
		end)
		add("Play next", "next_up", function()
			M.queue(rows, true)
		end)
		add("Add to queue", "queue", function()
			M.queue(rows, false)
		end)
	end
	local links = songs.of(rows, linked)
	if links and links.uris then
		table.insert(out, Menu.line())
		add("Copy links", "copy", function()
			M.copy(rows)
		end)
	end
	return { Menu.pane(out) }
end

-- What a drop puts into a playlist, or on Liked Songs.
function M.drop(uri: string, song: drag.Song)
	local carried = drag.songs(song)
	if uri == B.LIKED and carried.uris then
		local tracks = {}
		for _, one in carried.uris do
			if one:find("^spotify:track:") then
				table.insert(tracks, one)
			end
		end
		if #tracks > 0 then
			B.send("like", { uris = tracks, on = true })
		end
	elseif uri == B.LIKED then
		songs.send("like", carried, { on = true })
	elseif mine.has(uri) then
		songs.send("playlist_add", carried, { uri = uri })
	end
end

return M
