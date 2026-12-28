-- A button with words: "primary" for the one thing to do, "quiet" beside it.

export type Props = {
	label: string,
	on_click: () -> (),
	tone: ("primary" | "quiet" | "danger")?,
	icon: Node?,
	id: string?,
	disabled: (() -> boolean)?,
}

return function(props: Props): Node
	local primary, danger = props.tone == "primary", props.tone == "danger"
	local off = props.disabled
	return ui.row {
		id = props.id,
		role = "button",
		label = props.label,
		disabled = off,
		opacity = if off then function()
			return if off() then 0.45 else 1
		end else nil,
		focusable = true,
		focus_on_press = false,
		h = 36,
		px = 18,
		gap = 8,
		shrink = 0,
		items = "center",
		justify = "center",
		rounded = 18,
		bg = if primary then "$app.primary" else "$app.quiet",
		color = if primary then "$app.primary.text" elseif danger then "$app.danger" else "$text.primary",
		hover = { bg = if primary then "$app.primary.hover" else "$app.quiet.hover" },
		active = { bg = if primary then "$app.primary.pressed" else "$app.quiet.pressed", scale = 0.97 },
		on_click = props.on_click,
		on_key = function(e)
			if e.key == "Enter" or e.key == " " then
				props.on_click()
				return true
			end
			return nil
		end,
		props.icon,
		ui.text { props.label, text_size = "$type.13", weight = 600 },
	}
end
