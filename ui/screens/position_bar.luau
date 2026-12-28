-- How far along the song is, on every player: the time, the bar and the
-- length. It moves at the speed the song plays at, and shows where an
-- episode's chapters begin.

local Slider = require("../ds/slider")
local chapters = require("./chapters")
local clock = require("./clock")
local format = require("../format")
local now = require("./now")

export type Props = {
	-- The bar's id.
	name: string,
	-- The times under the bar, where there is no room beside it.
	under: boolean?,
}

local HIT, BAR = 20, 4

-- The time at the end counts down after a press, on every player, and stays so.
local counts_down = ui.persist("time-left", false)

local function marks(): Node
	return ui.show(function()
		return #chapters.items:get() > 1
	end, function()
		return ui.canvas {
			absolute = true,
			left = 0,
			right = 0,
			top = (HIT - BAR) / 2,
			h = BAR,
			pointer_events = "none",
			aria_hidden = true,
			draw = function(c, w, h)
				local length = clock.length:get()
				for i, one in chapters.items:get() do
					if i > 1 and one.ms < length then
						c:rect(one.ms / length * w - 1, 0, 2, h, "$background")
					end
				end
			end,
		}
	end)
end

return ui.component(function(props: Props): Node
	local at = ui.use_state(0)
	local seconds = ui.use_state(0)
	local held = ui.use_state(false)
	local moving: any = nil
	local tick: (() -> ())? = nil
	local duration = clock.length

	local function stop()
		if moving then
			moving:cancel()
			moving = nil
		end
		if tick then
			tick()
			tick = nil
		end
	end
	-- The seconds change on the second, and nothing runs in between.
	local function count()
		local place = clock.ms()
		seconds:set(place // 1000)
		if clock.running() and place < duration:peek() then
			tick = ui.after(clock.wait(1000 - place % 1000) + 4, count)
		end
	end
	-- Not all of it at once: a long episode is no single move.
	local function glide()
		moving = nil
		local place, length = clock.ms(), duration:peek()
		at:set(place / length)
		if clock.running() and length > place then
			local rest = clock.wait(length - place)
			local ms = math.min(rest, 50000)
			local to = (place + (length - place) * ms / rest) / length
			moving = anime.animate(at, {
				value = to,
				duration = ms,
				ease = "linear",
				frameRate = 20,
				onComplete = if ms < rest then glide else nil,
			})
		end
	end
	ui.effect(function()
		local _, _ = clock.beat:get(), duration:get()
		if held:peek() then
			return
		end
		stop()
		count()
		glide()
	end)
	ui.on_cleanup(stop)

	local function time(text: () -> string, align: "start" | "end", press: { [string]: any }?): Node
		local out: any = {
			function()
				return if now.idle() then "" else text()
			end,
			min_w = if props.under then nil else 42,
			shrink = 0,
			align = align,
			tabular = true,
			text_size = "$type.11",
			color = "$text.tertiary",
		}
		for key, value in (press or {}) :: any do
			out[key] = value
		end
		return ui.text(out)
	end
	local passed = time(function()
		return format.clock(seconds:get() * 1000)
	end, if props.under then "start" else "end")
	local function turn()
		counts_down:set(not counts_down:peek())
	end
	local length = time(function()
		local whole = duration:get()
		return if counts_down:get() then "-" .. format.clock(math.max(whole // 1000 - seconds:get(), 0) * 1000) else format.clock(whole)
	end, if props.under then "end" else "start", {
		id = `{props.name}-length`,
		role = "button",
		label = function()
			return if counts_down:get() then "Time left. Show the length" else "Length. Show the time left"
		end,
		disabled = now.idle,
		dim = false,
		focusable = true,
		focus_on_press = false,
		hover = { color = "$text.primary" },
		on_click = turn,
		on_key = function(e: any): boolean?
			if e.key == "Enter" or e.key == " " then
				turn()
				return true
			end
			return nil
		end,
	})
	local bar = ui.overlay {
		relative = true,
		grow = if props.under then nil else 1,
		w_full = props.under,
		min_w = 0,
		h = HIT,
		ui.row {
			w_full = true,
			h = HIT,
			Slider {
				id = props.name,
				label = "Position",
				held = held,
				at = at,
				value = function()
					return seconds:get() * 1000 / duration:get()
				end,
				disabled = now.idle,
				value_text = function()
					local place = `{format.clock(seconds:get() * 1000)} of {format.clock(duration:get())}`
					local chapter = chapters.items:get()[chapters.current:get()]
					return if chapter then `{place}, {chapter.title}` else place
				end,
				step = 0.02,
				on_drag = function(to)
					stop()
					at:set(to)
					seconds:set(to * duration:peek() // 1000)
				end,
				on_done = function(to)
					held:set(false)
					clock.seek(to * duration:peek())
				end,
			},
		},
		marks(),
	}
	if props.under then
		return ui.column {
			w_full = true,
			bar,
			ui.row { w_full = true, mt = -2, justify = "between", passed, length },
		}
	end
	return ui.row { w_full = true, gap = 8, items = "center", passed, bar, length }
end)
