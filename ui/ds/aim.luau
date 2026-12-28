-- Which menu stands open beside the lines of another, as the pointer moves
-- over them. On its way to the open one it crosses other lines, and those
-- must not take its place. No nodes and no clock of its own here, so that
-- whole paths of the pointer can be tested.

local M = {}

export type Point = { x: number, y: number }
export type Box = { x: number, y: number, w: number, h: number }

-- How long the pointer is over a line before its menu opens; before a line
-- it isn't passing over takes the open one away; and how long it may rest on
-- its way there, in ms.
M.OPEN, M.LEAVE, M.REST = 80, 90, 280

-- How far back the pointer's way is read from, and how far past the open
-- menu's corners it may point.
local BACK, SLACK = 8, 14

-- Whether going from one point to another leads to a box at the side.
function M.heads(from: Point, to: Point, box: Box): boolean
	local near: number
	if to.x < box.x then
		near = box.x
	elseif to.x > box.x + box.w then
		near = box.x + box.w
	else
		return to.y >= box.y - SLACK and to.y <= box.y + box.h + SLACK
	end
	local across = near - from.x
	-- How much of the way across it has come.
	local gone = if across == 0 then 0 else (to.x - from.x) / across
	if gone <= 0 then
		return false
	end
	local top = from.y + (box.y - SLACK - from.y) * gone
	local bottom = from.y + (box.y + box.h + SLACK - from.y) * gone
	return to.y >= top and to.y <= bottom
end

export type Line = { id: any, opens: boolean }

export type Aim = {
	-- The pointer came onto a line, or left it.
	enter: (line: Line) -> (),
	leave: (id: any) -> (),
	move: (to: Point) -> (),
	-- It left the lines, for the open menu or for anywhere else.
	out: () -> (),
	-- Opens the menu of a line at once, or none.
	show: (id: any?) -> (),
	stop: () -> (),
}

export type Props = {
	-- Which menu is open now.
	shown: () -> any?,
	show: (id: any?) -> (),
	-- Where the open one stands, once it does.
	box: () -> Box?,
	-- Calls back in so many ms, unless what it returns is called first.
	after: (ms: number, act: () -> ()) -> () -> (),
}

function M.new(props: Props): Aim
	local over: Line? = nil
	-- The pointer's last places, the newest at the end.
	local way: { Point } = {}
	-- Where it left the line whose menu is open.
	local left: Point? = nil
	local pending: (() -> ())? = nil
	local passing = false

	local function stop()
		if pending then
			pending()
			pending = nil
		end
		passing = false
	end
	local function turn(ms: number)
		stop()
		pending = props.after(ms, function()
			pending = nil
			passing = false
			local line = over
			if line and props.shown() ~= line.id then
				props.show(if line.opens then line.id else nil)
			end
		end)
	end
	-- Whether the pointer is on its way to the open menu.
	local function heading(to: Point): boolean
		local box = props.box()
		if not box then
			return true
		end
		local from = way[1] or to
		for i = #way, 1, -1 do
			local point = way[i]
			if math.abs(point.x - to.x) + math.abs(point.y - to.y) >= BACK then
				from = point
				break
			end
		end
		if M.heads(from, to, box) then
			return true
		end
		-- A path with a bend still counts while it gets nearer.
		local function far(point: Point): number
			return math.max(box.x - point.x, point.x - box.x - box.w, 0)
		end
		return left ~= nil and far(to) < far(from) and M.heads(left, to, box)
	end

	return {
		enter = function(line)
			over = line
			local shown = props.shown()
			if shown == line.id then
				stop()
			elseif shown ~= nil then
				turn(M.LEAVE)
			elseif line.opens then
				turn(M.OPEN)
			else
				stop()
			end
		end,
		leave = function(id)
			if over and over.id == id then
				over = nil
				stop()
			end
		end,
		move = function(to)
			local shown = props.shown()
			if over and shown ~= nil then
				if over.id == shown then
					left = to
				elseif heading(to) then
					turn(M.REST)
					passing = true
				elseif passing or not pending then
					turn(M.LEAVE)
				end
			end
			table.insert(way, to)
			if #way > 40 then
				table.remove(way, 1)
			end
		end,
		out = function()
			over, left = nil, nil
			table.clear(way)
			stop()
		end,
		show = function(id)
			stop()
			props.show(id)
		end,
		stop = stop,
	}
end

return M
