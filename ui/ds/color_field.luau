-- A colour one sets: a swatch, its code, and under them, when it is open,
-- its hue, how strong it is and how light.

local Icon = require("./icon")
local ink = require("./ink")

export type Props = {
	label: string,
	-- What it colours.
	text: string,
	value: () -> string,
	set: (color: string) -> (),
	-- Whether it is worked out from the others, and how to let it be again.
	auto: (() -> boolean)?,
	reset: (() -> ())?,
	open: () -> boolean,
	toggle: () -> (),
	id: string,
}

local HIT, KNOB = 22, 16

local function tone(props: { id: string, label: string, at: State<number>, stops: () -> { string }, put: (at: number) -> (), said: () -> string }): Node
	local track = ui.ref()
	local held = false
	local function read(e: any)
		props.put(math.clamp(e.local_x / math.max(track.width or 1, 1), 0, 1))
	end
	return ui.row {
		w_full = true,
		gap = 14,
		items = "center",
		ui.text { props.label, w = 74, align = "left", text_size = "$type.12", color = "$text.secondary" },
		ui.overlay {
			id = props.id,
			relative = true,
			ref = track,
			role = "slider",
			label = props.label,
			value = props.at,
			min = 0,
			max = 1,
			value_text = props.said,
			focusable = true,
			focus_on_press = false,
			dir = "ltr",
			grow = 1,
			min_w = 0,
			h = HIT,
			on_press = function(e)
				held = true
				read(e)
			end,
			on_pointer_move = function(e)
				if held then
					read(e)
				end
			end,
			on_release = function()
				held = false
			end,
			on_key = function(e)
				if e.key == "ArrowLeft" or e.key == "ArrowDown" then
					props.put(math.clamp(props.at:peek() - 0.01, 0, 1))
					return true
				elseif e.key == "ArrowRight" or e.key == "ArrowUp" then
					props.put(math.clamp(props.at:peek() + 0.01, 0, 1))
					return true
				end
				return nil
			end,
			ui.div {
				id = `{props.id}-track`,
				absolute = true,
				left = 0,
				right = 0,
				top = (HIT - 10) / 2,
				h = 10,
				rounded = 5,
				border = 1,
				border_over = true,
				border_color = "$border",
				gradient = function()
					return { angle = 90, stops = props.stops() }
				end,
			},
			ui.div {
				absolute = true,
				left = 0,
				top = (HIT - KNOB) / 2,
				h = KNOB,
				w = ui.map(props.at, {
					from = { 0, 1 },
					to = {
						0,
						function()
							return track.width or 0
						end,
					},
					clamp = true,
				}),
				pointer_events = "none",
				ui.div { absolute = true, right = -KNOB / 2, w = KNOB, h = KNOB, rounded = KNOB / 2, bg = "$app.primary", border = 2, border_color = "$app.menu", shadow = "$shadow.md" },
			},
		},
	}
end

local HUES = {}
for i = 0, 6 do
	HUES[i + 1] = ink.write(ink.from_hsl(i * 60, 0.85, 0.6))
end

local Mixer = ui.component(function(props: { of: Props }): Node
	local of = props.of
	local h, s, l = ink.to_hsl(ink.read(of.value()) or ink.BLACK)
	local hue, strong, light = ui.use_state(h / 360), ui.use_state(s), ui.use_state(l)
	-- What it was last set to from here: a grey has no hue of its own, and
	-- would lose the one that is chosen.
	local own = of.value()
	ui.effect(function()
		local now = of.value()
		if now ~= own then
			own = now
			local a, b, c = ink.to_hsl(ink.read(now) or ink.BLACK)
			hue:set(a / 360)
			strong:set(b)
			light:set(c)
		end
	end)
	local function mixed(a: number, b: number, c: number): string
		return ink.write(ink.from_hsl(a * 360, b, c))
	end
	local function slide(which: State<number>): (at: number) -> ()
		return function(at)
			which:set(at)
			own = mixed(hue:peek(), strong:peek(), light:peek())
			of.set(own)
		end
	end
	return ui.column {
		w_full = true,
		gap = 6,
		pb = 6,
		tone {
			id = `{of.id}-hue`,
			label = "Hue",
			at = hue,
			put = slide(hue),
			stops = function()
				return HUES
			end,
			said = function()
				return `{math.round(hue:get() * 360)} degrees`
			end,
		},
		tone {
			id = `{of.id}-strength`,
			label = "Strength",
			at = strong,
			put = slide(strong),
			stops = function()
				return { mixed(hue:get(), 0, light:get()), mixed(hue:get(), 1, light:get()) }
			end,
			said = function()
				return `{math.round(strong:get() * 100)} percent`
			end,
		},
		tone {
			id = `{of.id}-light`,
			label = "Lightness",
			at = light,
			put = slide(light),
			stops = function()
				return { "#000000", mixed(hue:get(), strong:get(), 0.5), "#ffffff" }
			end,
			said = function()
				return `{math.round(light:get() * 100)} percent`
			end,
		},
	}
end)

