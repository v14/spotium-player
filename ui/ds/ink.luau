-- Colours as numbers: enough to mix them, lay one over another and tell
-- whether one can be read on the other (WCAG's contrast).

export type Color = { number }

local M = {}

M.BLACK, M.WHITE = { 0, 0, 0 } :: Color, { 255, 255, 255 } :: Color

-- "#rrggbb", or "#rrggbbaa" whose last two are left out. nil for anything else.
function M.read(text: string?): Color?
	local r, g, b = (text or ""):match("^#(%x%x)(%x%x)(%x%x)")
	if r == nil or not (#(text :: string) == 7 or #(text :: string) == 9) then
		return nil
	end
	return { tonumber(r, 16) :: number, tonumber(g :: string, 16) :: number, tonumber(b :: string, 16) :: number }
end

function M.write(color: Color, alpha: number?): string
	local text = string.format("#%02x%02x%02x", math.round(color[1]), math.round(color[2]), math.round(color[3]))
	return if alpha and alpha < 1 then text .. string.format("%02x", math.round(alpha * 255)) else text
end

-- `t` of the way from `a` to `b`. Also `b` laid over `a`, `t` opaque.
function M.mix(a: Color, b: Color, t: number): Color
	return { a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t }
end

-- As hue (0 to 360), saturation and lightness (0 to 1), for whoever mixes a
-- colour by hand.
function M.to_hsl(color: Color): (number, number, number)
	local r, g, b = color[1] / 255, color[2] / 255, color[3] / 255
	local most, least = math.max(r, g, b), math.min(r, g, b)
	local light, span = (most + least) / 2, most - least
	if span == 0 then
		return 0, 0, light
	end
	local hue = if most == r then (g - b) / span % 6 elseif most == g then (b - r) / span + 2 else (r - g) / span + 4
	return hue * 60, span / (1 - math.abs(2 * light - 1)), light
end

function M.from_hsl(hue: number, saturation: number, light: number): Color
	local span = (1 - math.abs(2 * light - 1)) * saturation
	local at = hue % 360 / 60
	local mid = span * (1 - math.abs(at % 2 - 1))
	local r, g, b = 0, 0, 0
	if at < 1 then
		r, g = span, mid
	elseif at < 2 then
		r, g = mid, span
	elseif at < 3 then
		g, b = span, mid
	elseif at < 4 then
		g, b = mid, span
	elseif at < 5 then
		r, b = mid, span
	else
		r, b = span, mid
	end
	local base = light - span / 2
	return { (r + base) * 255, (g + base) * 255, (b + base) * 255 }
end

local function linear(part: number): number
	part /= 255
	return if part <= 0.04045 then part / 12.92 else ((part + 0.055) / 1.055) ^ 2.4
end

function M.light(color: Color): number
	return 0.2126 * linear(color[1]) + 0.7152 * linear(color[2]) + 0.0722 * linear(color[3])
end

function M.contrast(a: Color, b: Color): number
	local one, two = M.light(a), M.light(b)
	return (math.max(one, two) + 0.05) / (math.min(one, two) + 0.05)
end

local function worst(light: number, on: { number }): number
	local least = math.huge
	for _, other in on do
		least = math.min(least, (math.max(light, other) + 0.05) / (math.min(light, other) + 0.05))
	end
	return least
end

-- `color`, moved towards white or black no further than it takes to be read
-- on every one of `surfaces`.
function M.readable(color: Color, surfaces: { Color }, least: number): Color
	local on = {}
	for i, surface in surfaces do
		on[i] = M.light(surface)
	end
	if worst(M.light(color), on) >= least then
		return color
	end
	local best, best_at = color, 0
	-- Towards the end that reads better.
	local to = if worst(1, on) >= worst(0, on) then M.WHITE else M.BLACK
	for step = 1, 50 do
		-- As it will be written, so that rounding cannot undo it.
		local moved = M.mix(color, to, step / 50)
		moved = { math.round(moved[1]), math.round(moved[2]), math.round(moved[3]) }
		local at = worst(M.light(moved), on)
		if at >= least then
			return moved
		elseif at > best_at then
			best, best_at = moved, at
		end
	end
	return best
end

return M
