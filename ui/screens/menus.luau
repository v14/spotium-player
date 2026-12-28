-- The menus of songs, cards and the library's rows. A line stands in a menu
-- only where it does something.

local B = require("../bridge")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local account = require("./account")
local add_to = require("./add_to")
local artists = require("./artists")
local comments = require("./comments")
local dialogs = require("./dialogs")
local invite = require("./invite")
local keeps = require("./keeps")
local local_files = require("./local_files")
local mine = require("./mine")
local nav = require("./nav")
local place_lines = require("./place_lines")
local now = require("./now")
local smart = require("./smart")
local open = require("./open")

local M = {}

type Lines = {
	add: (label: string, icon: string, act: () -> ()) -> (),
	line: () -> (),
	put: (node: Node) -> (),
	done: () -> { Node },
}

local function lines(): Lines
	local out: { Node } = {}
	-- A line between groups goes in with the group after it.
	local due = false
	local function put(node: Node)
		if due then
			due = false
			table.insert(out, Menu.line())
		end
		table.insert(out, node)
	end
	return {
		put = put,
		add = function(label, icon, act)
			put(MenuItem { label = label, icon = icon, on_click = act })
		end,
		line = function()
			due = #out > 0
		end,
		done = function()
			return { Menu.pane(out) }
		end,
	}
end

local function copy(m: Lines, uri: string)
	m.add("Copy link", "copy", function()
		B.send("copy_link", { uri = uri })
	end)
end

-- What a pin's line calls each kind, in Spotify's own words. Liked Songs is
-- a playlist to it.
local PINNED = { folder = "folder", album = "album", artist = "artist", show = "podcast" }
local DJ = "spotify:playlist:37i9dQZF1EYkqdzj48dyYq"

-- What the account keeps of a place: its pin on top of the library.
local function pin(m: Lines, uri: string)
	local on = account.on("pins", uri) == true
	if on or account.pinnable(uri) then
		local kind = uri:match("^spotify:(%a+)") or uri:match("^(%a+):") or ""
		local what = if uri == DJ then "DJ" else PINNED[kind] or "playlist"
		m.add(`{if on then "Unpin" else "Pin"} {what}`, if on then "pin-solid" else "pin", function()
			B.send("pin", { uri = uri, on = not on })
		end)
	end
end

local function hide_artist(m: Lines, uri: string)
	local hidden = account.on("hidden_artists", uri)
	if hidden ~= nil then
		m.add(if hidden then "Play this artist again" else "Don't play this artist", "block", function()
			B.send("hide_artist", { uri = uri, on = not hidden })
		end)
	end
end

-- Playing what goes with it, and the page of those songs.
local function radio(m: Lines, uri: string)
	m.add("Start radio", "radio", function()
		B.send("radio", { uri = uri })
	end)
	place_lines.radio(m.add, uri)
end

-- “Move to folder”, for a playlist of the sidebar.
local function move_to(uri: string): Node?
	local id: string? = nil
	for _, item in B.playlists:peek() do
		if item.uri == uri and not item.folder then
			id = item.id
			break
		end
	end
	if not id or not account.can("folders") then
		return nil
	end
	local inside = account.inside(id)
	local out: { Node } = {
		MenuItem {
			label = "New folder",
			icon = "plus",
			on_click = function()
				dialogs.folder { id }
			end,
		},
	}
	if inside then
		table.insert(out, MenuItem {
			label = `Out of “{inside.name}”`,
			literal = true,
			icon = "leave",
			on_click = function()
				-- It goes before the outermost folder it lies in.
				local top: B.Playlist = inside
				local above = account.inside(top.id)
				while above do
					top = above
					above = account.inside(top.id)
				end
				B.send("sidebar_move", { id = id, before = top.id })
			end,
		})
	end
	local first = true
	for _, item in B.playlists:peek() do
		if item.folder and not (inside and inside.id == item.id) then
			if first then
				first = false
				table.insert(out, Menu.line())
			end
			table.insert(out, MenuItem {
				label = item.name,
				literal = true,
				on_click = function()
					B.send("sidebar_move", { id = id, into = item.id })
				end,
			})
		end
	end
	return Menu.more("Move to folder", "folder", function()
		return out
	end)
