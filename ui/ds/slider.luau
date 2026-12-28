-- A thin bar with a knob that shows while it is pointed at. `at` is where
-- it stands, 0 to 1, a state its width follows without the script; `on_drag` hears each move, `on_done` the last.

local motion = require("./motion")

export type Props = {
	label: string,
	at: State<number>,
	-- The same place as a number, for the keyboard and assistive technology.
	value: () -> number,
	value_text: (() -> string)?,
	step: number?,
	on_drag: ((at: number) -> ())?,
	on_done: ((at: number) -> ())?,
	-- Kept true while it is held.
	held: State<boolean>?,
	disabled: (() -> boolean)?,
	id: string?,
	hidden: any?,
	queries: any?,
	w: any?,
}

local KNOB, HIT = 12, 20

return ui.component(function(props: Props): Node
	local over = ui.use_state(false)
	local held = props.held or ui.use_state(false)
	local track = ui.ref()
	local last = 0
	local fill = ui.map(props.at, {
		from = { 0, 1 },
		to = {
			0,
			function()
				return track.width or 0
			end,
		},
		clamp = true,
	})
	local step = props.step or 0.05

	local function read(e: any): number
		local width = track.width or 1
		return math.clamp(e.local_x / math.max(width, 1), 0, 1)
	end
	local function lit(): boolean
		return over:get() or held:get()
	end
	local function key(to: number): boolean
		to = math.clamp(to, 0, 1)
		if props.on_drag then
			props.on_drag(to)
		end
		if props.on_done then
			props.on_done(to)
		end
		return true
	end

	return ui.overlay {
		id = props.id,
		-- What lies absolutely in it goes by the nearest relative box, and glass
		-- is one: without this the track lands on the edge of the player bar.
		relative = true,
		ref = track,
		hidden = props.hidden,
		queries = props.queries,
		disabled = props.disabled,
		dim = false,
		w = props.w,
		grow = if props.w then nil else 1,
		min_w = 0,
		h = HIT,
		role = "slider",
		label = props.label,
		value = props.value,
		min = 0,
		max = 1,
		value_text = props.value_text,
		focusable = true,
		focus_on_press = false,
		-- Time and loudness run left to right in every language.
		dir = "ltr",
		on_hover = function(inside)
			over:set(inside)
		end,
		on_press = function(e)
			last = read(e)
			held:set(true)
			if props.on_drag then
				props.on_drag(last)
			end
		end,
		on_pointer_move = function(e)
			if held:peek() then
				last = read(e)
				if props.on_drag then
					props.on_drag(last)
				end
			end
		end,
		on_release = function()
			if held:peek() then
				if props.on_done then
					props.on_done(last)
				end
				held:set(false)
			end
		end,
		on_key = function(e)
			if e.key == "ArrowLeft" or e.key == "ArrowDown" then
				return key(props.value() - step)
			elseif e.key == "ArrowRight" or e.key == "ArrowUp" then
				return key(props.value() + step)
			end
			return nil
		end,
		ui.div {
			id = if props.id then `{props.id}-track` else nil,
			absolute = true,
			left = 0,
			right = 0,
			top = (HIT - 4) / 2,
			h = 4,
			rounded = 2,
			bg = "$app.groove",
			overflow = "hidden",
			ui.div {
				h = 4,
				w = fill,
				rounded = 2,
				bg = "$app.fill",
				opacity = ui.tween(ui.computed(lit), { from = 0.72, to = 1, duration = motion.FAST }),
			},
		},
		-- The knob rides at the fill's end: a box as wide as the fill.
		ui.div {
			absolute = true,
			left = 0,
			top = (HIT - KNOB) / 2,
			h = KNOB,
			w = fill,
			pointer_events = "none",
			ui.div {
				absolute = true,
				right = -KNOB / 2,
				w = KNOB,
				h = KNOB,
				rounded = KNOB / 2,
				bg = "$app.primary",
				shadow = "$shadow.md",
				opacity = ui.tween(ui.computed(lit), { from = 0, to = 1, duration = motion.FAST }),
			},
		},
	}
end)
