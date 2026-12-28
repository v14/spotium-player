-- How much of a theme's own colour has to lie over a picture for the
-- theme's text to stay readable on it.

local ink = require("./ink")

local M = {}

export type Text = { color: ink.Color, alpha: number }

-- What a text colour has to reach, as WCAG counts contrast, and what it has
-- to keep where its theme gives it less than that.
export type Goal = { text: Text, contrast: number, least: number? }

-- A token's colour, as `ui.theme.get` gives it: "#rrggbbaa".
function M.token(name: string): Text?
	local value: any = ui.theme.get(name)
	local color = if type(value) == "string" then ink.read(value) else nil
	if not color then
		return nil
	end
	local alpha = if #value == 9 then tonumber(value:sub(8, 9), 16) or 255 else 255
	return { color = color, alpha = alpha / 255 }
end

-- The contrast of see-through text on `on`, and whether it is the lighter
-- of the two.
function M.contrast(text: Text, on: ink.Color): (number, boolean)
	local seen = ink.mix(on, text.color, text.alpha)
	return ink.contrast(seen, on), ink.light(seen) > ink.light(on)
end

-- The least of `ground`, 0 to 1, that has to lie over what is anywhere from
-- the one of `ends` to the other for every goal to be met. A theme whose
-- text falls short on its own ground is only asked for nearly what it has
-- there. `above` lies over all of it: a panel, the wash of a chosen row.
function M.cover(ground: ink.Color, ends: { ink.Color }, goals: { Goal }, above: { Text }): number
	local function washed(color: ink.Color): ink.Color
		for _, layer in above do
			color = ink.mix(color, layer.color, layer.alpha)
		end
		return color
	end
	local most = 0
	for _, goal in goals do
		local own, lighter = M.contrast(goal.text, washed(ground))
		local want = if own * 0.98 >= goal.contrast then goal.contrast else math.max(own * 0.94, math.min(goal.least or 0, own * 0.99))
		for _, under in ends do
			local function enough(a: number): boolean
				local contrast, brighter = M.contrast(goal.text, washed(ink.mix(under, ground, a)))
				-- Light text on something lighter still does not count: the
				-- greys between would swallow it.
				return brighter == lighter and contrast >= want
			end
			if not enough(most) then
				local low, high = most, 1
				for _ = 1, 9 do
					local middle = (low + high) / 2
					if enough(middle) then
						high = middle
					else
						low = middle
					end
				end
				most = high
			end
		end
	end
	return most
end

return M
