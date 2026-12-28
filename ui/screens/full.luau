-- The full screen player, over the whole window: the cover at its largest
-- on its own colour, and beside it the lyrics, the queue or the chapters.
-- The controls fade while the mouse rests. Escape leaves.

local B = require("../bridge")
local IconButton = require("../ds/icon_button")
local aside = require("./aside")
local chapters = require("./chapters")
local controls = require("./controls")
local dj = require("./dj")
local like = require("./like")
local lyrics = require("./lyrics")
local motion = require("../ds/motion")
local nav = require("./nav")
local now = require("./now")
local panes = require("./panes")
local playing = require("./playing")
local progress = require("./position_bar")
local scrollbar = require("../ds/scrollbar")
local sleep = require("./sleep")
local speed = require("./speed")
local visualiser = require("./visualiser")
local volume = require("./volume")
local wash = require("./wash")

local M = {}

type Side = "none" | "lyrics" | "queue" | "chapters"

-- How long the mouse rests before the controls go.
local REST = 3000
-- What stands under the cover: the words, and the bars when they show.
local WORDS, BARS = 82, 56

local kept = ui.persist("full-side", "none" :: Side)
local side = ui.computed(function(): Side
	local what = kept:get()
	return if what == "chapters" and #chapters.items:get() == 0 then "none" else what
end)

M.open = ui.computed(function(): boolean
	return nav.full:get() and B.player:get() ~= nil and B.session:get().status == "ready"
end)

-- What lies under it stops being drawn once it is covered.
M.covers = ui.state("full-covers", false)
ui.effect(function()
	if M.open:get() then
		return ui.after(motion.SLOW + 60, function()
			M.covers:set(true)
		end)
	end
	M.covers:set(false)
	return nil
end)

-- The controls --------------------------------------------------------------

local awake = ui.state("full-awake", true)
local menus = {
	sleep = ui.state("full-sleep-open", false),
	speed = ui.state("full-speed-open", false),
	words = ui.state("full-words-open", false),
}
local moved = 0
local resting: (() -> ())? = nil

local function rest()
	resting = nil
	local left = REST - (ui.now() - moved)
	if left > 0 then
		resting = ui.after(left + 5, rest)
	elseif now.playing:peek() and not menus.sleep:peek() and not menus.speed:peek() and not menus.words:peek() then
		awake:set(false)
	end
end

-- Something moved: the controls are there, and for a while longer.
function M.wake()
	moved = ui.now()
	awake:set(true)
	if resting == nil and nav.full:peek() then
		resting = ui.after(REST + 5, rest)
	end
end

ui.effect(function()
	-- Paused, or with a menu open, they stay.
	local _, _, _, _ = now.playing:get(), menus.sleep:get(), menus.speed:get(), menus.words:get()
	if M.open:get() then
		M.wake()
	elseif resting then
		resting()
		resting = nil
	end
end)

-- Lyrics and queue from a key: on the full screen while it is there, and in
-- their usual place otherwise.
function M.toggle(what: "lyrics" | "queue")
	if M.open:peek() then
		kept:set(if side:peek() == what then "none" else what)
		M.wake()
	elseif what == "lyrics" then
		lyrics.toggle()
	else
		panes.toggle_aside(what)
	end
end

-- The words over the whole window, and out of them again.
function M.words()
	if M.open:peek() and side:peek() == "lyrics" then
		nav.full:set(false)
	elseif B.player:peek() then
		ui.batch(function()
			kept:set("lyrics")
			nav.full:set(true)
		end)
	end
end

local function fading(): any
	return ui.tween(awake, { from = 0, to = 1, duration = motion.ms(420), ease = motion.EASE })
end

local function choice(what: Side, icon: () -> string, name: () -> string): Node
	return controls.mode {
		id = `full-{what}`,
		icon = icon,
		label = function()
			return if side:get() == what then `Close {name()}` else `Open {name()}`
		end,
		on = function()
			return side:get() == what
		end,
		act = function()
			kept:set(if side:peek() == what then "none" else what)
		end,
	}
end

local function bar(): Node
	return ui.row {
		absolute = true,
		top = 14,
		right = 18,
		gap = 4,
		items = "center",
		opacity = fading(),
		visualiser.button("full-visualiser"),
		ui.show(function()
			return side:get() == "lyrics"
		end, function()
			return lyrics.languages { name = "translate-full", plain = true, open = menus.words }
		end),
		choice("lyrics", function()
			return if now.episode:get() then "transcript" else "lyrics"
		end, function()
			return if now.episode:get() then "the transcript" else "the lyrics"
		end),
		ui.show(function()
			return #chapters.items:get() > 0
		end, function()
			return choice("chapters", function()
				return "chapters"
			end, function()
				return "the chapters"
			end)
		end),
		choice("queue", function()
			return "next_up"
		end, function()
			return "the queue"
		end),
		ui.show(now.sound, function()
			return IconButton {
				id = "full-mini",
				icon = "mini",
				label = "Go to the mini player",
				size = 32,
				glyph = 18,
				on_click = function()
					nav.full:set(false)
					B.send("mini_player", { on = true })
				end,
			}
		end),
		IconButton {
			id = "close-full",
			icon = "full-screen-exit",
			label = "Leave the full screen player",
			size = 32,
			glyph = 17,
			on_click = function()
				nav.full:set(false)
			end,
		},
	}
