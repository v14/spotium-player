-- The controls with parts laid absolutely, by themselves in the real glass,
-- for the tests: their parts belong in them, not on the glass's edge.

local B = require("./bridge")
local Bar = require("./ds/bar")
local ColorField = require("./ds/color_field")
local Fader = require("./ds/fader")
local Slider = require("./ds/slider")
local Switch = require("./ds/switch")

B.answer_with(function() end)
require("./ds/theme")

local at = ui.state("at", 0.5)

local function half(): number
	return at:get()
end

return ui.div {
	id = "root",
	w_full = true,
	h_full = true,
	p = 40,
	ui.glass {
		w = 520,
		radius = 12,
		container = true,
		ui.column {
			w_full = true,
			p = 60,
			gap = 40,
			Slider { id = "slider", label = "Slider", w = 200, at = at, value = half },
			Bar { id = "bar", label = "Bar", w = 200, min = 0, max = 1, step = 0.1, value = half, set = function() end, text = tostring },
			Fader { id = "fader", label = "Fader", most = 1, step = 0.1, text = "1", value = half, set = function() end },
			Switch {
				id = "switch",
				label = "Switch",
				on = function()
					return at:get() > 0
				end,
				set = function() end,
			},
			ColorField {
				id = "color",
				label = "Colour",
				text = "",
				value = function()
					return "#336699"
				end,
				set = function() end,
				open = function()
					return true
				end,
				toggle = function() end,
			},
		},
	},
}
