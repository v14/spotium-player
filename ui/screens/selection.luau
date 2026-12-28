-- Which rows of a list are chosen. The ids are kept in a plain table with a
-- number that says it changed: ten thousand of them in a state would be
-- copied at every press.

local B = require("../bridge")

local M = {}

export type Held = { shift: boolean?, cmd: boolean? }

export type Selection = {
	-- Whether a row is chosen; followed.
	has: (id: string) -> boolean,
	-- How many are; followed.
	count: () -> number,
	only: (id: string) -> (),
	-- Everything from where the choice began to this row.
	reach: (id: string) -> (),
	-- A click, with the keys held in it.
	press: (id: string, held: Held) -> (),
	-- The row took the keyboard's focus.
	focus: (id: string) -> (),
	-- An arrow was pressed: the focus that follows it is the listener's.
	moved: (shift: boolean) -> (),
	all: () -> (),
	clear: () -> (),
	-- The chosen rows, in the list's order.
	rows: () -> { B.Row },
	-- What the keys do with them; the rows bring it.
	key: ((e: any) -> boolean?)?,
}

-- The list whose rows were chosen last, for the keys that work on it from
-- anywhere on the page.
local current: Selection? = nil

function M.current(): Selection?
	return current
end

-- For a component that holds a list: `read` gives its rows, not followed.
-- A page's own list has the keys from the start.
function M.use(read: () -> { B.Row }, main: boolean?): Selection
	local chosen: { [string]: boolean } = {}
	local n = 0
	local anchor: string? = nil
	local turn = ui.use_state(0)
	-- When an arrow was last pressed, and whether with Shift.
	local key_at, key_shift = -math.huge, false
	local self: Selection = nil :: any

	local function changed()
		current = self
		turn:add(1)
	end
	local function only(id: string)
		if n == 1 and chosen[id] then
			anchor = id
			return
		end
		chosen, n, anchor = { [id] = true }, 1, id
		changed()
	end
	local function reach(id: string, more: boolean?)
		local from: string = anchor or id
		local first: number?, last: number? = nil, nil
		local rows = read()
		for i, item in rows do
			if item.id == from or item.id == id then
				if first == nil then
					first = i
				end
				last = i
			end
		end
		if not first or not last or (from ~= id and first == last) then
			only(id)
			return
		end
		if not more then
			chosen, n = {}, 0
		end
		for i = first :: number, last :: number do
			local it = rows[i].id
			if not chosen[it] then
				chosen[it] = true
				n += 1
			end
		end
		anchor = from
		changed()
	end

	local made: any = {
		has = function(id: string): boolean
			turn:get()
			return chosen[id] == true
		end,
		count = function()
			turn:get()
			return n
		end,
		only = only,
		reach = function(id: string)
			reach(id)
		end,
		press = function(id: string, held: Held)
			key_at = -math.huge
			if held.shift then
				reach(id, held.cmd)
			elseif held.cmd then
				if chosen[id] then
					chosen[id] = nil
					n -= 1
				else
					chosen[id] = true
					n += 1
				end
				anchor = id
				changed()
			else
				only(id)
			end
		end,
		focus = function(id: string)
			if os.clock() - key_at < 0.4 then
				key_at = -math.huge
				if key_shift then
					reach(id)
				else
					only(id)
				end
			elseif not chosen[id] and not (ui.modifiers.shift:peek() or ui.modifiers.meta:peek()) then
				-- A press on a chosen row may start to drag them all.
				only(id)
			end
		end,
		moved = function(shift: boolean)
			key_at, key_shift = os.clock(), shift
		end,
		all = function()
			chosen, n = {}, 0
			for _, item in read() do
				chosen[item.id] = true
				n += 1
			end
			changed()
		end,
		clear = function()
			if n > 0 then
				chosen, n, anchor = {}, 0, nil
				changed()
			end
		end,
		rows = function(): { B.Row }
			local out: { B.Row } = {}
			if n > 0 then
				for _, item in read() do
					if chosen[item.id] then
						table.insert(out, item)
					end
				end
			end
			return out
		end,
	}
	self = made
	if main then
		current = self
	end
	ui.on_cleanup(function()
		if current == self then
			current = nil
		end
	end)
	return self
end

return M
