-- What the lines of one menu know of each other: which has its menu open
-- beside it, and whether the pointer is on its way there (aim.luau).

local aim = require("./aim")
local menu_line = require("./menu_line")

local M = {}

local NAME = "menu-lines"

export type Lines = {
	aim: aim.Aim,
	shown: State<number?>,
	-- What the menus beside the lines stand in, by the line's id.
	beside: { [number]: Element },
	-- Whether the runtime is opening or closing a menu for a pointer that
	-- came onto a line, and not for a key, a press or a choice.
	hovering: boolean,
}

-- For the pane that holds the lines, in its component.
function M.new(): Lines
	local shown: State<number?> = ui.use_state(nil :: number?)
	local beside: { [number]: Element } = {}
	local lines: Lines = {
		shown = shown,
		beside = beside,
		hovering = false,
		aim = aim.new {
			shown = function()
				return shown:peek()
			end,
			show = function(id)
				shown:set(id)
			end,
			box = function()
				local id = shown:peek()
				local element = if id then beside[id] else nil
				local box = if element and element.mounted then ui.window_rect(element) else nil
				return if box then { x = box.x, y = box.y, w = box.width, h = box.height } else nil
			end,
			after = ui.after,
		},
	}
	ui.on_cleanup(lines.aim.stop)
	return lines
end

function M.provide(lines: Lines): { [string]: any }
	return { [NAME] = lines }
end

function M.lines(): Lines?
	return ui.use_context(NAME) :: any
end

local last = 0

-- An id for a line. A number, because a state gives back a copy of a table.
function M.id(): number
	last += 1
	return last
end

-- For a line, in its component. `id` is its own when it opens a menu.
function M.line(id: number?): menu_line.Around?
	local lines = M.lines()
	if not lines then
		return nil
	end
	local line = { id = id or M.id(), opens = id ~= nil }
	return {
		on_hover = function(inside)
			if inside then
				-- The runtime's own turn comes next, in the same breath.
				lines.hovering = true
				ui.after(0, function()
					lines.hovering = false
				end)
				lines.aim.enter(line)
			else
				lines.aim.leave(line.id)
			end
		end,
		lit = if id ~= nil
			then function()
				return lines.shown:get() == id
			end
			else nil,
	}
end

return M
