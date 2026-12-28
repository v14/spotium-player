-- What one does with a page that isn't one of songs: play it, keep it as a
-- playlist, like its song. Only what the page can do has a button.

local B = require("../bridge")
local Button = require("../ds/button")
local Heart = require("./heart")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local comments = require("./comments")
local menus = require("./menus")
local nav = require("./nav")
local now = require("./now")
local open = require("./open")
local pane = require("../ds/pane")
local shuffle = require("./shuffle")

local M = {}

type Read = () -> B.Place

-- The song or episode a page is of, by the address that plays it.
function M.of(uri: string): string?
	return uri:match("^(spotify:track:%w+):page$") or uri:match("^(spotify:episode:%w+):page$")
end

local function song(place: B.Place): B.Row?
	for _, section in place.sections or {} do
		if section.id == "song" and section.rows then
			return section.rows[1]
		end
	end
	return nil
end

-- Whether there is something to play, now or once the page has come.
function M.plays(place: B.Place): boolean
	return M.of(place.uri) ~= nil or place.playable == true
end

function M.play_button(read: Read, size: number, id: string): Node
	local uri = read().uri
	local of = M.of(uri)
	local function here(): boolean
		local p = B.player:get()
		if not p then
			return false
		end
		return if of then p.uri == of else p.context == uri
	end
	local function playing(): boolean
		return here() and now.playing:get()
	end
	return IconButton {
		id = id,
		icon = function()
			return if playing() then "pause" else "play"
		end,
		label = function()
			return if playing() then "Pause" else "Play"
		end,
		tone = "primary",
		size = size,
		glyph = math.round(size * 0.46),
		disabled = function()
			local place = read()
			local row = if of then song(place) else nil
			return place.error ~= nil or (of == nil and place.loading) or (row ~= nil and row.playable == false)
		end,
		on_click = function()
			if here() then
				B.send("toggle")
			elseif of then
				open.play(of, if of:find("^spotify:episode:") then "episode" else "song")
			else
				B.send("place_play", {})
			end
		end,
	}
end

-- The playlist is made once a press: the button rests until the app has
-- opened it, or has had time to say why not.
local Keep = ui.component(function(): Node
	local sent = ui.use_state(false)
	return Button {
		id = "place-save",
		label = "Save as playlist",
		icon = Icon { "add-circle", size = 17 },
		disabled = function()
			return sent:get()
		end,
		on_click = function()
			if sent:peek() then
				return
			end
			sent:set(true)
			B.send("place_save", {})
			ui.after(6000, function()
				sent:set(false)
			end)
		end,
	}
end)

local More = ui.component(function(props: { lines: () -> { Node } }): Node
	local shown = ui.use_state(false)
	return ui.menu(pane.look {
		open = shown,
		label = "More",
		placement = { side = "bottom", align = "start", offset = 6 },
		w = 226,
		anchor = IconButton {
			id = "place-more",
			icon = "more",
			label = "More",
			size = 40,
			glyph = 22,
			on_click = function()
				shown:set(not shown:peek())
			end,
		},
		build = function()
			return props.lines()[1]
		end,
	})
end)

local function heart(read: Read, uri: string): Node
	local function liked(): boolean
		local row = song(read())
		return row ~= nil and row.liked == true
	end
	return ui.show(function()
		local row = song(read())
		return row ~= nil and row.liked ~= nil
	end, function()
		return Heart {
			id = "place-like",
			size = 40,
			glyph = 22,
			uri = function()
				return uri
			end,
			liked = liked,
		}
	end)
end

-- The kinds that are lists of songs, which play in one go.
local SONGS: { [string]: boolean } = { radio = true, new_songs = true, top = true }

local function row(children: any): Node
	children.id = "place-actions"
	children.w_full = true
	children.h = 68
	children.pl, children.pr = 24, 18
	children.gap = 6
	children.items = "center"
	return ui.row(children)
end

-- The menu of what the page is about, on its button and on a right click on
-- its top.
function M.menu(read: Read): { Node }?
	local place = read()
	local of = M.of(place.uri)
	if not of then
		return if place.kind == "profile" then menus.link(place.uri) else nil
	end
	local it = song(place)
	local show: string? = nil
	for _, section in place.sections or {} do
		if section.id == "show" and section.items[1] then
			show = section.items[1].uri
		end
	end
	return menus.song {
		uri = of,
		name = place.title,
		liked = if it then it.liked else nil,
		artist_uri = if it then it.artist_uri else show,
		by = if it then it.by else nil,
		album_uri = if it then it.album_uri else nil,
		playable = if it then it.playable else nil,
	}
end

function M.view(read: Read): Node
	local uri, kind = read().uri, read().kind
	local of = M.of(uri)
	if of then
		local episode = kind == "episode"
		return row {
			ui.div { mr = 8, shrink = 0, M.play_button(read, 48, "place-play") },
			if episode then nil else heart(read, of),
			IconButton {
				id = "place-queue",
				icon = "queue",
				label = "Add to queue",
				size = 40,
				glyph = 21,
				on_click = function()
					B.send("queue_add", { uri = of })
				end,
			},
			More {
				lines = function()
					return M.menu(read) :: { Node }
				end,
			},
			ui.div { grow = 1, basis = 0 },
			if episode
				then ui.show(function()
					return B.account:get() ~= nil and comments.can(of)
				end, function()
					return Button {
						id = "place-comments",
						label = "Comments",
						icon = Icon { "chat", size = 17 },
						on_click = function()
							comments.open(of, read().title)
						end,
					}
				end)
				else Button {
					id = "place-credits",
					label = "Credits",
					on_click = function()
						nav.open(`{of}:credits`)
					end,
				},
		}
	elseif kind == "profile" then
		return row {
			ui.div {
				ml = -10,
				More {
					lines = function()
						return M.menu(read) :: { Node }
					end,
				},
			},
		}
	end
	-- The play button of a list of songs stands there from the start, so what
	-- is under it stays where it is.
	local function plays(): boolean
		local place = read()
		return place.playable == true or (place.loading and SONGS[kind] == true)
	end
	return ui.show(function()
		return plays() or read().saveable == true
	end, function()
		return row {
			ui.show(plays, function()
				return ui.row {
					shrink = 0,
					gap = 6,
					items = "center",
					ui.div { mr = 8, shrink = 0, M.play_button(read, 48, "place-play") },
					shuffle.page("place-shuffle", "place", function()
						return read().loading or read().error ~= nil
					end),
				}
			end),
			ui.show(function()
				return read().saveable == true
			end, function()
				return Keep {}
			end),
		}
	end)
end

return M
