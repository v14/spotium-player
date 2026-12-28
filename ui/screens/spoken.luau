-- What is said in the episode that plays. The part being said is lit, and a
-- press on one goes there. A hand on the wheel is left alone for a while.

local B = require("../bridge")
local Note = require("../ds/note")
local Skeleton = require("../ds/skeleton")
local clock = require("./clock")
local format = require("../format")
local motion = require("../ds/motion")
local scrollbar = require("../ds/scrollbar")
local shown = require("./shown")

local HAND = 5000

export type Props = { list: string, size: number, px: number }

local Lines = ui.component(function(props: Props & { said: B.Transcript }): Node
	local lines = props.said.lines
	local size = props.size
	local rows = ui.use_state(lines)
	local current = ui.use_state(0)
	local view: any = ui.ref()
	local tick: (() -> ())?, hands: (() -> ())? = nil, nil

	-- The lines that have a time, in order.
	local timed: { number } = {}
	for i, line in lines do
		if line.ms then
			table.insert(timed, i)
		end
	end

	local function centre()
		local i, list = current:peek(), view:peek()
		if list and i > 0 and not hands then
			list:scroll_to_row(i, { align = "center" })
		end
	end
	local function stop()
		if tick then
			tick()
			tick = nil
		end
	end
	local function follow()
		stop()
		local place = clock.ms()
		local low, high = 0, #timed
		while low < high do
			local middle = (low + high + 1) // 2
			if (lines[timed[middle]].ms or 0) <= place then
				low = middle
			else
				high = middle - 1
			end
		end
		local at = if low > 0 then timed[low] else 0
		if current:peek() ~= at then
			current:set(at)
			centre()
		end
		local after = timed[low + 1]
		if after and clock.running() then
			tick = ui.after(clock.wait(math.max((lines[after].ms or 0) - place, 0)) + 2, follow)
		end
	end
	ui.effect(function()
		local _ = clock.beat:get()
		follow()
	end)
	-- The list can go to a row once it has been laid out.
	local first = ui.after(60, centre)
	ui.on_cleanup(function()
		stop()
		first()
		if hands then
			hands()
		end
	end)

	local function row(line: B.Said, i: number): Node
		local function on(): boolean
			return current:get() == i
		end
		local function go()
			if hands then
				hands()
				hands = nil
			end
			clock.seek(line.ms or 0)
		end
		return ui.row {
			role = if line.ms then "button" else nil,
			label = line.text,
			pressed = if line.ms then on else nil,
			focusable = line.ms ~= nil,
			focus_on_press = false,
			w_full = true,
			px = props.px,
			pt = if line.heading then 18 else 5,
			pb = 5,
			gap = 12,
			items = "start",
			cursor = if line.ms then "pointer" else nil,
			color = function()
				return if on() then "$accent" elseif line.heading then "$text.primary" else "$text.secondary"
			end,
			hover = if line.ms then { color = "$text.primary" } else nil,
			on_click = if line.ms then go else nil,
			on_key = function(e)
				if line.ms and e.key == "Enter" then
					go()
					return true
				end
				return nil
			end,
			ui.text {
				line.text,
				literal = true,
				grow = 1,
				basis = 0,
				min_w = 0,
				max_w = 720,
				wrap = true,
				align = "left",
				text_size = if line.heading then size + 1 else size,
				line_height = math.round(size * 1.5),
				weight = if line.heading then 700 else 500,
			},
			if line.heading and line.ms
				then ui.text { format.clock(line.ms), tabular = true, text_size = "$type.12", line_height = math.round(size * 1.5), color = "$text.tertiary" }
				else nil,
		}
	end

	return ui.list {
		id = props.list,
		ref = view,
		label = "Transcript",
		w_full = true,
		h_full = true,
		data = rows,
		measured = true,
		height = math.round(size * 1.5) * 2 + 10,
		pt = 16,
		pb = 80,
		scrollbar = scrollbar(),
		on_wheel = function()
			if hands then
				hands()
			end
			hands = ui.after(HAND, function()
				hands = nil
				centre()
			end)
			return nil
		end,
		row = row,
	}
end)

local function middle(note: Node): Node
	return ui.column { w_full = true, h_full = true, justify = "center", pb = 32, note }
end

local function waiting(props: Props): Node
	local out: any = { label = "Loading", w_full = true, px = props.px, pt = 40, gap = 16, opacity = Skeleton.breath() }
	for i, width in { 0.9, 0.82, 0.94, 0.6, 0.88, 0.7 } do
		out[i] = Skeleton.bar { w = `{width * 100}%`, h = props.size * 0.8 }
	end
	return ui.column(out)
end

return ui.component(function(props: Props): Node
	ui.on_cleanup(shown("transcript_shown"))
	local state = ui.computed(function(): string
		local p, said = B.player:get(), B.spoken:get()
		if p == nil or (said and said.uri == p.uri and (said.status == "none" or (said.status == "ready" and #said.lines == 0))) then
			return "none"
		elseif said == nil or said.uri ~= p.uri or said.status == "loading" then
			return "loading"
		end
		return said.uri
	end)
	return ui.presence(state, function(what)
		if what == "loading" then
			return waiting(props)
		elseif what == "none" then
			return middle(Note {
				icon = "transcript",
				title = "No transcript for this episode",
				id = "no-transcript",
				small = props.size < 16,
			})
		end
		return Lines { list = props.list, size = props.size, px = props.px, said = B.spoken:peek() :: B.Transcript }
	end, { w_full = true, h_full = true, enter = motion.fade_in(motion.SLOW), exit = motion.fade(0) })
end)
