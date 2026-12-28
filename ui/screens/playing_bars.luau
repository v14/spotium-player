-- The small bars beside what plays. They move with the sound where this Mac
-- makes it. Another device's cannot be heard here, so there they only sway,
-- and they rest while the song is paused.

local B = require("../bridge")
local Bars = require("../ds/bars")
local motion = require("../ds/motion")
local now = require("./now")
local watched = require("./watched")

-- As much of a bar as stands when its part of the sound is silent.
local LEAST = 0.25

-- One reading for however many of them show.
local heard = ui.computed(function(): boolean
	return now.playing:get() and now.sound:get() and not now.away:get() and not motion.reduced()
end)

local function playing(): boolean
	return now.playing:get()
end

export type Props = { size: number, color: any? }

local Moving = ui.component(function(props: Props): Node
	local size = props.size
	local wide = size * 0.22
	return ui.canvas {
		w = size,
		h = size,
		shrink = 0,
		pointer_events = "none",
		aria_hidden = true,
		on_visible = watched("beat_shown"),
		draw = function(c, w, h)
			local beat = B.beat:get()
			for i = 1, 3 do
				local level = if beat then math.clamp(beat[i] or 0, 0, 1) else 0
				local tall = h * 0.9 * (LEAST + (1 - LEAST) * level)
				c:rect((i - 1) * (w - wide) / 2, h - tall, wide, tall, props.color or "$accent", 1)
			end
		end,
	}
end)

return function(props: Props): Node
	return ui.show(heard, function()
		return Moving { size = props.size, color = props.color }
	end, function()
		return Bars { size = props.size, color = props.color, playing = playing }
	end)
end
