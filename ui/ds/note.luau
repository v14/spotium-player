-- A few calm words where there is nothing to show, with what to do about it.

local Button = require("./button")
local Icon = require("./icon")

export type Props = {
	icon: string,
	title: string | () -> string,
	text: (string | () -> string)?,
	button: { label: string, id: string?, on_click: () -> () }?,
	id: string?,
	-- Smaller, for a pane.
	small: boolean?,
}

return function(props: Props): Node
	local small = props.small
	return ui.column {
		id = props.id,
		w_full = true,
		items = "center",
		px = 24,
		py = if small then 28 else 64,
		gap = 6,
		live = "polite",
		Icon { props.icon, size = if small then 24 else 32, color = "$text.tertiary" },
		ui.text {
			props.title :: any,
			literal = true,
			wrap = true,
			max_w = 420,
			align = "center",
			mt = 8,
			text_size = if small then 13.5 else 16,
			weight = 600,
		},
		if props.text
			then ui.text {
				props.text :: any,
				literal = true,
				wrap = true,
				max_w = if small then 220 else 380,
				align = "center",
				text_size = if small then 12.5 else 13.5,
				line_height = if small then 18 else 20,
				color = "$text.secondary",
			}
			else nil,
		if props.button
			then ui.div {
				mt = 12,
				Button { id = props.button.id, label = props.button.label, on_click = props.button.on_click },
			}
			else nil,
	}
end
