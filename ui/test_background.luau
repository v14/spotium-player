-- What lies behind text while a picture shows, for the tests: over the
-- lightest and the darkest of it, in whatever look they set.

local B = require("./bridge")
local palettes = require("./ds/palettes")

B.answer_with(function() end)
require("./ds/theme")

local backdrop = require("./screens/backdrop")
local background = require("./ds/background")

local NAMES = { "text.primary", "text.secondary", "text.tertiary", "app.panel", "app.selected", "background" }

local seen = ui.state("seen", {} :: { [string]: any })
ui.effect(function()
	local out: { [string]: any } = { page = backdrop.page(), bars = backdrop.bars() or ui.theme.get("app.bars") }
	for _, name in NAMES do
		out[name] = ui.theme.get(name :: any)
	end
	local look, now = backdrop.look(), B.background:get()
	if look and now then
		out.cover = background.cover(look, "background", "app.panel", now.dim)
	end
	seen:set(out)
end)

local every = {}
for i, theme in palettes.LIST do
	every[i] = { id = theme.id, name = theme.name, dark = theme.dark ~= nil, light = theme.light ~= nil }
end
ui.state("every", every)

return ui.div { id = "root", w_full = true, h_full = true, bg = "$app.page" }
