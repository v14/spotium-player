-- A slider for a number of its own kind, with what it says beside it. It
-- follows the value unless it is held.

local Slider = require("./slider")

export type Props = {
	label: string,
	value: () -> number,
	set: (value: number) -> (),
	min: number,
	max: number,
	-- What the value moves by.
	step: number,
	text: (value: number) -> string,
	-- Where a double click puts it back to.
	home: number?,
	disabled: (() -> boolean)?,
	id: string?,
	w: number?,
	-- How wide what it says may be.
	text_w: number?,
}

return ui.component(function(props: Props): Node
	local held = ui.use_state(false)
	local at = ui.use_state(0)
	local span = props.max - props.min
	local function place(): number
		return math.clamp((props.value() - props.min) / span, 0, 1)
	end
	ui.effect(function()
		local to = place()
		if not held:get() then
			at:set(to)
		end
	end)
	local off = props.disabled
	local last: number? = nil
	local function put(to: number)
		if off and off() then
			return
		end
		at:set(to)
		local value = math.clamp(math.round((props.min + to * span) / props.step) * props.step, props.min, props.max)
		-- Free of the crumbs a step like 0.1 leaves.
		value = math.round(value * 1000) / 1000
		if value ~= last then
			last = value
			props.set(value)
		end
	end
	return ui.row {
		gap = 12,
		shrink = 0,
		items = "center",
		opacity = if off then function()
			return if off() then 0.45 else 1
		end else nil,
		on_double_click = if props.home
			then function()
				last = nil
				props.set(props.home :: number)
			end
			else nil,
		Slider {
			id = props.id,
			label = props.label,
			at = at,
			held = held,
			value = place,
			value_text = function()
				return props.text(props.value())
			end,
			step = props.step / span,
			disabled = off,
			on_drag = put,
			on_done = function(to)
				put(to)
				last = nil
			end,
			w = props.w or 160,
		},
		ui.text {
			function()
				return props.text(props.value())
			end,
			w = props.text_w or 52,
			align = "right",
			tabular = true,
			text_size = "$type.12.5",
			color = "$text.secondary",
		},
	}
end)
