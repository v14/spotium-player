-- The top of a page that isn't one of songs. A thing with a picture of its
-- own stands as a playlist does, a genre fills its colour, an artist's story
-- lies under their picture, and a list of things has only its name.

local B = require("../bridge")
local Cover = require("../ds/cover")
local flight = require("./flight")
local head = require("./head")
local motion = require("../ds/motion")
local nav = require("./nav")
local press = require("./press")
local skeleton = require("../ds/skeleton")

local M = {}

export type Read = () -> B.Place
export type Shape = "plain" | "cover" | "colour" | "picture"

local SIDE = head.SIDE
-- How tall a genre and an artist's picture stand.
local COLOUR, PICTURE = 188, 300

-- Where the slim bar starts to come over each, and where it is there.
function M.slim(shape: Shape): (number, number)
	if shape == "cover" then
		local tall = head.height:get()
		return tall - 46, tall - 8
	elseif shape == "colour" then
		return COLOUR - 56, COLOUR - 20
	elseif shape == "picture" then
		return PICTURE - 56, PICTURE - 12
	end
	return 14, 44
end

local LABELS: { [string]: string } = {
	song = "Song",
	episode = "Podcast episode",
	concert = "Concert",
	venue = "Venue",
	discography = "Discography",
	about = "About the artist",
	liked_songs = "Songs you like by",
	profile = "Profile",
	radio = "Radio",
}

local ICONS: { [string]: string } = {
	episode = "podcast",
	profile = "person",
	concert = "calendar",
	venue = "map-pin",
	radio = "radio",
	about = "person",
	discography = "person",
	liked_songs = "person",
	concerts = "person",
}

function M.label(place: B.Place): string?
	-- Concerts are an artist's, or those near the listener, which say so.
	if place.kind == "concerts" then
		return if place.uri == "spotify:concerts" then nil else "Concerts"
	end
	return LABELS[place.kind]
end

-- How many songs a list of them has and how long they are, said under its
-- name as a playlist says it.
function M.counted(place: B.Place): string?
	local facts = place.facts or {}
	if place.kind == "stats" or not facts[1] or facts[1].label ~= "Songs" then
		return nil
	end
	local many = facts[1].value
	local out = `{many} {if many == "1" then "song" else "songs"}`
	if facts[2] and facts[2].label == "Length" then
		out ..= `, {(facts[2].value:gsub("(%d) h ", "%1 hr "))}`
	end
	return out
end

local function under(place: B.Place): string?
	-- Some say again what it is, and the button for the town says which.
	local words = if place.subtitle == M.label(place) or place.uri == "spotify:concerts" then nil else place.subtitle
	local count = M.counted(place)
	return if count and (words or "") ~= "" then `{words} • {count}` else count or words
end

-- What a page is about, when it is a part of something with its own page.
function M.parent(place: B.Place): string?
	local uri = place.uri
	local artist = uri:match("^(spotify:artist:[^:]+):")
	if artist then
		return artist
	end
	local person = uri:match("^(spotify:user:[^:]+):")
	if person then
		return person
	end
	local song = uri:match("^(spotify:track:[^:]+):credits$")
	if song then
		return `{song}:page`
	end
	return nil
end

local function fill(node: any): Node
	node.absolute, node.left, node.right, node.top, node.bottom = true, 0, 0, 0, 0
	return ui.div(node)
end

-- A name, as large as it has room for. One that is part of something with a
-- page of its own leads there.
local function title(read: Read, room: () -> number, tall: () -> number): Node
	return ui.show(function()
		return read().title ~= ""
	end, function()
		return ui.presence(function()
			return read().title
		end, function(words)
			local to = M.parent(read())
			local function go()
				if to then
					nav.open(to)
				end
			end
			return head.title(words, room, tall, {
				id = "place-title",
				cursor = if to then "pointer" else "default",
				hover = if to then { underline = true } else nil,
				focusable = to ~= nil,
				focus_on_press = false,
				on_click = if to then go else nil,
				on_key = if to then press(go) else nil,
			})
		end, { w_full = true, min_w = 0 })
	end, ui.div { opacity = skeleton.breath(), skeleton.bar { w = 260, h = 34, rounded = 8 } })
end

local function across(): number
	return head.room(false)
end

local function label(read: Read): Node
	return head.kind(function()
		return if read().title ~= "" then M.label(read()) else nil
	end, "place-kind")
end

local function small(read: () -> string?, id: string): Node
	return ui.show(function()
		return (read() or "") ~= ""
	end, function()
		return ui.text {
			function()
				return read() or ""
			end,
			id = id,
			literal = true,
			w_full = true,
			max_w = 720,
			lines = 2,
			truncate = true,
			align = "left",
			text_size = "$type.13",
			line_height = "$line.18",
			color = "$text.secondary",
		}
	end)
end

-- What stands under the name. An episode's podcast and a song's artist have
-- pages of their own.
local function subtitle(read: Read): Node
	local function to(): string?
		local place = read()
		for _, section in place.sections or {} do
			if place.kind == "song" and section.id == "song" and section.rows and section.rows[1] then
				return section.rows[1].artist_uri
			elseif place.kind == "episode" and section.id == "show" and section.items[1] then
				return section.items[1].uri
			end
		end
		return nil
	end
	local kind = read().kind
	if kind ~= "song" and kind ~= "episode" then
		return small(function()
			return under(read())
		end, "place-subtitle")
	end
	local function go()
		local uri = to()
		if uri then
			nav.open(uri)
		end
	end
	return ui.text {
		function()
			return read().subtitle or ""
		end,
		id = "place-subtitle",
		literal = true,
		role = "link",
		focusable = true,
		focus_on_press = false,
		disabled = function()
			return to() == nil
		end,
		dim = false,
		pointer_events = function()
			return if to() == nil then "none" else "auto"
		end,
		max_w = "100%",
		truncate = true,
		align = "left",
		cursor = "pointer",
		hover = { underline = true },
		text_size = "$type.14",
		line_height = "$line.20",
		weight = 600,
		on_click = go,
		on_key = press(go),
	}
