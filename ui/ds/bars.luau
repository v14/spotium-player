-- Three small bars that move while a song plays and rest while it is
-- paused.

local motion = require("./motion")

local SPEED = { 520, 690, 600 }
local REST = { 0.45, 0.8, 0.6 }

return function(props: { playing: () -> boolean, size: number?, color: any? }): Node
	local size = props.size or 14
	local bars: any = {
		w = size,
		h = size,
		shrink = 0,
		items = "end",
		justify = "between",
		aria_hidden = true,
	}
	for i = 1, 3 do
		local function bar(moving: boolean): Node
			return ui.div {
				w = size * 0.22,
				h = size * 0.9,
				rounded = 1,
				bg = props.color or "$accent",
				origin = { 0.5, 1 },
				scale_y = if moving
					then ui.loop { from = 0.25, to = 1, duration = SPEED[i], yoyo = true, ease = "inOut(2)", fps = 30 }
					else REST[i] * 0.5,
			}
		end
		bars[i] = ui.show(function()
			return props.playing() and not motion.reduced()
		end, function()
			return bar(true)
		end, function()
			return bar(false)
		end)
	end
	return ui.row(bars)
end
