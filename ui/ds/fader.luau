-- One upright slider of an equalizer: up is louder, and the middle is as it
-- was recorded.

local motion = require("./motion")

export type Props = {
	label: string,
	value: () -> number,
	set: (value: number) -> (),
	-- As far as it goes either way.
	most: number,
	step: number,
	text: string,
	disabled: (() -> boolean)?,
	id: string?,
	h: number?,
}

local KNOB, W = 14, 30

local function signed(value: number): string
	return if value > 0 then `+{value}` else tostring(value)
end

return ui.component(function(props: Props): Node
	local tall = props.h or 132
	local room = tall - KNOB
	local held, over = ui.use_state(false), ui.use_state(false)
	local at = ui.use_state(0)
	local off = props.disabled
	local last: number? = nil
	ui.effect(function()
		local to = math.clamp(0.5 - props.value() / props.most / 2, 0, 1)
		if not held:get() then
			at:set(to)
		end
	end)
	local function put(to: number)
		if off and off() then
			return
		end
		to = math.clamp(to, 0, 1)
		at:set(to)
		local value = math.round((0.5 - to) * 2 * props.most / props.step) * props.step
		if value ~= last then
			last = value
			props.set(value)
		end
	end
	local function read(e: any)
		put((e.local_y - KNOB / 2) / room)
	end
	local function nudge(by: number): boolean
		if not (off and off()) then
			props.set(math.clamp(props.value() + by, -props.most, props.most))
		end
		return true
	end
	local top = ui.map(at, { from = { 0, 1 }, to = { 0, room } })
	return ui.column {
		grow = 1,
		basis = 0,
		min_w = W,
		gap = 6,
		items = "center",
		ui.text {
			function()
				return signed(props.value())
			end,
			tabular = true,
			text_size = "$type.11",
			color = "$text.secondary",
		},
		ui.overlay {
			id = props.id,
			relative = true,
			role = "slider",
			label = props.label,
			value = props.value,
			min = -props.most,
			max = props.most,
			value_text = function()
				return `{signed(props.value())} decibels`
			end,
			disabled = off,
			dim = false,
			focusable = true,
			focus_on_press = false,
			w = W,
			h = tall,
			on_hover = function(inside)
				over:set(inside)
			end,
			on_press = function(e)
				held:set(true)
				read(e)
			end,
			on_pointer_move = function(e)
				if held:peek() then
					read(e)
				end
			end,
			on_release = function()
				held:set(false)
				last = nil
			end,
			on_double_click = function()
				last = nil
				if not (off and off()) then
					props.set(0)
				end
			end,
			on_key = function(e)
				if e.key == "ArrowUp" or e.key == "ArrowRight" then
					return nudge(props.step)
				elseif e.key == "ArrowDown" or e.key == "ArrowLeft" then
					return nudge(-props.step)
				end
				return nil
			end,
			ui.div {
				id = if props.id then `{props.id}-track` else nil,
				absolute = true,
				left = W / 2 - 2,
				top = KNOB / 2,
				w = 4,
				h = room,
				rounded = 2,
				bg = "$app.groove",
			},
			ui.div { absolute = true, left = W / 2 - 6, top = tall / 2 - 0.5, w = 12, h = 1, bg = "$border.strong" },
			ui.div {
				absolute = true,
				left = (W - KNOB) / 2,
				top = top,
				w = KNOB,
				h = KNOB,
				rounded = KNOB / 2,
				bg = "$app.primary",
				shadow = "$shadow.md",
				scale = ui.tween(
					ui.computed(function()
						return over:get() or held:get()
					end),
					{ from = 1, to = 1.18, duration = motion.ms(motion.FAST) }
				),
			},
		},
		ui.text { props.text, text_size = "$type.11", color = "$text.tertiary" },
	}
end)
