-- The sleep timer: a moon in the player that opens the choices, and the
-- time left in its place while the timer runs.

local B = require("../bridge")
local Icon = require("../ds/icon")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local format = require("../format")
local now = require("./now")

-- As wide as an hour's time, and as a button beside others while it is off.
local MOON = 32
local MINUTES = { 5, 10, 15, 30, 45, 60 }

-- When the app's number came, for counting on from it.
local came = 0
ui.effect(function()
	local _ = B.sleep:get()
	came = ui.now()
end)

-- It waits while the song it ends with is paused.
local function counting(): boolean
	local sleep = B.sleep:peek()
	return sleep ~= nil and sleep.counting ~= false
end

local function left(): number?
	local sleep = B.sleep:peek()
	if sleep == nil or sleep.left_ms == nil then
		return nil
	end
	return math.max(sleep.left_ms - (if counting() then ui.now() - came else 0), 0)
end

local M = { WIDTH = 44 }

export type Props = {
	name: string,
	open: State<boolean>?,
	-- Among other buttons: only as wide as it needs to be.
	tight: boolean?,
}

-- How wide it is among other buttons.
function M.width(): number
	return if B.sleep:get() then M.WIDTH else MOON
end

M.button = ui.component(function(props: Props): Node
	local open = props.open or ui.use_state(false)
	-- Seconds left, or nil while that is not known.
	local seconds = ui.use_state(nil :: number?)
	local tick: (() -> ())? = nil
	local function count()
		tick = nil
		local ms = left()
		seconds:set(if ms then math.ceil(ms / 1000) else nil)
		if ms and ms > 0 and counting() then
			tick = ui.after((ms - 1) % 1000 + 5, count)
		end
	end
	local function stop()
		if tick then
			tick()
			tick = nil
		end
	end
	ui.effect(function()
		local _ = B.sleep:get()
		stop()
		count()
	end)
	ui.on_cleanup(stop)

	local function on(): boolean
		return B.sleep:get() ~= nil
	end
	local function toggle()
		open:set(not (open:peek() or now.idle()))
	end
	return Menu.menu {
		open = open,
		label = "Sleep timer",
		placement = { side = "top", align = "center", offset = 14 },
		w = 196,
		anchor = ui.row {
			id = props.name,
			role = "button",
			label = function()
				local sleep, s = B.sleep:get(), seconds:get()
				if sleep == nil then
					return "Sleep timer"
				elseif s == nil then
					return "Sleep timer, until the end of this one"
				end
				local minutes = math.max(math.round(s / 60), 1)
				return `Sleep timer, {if minutes == 1 then "1 minute" else `{minutes} minutes`} left`
			end,
			tooltip = "Sleep timer",
			tooltip_delay = 600,
			focusable = true,
			focus_on_press = false,
			disabled = now.idle,
			opacity = function()
				return if now.idle() then 0.45 else 1
			end,
			w = if props.tight then M.width else M.WIDTH,
			h = 32,
			shrink = 0,
			items = "center",
			justify = "center",
			rounded = 8,
			color = function()
				return if on() then "$accent" else "$text.secondary"
			end,
			hover = { bg = "$hover" },
			active = { bg = "$pressed" },
			on_click = toggle,
			on_key = function(e)
				if e.key == "Enter" or e.key == " " then
					toggle()
					return true
				end
				return nil
			end,
			ui.show(function()
				return on() and seconds:get() ~= nil
			end, function()
				return ui.text {
					function()
						return format.clock((seconds:get() or 0) * 1000)
					end,
					id = `{props.name}-left`,
					tabular = true,
					text_size = 11.5,
					weight = 600,
				}
			end, function()
				return Icon { "moon", size = 17 }
			end),
		},
		lines = function()
			local sleep, p = B.sleep:peek(), B.player:peek()
			local out: { Node } = {}
			for i, minutes in MINUTES do
				out[i] = MenuItem {
					label = if minutes == 60 then "1 hour" else `{minutes} minutes`,
					on_click = function()
						B.send("sleep", { minutes = minutes })
					end,
				}
			end
			table.insert(out, MenuItem {
				label = if p and p.episode then "End of this episode" else "End of this song",
				checked = if sleep and sleep.mode == "end" then true else nil,
				on_click = function()
					open:set(false)
					B.send("sleep", { end_of_song = true })
				end,
			})
			if sleep then
				table.insert(out, Menu.line())
				table.insert(out, MenuItem {
					label = "Turn off the timer",
					on_click = function()
						B.send("sleep", {})
					end,
				})
			end
			return out
		end,
	}
end)

return M
