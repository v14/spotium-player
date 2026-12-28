-- Where the music plays: the menu of devices, and the line along the
-- player's foot while it plays somewhere else.

local B = require("../bridge")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local Menu = require("../ds/menu")
local Note = require("../ds/note")
local Skeleton = require("../ds/skeleton")
local Spinner = require("../ds/spinner")
local PlayingBars = require("./playing_bars")
local motion = require("../ds/motion")
local pane = require("../ds/pane")
local row_look = require("../ds/row_look")
local scrollbar = require("../ds/scrollbar")

local M = {}

local WIDTH = 304
-- The player under it, which it stands clear of.
local BAR = 88

local ICONS = {
	computer = "computer",
	phone = "phone",
	speaker = "speaker",
	tv = "tv",
	cast = "cast",
	other = "devices",
}

-- What it plays on when that is not this Mac: the list's word for it, or
-- the player's while the list isn't read.
local elsewhere = ui.computed(function(): string?
	for _, device in B.devices:get() or {} do
		if device.active then
			return if device.here then nil else device.name
		end
	end
	local p = B.player:get()
	return if p then p.device else nil
end)

local function device(id: string): Node
	local function find(list: { B.Device }?): B.Device?
		for _, one in list or {} do
			if one.id == id then
				return one
			end
		end
		return nil
	end
	local function active(): boolean
		local one = find(B.devices:get())
		return one ~= nil and one.active
	end
	local first = find(B.devices:peek()) :: B.Device
	local function use()
		local one = find(B.devices:peek())
		if one and not one.active then
			B.send("use_device", { id = id })
		end
	end
	return ui.row {
		id = `device-{id}`,
		role = "button",
		label = first.name,
		pressed = active,
		focusable = true,
		focus_on_press = false,
		w_full = true,
		h = 50,
		px = 10,
		gap = 12,
		items = "center",
		variants = row_look,
		on_click = use,
		on_key = function(e)
			if e.key == "Enter" then
				use()
				return true
			end
			return nil
		end,
		color = function()
			return if active() then "$accent" else "$text.primary"
		end,
		Icon { ICONS[first.kind] or "devices", size = 20 },
		ui.column {
			grow = 1,
			basis = 0,
			min_w = 0,
			gap = 1,
			ui.text { first.name, literal = true, w_full = true, truncate = true, align = "left", text_size = "$type.13.5", weight = 500 },
			ui.show(function()
				return active() or first.here
			end, function()
				return ui.text {
					function()
						return if not active() then "This Mac" elseif first.here then "Playing on this Mac" else "Playing here"
					end,
					text_size = "$type.12",
					color = "$text.secondary",
				}
			end),
		},
		ui.show(active, function()
			return PlayingBars { size = 13 }
		end),
	}
end

-- The Spotify app on this Mac, for what only it may play.
local function spotify(): Node
	local function status(): string
		local app = B.spotify_app:get()
		return if app then app.status else "off"
	end
	local function toggle()
		local app = B.spotify_app:peek()
		if app then
			B.send("spotify_app", { on = not app.on })
		end
	end
	return ui.show(function()
		local app = B.spotify_app:get()
		return app ~= nil and app.installed
	end, function()
		return ui.column {
			w_full = true,
			ui.div { h = 1, my = 6, mx = 10, bg = "$border" },
			ui.row {
				id = "spotify-app",
				role = "switch",
				label = "Play through the Spotify app",
				checked = function()
					local app = B.spotify_app:get()
					return app ~= nil and app.on
				end,
				focusable = true,
				focus_on_press = false,
				w_full = true,
				min_h = 50,
				px = 10,
				py = 7,
				gap = 12,
				items = "center",
				variants = row_look,
				color = function()
					return if status() == "on" then "$accent" else "$text.primary"
				end,
				on_click = toggle,
				on_key = function(e)
					if e.key == "Enter" or e.key == " " then
						toggle()
						return true
					end
					return nil
				end,
				Icon { "computer", size = 20 },
				ui.column {
					grow = 1,
					basis = 0,
					min_w = 0,
					gap = 1,
					ui.text { "Spotify app", w_full = true, truncate = true, align = "left", text_size = "$type.13.5", weight = 500 },
					ui.text {
						function()
							local s = status()
							return if s == "on"
								then "It makes the sound. Speed, equalizer and the visualiser rest."
								elseif s == "starting" then "Starting…"
								else "Let it make the sound"
						end,
						id = "spotify-app-status",
						live = "polite",
						w_full = true,
						wrap = true,
						align = "left",
						text_size = "$type.12",
						line_height = "$line.16",
						color = "$text.secondary",
					},
				},
				ui.switch(status, {
					starting = function()
						return Spinner { size = 14, label = "Starting" }
					end,
					on = function()
						return Icon { "check", size = 16 }
					end,
				}),
			},
		}
	end)
