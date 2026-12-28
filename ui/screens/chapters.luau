-- The chapters of the episode that plays, and which one it is in.

local B = require("../bridge")
local clock = require("./clock")
local format = require("../format")
local row_look = require("../ds/row_look")

local M = {}

local NONE: { B.Chapter } = {}

M.items = ui.computed(function(): { B.Chapter }
	local p, chapters = B.player:get(), B.chapters:get()
	return if p and chapters and chapters.uri == p.uri then chapters.items else NONE
end)

-- Which one plays, from 1. 0 before the first, and where there are none.
M.current = ui.state("chapter", 0)

local tick: (() -> ())? = nil

-- Finds the chapter, and wakes again when the next one starts.
local function follow()
	if tick then
		tick()
		tick = nil
	end
	local items, place = M.items:peek(), clock.ms()
	local at = 0
	for i, one in items do
		if one.ms > place then
			break
		end
		at = i
	end
	M.current:set(at)
	local after = items[at + 1]
	if after and clock.running() then
		tick = ui.after(clock.wait(math.max(after.ms - place, 0)) + 2, follow)
	end
end

ui.effect(function()
	local _, _ = clock.beat:get(), M.items:get()
	follow()
end)

-- One under the other, the one that plays lit. A press goes there.
function M.list(): Node
	return ui.each(M.items, function(one: B.Chapter, i: number)
		local function on(): boolean
			return M.current:get() == i
		end
		local function go()
			clock.seek(one.ms)
		end
		return ui.row {
			role = "button",
			label = `{one.title}, {format.clock(one.ms)}`,
			pressed = on,
			focusable = true,
			focus_on_press = false,
			w_full = true,
			min_h = 40,
			px = 8,
			py = 8,
			gap = 10,
			items = "start",
			variants = row_look,
			color = function()
				return if on() then "$accent" else "$text.primary"
			end,
			on_click = go,
			on_key = function(e)
				if e.key == "Enter" then
					go()
					return true
				end
				return nil
			end,
			ui.text {
				one.title,
				literal = true,
				grow = 1,
				basis = 0,
				min_w = 0,
				wrap = true,
				lines = 2,
				truncate = true,
				align = "left",
				text_size = "$type.13",
				line_height = "$line.18",
				weight = 500,
			},
			ui.text {
				format.clock(one.ms),
				shrink = 0,
				tabular = true,
				text_size = "$type.12",
				line_height = "$line.18",
				color = "$text.tertiary",
			},
		}
	end, { id = "chapters", w_full = true, role = "list" })
end

return M
