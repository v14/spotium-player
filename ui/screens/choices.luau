-- The ways to look at a page: a few as pills, one of which is on. Those with
-- a name of their own (an order, a distance) are a menu.

local B = require("../bridge")
local Icon = require("../ds/icon")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local pill = require("./pill")
local press = require("./press")
local towns = require("./towns")

local FEW = 5

local function choose(id: string, option: string)
	B.send("place_choose", { id = id, option = option })
end

local Drop = ui.component(function(props: { first: B.Choice, read: () -> B.Choice }): Node
	local first, read = props.first, props.read
	local open = ui.use_state(false)
	local function selected(): string
		local choice = read()
		for _, option in choice.options do
			if option.id == choice.selected then
				return option.label
			end
		end
		return ""
	end
	local name = first.label or "Show"
	return Menu.menu {
		open = open,
		label = name,
		placement = { side = "bottom", align = "start", offset = 6 },
		w = 200,
		anchor = ui.row {
			id = `choice-{first.id}`,
			role = "button",
			label = function()
				return `{name}: {selected()}`
			end,
			focusable = true,
			focus_on_press = false,
			h = 32,
			pl = 14,
			pr = 10,
			gap = 6,
			items = "center",
			rounded = 16,
			bg = "$app.quiet",
			hover = { bg = "$app.quiet.hover" },
			active = { bg = "$app.quiet.pressed" },
			on_click = ui.toggle(open),
			on_key = press(function()
				open:set(true)
			end),
			ui.text { name, literal = true, text_size = "$type.13", color = "$text.secondary" },
			ui.text { selected, literal = true, text_size = "$type.13", weight = 500 },
			Icon { "chevron-down", size = 14, color = "$text.secondary" },
		},
		lines = function()
			local choice = read()
			local out: { Node } = {}
			for _, option in choice.options do
				table.insert(out, MenuItem {
					label = option.label,
					literal = true,
					checked = option.id == choice.selected,
					on_click = function()
						choose(first.id, option.id)
					end,
				})
			end
			return out
		end,
	}
end)

local function pills(first: B.Choice, read: () -> B.Choice): Node
	return ui.each(ui.computed(function()
		return read().options
	end), function(option: { id: string, label: string })
		return pill.view {
			id = `choice-{first.id}-{option.id}`,
			label = option.label,
			on = function()
				return read().selected == option.id
			end,
			press = function()
				if read().selected ~= option.id then
					choose(first.id, option.id)
				end
			end,
		}
	end, {
		role = "tablist",
		label = first.label or "Show",
		direction = "row",
		flex_wrap = true,
		gap = 8,
		key = function(option: { id: string, label: string })
			return option.id
		end,
	} :: any)
end

return function(read: () -> B.Place): Node
	local all = ui.computed(function(): { B.Choice }
		return read().choices or {}
	end)
	local near = read().uri == "spotify:concerts"
	return ui.show(function()
		return near or #all:get() > 0
	end, function()
		return ui.row {
			id = "choices",
			w_full = true,
			px = 24,
			-- Clear of the play button, where there is one.
			pt = function()
				return if read().playable == true then 8 else 0
			end,
			pb = 20,
			gap = 8,
			flex_wrap = true,
			items = "center",
			if near then towns {} else nil,
			ui.each(all, function(first: B.Choice, _index: any, live: State<any>)
				local function now(): B.Choice
					return live:get()
				end
				if (first.label == nil or first.label == "") and #first.options <= FEW then
					return pills(first, now)
				end
				return Drop { first = first, read = now }
			end, {
				direction = "row",
				flex_wrap = true,
				gap = 16,
				key = function(it: B.Choice)
					return it.id
				end,
			}),
		}
	end)
end