end

-- A folder of the sidebar.
function M.folder(item: { id: string, name: string }): { Node }?
	local m = lines()
	if account.can("folders") then
		m.add("Rename", "pencil", function()
			dialogs.rename_folder(item.id, item.name)
		end)
		m.add("Delete folder", "trash", function()
			dialogs.delete_folder(item.id, item.name)
		end)
		m.line()
		m.add("New folder with this", "folder", function()
			dialogs.folder { item.id }
		end)
	end
	pin(m, item.id)
	return m.done()
end

-- Only that, for what has nothing else.
function M.link(uri: string): { Node }
	local m = lines()
	copy(m, uri)
	return m.done()
end

export type Song = {
	uri: string,
	-- What an episode is called, over its comments.
	name: string?,
	liked: boolean?,
	artist_uri: string?,
	-- Each artist, when there are several.
	by: { B.By }?,
	album_uri: string?,
	playable: boolean?,
	-- What plays it, or nil for a song that already plays.
	play: (() -> ())?,
	-- Its row in the open playlist, when that can be changed.
	row: string?,
	-- Whether it is hidden, where songs can be.
	hidden: boolean?,
	-- Its place in the queue, when the listener put it there.
	queued: string?,
	-- Its row in Local Files, when it was imported to the account.
	file: B.Row?,
}

-- The way to who made it: straight there, or with several artists to each.
local function to_artist(m: Lines, song: Song, episode: boolean)
	local pages = artists.pages(song.by)
	if #pages > 1 then
		m.put(Menu.more("Go to artist", "person", function()
			local out = {}
			for i, artist in pages do
				out[i] = MenuItem {
					label = artist.name,
					literal = true,
					on_click = function()
						nav.open(artist.uri :: string)
					end,
				}
			end
			return out
		end))
		return
	end
	local uri = song.artist_uri or (if pages[1] then pages[1].uri else nil)
	if uri then
		m.add(if episode then "Go to podcast" else "Go to artist", if episode then "podcast" else "person", function()
			nav.open(uri)
		end)
	end
end

function M.song(song: Song): { Node }
	local uri = song.uri
	local episode = uri:find("^spotify:episode:") ~= nil
	-- A file has no page and no link, and Spotify knows nothing of it.
	local file = song.file ~= nil or local_files.is_file(uri)
	local m = lines()
	local page = B.page:peek()
	m.put(add_to({ uri }, if song.row and page then page.uri else nil))
	if song.row then
		m.add("Remove from this playlist", "trash", function()
			B.send("playlist_remove", { id = song.row })
		end)
	end
	if smart.can_keep(uri) then
		m.add("Keep in this playlist", "sparkle", function()
			smart.keep(uri)
		end)
	end
	if song.liked ~= nil and not episode and not file then
		local liked = song.liked == true
		m.add(if liked then "Remove from Liked Songs" else "Add to Liked Songs", if liked then "heart-solid" else "heart", function()
			B.send("like", { uri = uri, on = not liked })
		end)
	end
	keeps.hide_line(m.add, uri, song.hidden)
	m.line()
	if song.playable ~= false then
		if song.play then
			m.add("Play", "play", song.play)
		end
		keeps.queue_lines(m.add, uri)
	end
	if song.queued then
		m.add("Remove from queue", "close", function()
			B.send("queue_remove", { id = song.queued })
		end)
	end
	m.line()
	if song.file then
		local_files.lines(m.add, song.file)
	elseif file then
		-- It has nothing of its own.
	elseif episode then
		local finished = account.on("finished", uri)
		if finished ~= nil then
			m.add(if finished then "Mark as not finished" else "Mark as finished", "check-circle", function()
				B.send("finish", { uri = uri, on = not finished })
			end)
		end
		if comments.can(uri) then
			m.add("Comments", "chat", function()
				comments.open(uri, song.name or "")
			end)
		end
	else
		radio(m, uri)
	end
	to_artist(m, song, episode)
	if song.album_uri and song.album_uri ~= song.artist_uri then
		m.add("Go to album", "disc", function()
			nav.open(song.album_uri :: string)
		end)
	end
	if file then
		return m.done()
	end
	place_lines.song(m.add, uri)
	m.line()
	if song.artist_uri and not episode then
		hide_artist(m, song.artist_uri)
	end
	copy(m, uri)
	return m.done()
