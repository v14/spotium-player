-- The look by itself, for the tests: what every token comes to with the
-- choices they set, and which themes there are.

local B = require("./bridge")
local palettes = require("./ds/palettes")

B.answer_with(function() end)
require("./ds/theme")

local NAMES = {
	"background", "surface.overlay", "surface.base", "surface.raised", "popover.bg",
	"text.primary", "text.secondary", "text.tertiary", "accent", "accent.text", "accent.hover", "danger",
	"hover", "app.page", "app.wash", "app.panel", "app.glass", "app.bar", "app.bars", "app.island", "app.menu", "app.pane", "app.selected",
	"app.primary", "app.primary.hover", "app.primary.pressed", "app.primary.text", "app.heart", "app.danger", "app.fill",
	"app.groove", "app.field", "app.quiet", "app.quiet.hover", "font.sans", "lyrics.font", "lyrics.size", "type.13", "line.20",
}

local worn = ui.state("worn", {} :: { [string]: any })
ui.effect(function()
	local out = {}
	for _, name in NAMES do
		out[name] = ui.theme.get(name :: any)
	end
	worn:set(out)
end)

local every, accents = {}, {}
for i, theme in palettes.LIST do
	every[i] = { id = theme.id, name = theme.name, dark = theme.dark ~= nil, light = theme.light ~= nil }
end
for i, accent in palettes.ACCENTS do
	accents[i] = accent.id
end
ui.state("every", every)
ui.state("accents", accents)

return ui.div { id = "root", w_full = true, h_full = true, bg = "$app.page" }