end

local function foot(): Node
	return ui.column {
		id = "full-controls",
		w_full = true,
		max_w = 860,
		shrink = 0,
		gap = 8,
		items = "center",
		opacity = fading(),
		progress { name = "full-position" },
		ui.overlay {
			relative = true,
			w_full = true,
			ui.row {
				w_full = true,
				justify = "center",
				controls.row {
					prefix = "full-",
					big = true,
					gap = 14,
					before = ui.row {
						w = 44,
						shrink = 0,
						ui.show(now.episode, function()
							return speed { name = "full-speed", open = menus.speed }
						end),
					},
					after = ui.row {
						w = 44,
						shrink = 0,
						ui.show(now.sound, function()
							return sleep.button { name = "full-sleep", open = menus.sleep }
						end),
					},
				},
			},
			ui.row {
				absolute = true,
				right = 0,
				top = 0,
				bottom = 0,
				items = "center",
				volume.View { prefix = "full-", w = 92 },
			},
		},
	}
end

-- The song ---------------------------------------------------------------

local Stage = ui.component(function(): Node
	local ground: any = ui.ref()
	local function size(): number
		local below = WORDS + (if visualiser.there() then BARS else 0)
		return math.clamp(math.min(ground.width or 0, (ground.height or 0) - below), 120, 720)
	end
	return ui.column {
		ref = ground,
		grow = 1,
		basis = 0,
		min_w = 0,
		h_full = true,
		items = "center",
		justify = "center",
		ui.column {
			w = size,
			shrink = 0,
			ui.overlay {
				w_full = true,
				h = size,
				shrink = 0,
				playing.cover { id = "full-cover", size = 320, fluid = true, rounded = 14, shadow = "$shadow.lg", large = true },
				dj.on_cover("full-dj-words", 6),
			},
			visualiser.view { id = "full-bars", h = 40, mt = 16 },
			ui.row {
				w_full = true,
				h = WORDS - 18,
				mt = 18,
				gap = 12,
				items = "center",
				ui.column {
					grow = 1,
					basis = 0,
					min_w = 0,
					dj.or_song {
						id = "full-dj",
						size = 20,
						loud = true,
						song = function()
							return ui.column {
								w_full = true,
								gap = 3,
								items = "start",
								playing.title { id = "full-title", size = 26, weight = 750 },
								playing.artists { id = "full-artists", size = 16 },
							}
						end,
					},
				},
				like { id = "like-full", size = 40, glyph = 24 },
				dj.button("full-dj-next"),
			},
		},
	}
end)

local function beside(): Node
	return ui.presence(function()
		return if side:get() ~= "none" then side:get() else nil
	end, function(what)
		return ui.div {
			id = "full-side",
			role = "group",
			label = if what == "lyrics" then lyrics.name elseif what == "queue" then "Queue" else "Chapters",
			w_full = true,
			h_full = true,
			if what == "lyrics"
				then lyrics.body { where = "full" }
				else ui.column {
					w_full = true,
					h_full = true,
					max_w = 460,
					mx = "auto",
					p = 8,
					rounded = 14,
					bg = "$app.field",
					if what == "queue"
						then aside.queue()
						else ui.scroll {
							grow = 1,
							basis = 0,
							w_full = true,
							scrollbar = scrollbar(),
							p = 6,
							chapters.list(),
						},
				},
		}
	end, { w_full = true, h_full = true, enter = motion.fade_in(motion.SLOW), exit = motion.fade(0, motion.FAST) })
end

local View = ui.component(function(): Node
	return ui.overlay {
		id = "full",
		role = "group",
		label = "Full screen player",
		w_full = true,
		h_full = true,
		bg = "$app.page",
		pointer_events = "auto",
		on_pointer_move = function()
			M.wake()
		end,
		on_click = function() end,
		on_wheel = function()
			return true
		end,
		wash.view(0.62, 0.24),
		ui.div { absolute = true, left = 0, right = 0, top = 0, h = 56, window_drag = true },
		ui.column {
			w_full = true,
			h_full = true,
			px = 48,
			pt = 64,
			pb = 24,
			gap = 18,
			items = "center",
			ui.row {
				w_full = true,
				grow = 1,
				basis = 0,
				min_h = 0,
				max_w = 1500,
				gap = 48,
				Stage {},
				ui.show(function()
					return side:get() ~= "none"
				end, function()
					return ui.div { grow = 1.1, basis = 0, min_w = 0, h_full = true, beside() }
				end),
			},
			foot(),
		},
		bar(),
	}
end)

function M.view(): Node
	return ui.presence(function()
		return if M.open:get() then "full" else nil
	end, function()
		return View {}
	end, {
		absolute = true,
		top = 0,
		left = 0,
		right = 0,
		bottom = 0,
		pointer_events = "none",
		enter = motion.fade_in(motion.SLOW),
		exit = motion.fade(0, motion.BASE),
	})
end

return M
