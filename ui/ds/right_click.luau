-- A right click that a button took. The click goes on to the row the button
-- is in, whose own menu then stays shut.

local M = {}

local took = false

-- Said by the button.
function M.take()
	took = true
	-- For a button in no such row.
	ui.after(0, function()
		took = false
	end)
end

-- Asked by the row before its menu opens.
function M.taken(): boolean
	local was = took
	took = false
	return was
end

return M
