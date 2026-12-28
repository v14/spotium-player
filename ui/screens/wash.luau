-- The cover's colour, washed over a screen. Through quick skips it holds
-- still, and goes once to the colour of the song one stays with. Nothing where
-- the listener wants no colour from the covers.

local B = require("../bridge")
local format = require("../format")
local look = require("../ds/look")
local motion = require("../ds/motion")

local M = {}

local REST, FADE = 300, 500

local function wanted(): string?
	local p = B.player:get()
	return if look.tint() and p and format.alpha(p.color, 1) then p.color else nil
end

local color = ui.state("wash", nil :: string?)
local due: (() -> ())? = nil

ui.effect(function()
	local to = wanted()
	if due then
		due()
		due = nil
	end
	if color:peek() == nil then
		color:set(to)
	elseif to ~= color:peek() then
		due = ui.after(REST, function()
			due = nil
			color:set(to)
		end)
	end
end)

-- From `top` to `foot`, how strong the colour is.
function M.view(top: number, foot: number): Node
	return ui.presence(color, function(from)
		return ui.div {
			w_full = true,
			h_full = true,
			gradient = {
				angle = 180,
				stops = {
					{ 0, format.alpha(from, top) :: string },
					{ 1, format.alpha(from, foot) :: string },
				},
			},
		}
	end, {
		absolute = true,
		top = 0,
		left = 0,
		right = 0,
		bottom = 0,
		pointer_events = "none",
		enter = motion.fade_in(FADE),
		exit = motion.fade(0, FADE),
	})
end

return M