end

local function list(): Node
	local ids = ui.computed(function(): { string }
		local out = {}
		for i, one in B.devices:get() or {} do
			out[i] = one.id
		end
		return out
	end)
	return ui.column {
		id = "devices",
		w_full = true,
		ui.text { "Play on", heading = 2, px = 10, pt = 8, pb = 8, text_size = "$type.14.5", weight = 650 },
		ui.show(function()
			return B.devices:get() == nil
		end, function()
			local out: any = { label = "Loading", w_full = true, opacity = Skeleton.breath() }
			for i = 1, 3 do
				out[i] = ui.row {
					h = 50,
					px = 10,
					gap = 12,
					items = "center",
					Skeleton.bar { w = 20, h = 20, rounded = 5 },
					Skeleton.bar { w = 150 - i * 22, h = 10 },
				}
			end
			return ui.column(out)
		end),
		ui.show(function()
			return B.devices:get() ~= nil and #ids:get() == 0
		end, function()
			return Note {
				icon = "devices",
				title = "No devices found",
				text = "Open Spotify on another device to see it here.",
				small = true,
			}
		end),
		ui.each(ids, device, { w_full = true, key = function(id: string)
			return id
		end }),
		spotify(),
	}
end

M.button = ui.component(function(): Node
	local open = ui.use_state(false)
	-- The list's own height: a scroll keeps the height it opened with, and
	-- the devices come after that.
	local all: any = ui.ref()
	ui.effect(function()
		if open:get() then
			B.send("devices_shown", { on = true })
			return function()
				B.send("devices_shown", { on = false })
			end
		end
		return nil
	end)
	return ui.popover(pane.look {
		open = open,
		label = "Devices",
		placement = { side = "top", align = "end", offset = 14 },
		w = WIDTH,
		anchor = IconButton {
			id = "open-devices",
			icon = "devices",
			label = "Play on another device",
			size = 32,
			glyph = 17,
			color = function()
				return if elsewhere:get() then "$accent" else "$text.secondary"
			end,
			on_click = function()
				open:set(not open:peek())
			end,
		},
		build = function()
			return ui.div {
				w_full = true,
				p = 6,
				ui.scroll {
					w_full = true,
					h = function()
						return math.clamp(all.height or 0, 90, Menu.room(440, BAR))
					end,
					scrollbar = scrollbar(),
					overscroll = "contain",
					ui.div { ref = all, w_full = true, shrink = 0, list() },
				},
			}
		end,
	})
end)

local STRIP = 26

-- “Listening on …”, under the player's controls.
function M.strip(): Node
	local there = ui.computed(function(): boolean
		return elsewhere:get() ~= nil
	end)
	-- The name stays while the line closes.
	local name = ui.use_state("")
	ui.effect(function()
		local now = elsewhere:get()
		if now then
			name:set(now)
		end
	end)
	return ui.div {
		w_full = true,
		overflow = "hidden",
		h = ui.tween(there, { from = 0, to = STRIP, duration = motion.ms(motion.SLOW), ease = motion.OUT }),
		invisible = function()
			return not there:get()
		end,
		ui.row {
			w_full = true,
			h = STRIP,
			px = 16,
			gap = 7,
			items = "center",
			justify = "end",
			bg = "$accent",
			color = "$accent.text",
			Icon { "speaker", size = 13 },
			ui.text {
				function()
					return `Listening on {name:get()}`
				end,
				id = "device",
				literal = true,
				live = "polite",
				truncate = true,
				text_size = "$type.12",
				weight = 600,
			},
		},
	}
end

return M
