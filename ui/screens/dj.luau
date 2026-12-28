-- Spotify's DJ: it makes the next few songs while it plays, and a voice
-- speaks between them (docs/bridge/dj.md).

local B = require("../bridge")
local Button = require("../ds/button")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local motion = require("../ds/motion")
local nav = require("./nav")
local pane = require("../ds/pane")
local PlayingBars = require("./playing_bars")

local M = {}

M.plays = ui.computed(function(): boolean
	local p = B.player:get()
	return p ~= nil and p.is_dj == true
end)

-- Shuffle and repeat rest: DJ has an order of its own.
function M.rests(): boolean
	return B.player:get() == nil or M.plays:get()
end

-- What it says, "" while the words are not known, nil while music plays.
local function said(): string?
	local p = B.player:get()
	return if p then p.dj else nil
end

-- DJ was asked for a song that is not there yet.
M.asked = ui.computed(function(): boolean
	local p = B.player:get()
	return p ~= nil and p.is_dj == true and p.dj_asked == true
end)

-- Its page is in view, and shows the words itself.
function M.in_view(): boolean
	local page = B.page:get()
	return page ~= nil and page.is_dj == true and nav.current:get() == page.uri and not nav.lyrics:get() and not nav.library:get()
end

M.talks = ui.computed(function(): boolean
	return said() ~= nil
end)

-- The bars and the words that say who speaks, or who is about to. `loud` is
-- read out as well.
function M.sign(props: { id: string?, size: number?, loud: boolean?, asked: boolean? }): Node
	return ui.row {
		gap = 8,
		items = "center",
		PlayingBars { size = 12 },
		ui.text {
			if props.asked then "DJ" else "The DJ is talking",
			id = props.id,
			live = if props.loud then "polite" else nil,
			text_size = props.size or 13,
			weight = 600,
			truncate = true,
		},
	}
end

-- While it talks or picks, a player says so where the song's title and
-- artists are.
function M.or_song(props: { id: string, size: number?, loud: boolean?, song: () -> Node }): Node
	local function says(asked: boolean): Node
		return ui.column {
			w_full = true,
			gap = 2,
			items = "start",
			M.sign { id = props.id, size = props.size, loud = props.loud, asked = asked },
			ui.text {
				if asked then "Picking your music" else "Your music is next",
				truncate = true,
				text_size = "$type.12",
				color = "$text.secondary",
			},
		}
	end
	return ui.show(M.asked, function()
		return says(true)
	end, function()
		return ui.show(M.talks, function()
			return says(false)
		end, props.song)
	end)
end

-- What it says, on glass, when the app knows the words. `there` says whether
-- this is a place to show them now.
function M.words(props: { id: string, lines: number?, there: (() -> boolean)? }): Node
	return ui.presence(function()
		local words = said()
		return if words and words ~= "" and (props.there == nil or props.there()) then words else nil
	end, function(words)
		return ui.row {
			w_full = true,
			justify = "center",
			ui.div(pane.look {
				backdrop_blur = 24,
				shadow = "$shadow.md",
				max_w = 560,
				px = 16,
				py = 11,
				ui.text {
					words,
					id = props.id,
					literal = true,
					text_size = "$type.13",
					line_height = "$line.19",
					lines = props.lines or 4,
					truncate = true,
					wrap = "balance",
					align = "center",
				},
			}),
		}
	end, { w_full = true, enter = motion.rise(6), exit = motion.fade(0) })
end

-- What it says or that it picks, in Now Playing.
function M.card(): Node
	local function says(asked: boolean): Node
		return ui.column {
			w_full = true,
			mt = 16,
			p = 14,
			gap = 6,
			rounded = 10,
			bg = "$app.field",
			M.sign { id = "dj-card", asked = asked },
			ui.show(function()
				return asked or said() ~= ""
			end, function()
				return ui.text {
					function()
						return if asked then "Picking your music" else said() or ""
					end,
					id = "dj-said",
					literal = true,
					w_full = true,
					wrap = true,
					text_size = "$type.13",
					line_height = "$line.19",
					color = "$text.secondary",
				}
			end),
		}
	end
	return ui.show(M.asked, function()
		return says(true)
	end, function()
		return ui.show(M.talks, function()
			return says(false)
		end)
	end)
end

-- The words along the foot of a cover, where a player has no other room.
function M.on_cover(id: string, lines: number): Node
	return ui.div { absolute = true, left = 10, right = 10, bottom = 10, pointer_events = "none", M.words { id = id, lines = lines } }
end

local function pick()
	if M.plays:peek() then
		B.send("dj_next")
	else
		B.send("play_page", {})
	end
end

-- Another mood, artist or time: beside the song while DJ plays.
function M.button(id: string, size: number?): Node
	return ui.show(M.plays, function()
		return IconButton {
			id = id,
			icon = "dj",
			label = "Let DJ pick something else",
			size = size or 32,
			glyph = if size then size * 0.6 else 18,
			on_click = pick,
		}
	end)
end

-- And on its page.
function M.pick(): Node
	return Button {
		id = "dj-pick",
		label = "Let DJ pick",
		icon = Icon { "dj", size = 17 },
		on_click = pick,
	}
end

-- What its page has in place of songs: the words while it talks.
function M.body(): Node
	return ui.presence(function(): string
		local words = if M.plays:get() then said() else nil
		if words then
			return `says {words}`
		end
		if M.asked:get() then
			return "picks"
		end
		return if M.plays:get() then "plays" else "rests"
	end, function(what)
		local words = what:match("^says (.*)$")
		if words == nil then
			return ui.text {
				if what == "picks"
					then "DJ is picking your music"
					elseif what == "plays" then "Not in the mood for this? Let DJ pick something else."
					else "DJ picks songs for you and talks between them. Press play to start.",
				id = "dj-hint",
				w_full = true,
				max_w = 560,
				wrap = true,
				align = "left",
				text_size = "$type.14",
				line_height = "$line.21",
				color = "$text.secondary",
			}
		end
		return ui.column {
			w_full = true,
			max_w = 680,
			gap = 12,
			live = "polite",
			ui.row { color = "$text.secondary", M.sign { id = "dj-talks" } },
			if words ~= ""
				then ui.text {
					words,
					id = "dj-page-words",
					literal = true,
					w_full = true,
					wrap = true,
					align = "left",
					text_size = "$type.24",
					line_height = "$line.33",
					weight = 600,
					letter_spacing = -0.3,
				}
				else nil,
		}
	end, { w_full = true, px = 24, pt = 14, enter = motion.rise(6), exit = motion.fade(0) })
end

return M
