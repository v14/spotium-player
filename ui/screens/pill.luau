-- A pill: one of a few ways to look at the same thing.

local press = require("./press")

export type Props = {
	id: string,
	label: string,
	on: () -> boolean,
	press: () -> (),
	hidden: (() -> boolean)?,
	-- Stands alone, and is on or off.
	toggles: boolean?,
}

local M = {}

function M.view(props: Props): Node
	local on = props.on
	return ui.row {
		id = props.id,
		role = if props.toggles then "button" else "tab",
		label = props.label,
		selected = if props.toggles then nil else on,
		pressed = if props.toggles then on else nil,
		focusable = true,
		focus_on_press = false,
		h = 32,
		px = 14,
		shrink = 0,
		items = "center",
		rounded = 16,
		hidden = props.hidden,
		bg = function()
			return if on() then "$app.primary" else "$app.quiet"
		end,
		color = function()
			return if on() then "$app.primary.text" else "$text.primary"
		end,
		active = { scale = 0.97 },
		on_click = props.press,
		on_key = press(props.press),
		ui.text { props.label, literal = true, text_size = "$type.13", weight = 500 },
	}
end

return M
