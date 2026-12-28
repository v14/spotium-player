-- How fast an episode plays.

local B = require("../bridge")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local now = require("./now")

local SPEEDS = { 0.5, 0.8, 1, 1.2, 1.5, 1.8, 2, 2.5, 3, 3.5 }

local function words(speed: number): string
	return `{math.round(speed * 100) / 100}×`
end

local function speed(): number
	local settings = B.settings:get()
	return if settings then settings.speed or 1 else 1
end

return ui.component(function(props: { name: string, open: State<boolean>? }): Node
	local open = props.open or ui.use_state(false)
	local function off(): boolean
		return now.idle() or now.away:get()
	end
	local function toggle()
		open:set(not (open:peek() or off()))
	end
	return Menu.menu {
		open = open,
		label = "Speed",
		placement = { side = "top", align = "center", offset = 14 },
		w = 132,
		anchor = ui.row {
			id = props.name,
			role = "button",
			label = function()
				return if now.away:get() then "Speed, only when Spotium plays the sound itself" else `Speed, {words(speed())}`
			end,
			tooltip = "Speed",
			tooltip_delay = 600,
			focusable = true,
			focus_on_press = false,
			disabled = off,
			opacity = function()
				return if off() then 0.45 else 1
			end,
			w = 44,
			h = 32,
			shrink = 0,
			items = "center",
			justify = "center",
			rounded = 8,
			color = function()
				return if speed() ~= 1 and not off() then "$accent" else "$text.secondary"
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
			ui.text {
				function()
					return words(speed())
				end,
				literal = true,
				tabular = true,
				text_size = "$type.12.5",
				weight = 650,
			},
		},
		lines = function()
			local out: { Node } = {}
			for i, one in SPEEDS do
				out[i] = MenuItem {
					label = words(one),
					literal = true,
					checked = math.abs(one - speed()) < 0.005,
					on_click = function()
						open:set(false)
						B.send("set", { name = "speed", value = one })
					end,
				}
			end
			return out
		end,
	}
end)