return ui.component(function(props: Props): Node
	local typed = ui.use_state(props.value())
	local wrong = ui.use_state(false)
	local writing = false
	ui.effect(function()
		local now = props.value()
		if not writing then
			typed:set(now)
			wrong:set(false)
		end
	end)
	local function take(text: string)
		local plain = text:gsub("%s", ""):lower()
		if plain:sub(1, 1) ~= "#" then
			plain = "#" .. plain
		end
		-- "#abc" is "#aabbcc".
		plain = plain:gsub("^#(%x)(%x)(%x)$", "#%1%1%2%2%3%3")
		local color = if #plain == 7 then ink.read(plain) else nil
		wrong:set(color == nil)
		if color then
			props.set(ink.write(color))
		end
	end
	return ui.column {
		w_full = true,
		px = 16,
		border = 1,
		border_sides = { 1, 0, 0, 0 },
		border_color = "$border.subtle",
		ui.row {
			w_full = true,
			h = 56,
			gap = 14,
			items = "center",
			ui.row {
				id = `{props.id}-open`,
				role = "button",
				label = `{props.label} colour`,
				expanded = props.open,
				focusable = true,
				focus_on_press = false,
				grow = 1,
				basis = 0,
				min_w = 0,
				h_full = true,
				gap = 14,
				items = "center",
				on_click = props.toggle,
				on_key = function(e)
					if e.key == "Enter" or e.key == " " then
						props.toggle()
						return true
					end
					return nil
				end,
				ui.div { w = 32, h = 32, shrink = 0, rounded = 9, bg = props.value :: any, border = 1, border_over = true, border_color = "$border.strong" },
				ui.column {
					grow = 1,
					basis = 0,
					min_w = 0,
					gap = 1,
					ui.text { props.label, w_full = true, truncate = true, align = "left", text_size = "$type.13.5", weight = 500 },
					ui.text {
						function()
							return if wrong:get() then "Write it like #1ed760" else props.text
						end,
						w_full = true,
						truncate = true,
						align = "left",
						text_size = "$type.12",
						color = function()
							return if wrong:get() then "$app.danger" else "$text.secondary"
						end,
					},
				},
			},
			if props.reset
				then ui.show(function()
					return not (props.auto and props.auto())
				end, function()
					return ui.row {
						id = `{props.id}-reset`,
						role = "button",
						label = `Work out {props.label:lower()} again`,
						tooltip = "Worked out from the other colours",
						focusable = true,
						focus_on_press = false,
						h = 28,
						px = 9,
						items = "center",
						rounded = 7,
						color = "$text.secondary",
						hover = { bg = "$hover", color = "$text.primary" },
						on_click = props.reset,
						on_key = function(e)
							if e.key == "Enter" or e.key == " " then
								(props.reset :: () -> ())()
								return true
							end
							return nil
						end,
						ui.text { "Reset", text_size = "$type.12", weight = 500 },
					}
				end, function()
					return ui.text { "Automatic", px = 9, text_size = "$type.12", color = "$text.tertiary" }
				end)
				else nil,
			ui.input {
				id = `{props.id}-code`,
				label = `{props.label}, as a code`,
				value = function()
					return typed:get()
				end,
				w = 92,
				h = 32,
				px = 10,
				shrink = 0,
				rounded = 9,
				border = 1,
				border_color = function()
					return if wrong:get() then "$app.danger" else "transparent"
				end,
				bg = "$app.field",
				font = "mono",
				text_size = "$type.12",
				on_focus = function()
					writing = true
				end,
				on_blur = function()
					writing = false
					typed:set(props.value())
					wrong:set(false)
				end,
				on_change = function(text)
					typed:set(text)
					take(text)
				end,
			},
			Icon {
				function()
					return if props.open() then "chevron-down" else "chevron"
				end,
				size = 14,
				color = "$text.tertiary",
			},
		},
		ui.show(props.open, function()
			return Mixer { of = props }
		end),
	}
end)
