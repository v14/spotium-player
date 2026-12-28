-- A field in a dialog, with its name over it.

export type Props = {
	id: string,
	label: string,
	value: State<string>,
	placeholder: string?,
	-- A field of several lines.
	lines: number?,
	autofocus: boolean?,
	on_submit: (() -> ())?,
}

return function(props: Props): Node
	local box: any = {
		id = props.id,
		label = props.label,
		value = props.value,
		placeholder = props.placeholder,
		autofocus = props.autofocus,
		w_full = true,
		px = 12,
		rounded = 9,
		bg = "$app.field",
		border = 1,
		border_color = "$border",
		text_size = "$type.14",
		on_submit = props.on_submit,
	}
	if props.lines then
		box.h, box.py = 22 * props.lines + 18, 9
		box.line_height = "$line.20"
	else
		box.h = 38
	end
	return ui.column {
		w_full = true,
		gap = 6,
		ui.text { props.label, text_size = "$type.12", weight = 600, color = "$text.secondary" },
		if props.lines then ui.textarea(box) else ui.input(box),
	}
end
