-- Every length, curve and spring the app moves with. The idea of one place
-- that also answers "reduce motion" is Zeron's (see licenses/Zeron-MIT.txt):
-- under it, things land at once and fades stay short.

local B = require("../bridge")

local M = {}

M.FAST, M.BASE, M.SLOW = 120, 180, 280
M.EASE = "cubicBezier(.25,.1,.25,1)"
M.OUT = "cubicBezier(.22,1,.36,1)"

-- Asked for in the Mac's settings, or in Spotium's.
function M.reduced(): boolean
	return ui.prefers.reduced_motion:get() or B.look:get().reduce_motion
end

function M.reduced_now(): boolean
	return ui.prefers.reduced_motion:peek() or B.look:peek().reduce_motion
end

-- A fade, for `enter`, `exit` and `anime.animate`.
function M.fade(to: number, ms: number?): ElementParams
	return { opacity = to, duration = math.min(ms or M.BASE, if M.reduced_now() then M.FAST else math.huge), ease = M.EASE }
end

-- A page or panel coming in: it fades and rises a little.
function M.rise(points: number?): ElementParams
	if M.reduced_now() then
		return { opacity = { from = 0, to = 1 }, duration = M.FAST }
	end
	return {
		opacity = { from = 0, to = 1 },
		y = { from = points or 8, to = 0 },
		duration = M.SLOW,
		ease = M.OUT,
	}
end

function M.fade_in(ms: number?): ElementParams
	return {
		opacity = { from = 0, to = 1 },
		duration = if M.reduced_now() then M.FAST else ms or M.BASE,
		ease = M.EASE,
	}
end

-- How long a move takes: none to speak of under "reduce motion", where one
-- millisecond stands for none since zgx wants a length above zero.
function M.ms(ms: number): number
	return if M.reduced_now() then 1 else ms
end

return M
