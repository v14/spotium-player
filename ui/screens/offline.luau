-- A quiet sign while this Mac has no network. It goes by itself, and so does
-- everything else once the network is back.

local B = require("../bridge")
local Icon = require("../ds/icon")
local motion = require("../ds/motion")

-- A Mac that wakes or changes networks has none for a moment, which is not
-- worth a word.
local PATIENCE = 1500

return ui.component(function(): Node
	local shown = ui.use_state(false)
	ui.effect(function()
		if B.online:get() ~= false then
			shown:set(false)
			return
		end
		ui.on_cleanup(ui.after(PATIENCE, function()
			shown:set(true)
		end))
	end)
	return ui.presence(function(): string?
		return if shown:get() then "offline" else nil
	end, function()
		return ui.row {
			id = "offline",
			role = "status",
			label = "No internet connection",
			tooltip = "Spotium goes on by itself once the network is back",
			shrink = 0,
			h = 28,
			pl = 9,
			pr = 11,
			gap = 6,
			items = "center",
			rounded = 14,
			bg = "$app.well",
			color = "$text.secondary",
			Icon { "no-network", size = 15 },
			ui.text { "Offline", text_size = "$type.12.5", weight = 500, wrap = false },
		}
	end, { shrink = 0, enter = motion.fade_in(), exit = motion.fade(0) })
end)
