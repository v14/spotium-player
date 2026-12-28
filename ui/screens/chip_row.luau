-- Chips in one line. Where they don't all fit, a round arrow at either side
-- goes on to the rest; the wheel and a drag go there too.

local IconButton = require("../ds/icon_button")
local motion = require("../ds/motion")

export type Props = {
	-- The id of the line; `id` would be this component's own.
	name: string?,
	label: string,
	role: ("group" | "tablist")?,
	h: number,
	px: number,
	-- Space under the chips, inside `h`.
	pb: number?,
	-- The arrows' size.
	arrow: number?,
	-- The line stands still, so a wheel that turns up and down goes along it
	-- too. In a page that scrolls, the page takes that.
	wheel: boolean?,
	-- Set back to its start as this changes.
	from_start: State<any>?,
	chips: Node,
}

-- How far a press may stray and still be a click.
local STRAY = 4
local FADE = 24

return ui.component(function(props: Props): Node
	local px, pb = props.px, props.pb or 0
	local size = props.arrow or 28
	local at = ui.use_state(0)
	local room, long = ui.use_state(0), ui.use_state(0)
	local range = ui.computed(function(): number
		return if room:get() == 0 then 0 else math.max(0, long:get() + 2 * px - room:get())
	end)
	local before = ui.computed(function(): boolean
		return math.min(at:get(), range:get()) > 1
	end)
	local after = ui.computed(function(): boolean
		return at:get() < range:get() - 1
	end)

	local moving: any = nil
	local function halt()
		if moving then
			moving:cancel()
			moving = nil
		end
	end
	ui.on_cleanup(halt)
	local function go(to: number)
		halt()
		moving = anime.animate(at, { value = math.clamp(to, 0, range:peek()), duration = motion.ms(360), ease = motion.OUT })
	end

	local first = true
	ui.effect(function()
		if props.from_start then
			props.from_start:get()
			if not first and at:peek() > 0 then
				go(0)
			end
			first = false
		end
	end)

	-- Where a drag began, and whether it is one yet.
	local held: { x: number, at: number }? = nil
	local dragging = ui.use_state(false)

	local function arrow(way: number, icon: string, label: string, shows: State<boolean>): Node
		return ui.show(shows, function()
			return ui.div {
				absolute = true,
				top = math.floor((props.h - pb - size) / 2),
				left = if way < 0 then math.max(px - 4, 4) else nil,
				right = if way > 0 then math.max(px - 4, 4) else nil,
				IconButton {
					id = if props.name then `{props.name}-{if way < 0 then "back" else "on"}` else nil,
					icon = icon,
					label = label,
					tooltip = false,
					tone = "quiet",
					size = size,
					glyph = math.round(size * 0.57),
					-- The chips are reached one by one, and come into view as they are.
					focusable = false,
					on_click = function()
						go(at:peek() + way * room:peek() / 1.25)
					end,
				},
			}
		end)
	end

	local clear = math.max(px - 4, 4) + size
	return ui.div {
		-- The arrows and what a drag lays over the chips stand in this box.
		relative = true,
		w_full = true,
		h = props.h,
		shrink = 0,
		ui.scroll_x {
			id = props.name,
			role = props.role or "group",
			label = props.label,
			w_full = true,
			h = props.h,
			px = px,
			pb = pb,
			items = "center",
			offset = at,
			scroll_padding = { left = clear + FADE, right = clear + FADE } :: any,
			fade_x = function(): Pair
				return { if before:get() then FADE else 0, if after:get() then FADE else 0 }
			end,
			fade_insets_x = function(): Pair
				return { if before:get() then clear else 0, if after:get() then clear else 0 }
			end,
			on_resize = function(box: any)
				room:set(box.w)
			end,
			on_wheel = function(e): boolean?
				halt()
				if props.wheel and math.abs(e.dy) > math.abs(e.dx) and range:peek() > 0 then
					at:set(math.clamp(at:peek() + e.dy, 0, range:peek()))
					return true
				end
				return nil
			end,
			on_press = function(e)
				halt()
				held = { x = e.x, at = at:peek() }
			end,
			on_pointer_move = function(e)
				local from = held
				if not from or range:peek() == 0 then
					return
				end
				if not dragging:peek() and math.abs(e.x - from.x) <= STRAY then
					return
				end
				dragging:set(true)
				at:set(math.clamp(from.at + from.x - e.x, 0, range:peek()))
			end,
			on_release = function()
				held = nil
				dragging:set(false)
			end,
			ui.row {
				shrink = 0,
				on_resize = function(box: any)
					long:set(box.w)
				end,
				props.chips,
			},
		},
		-- Lies over the chips while they are dragged, so letting go over one
		-- is no click on it.
		ui.show(dragging, function()
			return ui.div {
				absolute = true,
				top = 0,
				left = 0,
				right = 0,
				bottom = 0,
				on_click = function() end,
			}
		end),
		arrow(-1, "chevron-left", "Show the chips before", before),
		arrow(1, "chevron", "Show more chips", after),
	}
end)
