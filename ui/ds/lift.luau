-- The theme's quiet text and its accent while a picture lies behind them:
-- nearer to its main text. As they are they leave so little between
-- themselves and their own ground that a picture held back far enough for
-- them would hardly be seen.

local B = require("../bridge")
local ink = require("./ink")

local M = {}

-- How far each goes towards the main text, and what it is where the theme
-- says nothing of its own (ds/themes/dark.json and light.json).
local QUIET: { [string]: { by: number, own: string } } = {
	["text.secondary"] = { by = 0.6, own = "alpha({text.primary}, 0.86)" },
	["text.tertiary"] = { by = 0.7, own = "alpha({text.primary}, 0.8)" },
}
local ACCENT = 0.35

local on = ui.computed(function(): boolean
	local now = B.background:get()
	if not now then
		return false
	end
	local picture = now.picture
	return (now.kind == "image" and picture ~= nil and picture.src ~= nil) or (now.kind == "playing" and now.cover ~= nil)
end)

-- Into a theme's tokens, before they are worn. Followed by whoever reads it.
-- `palette` is what the theme was made of.
function M.tokens(into: { [string]: any }, palette: { [string]: any })
	if not on:get() then
		return
	end
	local text = ink.read(into["text.primary"] or palette.text)
	local accent = ink.read(into.accent or palette.accent)
	if text and accent then
		into.accent = ink.write(ink.mix(accent, text, ACCENT))
	end
	for name, quiet in QUIET do
		local own = ink.read(into[name])
		into[name] = if own and text then ink.write(ink.mix(own, text, quiet.by)) else quiet.own
	end
end

return M
