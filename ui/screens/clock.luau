-- How far along the song is. It runs on by itself from the last position
-- the app wrote, counted from when that arrived, as fast as it says: a
-- podcast may run at another speed.

local B = require("../bridge")

local M = {}

local from, since, running, rate = 0, 0, false, 1

-- Changes when the position jumps, starts or stops: whoever counts along
-- counts anew.
M.beat = ui.state("clock-beat", 0)

-- The song's length.
M.length = ui.computed(function(): number
	local p = B.player:get()
	return if p then math.max(p.duration_ms, 1) else 1
end)

function M.ms(): number
	return math.clamp(from + (if running then (ui.now() - since) * rate else 0), 0, M.length:peek())
end

function M.running(): boolean
	return running
end

-- How long until the song has gone on by `ms`.
function M.wait(ms: number): number
	return ms / rate
end

local function set(ms: number, runs: boolean, at: number)
	from, since, running, rate = ms, ui.now(), runs, at
	M.beat:set(M.beat:peek() + 1)
end

ui.effect(function()
	local p = B.position:get()
	set(p.ms, p.running, if p.rate and p.rate > 0 then p.rate else 1)
end)

function M.seek(ms: number)
	set(ms, running, rate)
	B.send("seek", { ms = math.floor(ms + 0.5) })
end

-- On or back by some seconds from here.
function M.skip(seconds: number)
	set(math.clamp(M.ms() + seconds * 1000, 0, M.length:peek()), running, rate)
	B.send("skip", { seconds = seconds })
end

return M
