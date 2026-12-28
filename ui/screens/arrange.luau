-- The sidebar put in order by hand: what a carried playlist or folder is, on
-- which row it may land, and where it goes when it is let go there.

local B = require("../bridge")
local drag = require("./drag")

local M = {}

M.LIST = "playlists"

-- What is carried. It is told from a song by `side`, its row's id.
export type Carried = { uri: string, name: string, side: string }

type Place = { id: string, how: "before" | "after" | "into" }
local place = ui.state("arrange-place", nil :: Place?)

local function at(id: string): number?
	for i, item in B.playlists:peek() do
		if item.id == id then
			return i
		end
	end
	return nil
end

-- Whether the row `id` is the folder `of`, or lies in it.
local function within(id: string, of: string): boolean
	if id == of then
		return true
	end
	local from, to = at(of), at(id)
	local items = B.playlists:peek()
	if not from or not to or to < from then
		return false
	end
	for i = from + 1, to do
		if items[i].depth <= items[from].depth then
			return false
		end
	end
	return true
end

-- The row after `id` beside it, or the folder both would be in.
local function next_to(id: string): (string?, string?)
	local i = at(id)
	if not i then
		return nil, nil
	end
	local items = B.playlists:peek()
	local depth = items[i].depth
	for k = i + 1, #items do
		if items[k].depth == depth then
			return items[k].id, nil
		elseif items[k].depth < depth then
			break
		end
	end
	for k = i - 1, 1, -1 do
		if items[k].depth < depth then
			return nil, items[k].id
		end
	end
	return nil, nil
end

function M.is(what: any): boolean
	return what.side ~= nil
end

function M.carry(item: { id: string, uri: string, name: string }): Carried
	return { uri = item.uri, name = item.name, side = item.id }
end

-- Whether `what` can land on the row `id`.
function M.takes(what: any, id: string): boolean
	return what.side ~= nil and not within(id, what.side)
end

local function how(folder: boolean, open: boolean, e: any): "before" | "after" | "into"
	local part = e.local_y / e.h
	if not folder then
		return if part < 0.5 then "before" else "after"
	elseif part < 0.3 then
		return "before"
	end
	-- Under an open folder's name is its inside.
	return if open or part < 0.7 then "into" else "after"
end

function M.over(id: string, folder: boolean, open: boolean, e: any)
	drag.along(M.LIST, e.y)
	local now, new = place:peek(), how(folder, open, e)
	if not now or now.id ~= id or now.how ~= new then
		place:set { id = id, how = new }
	end
end

function M.leave(id: string)
	local now = place:peek()
	if now and now.id == id then
		place:set(nil)
	end
end

function M.over_all()
	drag.over()
	place:set(nil)
end

function M.drop(what: Carried, id: string, folder: boolean, open: boolean, e: any)
	local new = how(folder, open, e)
	M.over_all()
	local before, into = nil :: string?, nil :: string?
	if new == "before" then
		before = id
	elseif new == "into" then
		into = id
	else
		before, into = next_to(id)
	end
	-- It lies there already.
	local after, parent = next_to(what.side)
	if before == what.side or (before ~= nil and before == after) or (before == nil and after == nil and into == parent) then
		return
	end
	B.send("sidebar_move", { id = what.side, before = before, into = into })
end

-- Whether it would land in the folder `id`.
function M.lands_in(id: string): boolean
	local now = place:get()
	return now ~= nil and now.id == id and now.how == "into"
end

-- The line that shows where it lands, as deep as the row it lies by.
function M.line(id: string, left: () -> number): Node
	local function here(way: string): boolean
		local now = place:get()
		return now ~= nil and now.id == id and now.how == way
	end
	return ui.show(function()
		return here("before") or here("after")
	end, function()
		return ui.div {
			absolute = true,
			left = left,
			right = 6,
			top = function(): any
				return if here("before") then -1 else nil
			end,
			bottom = function(): any
				return if here("after") then -1 else nil
			end,
			h = 2,
			rounded = 1,
			bg = "$accent",
			pointer_events = "none",
		}
	end)
end

return M
