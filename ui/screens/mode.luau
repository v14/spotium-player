-- A button that stays on: lit, with a dot under it.

local IconButton = require("../ds/icon_button")
local motion = require("../ds/motion")
local now = require("./now")

export type Mode = {
	id: string,
	icon: () -> string,
	label: () -> string,
	on: () -> boolean,
	act: () -> (),
	-- 32 and 17 in a player.
	size: number?,
	glyph: number?,
	disabled: (() -> boolean)?,
	queries: any?,
	hidden: any?,
}

return function(props: Mode): Node
	local size = props.size or 32
	return ui.overlay {
		-- The dot is placed in this box, not in the glass around it.
		relative = true,
		w = size,
		h = size,
		shrink = 0,
		queries = props.queries,
		hidden = props.hidden,
		IconButton {
			id = props.id,
			icon = props.icon,
			label = props.label,
			pressed = props.on,
			color = function()
				return if props.on() then "$accent" else "$text.secondary"
			end,
			size = size,
			glyph = props.glyph or 17,
			disabled = props.disabled or now.idle,
			on_click = props.act,
		},
		ui.div {
			id = `{props.id}-dot`,
			absolute = true,
			bottom = 1,
			left = size / 2 - 2,
			w = 4,
			h = 4,
			rounded = 2,
			bg = "$accent",
			pointer_events = "none",
			opacity = ui.tween(ui.computed(props.on), { from = 0, to = 1, duration = motion.FAST }),
		},
	}
end
