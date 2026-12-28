-- The sound as 24 bars, low notes first, and nothing at all in silence. The
-- app measures only while they can be seen.

local B = require("../bridge")
local IconButton = require("../ds/icon_button")
local motion = require("../ds/motion")
local now = require("./now")
local press = require("./press")
local watched = require("./watched")

local M = {}

local COUNT = 24

-- Whether the listener wants it, kept.
M.on = ui.persist("visualiser", true)

local function toggle()
	M.on:set(not M.on:peek())
end

-- Whether there is a sound to show, and it is wanted.
function M.there(): boolean
	return now.sound:get() and M.on:get() and not now.away:get() and not now.idle()
end

local function heard(sound: B.Visualiser): boolean
	for i = 1, COUNT do
		if (sound.bars[i] or 0) > 0.004 or (sound.peaks[i] or 0) > 0.004 then
			return true
		end
	end
	return false
end

local Bars = ui.component(function(props: { h: number, color: any?, faint: any? }): Node
	return ui.canvas {
		w_full = true,
		h = props.h,
		shrink = 0,
		pointer_events = "none",
		aria_hidden = true,
		on_visible = watched("visualiser_shown"),
		draw = function(c, w, h)
			local sound = B.visualiser:get()
			if not sound or not heard(sound) then
				return
			end
			local step = w / COUNT
			local wide = math.min(step * 0.56, 14)
			for i = 1, COUNT do
				local x = (i - 0.5) * step - wide / 2
				local level = math.clamp(sound.bars[i] or 0, 0, 1)
				local tall = math.max(level * (h - 5), 3)
				c:rect(x, h - tall, wide, tall, props.color or "$text.primary", math.min(wide / 2, 3))
				local peak = math.clamp(sound.peaks[i] or 0, 0, 1)
				if peak > level + 0.03 then
					c:rect(x, math.max(h - peak * (h - 5) - 4, 0), wide, 2, props.faint or "$text.tertiary", 1)
				end
			end
		end,
	}
end)

export type Props = {
	id: string,
	h: number,
	mt: number?,
}

function M.view(props: Props): Node
	return ui.show(M.there, function()
		return ui.div { w_full = true, pt = props.mt, shrink = 0, opacity = 0.85, Bars { id = props.id, h = props.h } }
	end)
end

-- Over a cover -------------------------------------------------------------

-- From the foot of the cover: its shade, and the bars in it.
local SHADE, TALL, FOOT, SIDE = 104, 40, 12, 14
local DARK = { angle = 180, stops = { { 0, "#00000000" }, { 0.45, "#00000059" }, { 1, "#000000a6" } } }

-- The bars over the foot of a cover. They take no room, and are there only
-- while something sounds. Covers are of any colour, so the bars are white on
-- a shade in every theme, as a song's button is over its cover.
local function over(id: string, rounded: number): Node
	return ui.presence(function(): string?
		return if M.there() and now.playing:get() then "bars" else nil
	end, function()
		return ui.column {
			id = `{id}-over`,
			w_full = true,
			h_full = true,
			justify = "end",
			px = SIDE,
			pb = FOOT,
			gradient = DARK,
			Bars { id = id, h = TALL, color = "#fffffff0", faint = "#ffffff99" },
		}
	end, {
		absolute = true,
		left = 0,
		right = 0,
		bottom = 0,
		h = SHADE,
		rounded_bl = rounded,
		rounded_br = rounded,
		overflow = "hidden",
		pointer_events = "none",
		enter = motion.fade_in(motion.BASE),
		exit = motion.fade(0, motion.BASE),
	})
end

-- The cover with the bars over it, which a click hides and brings back.
function M.cover(props: { id: string, bars: string, rounded: number, cover: Node }): Node
	local function rests(): boolean
		return not now.sound:get() or now.away:get() or now.idle()
	end
	return ui.overlay {
		id = props.id,
		role = "button",
		label = function()
			return if rests() then "Cover" elseif M.on:get() then "Hide the visualiser" else "Show the visualiser"
		end,
		relative = true,
		shrink = 0,
		rounded = props.rounded,
		focusable = true,
		focus_on_press = false,
		disabled = rests,
		-- The song's picture is not dimmed with it.
		opacity = 1,
		on_click = toggle,
		on_key = press(toggle),
		props.cover,
		over(props.bars, props.rounded),
	}
end

-- Turns it on and off.
function M.button(id: string, size: number?): Node
	return ui.show(now.sound, function()
		return IconButton {
			id = id,
			icon = "spectrum",
			label = function()
				if now.away:get() then
					return "Visualiser, only when Spotium plays the sound itself"
				end
				return if M.on:get() then "Hide the visualiser" else "Show the visualiser"
			end,
			size = size or 32,
			glyph = 17,
			pressed = function()
				return M.on:get()
			end,
			color = function()
				return if M.on:get() and not now.away:get() then "$accent" else "$text.secondary"
			end,
			disabled = function()
				return now.away:get()
			end,
			on_click = toggle,
		}
	end)
end

return M
