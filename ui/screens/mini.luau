-- The mini player: a small window that stays over the others. Low, it is a
-- line with the cover at its side; taller, the cover fills it.

local B = require("../bridge")
local IconButton = require("../ds/icon_button")
local controls = require("./controls")
local dj = require("./dj")
local like = require("./like")
local motion = require("../ds/motion")
local now = require("./now")
local playing = require("./playing")
local progress = require("./position_bar")
local sleep = require("./sleep")
local speed = require("./speed")
local volume = require("./volume")
local wash = require("./wash")

local PAD = 12
-- From these heights the progress shows, and the cover goes on top.
local ROOM, TALL = 116, 230

-- The window's own word for it. The app's is `mini`; closing the window
-- tells the app.
local open = ui.state("mini-open", false)
ui.effect(function()
	open:set(B.mini:get())
end)
ui.effect(function()
	if not open:get() and B.mini:peek() then
		B.send("mini_player", { on = false })
	end
end)

local function close(): Node
	return IconButton {
		id = "close-mini",
		icon = "close",
		label = "Close the mini player",
		size = 24,
		glyph = 13,
		on_click = function()
			open:set(false)
		end,
	}
end

local function words(): Node
	return ui.column {
		grow = 1,
		basis = 0,
		min_w = 0,
		dj.or_song {
			id = "mini-dj",
			song = function()
				return ui.column {
					w_full = true,
					gap = 2,
					items = "start",
					playing.title { id = "mini-title", size = 13.5, weight = 650 },
					playing.artists { id = "mini-artists", size = 12 },
				}
			end,
		},
	}
end

local function transport(few: boolean): Node
	return controls.row {
		prefix = "mini-",
		few = few,
		gap = 2,
		before = if few then nil else ui.show(now.episode, function()
			return speed { name = "mini-speed" }
		end),
		after = if few then nil else ui.show(now.sound, function()
			return sleep.button { name = "mini-sleep" }
		end),
	}
end

-- The cover as high as the line is.
local Low = ui.component(function(props: { room: boolean }): Node
	local row: any = ui.ref()
	local function size(): number
		return math.clamp(row.height or 60, 48, 190)
	end
	return ui.row {
		ref = row,
		w_full = true,
		h_full = true,
		gap = PAD,
		items = "center",
		ui.div {
			w = size,
			h = size,
			shrink = 0,
			playing.cover { id = "mini-cover", size = 120, fluid = true, rounded = 8, large = true },
		},
		if props.room
			then ui.column {
				grow = 1,
				basis = 0,
				min_w = 0,
				gap = 4,
				ui.row { w_full = true, gap = 4, items = "start", words(), like { id = "like-mini", size = 24, glyph = 14 }, dj.button("mini-dj-next", 24), close() },
				ui.div { w_full = true, transport(true) },
				progress { name = "mini-position" },
			}
			else ui.row { grow = 1, basis = 0, min_w = 0, gap = 6, items = "center", words(), transport(true), close() },
	}
end)

local High = ui.component(function(): Node
	local ground: any = ui.ref()
	local function size(): number
		return math.max(math.min(ground.width or 0, ground.height or 0), 40)
	end
	return ui.column {
		w_full = true,
		h_full = true,
		gap = 8,
		ui.row {
			w_full = true,
			h = 24,
			shrink = 0,
			mt = -4,
			mr = -4,
			items = "center",
			justify = "between",
			volume.View { prefix = "mini-", w = 72, size = 24, glyph = 15 },
			close(),
		},
		ui.row {
			ref = ground,
			w_full = true,
			grow = 1,
			basis = 0,
			min_h = 0,
			items = "center",
			justify = "center",
			ui.overlay {
				w = size,
				h = size,
				shrink = 0,
				playing.cover { id = "mini-cover", size = 300, fluid = true, rounded = 10, shadow = "$shadow.md", large = true },
				dj.on_cover("mini-dj-words", 4),
			},
		},
		ui.row { w_full = true, h = 40, shrink = 0, gap = 8, items = "center", words(), like { id = "like-mini" }, dj.button("mini-dj-next") },
		progress { name = "mini-position" },
		transport(false),
	}
end)

local function nothing(): Node
	return ui.row {
		w_full = true,
		h_full = true,
		gap = 8,
		items = "center",
		ui.text { "Nothing is playing", grow = 1, basis = 0, align = "center", text_size = "$type.13", color = "$text.secondary" },
		close(),
	}
end

ui.window {
	id = "mini",
	title = "Mini player",
	open = open,
	width = 340,
	height = 148,
	min_width = 270,
	min_height = 76,
	max_width = 640,
	max_height = 760,
	frame_autosave = "mini",
	level = "always_on_top",
	decorations = false,
	function(): Node
		local root: any = ui.ref()
		local shape = ui.computed(function(): string
			local height = root.height or 0
			height = if height > 0 then height else 148
			if now.idle() then
				return "nothing"
			end
			return if height >= TALL then "high" elseif height >= ROOM then "room" else "low"
		end)
		return ui.overlay {
			id = "mini-player",
			ref = root,
			role = "group",
			label = "Mini player",
			w_full = true,
			h_full = true,
			color = "$text.primary",
			bg = "$app.page",
			window_drag = true,
			on_key = function(e)
				if e.key == " " and not (e.editing or e["repeat"]) and B.player:peek() then
					B.send("toggle")
					return true
				elseif e.key == "Escape" or (e.key == "w" and e.cmd) then
					open:set(false)
					return true
				end
				return nil
			end,
			wash.view(0.42, 0.16),
			ui.presence(shape, function(what)
				return ui.div {
					w_full = true,
					h_full = true,
					p = PAD,
					if what == "nothing"
						then nothing()
						elseif what == "high" then High {}
						else Low { room = what == "room" },
				}
			end, { w_full = true, h_full = true, enter = motion.fade_in(motion.BASE), exit = motion.fade(0) }),
		}
	end,
}

return nil
