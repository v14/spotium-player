-- On or off. Its knob slides, and the track fills with the accent.

local motion = require("./motion")

export type Props = {
	label: string,
	on: () -> boolean,
	set: (on: boolean) -> (),
	disabled: (() -> boolean)?,
	id: string?,
}

local W, H, KNOB = 38, 22, 18

return function(props: Props): Node
	local off = props.disabled
	local on = ui.computed(props.on)
	local function flip()
		if not (off and off()) then
			props.set(not props.on())
		end
	end
	local function filled(to: number, from: number?): any
		return ui.tween(on, { from = from or 0, to = to, duration = motion.ms(motion.BASE) })
	end
	return ui.overlay {
		id = props.id,
		relative = true,
		role = "switch",
		label = props.label,
		checked = props.on,
		disabled = off,
		dim = false,
		opacity = if off then function()
			return if off() then 0.45 else 1
		end else nil,
		focusable = true,
		focus_on_press = false,
		w = W,
		h = H,
		shrink = 0,
		rounded = H / 2,
		bg = "$app.groove",
		overflow = "hidden",
		on_click = flip,
		on_key = function(e)
			if e.key == "Enter" or e.key == " " then
				flip()
				return true
			end
			return nil
		end,
		ui.div {
			id = if props.id then `{props.id}-track` else nil,
			absolute = true,
			left = 0,
			right = 0,
			top = 0,
			bottom = 0,
			bg = "$accent",
			opacity = filled(1),
		},
		ui.div {
			absolute = true,
			left = (H - KNOB) / 2,
			top = (H - KNOB) / 2,
			w = KNOB,
			h = KNOB,
			rounded = KNOB / 2,
			bg = "#ffffff",
			shadow = "$shadow.sm",
			x = filled(W - H),
		},
	}
end