end

-- Whether a playlist of the listener's own is public. Its open page says it.
local function is_public(uri: string): boolean?
	local page = B.page:peek()
	return if page and page.uri == uri then page.public else nil
end

-- Asks for the open page again.
function M.refresh()
	local page = B.page:peek()
	if page and nav.is_page(nav.current:peek()) and not page.loading then
		B.send("refresh_page")
	end
end

-- A playlist, album, artist or podcast, wherever it stands.
function M.place(uri: string, name: string, kind: string, image: string?, saved: boolean?): { Node }
	local m = lines()
	local plays = now.context:peek() == uri and now.playing:peek()
	m.add(if plays then "Pause" else "Play", if plays then "pause" else "play", function()
		now.toggle(uri, kind)
	end)
	if nav.current:peek() ~= uri then
		m.add("Open", "chevron", function()
			nav.open(uri)
		end)
	end
	if kind == "album" then
		keeps.queue_lines(m.add, uri)
	end
	if kind == "local" then
		m.line()
		local_files.page_lines(m.add)
		if nav.current:peek() == uri then
			m.add("Refresh", "refresh", function()
				B.send("local_refresh")
			end)
		end
		return m.done()
	end
	m.line()
	local own = kind == "playlist" and mine.owns(uri)
	if own then
		m.add("Edit details", "pencil", function()
			dialogs.edit(uri, name, image)
		end)
		m.add("Delete", "trash", function()
			dialogs.delete(uri, name)
		end)
		m.line()
		local public = is_public(uri)
		if public ~= nil then
			m.add(if public then "Make private" else "Make public", if public then "lock" else "globe", function()
				B.send("playlist_edit", { uri = uri, public = not public })
			end)
		end
		if invite.can(uri) then
			m.add("Invite others to edit", "invite", invite.edit)
		end
	elseif kind ~= "liked" then
		local has = mine.saved(uri)
		if has == nil then
			has = saved
		end
		if has ~= nil then
			local on = has == true
			if kind == "artist" then
				m.add(if on then "Unfollow" else "Follow", if on then "check-circle" else "add-circle", function()
					B.send("follow", { uri = uri, on = not on })
				end)
			else
				m.add(if on then "Remove from Your Library" else "Add to Your Library", if on then "check-circle" else "add-circle", function()
					B.send("save_page", { uri = uri, on = not on })
				end)
			end
		end
	end
	if kind == "playlist" then
		local out = account.on("left_out", uri)
		if out ~= nil then
			m.add(if out then "Use for my taste" else "Leave out of my taste", if out then "add-circle" else "minus-circle", function()
				B.send("leave_out", { uri = uri, on = not out })
			end)
		end
		local move = move_to(uri)
		if move then
			m.put(move)
		end
	elseif kind == "artist" then
		hide_artist(m, uri)
	end
	pin(m, uri)
	m.line()
	if kind ~= "liked" and kind ~= "show" then
		radio(m, uri)
	end
	place_lines.place(m.add, uri, kind, own)
	m.line()
	if kind ~= "liked" then
		copy(m, uri)
	end
	if nav.current:peek() == uri then
		m.add("Refresh", "refresh", M.refresh)
	end
	return m.done()
end

function M.card(card: B.Card): { Node }
	if card.kind == "song" or card.kind == "episode" then
		return M.song {
			uri = card.uri,
			name = card.title,
			liked = card.saved,
			play = function()
				open.play(card.uri, card.kind)
			end,
		}
	elseif place_lines.simple(card) then
		local m = lines()
		place_lines.card(m.add, card)
		return m.done()
	end
	return M.place(card.uri, card.title, card.kind, card.image, card.saved)
end

-- For a node's `context_menu`, at a press.
M.style = Menu.style

return M
