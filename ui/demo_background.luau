-- The background part of Settings on its own, over the background it
-- sets, for the tests and for a look at it:
--
--     zgx run demo_background.luau dunes busy ascii

require("./ds/theme")

local host = require("./demo/host")
local backdrop = require("./screens/backdrop")
local settings = require("./screens/settings/background")

host.start(ui.args[1])

return ui.overlay {
	id = "background-demo",
	w_full = true,
	h_full = true,
	bg = "$background",
	color = "$text.primary",
	backdrop.window(),
	ui.scroll {
		w_full = true,
		h_full = true,
		p = 24,
		items = "center",
		ui.column {
			w_full = true,
			max_w = 760,
			p = 20,
			rounded = 12,
			shrink = 0,
			bg = backdrop.page,
			settings.Section(),
		},
	},
}
