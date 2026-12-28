-- Songs under the pointer: what is carried, how it looks on its way, and
-- where it would land in a list that can be put in order.

local Icon = require("../ds/icon")
local motion = require("../ds/motion")
local songs = require("./songs")

local M = {}

export type Song = {
	uri: string,
	name: string,
	-- Its row in the open playlist, when that can be put in order.
	row: string?,
	-- Its place in the queue.
	queued: string?,
	-- Several at once: their songs, and their rows in the open page.
	songs: songs.Songs?,
	rows: { string }?,
}

-- What is carried, as an action takes it.
function M.songs(song: Song): songs.Songs
	return song.songs or { uris = { song.uri } }
end

-- Where a drop would put it: before the row `id`, or after it.
type Place = { list: string, id: string, after: boolean }
local place = ui.state("drag-place", nil :: Place?)

function M.preview(song: Song): Node
	return ui.row {
		h = 34,
		max_w = 260,
		px = 12,
		gap = 8,
		items = "center",
		rounded = 17,
		bg = "$app.menu",
		border = 1,
		border_color = "$border",
		shadow = "$shadow.lg",
		color = "$text.primary",
		Icon { "note", size = 14, color = "$text.secondary" },
		ui.text {
			if song.rows then `{#song.rows} songs` else song.name,
			literal = true,
			min_w = 0,
			truncate = true,
			text_size = "$type.13",
			weight = 500,
		},
	}
end

-- Near the top or bottom of a list's view, it scrolls along under the song.
local EDGE, PACE = 56, 620
type View = { view: any, offset: State<number>, top: number, moving: any?, way: number }
local views: { [string]: View } = {}

function M.scrolls(list: string, view: any, offset: State<number>, top: number)
	local mine: View = { view = view, offset = offset, top = top, moving = nil, way = 0 }
	views[list] = mine
	ui.on_cleanup(function()
		if mine.moving then
			mine.moving:cancel()
		end
		if views[list] == mine then
			views[list] = nil
		end
	end)
end

-- Page Up and Down, Home and End, for a list that nothing has pressed yet.
function M.page(name: string, key: string): boolean
	local list = views[name]
	local node = if list then list.view:peek() else nil
	local info, box = if node then node:scroll_info() else nil, if node then ui.window_rect(node) else nil
	if not list or not info or not box then
		return false
	end
	local at, by = list.offset:peek(), (box.height - list.top) * 0.9
	local to = if key == "Home" then 0 elseif key == "End" then info.range elseif key == "PageUp" then at - by else at + by
	to = math.clamp(to, 0, info.range)
	if math.abs(to - at) < 4000 then
		anime.animate(list.offset, { value = to, duration = motion.ms(motion.BASE), ease = motion.OUT })
	else
		-- A long way would only blur past.
		list.offset:set(to)
	end
	return true
end

local function drift(list: View, way: number)
	if list.way == way then
		return
	end
	list.way = way
	if list.moving then
		list.moving:cancel()
		list.moving = nil
	end
	local node = list.view:peek()
	local info = if node then node:scroll_info() else nil
	if way == 0 or not info then
		return
	end
	local from = list.offset:peek()
	local to = if way < 0 then 0 else info.range
	if to ~= from then
		list.moving = anime.animate(list.offset, { value = to, duration = math.abs(to - from) / PACE * 1000, ease = "linear" })
	end
end

local function along(name: string, y: number)
	local list = views[name]
	local node = if list then list.view:peek() else nil
	local box = if node then ui.window_rect(node) else nil
	if list and box then
		local top, bottom = box.y + list.top, box.y + box.height
		drift(list, if y < top + EDGE then -1 elseif y > bottom - EDGE then 1 else 0)
	end
end

M.along = along

function M.over()
	for _, list in views do
		drift(list, 0)
	end
	place:set(nil)
end

-- What a row of an ordered list takes on: it shows where a song would land,
-- and `drop(song, before)` puts it there, `before` nil for the end.
function M.target(props: any, list: string, id: string, takes: (song: Song) -> boolean, after: (id: string) -> string?, drop: (song: Song, before: string?) -> ())
	local function mine(song: any): boolean
		return takes(song)
	end
	props.drop_when = mine
	props.on_drag_over = function(_song: any, e: any)
		along(list, e.y)
		local low = e.local_y > e.h / 2
		local now = place:peek()
		if not now or now.id ~= id or now.after ~= low or now.list ~= list then
			place:set { list = list, id = id, after = low }
		end
	end
	props.on_drag_leave = function()
		local now = place:peek()
		if now and now.id == id and now.list == list then
			place:set(nil)
		end
	end
	props.on_drop = function(song: any, e: any)
		M.over()
		local before: string? = if e.local_y > e.h / 2 then after(id) else id
		local moved: Song = song
		-- One that lands where it was stays there. Several come together.
		local own = moved.row or moved.queued
		if moved.rows or own == nil or (id ~= own and before ~= own) then
			drop(moved, before)
		end
	end
end

-- The line that shows where it lands.
function M.line(list: string, id: string): Node
	return ui.show(function()
		local now = place:get()
		return now ~= nil and now.list == list and now.id == id
	end, function()
		return ui.div {
			absolute = true,
			left = 6,
			right = 6,
			top = function(): any
				local now = place:get()
				return if now and now.after then nil else -1
			end,
			bottom = function(): any
				local now = place:get()
				return if now and now.after then -1 else nil
			end,
			h = 2,
			rounded = 1,
			bg = "$accent",
			pointer_events = "none",
		}
	end)
end

return M
