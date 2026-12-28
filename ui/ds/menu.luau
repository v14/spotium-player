-- Every menu: a pane over what it opened on (`ds/pane.luau`).

local around = require("./menu_around")
local menu_line = require("./menu_line")
local pane_look = require("./pane")
local scrollbar = require("./scrollbar")

local M = {}

-- For `context_menu_style`.
M.style = pane_look.look { min_w = 208 } :: Styles

-- What a menu keeps free of the window's height.
local AROUND = 24

-- The tallest a menu's lines may stand, with `more` over or under them.
function M.room(most: number?, more: number?): number
	return math.max(math.min(ui.window.size:get().height - AROUND - (more or 0), most or 720), 90)
end

local Pane = ui.component(function(props: { lines: { Node }, scrolls: boolean, most: number?, offset: State<number>?, entered: (() -> ())? }): Node
	local lines = around.new()
	local pane: any = {
		w_full = true,
		p = 5,
		provide = around.provide(lines),
		on_pointer_move = function(e: any)
			lines.hovering = false
			lines.aim.move { x = e.x, y = e.y }
		end,
		on_hover = function(inside: boolean)
			if not inside then
				lines.aim.out()
			elseif props.entered then
				props.entered()
			end
		end,
	}
	if props.scrolls then
		local column: any = { w_full = true }
		for i, line in props.lines do
			column[i] = line
		end
		pane[1] = ui.scroll {
			w_full = true,
			max_h = function()
				return M.room(props.most)
			end,
			offset = props.offset,
			scrollbar = scrollbar(),
			overscroll = "contain",
			ui.column(column),
		}
	else
		for i, line in props.lines do
			pane[i] = line
		end
	end
	return ui.div(pane)
end)

-- The pane, holding a menu's lines. They scroll where they are too many for
-- the window, or for `most`.
function M.pane(lines: { Node }, most: number?, offset: State<number>?): Node
	return Pane { lines = lines, scrolls = true, most = most, offset = offset }
end

-- A pane whose content scrolls a part of its own. `entered` is called as the
-- pointer comes into it.
function M.frame(content: { Node }, entered: (() -> ())?): Node
	return Pane { lines = content, scrolls = false, entered = entered }
end

-- What sets a menu's groups apart.
function M.line(): Node
	return ui.div { h = 1, my = 5, mx = 9, bg = "$border" }
end

export type More = {
	label: string,
	icon: string,
	-- What stands in its pane, built as it first opens. `close` shuts it, and
	-- `ready` is called once it is open for keys and not only for a look.
	pane: (close: () -> (), ready: State<number>) -> Node,
	-- Told as it opens and closes.
	shown: ((on: boolean) -> ())?,
	w: number?,
}

-- A line that opens a menu beside it.
M.beside = ui.component(function(props: More): Node
	local id = around.id()
	local lines = around.lines() :: around.Lines
	-- How often it was asked to take the keys.
	local ready = ui.use_state(0)
	local opened = ui.use_state(false)
	local function open(): boolean
		return lines.shown:get() == id
	end
	local was = false
	local function tell(on: boolean)
		if on ~= was then
			was = on
			if props.shown then
				props.shown(on)
			end
		end
	end
	ui.effect(function()
		local on = open()
		if on then
			opened:set(true)
		end
		tell(on)
	end)
	ui.on_cleanup(function()
		tell(false)
	end)
	local function close()
		if lines.shown:peek() == id then
			lines.aim.show(nil)
		end
	end
	local function take()
		lines.aim.show(id)
		ready:set(ready:peek() + 1)
	end
	return ui.submenu(pane_look.look {
		open = open,
		-- The runtime opens and closes at once as the pointer comes onto a
		-- line. That is left to `aim`, which knows where the pointer is going;
		-- a key, a press and a choice are done as asked.
		on_close = function(want: boolean)
			if lines.hovering then
				return
			elseif want then
				take()
			else
				close()
			end
		end,
		label = props.label,
		trigger = menu_line({ label = props.label, icon = props.icon, more = true, on_click = take }, around.line(id)),
		w = props.w or 208,
		ui.div {
			w_full = true,
			on_mount = function(element: Element)
				lines.beside[id] = element
			end,
			ui.show(function()
				return opened:get()
			end, function()
				return props.pane(close, ready)
			end),
		},
	})
end) :: (props: More) -> Node

-- A line that opens more lines beside it.
function M.more(label: string, icon: string, lines: () -> { Node }): Node
	return M.beside {
		label = label,
		icon = icon,
		pane = function()
			return M.pane(lines(), 380)
		end,
	}
end

export type Props = {
	open: State<boolean>,
	label: string,
	anchor: Node,
	placement: Placement?,
	w: number?,
	lines: () -> { Node },
}

-- A menu under a button. Its lines are built each time it opens.
function M.menu(props: Props): Node
	return ui.menu(pane_look.look {
		open = props.open,
		label = props.label,
		anchor = props.anchor,
		placement = props.placement or { side = "bottom", align = "end", offset = 6 },
		w = props.w or 208,
		build = function()
			return M.pane(props.lines())
		end,
	})
end

return M