end

-- The colour a page stands on, down past its buttons.
local function colours(read: Read, tall: () -> number): Node
	return head.tint(function()
		return read().color
	end, tall)
end

local function cover(read: Read): Node
	local uri = read().uri
	local round = read().round == true
	return ui.overlay {
		id = "place-header",
		w_full = true,
		h = head.height,
		overflow = "visible",
		colours(read, function()
			return head.height:get() + 110
		end),
		ui.row {
			w_full = true,
			h = head.height,
			px = SIDE,
			pt = head.TOP,
			pb = head.UNDER,
			gap = head.GAP,
			items = "end",
			ui.div {
				w = head.cover,
				h = head.cover,
				shrink = 0,
				on_mount = function()
					flight.land(uri)
				end,
				invisible = function()
					return flight.on_its_way(uri)
				end,
				Cover {
					id = "place-cover",
					src = function()
						return read().image or flight.picture(uri)
					end,
					size = 188,
					fluid = true,
					rounded = if round then 200 else 8,
					icon = ICONS[read().kind] or "note",
					shadow = "$shadow.lg",
				},
			},
			ui.column {
				grow = 1,
				basis = 0,
				min_w = 0,
				h = head.cover,
				gap = 6,
				justify = "end",
				label(read),
				title(read, function()
					return head.room(true)
				end, function()
					-- What it is over it, and up to two lines under it.
					return head.cover:get() + 14 - 72
				end),
				subtitle(read),
			},
		},
	}
end

local function plain(read: Read): Node
	return ui.row {
		w_full = true,
		px = SIDE,
		pt = 26,
		pb = 14,
		gap = 16,
		items = "center",
		-- Whose it is: an artist or a listener, small and round.
		ui.show(function()
			return read().round == true and read().image ~= nil
		end, function()
			return Cover {
				src = function()
					return read().image
				end,
				size = 64,
				rounded = 32,
				icon = "person",
				shadow = "$shadow.sm",
			}
		end),
		ui.column {
			grow = 1,
			basis = 0,
			min_w = 0,
			gap = 4,
			label(read),
			title(read, function()
				return across() - (if read().round == true and read().image ~= nil then 80 else 0)
			end, function()
				return 40
			end),
			small(function()
				return under(read())
			end, "place-subtitle"),
		},
	}
end

local function colour(read: Read): Node
	return ui.overlay {
		w_full = true,
		h = COLOUR,
		overflow = "visible",
		colours(read, function()
			return COLOUR + 110
		end),
		ui.column {
			w_full = true,
			h = COLOUR,
			px = SIDE,
			pb = 24,
			gap = 6,
			justify = "end",
			title(read, across, function()
				return 100
			end),
			small(function()
				return read().subtitle
			end, "place-subtitle"),
		},
	}
end

-- An artist's picture across the page, their name at its foot. It drifts
-- slower than the page and melts into it.
local function picture(read: Read, offset: State<number>): Node
	local still = motion.reduced_now()
	return ui.overlay {
		w_full = true,
		ui.presence(function(): string?
			local place = read()
			return if place.pictures and place.pictures[1] then place.pictures[1] else place.image
		end, function(src)
			local loaded = ui.use_state(false)
			return fill {
				overflow = "hidden",
				mask_gradient = {
					angle = 180,
					stops = {
						{ 0, "#000000ff" },
						{ 0.35, "#000000e8" },
						{ 0.6, "#00000090" },
						{ 0.82, "#00000030" },
						{ 1, "#00000000" },
					},
				},
				ui.image {
					src = src,
					label = "",
					w_full = true,
					h_full = true,
					fit = "cover",
					y = if still then 0 else ui.map(offset, { from = { 0, PICTURE }, to = { 0, PICTURE * 0.38 }, clamp = true }),
					opacity = ui.tween(loaded, { from = 0, to = 1, duration = if still then motion.FAST else 420 }),
					on_load = function()
						loaded:set(true)
					end,
				},
				-- Keeps the name readable over any picture, pale or dark.
				fill {
					bg = "$app.wash",
					mask_gradient = { angle = 180, stops = { { 0.3, "#00000000" }, { 0.62, "#000000a8" }, { 0.85, "#000000ff" } } },
				},
			}
		end, {
			absolute = true,
			left = 0,
			right = 0,
			top = 0,
			h = PICTURE + 40,
			pointer_events = "none",
			initial = true,
			enter = motion.fade_in(240),
			exit = motion.fade(0, 240),
		}),
		ui.column {
			w_full = true,
			h = PICTURE,
			px = SIDE,
			pb = 16,
			gap = 6,
			justify = "end",
			label(read),
			title(read, across, function()
				return 110
			end),
		},
	}
end

function M.view(shape: Shape, read: Read, offset: State<number>): Node
	if shape == "cover" then
		return cover(read)
	elseif shape == "colour" then
		return colour(read)
	elseif shape == "picture" then
		return picture(read, offset)
	end
	return plain(read)
end

return M
