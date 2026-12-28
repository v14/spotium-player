-- A number one steps up and down: less, what it is, more.

local IconButton = require("./icon_button")

export type Props = {
	label: string,
	value: () -> number,
	set: (value: number) -> (),
	min: number,
	max: number,
	step: number?,
	-- What the number says, if not only itself.
	text: ((value: number) -> string)?,
	disabled: (() -> boolean)?,
	id: string?,
	w: number?,
}

return function(props: Props): Node
	local step, off = props.step or 1, props.disabled
	local function may(by: number): boolean
		local to = props.value() + by
		return to >= props.min - 0.001 and to <= props.max + 0.001 and not (off and off())
	end
	local function move(by: number): boolean
		if may(by) then
			props.set(props.value() + by)
		end
		return true
	end
	local function said(): string
		local value = props.value()
		return if props.text then props.text(value) else tostring(value)
	end
	local function button(id: string, icon: string, label: string, by: number): Node
		return IconButton {
			id = if props.id then `{props.id}-{id}` else nil,
			icon = icon,
			label = label,
			size = 26,
			glyph = 14,
			tooltip = false,
			focusable = false,
			disabled = function()
				return not may(by)
			end,
			on_click = function()
				move(by)
			end,
		}
	end
	return ui.row {
		id = props.id,
		role = "spinbutton",
		label = props.label,
		value = props.value,
		value_text = said,
		min = props.min,
		max = props.max,
		disabled = off,
		dim = false,
		focusable = true,
		focus_on_press = false,
		h = 32,
		px = 3,
		shrink = 0,
		items = "center",
		rounded = 9,
		bg = "$app.field",
		on_key = function(e)
			if e.key == "ArrowUp" or e.key == "ArrowRight" then
				return move(step)
			elseif e.key == "ArrowDown" or e.key == "ArrowLeft" then
				return move(-step)
			end
			return nil
		end,
		button("less", "minus", `{props.label}: less`, -step),
		ui.text {
			said,
			w = props.w or 48,
			align = "center",
			truncate = true,
			tabular = true,
			text_size = "$type.13",
			weight = 500,
			opacity = if off then function()
				return if off() then 0.45 else 1
			end else nil,
		},
		button("more", "plus", `{props.label}: more`, step),
	}
end
