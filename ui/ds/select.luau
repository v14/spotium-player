-- One of many: a button that says which, and a menu of the rest. With
-- `find`, a field over the list narrows it.

local Icon = require("./icon")
local Menu = require("./menu")
local MenuItem = require("./menu_item")
local pane = require("./pane")
local scrollbar = require("./scrollbar")

export type Id = string | number
export type Option = {
	id: Id,
	label: string,
	-- Said over the first option of a group.
	group: string?,
	-- Not one to choose: it does something, under a line.
	act: (() -> ())?,
}

export type Props = {
	label: string,
	-- Read as the menu opens, and while it is open.
	options: () -> { Option },
	value: () -> Id,
	pick: (id: Id) -> (),
	-- What the button says, if not the chosen option's label.
	shown: (() -> string)?,
	-- A field to narrow the list with, and what it asks for.
	find: string?,
	-- Called as it opens.
	on_open: (() -> ())?,
	disabled: (() -> boolean)?,
	id: string?,
	w: number?,
}

local ROW, HEADING, LINE, MOST = 30, 26, 11, 340

local function heading(text: string): Node
	return ui.text { text, px = 9, pt = 8, pb = 4, align = "left", text_size = "$type.11", weight = 600, color = "$text.tertiary" }
end

local function lines(props: Props): Node
	local rows: { Node } = {}
	local group: string? = nil
	local now = props.value()
	-- How far down the chosen one is, so that a long menu opens at it.
	local y, chosen = 0, 0
	for _, option in props.options() do
		if option.act then
			y += LINE
			table.insert(rows, Menu.line())
		elseif option.group and option.group ~= group then
			group = option.group
			table.insert(rows, heading(option.group))
			y += HEADING
		end
		if not option.act and option.id == now then
			chosen = y
		end
		y += ROW
		table.insert(
			rows,
			MenuItem {
				label = option.label,
				literal = true,
				checked = if option.act then nil else now == option.id,
				on_click = option.act or function()
					props.pick(option.id)
				end,
			}
		)
	end
	local offset = ui.use_state(math.clamp(chosen - (MOST - ROW) / 2, 0, math.max(y - MOST, 0)))
	return Menu.pane(rows, MOST, offset)
end

-- Thousands of fonts build only the rows that show.
local Finder = ui.component(function(props: { of: Props, close: () -> () }): Node
	local of = props.of
	local words, lit = ui.use_state(""), ui.use_state(1)
	local found = ui.computed(function(): { Option }
		local text = words:get():lower()
		local out = {}
		for _, option in of.options() do
			if text == "" or option.label:lower():find(text, 1, true) then
				table.insert(out, option)
			end
		end
		return out
	end)
	local list = ui.ref()
	local function light(at: number)
		lit:set(math.clamp(at, 1, math.max(#found:peek(), 1)))
		local rows = list:peek()
		if rows then
			rows:scroll_to_row(lit:peek(), { align = "nearest" })
		end
	end
	ui.effect(function()
		words:get()
		light(1)
	end)
	local function choose(option: Option?)
		if option then
			of.pick(option.id)
			props.close()
		end
	end
	return Menu.frame {
		ui.row {
			w_full = true,
			h = 32,
			px = 9,
			gap = 8,
			mb = 5,
			items = "center",
			rounded = 8,
			bg = "$app.field",
			Icon { "search", size = 14, color = "$text.secondary" },
			ui.input {
				id = if of.id then `{of.id}-find` else nil,
				label = of.find,
				placeholder = of.find,
				value = words,
				grow = 1,
				min_w = 0,
				h = 30,
				p = 0,
				border = 0,
				bg = "transparent",
				focus = { border = 0, shadow = false, outline = 0 },
				text_size = "$type.13",
				on_submit = function()
					choose(found:peek()[lit:peek()])
				end,
				on_key = function(e)
					if e.key == "ArrowDown" or e.key == "ArrowUp" then
						light(lit:peek() + (if e.key == "ArrowDown" then 1 else -1))
						return true
					end
					return nil
				end,
			},
		},
		ui.show(
			function()
				return #found:get() == 0
			end,
			function()
				return ui.text { "Nothing by that name", w_full = true, align = "center", py = 18, text_size = "$type.13", color = "$text.secondary" }
			end,
			function()
				return ui.list {
					ref = list,
					role = "listbox",
					label = of.label,
					w = "100%",
					h = function()
						return math.min(#found:get() * ROW, Menu.room(300, 60))
					end,
					count = function()
						return #found:get()
					end,
					height = ROW,
					scrollbar = scrollbar(),
					overscroll = "contain",
					row = function(i: number): Node
						local function option(): Option?
							return found:get()[i]
						end
						local function chosen(): boolean
							local it = option()
							return it ~= nil and it.id == of.value()
						end
						return ui.row {
							role = "option",
							label = function()
								local it = option()
								return if it then it.label else ""
							end,
							selected = chosen,
							w_full = true,
							h = ROW,
							px = 9,
							gap = 10,
							items = "center",
							rounded = 6,
							bg = function()
								return if lit:get() == i then "$hover" else "transparent"
							end,
							hover = { bg = "$hover" },
							on_click = function()
								choose(found:peek()[i])
							end,
							ui.text {
								function()
									local it = option()
									return if it then it.label else ""
								end,
								literal = true,
								grow = 1,
								basis = 0,
								min_w = 0,
								truncate = true,
								align = "left",
								text_size = "$type.13",
							},
							ui.show(chosen, function()
								return Icon { "check", size = 14, color = "$accent" }
							end),
						}
					end,
				}
			end
		),
	}
end)

local Select = ui.component(function(given: { of: Props }): Node
	local props = given.of
	local open: State<boolean> = ui.use_state(false)
	local off = props.disabled
	local width = props.w or 200
	local function toggle()
		if off and off() then
			return
		end
		if not open:peek() and props.on_open then
			props.on_open()
		end
		open:set(not open:peek())
	end
	local function said(): string
		if props.shown then
			return props.shown()
		end
		local now = props.value()
		for _, option in props.options() do
			if option.id == now then
				return option.label
			end
		end
		return ""
	end
	local anchor = ui.row {
		id = props.id,
		role = "button",
		expanded = open,
		label = function()
			return `{props.label}: {said()}`
		end,
		disabled = off,
		dim = false,
		opacity = if off then function()
			return if off() then 0.45 else 1
		end else nil,
		focusable = true,
		focus_on_press = false,
		w = width,
		h = 32,
		pl = 12,
		pr = 8,
		gap = 6,
		shrink = 0,
		items = "center",
		rounded = 9,
		bg = "$app.field",
		hover = { bg = "$app.field.hover" },
		on_click = toggle,
		on_key = function(e)
			if e.key == "Enter" or e.key == " " or e.key == "ArrowDown" then
				toggle()
				return true
			end
			return nil
		end,
		ui.text {
			said,
			literal = true,
			grow = 1,
			basis = 0,
			min_w = 0,
			truncate = true,
			align = "left",
			text_size = "$type.13",
		},
		Icon { "chevron-down", size = 14, color = "$text.secondary" },
	}
	local look: any = pane.look {
		open = open,
		label = props.label,
		anchor = anchor,
		placement = { side = "bottom", align = "end", offset = 6 },
		w = math.max(width, 220),
	}
	if props.find then
		look.build = function()
			return Finder {
				of = props,
				close = function()
					open:set(false)
				end,
			}
		end
		return ui.popover(look)
	end
	look.build = function()
		return lines(props)
	end
	return ui.menu(look)
end)

return function(props: Props): Node
	return Select { of = props }
end
