-- One of a few, all of them in sight: a row of words with the chosen one lit.

export type Id = string | number
export type Option = { id: Id, label: string }

export type Props = {
	label: string,
	options: { Option },
	value: () -> Id,
	pick: (id: Id) -> (),
	disabled: (() -> boolean)?,
	id: string?,
}

return function(props: Props): Node
	local off = props.disabled
	local function may(): boolean
		return not (off and off())
	end
	local function step(by: number)
		local now = props.value()
		for i, option in props.options do
			if option.id == now then
				local to = props.options[math.clamp(i + by, 1, #props.options)]
				if to.id ~= now and may() then
					props.pick(to.id)
				end
				return
			end
		end
		if may() then
			props.pick(props.options[1].id)
		end
	end
	local row: any = {
		id = props.id,
		role = "radiogroup",
		label = props.label,
		disabled = off,
		dim = false,
		opacity = if off then function()
			return if off() then 0.45 else 1
		end else nil,
		shrink = 0,
		p = 3,
		gap = 2,
		rounded = 10,
		bg = "$app.field",
		-- One stop of Tab, at the chosen one. The arrows go on to the next one
		-- and choose it.
		focus_group = "horizontal",
		on_key = function(e)
			if e.key == "ArrowLeft" then
				step(-1)
			elseif e.key == "ArrowRight" then
				step(1)
			end
			return nil
		end,
	}
	for i, option in props.options do
		local function chosen(): boolean
			return props.value() == option.id
		end
		row[i] = ui.row {
			role = "radio",
			label = option.label,
			checked = chosen,
			selected = chosen,
			disabled = off,
			dim = false,
			h = 26,
			px = 12,
			items = "center",
			justify = "center",
			rounded = 7,
			bg = function()
				return if chosen() then "$app.selected" else "transparent"
			end,
			color = function()
				return if chosen() then "$text.primary" else "$text.secondary"
			end,
			hover = { color = "$text.primary" },
			focus_on_press = false,
			on_click = function()
				if may() then
					props.pick(option.id)
				end
			end,
			ui.text { option.label, text_size = "$type.13", weight = 500 },
		}
	end
	return ui.row(row)
end
