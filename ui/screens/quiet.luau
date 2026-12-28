-- Quiet words beside a title that do something, or lead somewhere.

export type Props = {
	id: string,
	words: string,
	-- What it does, said in full.
	label: string,
	act: () -> (),
	link: boolean?,
}

return function(props: Props): Node
	return ui.row {
		id = props.id,
		role = if props.link then "link" else "button",
		label = props.label,
		focusable = true,
		focus_on_press = false,
		shrink = 0,
		h = 28,
		px = 8,
		items = "center",
		rounded = 7,
		color = "$text.secondary",
		hover = { bg = "$hover", color = "$text.primary" },
		on_click = props.act,
		on_key = function(e)
			if e.key == "Enter" then
				props.act()
				return true
			end
			return nil
		end,
		ui.text { props.words, text_size = "$type.12", weight = 500 },
	}
end
