-- The words of the song that plays: over the page, beside it, and on the
-- full screen player. The line being sung stands out in the middle and the
-- rest wait dimmed; a press on one goes there. A hand on the wheel is left
-- alone for a while. For an episode it is the transcript.

local B = require("../bridge")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local Note = require("../ds/note")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local Skeleton = require("../ds/skeleton")
local clock = require("./clock")
local looks = require("../ds/look")
local motion = require("../ds/motion")
local nav = require("./nav")
local now = require("./now")
local panes = require("./panes")
local shown = require("./shown")
local spoken = require("./spoken")
local wash = require("./wash")

local M = {}

-- How long the lines wait after the listener has scrolled them.
local HAND = 5000

export type Where = "page" | "pane" | "full"

-- Sizes in points are what they are before the listener changes the size of
-- the lyrics; the text itself is in tokens, which follow it.
type Look = {
	size: number,
	line: number,
	-- The tokens of a line, and of one in a narrow place.
	text: string,
	less: string,
	px: number,
	top: number,
	foot: number,
	-- How small the lines that wait are.
	small: number,
	-- The words of a song that isn't timed.
	plain: string,
	-- A translation.
	under: string,
}

local LOOKS: { [Where]: Look } = {
	page = {
		size = 32, line = 40, text = "size", less = "small", plain = "plain", under = "under",
		px = 56, top = 120, foot = 260, small = 0.86,
	},
	pane = {
		size = 20, line = 26, text = "pane", less = "pane", plain = "pane.plain", under = "pane.under",
		px = 20, top = 40, foot = 200, small = 0.93,
	},
	full = {
		size = 34, line = 42, text = "full", less = "small", plain = "plain", under = "full.under",
		px = 12, top = 160, foot = 320, small = 0.86,
	},
}

local function size(name: string): string
	return `$lyrics.{name}`
end
local function height(name: string): string
	return if name == "size" then "$lyrics.line" else `$lyrics.{name}.line`
end

