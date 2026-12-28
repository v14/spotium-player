-- Where concerts are looked for: a town, found by its name.

local B = require("../bridge")
local Icon = require("../ds/icon")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local Spinner = require("../ds/spinner")
local pane = require("../ds/pane")
local press = require("./press")

type Town = { id: string, name: string }

-- What is chosen, by its name: the app may say it by its id.
local function chosen(): string?
	local towns = B.towns:get()
	local selected = if towns then towns.selected else nil
	if not towns or not selected or selected == "" then
		return nil
	end
	for _, town in towns.items do
		if town.id == selected then
			return town.name
		end
	end
	return selected
end

local function is(town: Town): boolean
	local towns = B.towns:get()
	return towns ~= nil and (towns.selected == town.id or towns.selected == town.name)
end

local function field(open: State<boolean>): Node
	local text = ui.use_state("")
	local sent = ""
	ui.effect(function()
		local words = text:get()
		if words ~= sent then
			sent = words
			B.send("towns_search", { text = words })
		end
	end)
	local items = ui.computed(function(): { Town }
		local towns = B.towns:get()
		return if towns and text:get():find("%S") then towns.items else {}
	end)
	local function use(town: Town)
		B.send("town_use", { id = town.id })
		open:set(false)
	end
	return ui.column {
		w_full = true,
		gap = 4,
		ui.input(({
			id = "town-field",
			label = "Find a town",
			placeholder = "Find a town",
			autofocus = true,
			value = text,
			w_full = true,
			h = 34,
			px = 11,
			rounded = 9,
			bg = "$app.field",
			border = 1,
			border_color = "$border",
			text_size = "$type.13.5",
			on_submit = function()
				local first = items:peek()[1]
				if first then
					use(first)
				end
			end,
		} :: any) :: any),
		ui.each(items, function(town: Town)
			return MenuItem {
				label = town.name,
				literal = true,
				checked = is(town),
				on_click = function()
					use(town)
				end,
			}
		end, {
			w_full = true,
			max_h = function()
				return Menu.room(260, 60)
			end,
			key = function(town: Town)
				return town.id
			end,
		}),
		ui.show(function()
			return text:get():find("%S") ~= nil and #items:get() == 0
		end, function()
			return ui.row {
				w_full = true,
				h = 34,
				px = 10,
				gap = 8,
				items = "center",
				color = "$text.secondary",
				ui.show(function()
					local towns = B.towns:get()
					return towns ~= nil and towns.loading
				end, function()
					return Spinner { size = 14 }
				end, function()
					return ui.text { "No town by that name", text_size = "$type.13" }
				end),
			}
		end),
	}
end

return ui.component(function(): Node
	local open = ui.use_state(false)
	return ui.popover(pane.look {
		open = open,
		label = "Where to look for concerts",
		placement = { side = "bottom", align = "start", offset = 6 },
		w = 260,
		anchor = ui.row {
			id = "town",
			role = "button",
			label = function()
				local town = chosen()
				return if town then `Concerts near {town}. Change the town` else "Choose a town"
			end,
			focusable = true,
			focus_on_press = false,
			h = 32,
			pl = 11,
			pr = 14,
			gap = 7,
			items = "center",
			rounded = 16,
			bg = "$app.quiet",
			hover = { bg = "$app.quiet.hover" },
			active = { bg = "$app.quiet.pressed" },
			on_click = ui.toggle(open),
			on_key = press(function()
				open:set(true)
			end),
			Icon { "map-pin", size = 16 },
			ui.text {
				function()
					return chosen() or "Choose a town"
				end,
				literal = true,
				max_w = 220,
				truncate = true,
				text_size = "$type.13",
				weight = 500,
			},
		},
		build = function()
			return Menu.pane { field(open) }
		end,
	})
end)
