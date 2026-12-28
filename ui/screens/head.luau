-- What the tops of pages share: how large their cover is, how large their
-- title, and the colour they stand on. A cover grows with the page, and a
-- title is as large as fits on one line beside it.

local format = require("../format")
local ink = require("../ds/ink")
local legible = require("../ds/legible")
local look = require("../ds/look")
local motion = require("../ds/motion")

local M = {}

-- Over the cover, beside it and under it.
M.TOP, M.SIDE, M.UNDER, M.GAP = 28, 24, 16, 20
-- A cover on a narrow page and on a wide one, and how wide those are.
local LEAST, MOST = 128, 232
local NARROW, WIDE = 600, 1024

-- How wide the page is. The window says so (shell.luau).
M.width = ui.state("page-width", 800)

M.cover = ui.computed(function(): number
	local along = (M.width:get() - NARROW) / (WIDE - NARROW)
	return math.round(math.clamp(LEAST + along * (MOST - LEAST), LEAST, MOST))
end)

-- As tall with a wide picture as with a cover.
M.height = ui.computed(function(): number
	return M.TOP + M.cover:get() + M.UNDER
end)

-- Titles -------------------------------------------------------------------

M.WEIGHT = 800
local SIZES = { 96, 84, 72, 60, 48, 40, 32 }
-- For a title that takes two lines even at the last of those.
local SMALL = 24

function M.line(size: number): number
	return math.round(size * 1.12)
end

function M.spacing(size: number): number
	return -size * 0.025
end

local function wide(words: string, size: number): number
	return ui.measure_text(words, { size = size, weight = M.WEIGHT, letter_spacing = M.spacing(size) }).w
end

-- The largest size at which `words` fit on a line `room` wide and leave
-- the lines under them their place in `tall`, and how many lines they take.
function M.fit(words: string, room: number, tall: number): (number, number)
	-- Glyphs a size apart are as wide in proportion, near enough to ask once.
	local at_one = wide(words, 100) / 100
	for _, size in SIZES do
		if at_one * size * 1.01 <= room and M.line(size) <= tall then
			return size, 1
		end
	end
	-- Words break where they do, so two lines hold a little less than twice.
	return if at_one * 32 <= room * 1.8 and M.line(32) * 2 <= tall then 32 else SMALL, 2
end

-- What a title beside a cover, or across the page, has to itself.
function M.room(beside: boolean): number
	return M.width:get() - 2 * M.SIDE - (if beside then M.cover:get() + M.GAP else 0)
end

-- A title in the largest size its place has room for. `more` is whatever
-- else the text does. A new one is built when the words change.
function M.title(words: string, room: () -> number, tall: () -> number, more: any): Node
	local size = ui.computed(function(): number
		return (M.fit(words, room(), tall()))
	end)
	local out = table.clone(more)
	out[1] = words
	out.literal = true
	out.heading = 1
	out.w_full = true
	out.lines = function()
		return if size:get() > 32 then 1 else 2
	end
	out.truncate = true
	out.align = "left"
	out.weight = M.WEIGHT
	out.text_size = size
	out.line_height = function()
		return M.line(size:get())
	end
	out.letter_spacing = function()
		return M.spacing(size:get())
	end
	return ui.text(out)
end

-- What it is, over its title.
function M.kind(read: () -> string?, id: string): Node
	return ui.show(function()
		return (read() or "") ~= ""
	end, function()
		return ui.text {
			function()
				return read() or ""
			end,
			id = id,
			literal = true,
			w_full = true,
			truncate = true,
			align = "left",
			text_size = "$type.13",
			weight = 500,
			color = "$text.primary",
		}
	end)
end

-- Colour -------------------------------------------------------------------

-- How strong a page's colour is at its top, however readable.
local STRONG = 0.85

-- As much of `color` as still leaves small text readable on it.
local function strength(color: string): number
	local page, text = legible.token("app.page"), legible.token("text.secondary")
	local over = ink.read(color)
	if not (page and text and over) then
		return 0.4
	end
	return math.min(STRONG, 1 - legible.cover(page.color, { over }, { { text = text, contrast = 4.5 } }, {}))
end

-- Down the header and on under what follows it.
local FADE = { { 0, 1 }, { 0.6, 0.62 }, { 0.68, 0.36 }, { 0.84, 0.13 }, { 1, 0 } }

local function plain(): Node
	local stops: { any } = {}
	for i, at in FADE do
		stops[i] = { at[1], format.alpha("#000000", at[2]) :: string }
	end
	return ui.div {
		id = "head-plain",
		absolute = true,
		top = 0,
		left = 0,
		right = 0,
		bottom = 0,
		bg = "$text.primary",
		opacity = 0.13,
		mask_gradient = { angle = 180, stops = stops },
	}
end

-- The colour a page stands on, `tall` points down: its cover's, or a grey
-- until that is known and where there is none.
function M.tint(color: () -> string?, tall: () -> number): Node
	return ui.presence(function(): string
		local now = color()
		return if look.tint() and format.alpha(now, 1) then now :: string else "none"
	end, function(now)
		if now == "none" then
			return plain()
		end
		return ui.div {
			id = "head-colour",
			absolute = true,
			top = 0,
			left = 0,
			right = 0,
			bottom = 0,
			gradient = function()
				local most = strength(now)
				local stops: { any } = {}
				for i, at in FADE do
					stops[i] = { at[1], format.alpha(now, at[2] * most) :: string }
				end
				return { angle = 180, stops = stops }
			end,
		}
	end, {
		absolute = true,
		left = 0,
		right = 0,
		top = 0,
		h = tall,
		pointer_events = "none",
		initial = true,
		enter = motion.fade_in(420),
		exit = motion.fade(0, 420),
	})
end

return M