local Lines = ui.component(function(props: { lyrics: B.Lyrics, where: Where }): Node
	local lines, synced = props.lyrics.lines, props.lyrics.synced
	local look = LOOKS[props.where]
	local current = ui.use_state(0)
	local offset = ui.use_state(0)
	local view: any, words: any = ui.ref(), ui.ref()
	local nodes: { any } = {}
	local moving: any, tick: (() -> ())?, hands: (() -> ())? = nil, nil, nil

	local function still()
		if moving then
			moving:cancel()
			moving = nil
		end
	end
	local function centre(at_once: boolean?)
		local i = math.max(current:peek(), 1)
		local node, box = if nodes[i] then nodes[i]:peek() else nil, view:peek()
		if hands or not node or not box then
			return
		end
		local line, frame, info = ui.window_rect(node), ui.window_rect(box), box:scroll_info()
		if not line or not frame or not info then
			return
		end
		local middle = line.y + line.height / 2 - frame.y + offset:peek()
		local to = math.clamp(middle - frame.height * 0.42, 0, math.max(info.range, 0))
		still()
		if at_once or motion.reduced_now() then
			offset:set(to)
		else
			moving = anime.animate(offset, { value = to, duration = 620, ease = motion.OUT })
		end
	end
	local function stop()
		if tick then
			tick()
			tick = nil
		end
	end
	-- Finds the line, and wakes again when the next one starts.
	local function follow()
		stop()
		local place = clock.ms()
		local at = 0
		for i, line in lines do
			if (line.ms or 0) > place then
				break
			end
			at = i
		end
		if current:peek() ~= at then
			current:set(at)
			centre()
		end
		local next_line = lines[at + 1]
		if clock.running() and next_line then
			tick = ui.after(clock.wait(math.max((next_line.ms or 0) - place, 0)) + 2, follow)
		end
	end
	local function by_hand()
		still()
		if hands then
			hands()
		end
		hands = ui.after(HAND, function()
			hands = nil
			centre()
		end)
	end
	local function sing(line: B.Line)
		if hands then
			hands()
			hands = nil
		end
		clock.seek(line.ms or 0)
	end

	if synced then
		ui.effect(function()
			local _ = clock.beat:get()
			follow()
		end)
		local width, tall, all = 0, 0, 0
		ui.effect(function()
			-- (The words' own height moves with their font, size and width.)
			local w, h, a = view.width or 0, view.height or 0, words.height or 0
			if w > 0 and (w ~= width or h ~= tall or a ~= all) then
				width, tall, all = w, h, a
				-- Once the lines have their new places.
				ui.after(0, function()
					centre(true)
				end)
			end
		end)
	end
	ui.on_cleanup(function()
		still()
		stop()
		if hands then
			hands()
		end
	end)

	-- What a line says in the language the listener chose.
	local function translated(one: B.Line): Node?
		return if one.translation and one.translation ~= ""
			then ui.text {
				one.translation,
				literal = true,
				w_full = true,
				wrap = true,
				align = "left",
				mt = 2,
				font = "$lyrics.font",
				text_size = size(look.under),
				line_height = height(look.under),
				weight = 500,
				opacity = 0.72,
			}
			else nil
	end

	local function line(one: B.Line, i: number): Node
		local node: any = ui.ref()
		nodes[i] = node
		-- Where nobody sings.
		local quiet = one.text == ""
		if not synced then
			if quiet then
				return ui.div { h = 24 }
			end
			return ui.column {
				w_full = true,
				pb = if one.translation then 8 else 0,
				ui.text {
					one.text,
					literal = true,
					w_full = true,
					wrap = true,
					align = "left",
					font = "$lyrics.font",
					text_size = size(look.plain),
					line_height = height(look.plain),
					weight = 600,
				},
				translated(one),
			}
		end
		local on = ui.computed(function(): boolean
			return current:get() == i
		end)
		return ui.row {
			ref = node,
			role = "button",
			label = if quiet then "Music" elseif one.translation then `{one.text}, {one.translation}` else one.text,
			pressed = on,
			focusable = true,
			focus_on_press = false,
			w_full = true,
			py = 7,
			cursor = "pointer",
			origin = { 0, 0.5 },
			scale = ui.tween(on, { from = look.small, to = 1, duration = motion.ms(320), ease = motion.OUT }),
			opacity = ui.tween(on, { from = 0.42, to = 1, duration = motion.ms(320), ease = motion.EASE }),
			hover = { color = "$accent" },
			on_click = function()
				sing(one)
			end,
			on_key = function(e)
				if e.key == "Enter" then
					sing(one)
					return true
				end
				return nil
			end,
			if quiet then ui.row {
				h = function()
					return look.line * looks.lyrics_scale()
				end,
				ui.div { origin = { 0, 0.5 }, scale = looks.lyrics_scale, Icon { "note", size = look.size - 4 } },
			} else ui.column {
				min_w = 0,
				w_full = true,
				ui.text {
					one.text,
					literal = true,
					w_full = true,
					min_w = 0,
					wrap = true,
					align = "left",
					font = "$lyrics.font",
					text_size = size(look.text),
					line_height = height(look.text),
					weight = 750,
					letter_spacing = -0.5,
					queries = { { max_width = 560, style = { text_size = size(look.less), line_height = height(look.less) } } },
				},
				translated(one),
			},
		}
	end

	local out: any = {
		ref = words,
		w_full = true,
		-- As wide as the listener wants a line at most.
		max_w = function()
			local width = looks.lyrics_width()
			return if width then width + look.px * 2 else "100%"
		end,
		px = look.px,
		pt = if synced then look.top else look.top * 0.6,
		pb = if synced then look.foot else 72,
		gap = if synced then 4 else 0,
		items = "start",
		queries = { { max_width = 640, style = { px = math.min(look.px, 32) } } },
	}
	if not synced then
		table.insert(out, ui.text { "These lyrics aren’t timed to the song.", mb = 20, text_size = "$type.13", color = "$text.secondary" })
	end
	for i, one in lines do
		table.insert(out, line(one, i))
	end
	return ui.scroll {
		id = `{props.where}-lines`,
		ref = view,
		w_full = true,
		h_full = true,
		offset = offset,
		on_wheel = if synced
			then function()
				by_hand()
				return nil
			end
			else nil,
		mask_gradient = {
			angle = 180,
			stops = { { 0, "#00000000" }, { if props.where == "pane" then 0.05 else 0.12, "#000000ff" }, { 0.84, "#000000ff" }, { 1, "#00000000" } },
		},
		ui.column(out),
	}
end)

local function waiting(where: Where): Node
	local look = LOOKS[where]
	local out: any = { label = "Loading", w_full = true, px = look.px, pt = look.top, gap = 26, opacity = Skeleton.breath() }
	for i, width in { 0.62, 0.8, 0.5, 0.72, 0.58, 0.84 } do
		out[i] = Skeleton.bar { w = `{width * 100}%`, h = look.size * looks.lyrics_scale() * 0.75, rounded = 7 }
	end
	return ui.column(out)
end

-- What to show: a word for a state, or the song whose lyrics are there.
local state = ui.computed(function(): string
	local p, words = B.player:get(), B.lyrics:get()
	if p == nil then
		return "nothing"
	elseif words == nil or words.uri ~= p.uri or words.status == "loading" then
		return "loading"
	elseif words.status == "failed" then
		return "failed"
	elseif words.status == "none" or #words.lines == 0 then
		return "none"
	end
	return `{words.uri}\0{words.language or ""}`
end)

local function middle(note: Node): Node
	return ui.column { w_full = true, h_full = true, justify = "center", pb = 32, note }
end

local function retry()
	B.send("lyrics_retry")
end

-- The words, wherever they show. The app reads them only meanwhile.
M.body = ui.component(function(props: { where: Where }): Node
	local where = props.where
	local small = where == "pane"
	return ui.show(now.episode, function()
		return spoken { size = if small then 14 else 18, px = LOOKS[where].px, list = `{where}-transcript` }
	end, function()
		ui.on_cleanup(shown("lyrics_shown"))
		return ui.presence(state, function(what)
			if what == "nothing" then
				return middle(Note { icon = "lyrics", title = "Nothing is playing", text = "Play a song to see its lyrics.", small = small })
			elseif what == "loading" then
				return waiting(where)
			elseif what == "none" then
				return middle(Note { icon = "lyrics", title = "No lyrics for this song", id = "no-lyrics", small = small })
			elseif what == "failed" then
				return middle(Note {
					icon = "lyrics",
					title = "The lyrics didn’t load",
					small = small,
					button = { label = "Try again", id = "retry-lyrics", on_click = retry },
				})
			end
			return Lines { lyrics = B.lyrics:peek() :: B.Lyrics, where = where }
		end, { w_full = true, h_full = true, enter = motion.fade_in(motion.SLOW), exit = motion.fade(0) })
	end)
end)

-- The languages the words are translated to, where there are any.
M.languages = ui.component(function(props: { name: string, plain: boolean?, open: State<boolean>? }): Node
	local open = props.open or ui.use_state(false)
	return ui.show(function()
		local p, words = B.player:get(), B.lyrics:get()
		return p ~= nil and words ~= nil and words.uri == p.uri and words.languages ~= nil and #words.languages > 0
	end, function()
		return Menu.menu {
			open = open,
			label = "Translation",
			anchor = IconButton {
				id = props.name,
				icon = "translate",
				label = "Translation",
				tone = if props.plain then "ghost" else "quiet",
				size = 32,
				glyph = 17,
				color = function()
					local words = B.lyrics:get()
					return if words and words.language then "$accent" else "$text.secondary"
				end,
				on_click = function()
					open:set(not open:peek())
				end,
			},
			lines = function()
				local words = B.lyrics:peek()
				local out = {
					MenuItem {
						label = "No translation",
						checked = words == nil or words.language == nil,
						on_click = function()
							open:set(false)
							B.send("lyrics_language", {})
						end,
					},
				}
				for _, one in if words and words.languages then words.languages else {} do
					table.insert(out, MenuItem {
						label = one.label,
						literal = true,
						checked = words ~= nil and words.language == one.id,
						on_click = function()
							open:set(false)
							B.send("lyrics_language", { id = one.id })
						end,
					})
				end
				return out
			end,
		}
	end)
end)

-- Where they were last: over the page, or beside it.
local last = ui.persist("lyrics-where", "page" :: "page" | "beside")

function M.shows(): boolean
	return nav.lyrics:get() or panes.shows("lyrics")
end

local function open(where: "page" | "beside")
	last:set(where)
	ui.batch(function()
		nav.lyrics:set(where == "page")
		if panes.shows("lyrics") ~= (where == "beside") then
			panes.toggle_aside("lyrics")
		elseif where == "page" and panes.place:peek() == "over" then
			-- In a small window a panel would lie on the words.
			panes.close_aside()
		end
	end)
end

function M.beside()
	open("beside")
end

function M.over()
	open("page")
end

function M.toggle()
	if M.shows() then
		nav.lyrics:set(false)
		if panes.shows("lyrics") then
			panes.close_aside()
		end
	else
		open(last:peek())
	end
end

function M.name(): string
	return if now.episode:get() then "Transcript" else "Lyrics"
end

local View = ui.component(function(): Node
	return ui.div {
		id = "lyrics",
		role = "group",
		label = M.name,
		w_full = true,
		h_full = true,
		bg = "$app.page",
		pointer_events = "auto",
		-- What lies under it hears no wheel and no press.
		on_click = function() end,
		on_wheel = function()
			return true
		end,
		wash.view(0.5, 0.2),
		M.body { where = "page" },
		ui.row {
			absolute = true,
			top = 14,
			right = 14,
			gap = 8,
			M.languages { name = "translate" },
			IconButton {
				id = "lyrics-beside",
				icon = "aside",
				label = "Show beside the page",
				tone = "quiet",
				size = 32,
				glyph = 17,
				on_click = M.beside,
			},
			IconButton {
				id = "close-lyrics",
				icon = "close",
				label = function()
					return `Close the {M.name():lower()}`
				end,
				tone = "quiet",
				size = 32,
				glyph = 17,
				on_click = function()
					nav.lyrics:set(false)
				end,
			},
		},
	}
end)

function M.view(): Node
	return ui.presence(function()
		return if nav.lyrics:get() then "lyrics" else nil
	end, function()
		return View {}
	end, { absolute = true, top = 0, left = 0, right = 0, bottom = 0, pointer_events = "none", enter = motion.rise(16), exit = motion.fade(0) })
end

return M
