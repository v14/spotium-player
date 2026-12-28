-- A line that is on or off: its words, and a switch at its end.

local motion = require("../ds/motion")

export type Props = {
	id: string?,
	label: string,
	-- What it does, under its name.
	text: string?,
	on: () -> boolean,
	act: (on: boolean) -> (),
	disabled: (() -> boolean)?,
}

local W, H, KNOB = 36, 22, 16

return function(props: Props): Node
	local function press()
		if not (props.disabled and props.disabled()) then
			props.act(not props.on())
		end
	end
	local on = ui.computed(props.on)
	return ui.row {
		id = props.id,
		role = "switch",
		label = props.label,
		checked = props.on,
		focusable = true,
		focus_on_press = false,
		disabled = props.disabled,
		w_full = true,
		min_h = 36,
		gap = 14,
		items = "center",
		on_click = press,
		on_key = function(e)
			if e.key == "Enter" or e.key == " " then
				press()
				return true
			end
			return nil
		end,
		ui.column {
			grow = 1,
			basis = 0,
			min_w = 0,
			gap = 1,
			ui.text { props.label, w_full = true, wrap = true, text_size = "$type.13.5", weight = 500 },
			if props.text
				then ui.text { props.text, w_full = true, wrap = true, text_size = "$type.12", line_height = "$line.16", color = "$text.secondary" }
				else nil,
		},
		ui.div {
			relative = true,
			w = W,
			h = H,
			shrink = 0,
			rounded = H / 2,
			bg = function()
				return if props.on() then "$app.primary" else "$app.groove"
			end,
			ui.div {
				absolute = true,
				top = (H - KNOB) / 2,
				left = 0,
				w = KNOB,
				h = KNOB,
				rounded = KNOB / 2,
				bg = function()
					return if props.on() then "$app.primary.text" else "$app.island"
				end,
				shadow = "$shadow.sm",
				x = ui.tween(on, { from = 3, to = W - KNOB - 3, duration = motion.ms(motion.BASE), ease = motion.OUT }),
			},
		},
	}
end
