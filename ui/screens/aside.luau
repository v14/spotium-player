-- Now Playing: the song at large and what comes after it, the whole queue,
-- its lyrics, or what friends play. Beside the page where there is room, over it where there is not.

local B = require("../bridge")
local IconButton = require("../ds/icon_button")
local about_song = require("./about_song")
local chapters = require("./chapters")
local dj = require("./dj")
local friends = require("./friends")
local library = require("./library")
local like = require("./like")
local lyrics = require("./lyrics")
local motion = require("../ds/motion")
local nav = require("./nav")
local now = require("./now")
local panes = require("./panes")
local playing = require("./playing")
local queue = require("./queue")
local quiet = require("./quiet")
local scrollbar = require("../ds/scrollbar")
local visualiser = require("./visualiser")
local wash = require("./wash")

local M = {}

local PAD = 16
local WIDE = panes.ASIDE - PAD * 2

local function close(): Node
	return IconButton { id = "close-aside", icon = "close", label = "Close", size = 32, glyph = 17, on_click = panes.close_aside }
end

local function head(id: string, title: () -> string, beside: Node?): Node
	return ui.row {
		w_full = true,
		h = 52,
		shrink = 0,
		pl = PAD,
		pr = 10,
		gap = 8,
		items = "center",
		ui.text {
			title,
			id = id,
			literal = true,
			heading = 2,
			grow = 1,
			basis = 0,
			truncate = true,
			align = "left",
			text_size = "$type.14.5",
			weight = 650,
		},
		beside,
		close(),
	}
end

-- The song --------------------------------------------------------------

local function box(title: string, inside: Node): Node
	return ui.column {
		w_full = true,
		mt = 16,
		p = 6,
		rounded = 10,
		bg = "$app.field",
		ui.text { title, heading = 3, px = 8, py = 8, text_size = "$type.13", weight = 600 },
		inside,
	}
end

local function song(): Node
	local first = ui.computed(function(): { B.Queued }
		local queue = B.queue:get()
		return { queue[1] }
	end)
	return ui.scroll {
		id = "now",
		grow = 1,
		basis = 0,
		w_full = true,
		scrollbar = scrollbar(),
		ui.column {
			w_full = true,
			px = PAD,
			pb = PAD,
			visualiser.cover {
				id = "now-cover-button",
				bars = "now-visualiser",
				rounded = 10,
				cover = playing.cover { id = "now-cover", size = WIDE, rounded = 10, shadow = "$shadow.md", large = true },
			},
			ui.row {
				w_full = true,
				pt = 16,
				gap = 8,
				items = "center",
				ui.column {
					grow = 1,
					basis = 0,
					min_w = 0,
					h = 48,
					justify = "center",
					gap = 2,
					items = "start",
					playing.title { id = "now-name", size = 20, weight = 700 },
					playing.artists { id = "now-artist", size = 13.5 },
				},
				visualiser.button("toggle-visualiser"),
				like { id = "like-now", size = 36, glyph = 20 },
				dj.button("dj-next-now"),
			},
			dj.card(),
			ui.show(function()
				return #chapters.items:get() > 0
			end, function()
				return box("Chapters", chapters.list())
			end),
			ui.show(function()
				local p = B.player:get()
				return #first:get() > 0 or (p ~= nil and p.dj == nil)
			end, function()
				return ui.column {
					id = "up-next",
					w_full = true,
					mt = 16,
					p = 6,
					rounded = 10,
					bg = "$app.field",
					ui.row {
						w_full = true,
						h = 34,
						pl = 8,
						pr = 2,
						items = "center",
						ui.text {
							function()
								return if #first:get() > 0 then "Next in queue" else "Your queue is empty"
							end,
							heading = 3,
							grow = 1,
							basis = 0,
							truncate = true,
							align = "left",
							text_size = "$type.13",
							weight = 600,
						},
						ui.show(function()
							return #first:get() > 0
						end, function()
							return quiet {
								id = "see-queue",
								words = "Open queue",
								label = "Open the queue",
								act = function()
									panes.toggle_aside("queue")
								end,
							}
						end),
					},
					ui.each(first, queue.waiting, { w_full = true, key = queue.key }),
					ui.show(function()
						return #first:get() == 0
					end, function()
						return ui.row {
							px = 4,
							pb = 6,
							quiet {
								id = "find-something",
								words = "Search for something new",
								label = "Search for something new",
								act = nav.search,
							},
						}
					end),
				}
			end),
			about_song.view {},
		},
	}
