-- The volume: the speaker, which mutes, and its bar. The wheel turns it over
-- either.

local B = require("../bridge")
local IconButton = require("../ds/icon_button")
local Slider = require("../ds/slider")
local now = require("./now")

local M = {}

-- Between the speaker and the bar.
M.SPACE = 4
-- As far as the wheel turns for all of it.
local WHEEL = 400

local function level(): number
	local p = B.player:get()
	return if p then p.volume else 1
end

-- The volume before it was muted.
local before = ui.state("volume-before", 0.6)

-- The speaker's press, and the key M's (shortcuts.luau): a second one brings
-- back the volume there was, whichever of them muted it.
function M.mute()
	local p = B.player:peek()
	if p == nil then
		return
	end
	if p.volume > 0 then
		before:set(p.volume)
		B.send("volume", { value = 0 })
	else
		B.send("volume", { value = before:peek() })
	end
end

export type Props = {
	-- Goes before both ids, for a player other than the bar.
	prefix: string?,
	-- The bar's width.
	w: any,
	-- The speaker's button, 32 in a player.
	size: number?,
	glyph: number?,
}

M.View = ui.component(function(props: Props): Node
	local prefix = props.prefix or ""
	-- Nothing fills the bar before a player says how loud it is.
	local at = ui.computed(function(): number
		return if now.idle() then 0 else level()
	end)
	return ui.row {
		gap = M.SPACE,
		shrink = 0,
		items = "center",
		on_wheel = function(e): boolean
			local p = B.player:peek()
			local by = if math.abs(e.dy) > math.abs(e.dx) then -e.dy else e.dx
			if p and by ~= 0 then
				B.send("volume", { value = math.clamp(p.volume + math.clamp(by / WHEEL, -0.1, 0.1), 0, 1) })
			end
			return true
		end,
		IconButton {
			id = prefix .. "mute",
			icon = function()
				local v = level()
				return if v <= 0 then "volume-off" elseif v < 0.5 then "volume-low" else "volume"
			end,
			label = function()
				return if level() <= 0 then "Unmute" else "Mute"
			end,
			size = props.size or 32,
			glyph = props.glyph or 18,
			disabled = now.idle,
			on_click = M.mute,
		},
		Slider {
			id = prefix .. "volume",
			label = "Volume",
			w = props.w,
			at = at,
			value = level,
			disabled = now.idle,
			value_text = function()
				return `{math.floor(level() * 100 + 0.5)}%`
			end,
			on_drag = function(to)
				B.send("volume", { value = to })
			end,
		},
	}
end)

return M
