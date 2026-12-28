-- The window's side panes: which are open, and how wide. A window with no
-- room for all of them lays Now Playing over the page, and shows the library
-- as covers once the page would be left too little; what is opened there is
-- not kept.

local B = require("../bridge")
local motion = require("../ds/motion")
local nav = require("./nav")

local M = {}

-- Your Library as covers only, and how far its edge drags.
M.COVERS = 72
M.LEAST, M.MOST = 240, 420
M.ASIDE = 304
M.GAP = 8
-- What the page keeps when the library is dragged wider.
local PAGE = 420
-- The panes' gaps and the window's edges.
local AROUND = 32

local width = ui.persist("library-width", 272)
local folded = ui.persist("library-folded", false)
local unfolded_small = ui.state("library-unfolded-small", false)

-- No room for the library's words beside a page.
local small = ui.computed(function(): boolean
	return ui.window.size:get().width < AROUND + M.LEAST + PAGE
end)
local crowded = ui.computed(function(): boolean
	return ui.window.size:get().width < 1200
end)

-- Whether it is folded beside the page, whatever it is over it.
local folds = ui.computed(function(): boolean
	return folded:get() or (small:get() and not unfolded_small:get())
end)

M.compact = ui.computed(function(): boolean
	return folds:get() and not nav.library:get()
end)

-- By hand: the window's size folds and opens nothing after that.
local function fold(on: boolean)
	ui.batch(function()
		folded:set(on)
		unfolded_small:set(not on)
	end)
end

function M.toggle_library()
	if nav.library:peek() then
		-- Over the page it has one smaller size to go to, as in Spotify.
		nav.library:set(false)
		fold(false)
	else
		fold(not folds:peek())
	end
end

-- Now Playing: the song, the queue, its lyrics, or what friends play.
export type Aside = "now" | "queue" | "lyrics" | "friends"

local kept = ui.persist("aside", "now" :: Aside)
-- Whether the app reads what friends play.
M.friends = ui.computed(function(): boolean
	return B.friends:get() ~= nil
end)
M.aside = ui.computed(function(): Aside
	local what = kept:get()
	return if what == "friends" and not M.friends:get() then "now" else what
end)
local open_wide = ui.persist("aside-open", true)
local open_small = ui.state("aside-open-small", false)

-- "beside" the page, "over" it, or "shut". Of a song there is nothing to
-- show until one has played.
M.place = ui.computed(function(): "beside" | "over" | "shut"
	if B.player:get() == nil and M.aside:get() ~= "friends" then
		return "shut"
	elseif crowded:get() then
		return if open_small:get() then "over" else "shut"
	end
	return if open_wide:get() then "beside" else "shut"
end)

function M.shows(what: Aside): boolean
	return M.place:get() ~= "shut" and M.aside:get() == what
end

function M.close_aside()
	(if crowded:peek() then open_small else open_wide):set(false)
end

function M.toggle_aside(what: Aside)
	if M.place:peek() ~= "shut" and M.aside:peek() == what then
		M.close_aside()
	else
		ui.batch(function()
			kept:set(what);
			(if crowded:peek() then open_small else open_wide):set(true)
		end)
	end
end

-- A width that glides from one place to another, and lands at once when the
-- system asks for less motion. Small steps, as a hand makes, it just takes.
local function glide(first: number): (State<number>, (to: number, by_hand: boolean?) -> ())
	local live = ui.use_state(first)
	local goal = first
	local moving: any = nil
	return live, function(to, by_hand)
		if moving and goal == to then
			return
		end
		goal = to
		if moving then
			moving:cancel()
			moving = nil
		end
		if live:peek() == to then
			return
		elseif motion.reduced_now() or (by_hand and math.abs(to - live:peek()) < 24) then
			live:set(to)
		else
			moving = anime.animate(live, {
				value = to,
				duration = 260,
				ease = motion.OUT,
				onComplete = function()
					moving = nil
				end,
			})
		end
	end
end

local function aside_width(): number
	return if M.place:get() == "beside" then M.ASIDE + M.GAP else 0
end

-- What Now Playing takes from the page beside it, its gap with it.
function M.aside_width(): State<number>
	local live, go = glide(aside_width())
	ui.effect(function()
		go(aside_width())
	end)
	return live
end

export type Library = {
	-- What it takes from the page beside it.
	width: State<number>,
	-- How wide it is drawn: over the page as well, while it is wide.
	reach: State<number>,
	-- How much of the page's side that takes, and whether it is all of it.
	over: State<number>,
	covers: State<boolean>,
	-- Its edge is taken at `x`, moved to `x`, and let go.
	take: (x: number) -> (),
	move: (x: number) -> (),
	drop: () -> (),
	nudge: (by: number) -> (),
}

-- The widest it can be while the page keeps its room.
local function most(): number
	return math.clamp(ui.window.size:get().width - AROUND - PAGE - aside_width(), M.LEAST, M.MOST)
end

local function library_width(): number
	return if folds:get() then M.COVERS else math.clamp(width:get(), M.LEAST, most())
end

-- As wide as it is over the page: up to Now Playing, or the window's edge.
M.wide = ui.computed(function(): number
	return ui.window.size:get().width - 2 * M.GAP - aside_width()
end)

-- Your Library's width, for the one that draws it and its edge.
function M.library(): Library
	local live, go = glide(library_width())
	local held = false
	ui.effect(function()
		local to = library_width()
		if not held then
			go(to)
		end
	end)
	local from, start, before = 0, 0, 0
	-- Wide, it grows out of the width it has, which it goes back to.
	local grown, grow = glide(if nav.library:peek() then 1 else 0)
	ui.effect(function()
		grow(if nav.library:get() then 1 else 0)
	end)
	local beside = M.aside_width()
	local rest = ui.computed(function(): number
		return ui.window.size:get().width - 2 * M.GAP - beside:get() - live:get()
	end)
	return {
		width = live,
		-- It covers the gap before the page as well.
		over = ui.computed(function(): number
			return math.clamp(rest:get() * grown:get(), 0, math.max(0, rest:get() - M.GAP))
		end),
		reach = ui.computed(function(): number
			return live:get() + rest:get() * grown:get()
		end),
		covers = ui.computed(function(): boolean
			return grown:get() == 1
		end),
		take = function(x)
			held = true
			from, start, before = x, live:peek(), width:peek()
		end,
		move = function(x)
			if not held then
				return
			end
			local want = start + x - from
			-- Past half of its least width it folds, and back it opens.
			local covers = want < (M.COVERS + M.LEAST) / 2
			if covers ~= folds:peek() then
				fold(covers)
			end
			local to = if covers then M.COVERS else math.clamp(want, M.LEAST, most())
			-- Folded, it keeps the width it had to open to.
			width:set(if covers then before else to)
			go(to, true)
		end,
		drop = function()
			held = false
		end,
		nudge = function(by)
			if folds:peek() then
				if by > 0 then
					fold(false)
				end
			elseif by < 0 and width:peek() <= M.LEAST then
				fold(true)
			else
				width:set(math.clamp(width:peek() + by, M.LEAST, most()))
			end
		end,
	}
end

return M