end

-- The pane -----------------------------------------------------------------

local TITLES = { friends = "friends-title", lyrics = "lyrics-title", now = "now-from" }

local function words(): Node
	return ui.div {
		id = "lyrics-pane",
		role = "group",
		label = lyrics.name,
		grow = 1,
		basis = 0,
		w_full = true,
		lyrics.body { where = "pane" },
	}
end

local function pane(): Node
	return ui.presence(panes.aside, function(what)
		return ui.overlay {
			w_full = true,
			h_full = true,
			if what == "lyrics" then wash.view(0.34, 0.12) else nil,
			ui.column {
				w_full = true,
				h_full = true,
				if what == "queue" then queue.head(close()) else head(
					TITLES[what],
					function()
						if what == "friends" then
							return "Friend activity"
						elseif what == "lyrics" then
							return lyrics.name()
						end
						local context = now.context:get()
						return (if context then library.name(context) else nil) or "Now playing"
					end,
					if what == "lyrics"
						then ui.row {
							gap = 2,
							lyrics.languages { name = "translate-pane", plain = true },
							IconButton {
								id = "lyrics-over",
								icon = "expand",
								label = "Show over the page",
								size = 32,
								glyph = 16,
								on_click = lyrics.over,
							},
						}
						else nil
				),
				if what == "queue"
					then queue.pane()
					elseif what == "friends" then friends.view()
					elseif what == "lyrics" then words()
					else song(),
			},
		}
	end, { w_full = true, h_full = true, enter = motion.fade_in(motion.BASE), exit = motion.fade(0, motion.FAST) })
end

local function label(): string
	local what = panes.aside:get()
	return if what == "queue"
		then "Queue"
		elseif what == "friends" then "Friend activity"
		elseif what == "lyrics" then lyrics.name()
		else "Now Playing"
end

M.queue = queue.view

-- Beside the page. The pane keeps its width while its place opens and
-- closes, so nothing in it moves.
M.beside = ui.component(function(): Node
	local width = panes.aside_width()
	local there = ui.computed(function(): boolean
		return width:get() > 0 or panes.place:get() == "beside"
	end)
	return ui.div {
		w = width,
		h_full = true,
		shrink = 0,
		overflow = "hidden",
		ui.show(there, function()
			return ui.div {
				id = "aside",
				role = "group",
				label = label,
				absolute = true,
				left = panes.GAP,
				top = 0,
				w = panes.ASIDE,
				h_full = true,
				rounded = 12,
				overflow = "hidden",
				bg = "$app.panel",
				border = 1,
				border_over = true,
				border_color = "$border.subtle",
				pane(),
			}
		end),
	}
end)

function M.over(): Node
	return ui.presence(function()
		return if panes.place:get() == "over" then "over" else nil
	end, function()
		return ui.div {
			id = "aside",
			role = "group",
			label = label,
			w_full = true,
			h_full = true,
			rounded = 12,
			overflow = "hidden",
			bg = "$app.menu",
			border = 1,
			border_over = true,
			border_color = "$border",
			shadow = "$shadow.lg",
			pointer_events = "auto",
			pane(),
		}
	end, {
		absolute = true,
		right = 0,
		top = 0,
		bottom = 0,
		w = panes.ASIDE,
		pointer_events = "none",
		enter = if motion.reduced_now()
			then motion.fade_in()
			else {
				opacity = { from = 0, to = 1 },
				x = { from = 24, to = 0 },
				duration = motion.SLOW,
				ease = motion.OUT,
			},
		exit = motion.fade(0, motion.FAST),
	})
end

return M
