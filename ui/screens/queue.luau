-- The queue: the song that plays, what the listener put after it and what
-- its list brings next. Under a second tab, the songs that were heard last.

local B = require("../bridge")
local Cover = require("../ds/cover")
local Explicit = require("../ds/explicit")
local Heart = require("./heart")
local IconButton = require("../ds/icon_button")
local TextLink = require("../ds/text_link")
local artists = require("./artists")
local clear_queue = require("./clear_queue")
local drag = require("./drag")
local keeps = require("./keeps")
local library = require("./library")
local menus = require("./menus")
local motion = require("../ds/motion")
local nav = require("./nav")
local now = require("./now")
local PlayingBars = require("./playing_bars")
local quiet = require("./quiet")
local right_click = require("../ds/right_click")
local scrollbar = require("../ds/scrollbar")
local skeleton = require("../ds/skeleton")
local smart = require("./smart")

local M = {}

local PAD = 16
local TALL, COVER = 56, 42
-- As many songs of the queue as one reads.
local MOST = 60

type Live = State<any>
-- The song that plays, one that waits, or one that was heard.
type Kind = "plays" | "waits" | "heard"

local function part(queued: boolean): { B.Queued }
	local out = {}
	for _, item in B.queue:get() do
		if item.queued == queued and #out < MOST then
			table.insert(out, item)
		end
	end
	return out
end

local mine = ui.computed(function(): { B.Queued }
	return part(true)
end)
local rest = ui.computed(function(): { B.Queued }
	return part(false)
end)
local plays = ui.computed(function(): { B.Queued }
	local p = B.player:get()
	return if p
		then {
			{
				id = p.uri,
				uri = p.uri,
				name = p.name,
				artists = p.artists,
				artist_uri = p.artist_uri,
				by = p.by,
				album_uri = p.album_uri,
				image = p.image,
				duration_ms = p.duration_ms,
				liked = if p.dj then nil else p.liked,
				explicit = p.explicit,
				queued = false,
			},
		}
		else {}
end)

local function after(id: string): string?
	local list = B.queue:peek()
	for i, item in list do
		if item.id == id then
			return if list[i + 1] then list[i + 1].id else nil
		end
	end
	return nil
end

-- A song's cover, with what plays it over it under the pointer. The one that
-- plays has the bars there meanwhile, as it does in a list.
local function cover(live: Live, kind: Kind, over: State<boolean>, play: () -> ()): Node
	local function going(): boolean
		local p = B.player:get()
		return kind == "plays" and p ~= nil and p.playing
	end
	return ui.overlay {
		relative = true,
		w = COVER,
		h = COVER,
		shrink = 0,
		rounded = 5,
		overflow = "hidden",
		Cover {
			src = function()
				return live:get().image
			end,
			size = COVER,
			rounded = 5,
		},
		ui.show(over, function()
			return ui.row {
				absolute = true,
				left = 0,
				top = 0,
				w = COVER,
				h = COVER,
				items = "center",
				justify = "center",
				bg = "#00000080",
				IconButton {
					icon = function()
						return if going() then "pause" else "play"
					end,
					label = function()
						return `{if going() then "Pause" else "Play"} {live:get().name}`
					end,
					tooltip = false,
					focusable = false,
					size = 32,
					glyph = 16,
					color = "#ffffff",
					on_click = play,
				},
			}
		end, if kind == "plays"
			then function()
				return ui.row {
					absolute = true,
					left = 0,
					top = 0,
					w = COVER,
					h = COVER,
					items = "center",
					justify = "center",
					bg = "#00000080",
					PlayingBars { size = 14, color = "#ffffff" },
				}
			end
			else nil),
	}
end

local Line = ui.component(function(props: { live: Live, kind: Kind }): Node
	local live, kind = props.live, props.kind
	local first: B.Queued = live:peek()
	local id = first.id
	local waits = kind == "waits"
	local own = waits and first.queued
	local over = ui.use_state(false)
	local function play()
		if kind == "plays" then
			B.send("toggle")
		elseif waits then
			B.send("queue_play", { id = id })
		else
			B.send("play_song", { uri = live:peek().uri })
		end
	end
	local function remove()
		B.send("queue_remove", { id = id })
	end
	local row: any = {
		relative = true,
		role = "listitem",
		label = function()
			local item: B.Queued = live:get()
			return `{item.name}, {item.artists}`
		end,
		focusable = kind ~= "plays",
		focus_on_press = false,
		w_full = true,
		h = TALL,
		px = 8,
		gap = 12,
		items = "center",
		rounded = 8,
		hover = { bg = "$hover" },
		on_hover = function(inside: boolean)
			over:set(inside)
		end,
		on_double_click = if kind ~= "plays" then play else nil,
		on_key = function(e: any): boolean?
			if kind ~= "plays" and e.key == "Enter" then
				play()
				return true
			elseif own and (e.key == "Backspace" or e.key == "Delete") then
				remove()
				return true
			end
			return nil
		end,
		context_menu_style = menus.style,
		context_menu = function()
			if right_click.taken() then
				return nil
			end
			local item: B.Queued = live:peek()
			return menus.song {
				uri = item.uri,
				name = item.name,
				play = if kind ~= "plays" then play else nil,
				queued = if own then id else nil,
				artist_uri = item.artist_uri,
				by = item.by,
				album_uri = item.album_uri,
				liked = item.liked,
			}
		end,
		on_drag = function()
			local item: B.Queued = live:peek()
			return { uri = item.uri, name = item.name, queued = if waits then id else nil } :: drag.Song
		end,
		drag_preview = drag.preview,
		drag_preview_anchor = { 0, 0 },
		drag_preview_offset = { 12, 10 },
		on_drag_end = drag.over,
		cover(live, kind, over, play),
		ui.column {
			grow = 1,
			basis = 0,
			min_w = 0,
			gap = 2,
			items = "start",
			TextLink {
				read = function()
					return live:get().name
				end,
				go = function()
					local uri = live:get().album_uri
					return if uri
						then function()
							nav.open(uri)
						end
						else nil
				end,
				size = 13.5,
				weight = 500,
				color = if kind == "plays" then "$accent" else "$text.primary",
			},
			ui.row {
				w_full = true,
				min_w = 0,
				gap = 5,
				items = "center",
				ui.show(function()
					return live:get().explicit == true
				end, Explicit),
				artists.line {
					read = function()
						return live:get()
					end,
					size = 12,
				},
			},
		},
		smart.mark(first.uri),
		ui.show(function()
			return over:get() and (own or live:get().liked ~= nil)
		end, function()
			return ui.row {
				shrink = 0,
				items = "center",
				ui.show(function()
					return live:get().liked ~= nil
				end, function()
					return Heart {
						uri = function()
							return live:get().uri
						end,
						liked = function()
							return live:get().liked == true
						end,
						size = 28,
						glyph = 15,
						focusable = false,
					}
				end),
				if own
					then IconButton {
						icon = "close",
						label = function()
							return `Remove {live:get().name} from the queue`
						end,
						size = 28,
						glyph = 14,
						focusable = false,
						on_click = remove,
					}
					else nil,
			}
		end),
	}
	-- Any song that waits can go before or after any other.
	if waits then
		drag.target(row, "queue", id, function(song)
			return song.queued ~= nil
		end, after, function(song, before)
			B.send("queue_move", { id = song.queued, before = before })
		end)
		table.insert(row, drag.line("queue", id))
	end
	return ui.row(row)
end)

function M.waiting(_first: B.Queued, _index: any, live: Live): Node
	return Line { live = live, kind = "waits" }
end

local function current(_first: B.Queued, _index: any, live: Live): Node
	return Line { live = live, kind = "plays" }
end

local function heard(_first: B.Queued, _index: any, live: Live): Node
	return Line { live = live, kind = "heard" }
end

function M.key(item: B.Queued): string
	return item.id
end

local function section(title: () -> string, items: any, row: any, beside: Node?): Node
	return ui.show(function()
		return #items:get() > 0
	end, function()
		return ui.column {
			w_full = true,
			pb = 18,
			ui.row {
				w_full = true,
				h = 30,
				pl = 8,
				pr = 2,
				items = "center",
				ui.text { title, literal = true, heading = 3, grow = 1, basis = 0, truncate = true, align = "left", text_size = "$type.14", weight = 650 },
				beside,
			},
			ui.each(items, row, { w_full = true, role = "list", key = M.key }),
		}
	end)
end

local function nothing(title: string, text: string): Node
	return ui.column {
		w_full = true,
		pt = 36,
		px = 16,
		gap = 4,
		items = "center",
		ui.text { title, text_size = "$type.14", weight = 650 },
		ui.text { text, text_size = "$type.12", color = "$text.secondary", align = "center", wrap = "balance" },
	}
end

function M.view(): Node
	local view: any = ui.ref()
	local offset = ui.use_state(0)
	drag.scrolls("queue", view, offset, 0)
	return ui.scroll {
		id = "queue",
		ref = view,
		offset = offset,
		grow = 1,
		basis = 0,
		w_full = true,
		scrollbar = scrollbar(),
		ui.column {
			w_full = true,
			px = 8,
			pt = 4,
			section(function()
				return "Now playing"
			end, plays, current, keeps.save_queue()),
			section(function()
				return "Next in queue"
			end, mine, M.waiting, quiet {
				id = "clear-queue",
				words = "Clear queue",
				label = "Clear the queue",
				act = clear_queue.ask,
			}),
			section(function()
				local context = now.context:get()
				local name = if context then library.name(context) else nil
				return if name then `Next from: {name}` else "Next up"
			end, rest, M.waiting),
			ui.show(function()
				return #B.queue:get() == 0
			end, function()
				return nothing("Add to your queue", "Right click a song and choose Add to queue to see it here.")
			end),
		},
	}
end

-- What was heard ----------------------------------------------------------

local function waits_for_heard(): Node
	local out: any = { id = "heard-loading", role = "status", label = "Loading", w_full = true, opacity = skeleton.breath() }
	for _ = 1, 8 do
		table.insert(out, ui.row {
			w_full = true,
			h = TALL,
			px = 8,
			gap = 12,
			items = "center",
			skeleton.bar { w = COVER, h = COVER, rounded = 5 },
			ui.column { gap = 8, skeleton.bar { w = 140, h = 10 }, skeleton.bar { w = 90, h = 9 } },
		})
	end
	return ui.column(out)
end

local function lately(): Node
	local items = ui.computed(function(): { B.Queued }
		return B.heard:get() or {}
	end)
	-- Another song, another row at the top.
	ui.effect(function()
		local p = B.player:get()
		local _ = if p then p.uri else nil
		B.send("home_shown")
	end)
	return ui.scroll {
		id = "heard",
		grow = 1,
		basis = 0,
		w_full = true,
		scrollbar = scrollbar(),
		ui.column {
			w_full = true,
			px = 8,
			pt = 4,
			pb = PAD,
			ui.switch(function()
				return if B.heard:get() == nil then "waits" elseif #items:get() == 0 then "none" else "songs"
			end, {
				waits = waits_for_heard,
				none = function()
					return nothing("Nothing played lately", "Songs you play show here.")
				end,
				songs = function()
					return ui.each(items, heard, { w_full = true, role = "list", key = M.key })
				end,
			}),
		},
	}
end

-- The two tabs ---------------------------------------------------------------

type Tab = "queue" | "heard"
local tab = ui.state("queue-tab", "queue" :: Tab)

local function choice(id: Tab, words: string): Node
	local function on(): boolean
		return tab:get() == id
	end
	return ui.column {
		id = `{id}-tab`,
		relative = true,
		role = "tab",
		label = words,
		selected = on,
		focusable = true,
		focus_on_press = false,
		h = 32,
		px = 4,
		shrink = 0,
		justify = "center",
		rounded = 4,
		color = function()
			return if on() then "$text.primary" else "$text.secondary"
		end,
		hover = { color = "$text.primary" },
		on_click = function()
			tab:set(id)
		end,
		on_key = function(e)
			if e.key == "Enter" or e.key == " " then
				tab:set(id)
				return true
			elseif e.key == "ArrowLeft" or e.key == "ArrowRight" then
				tab:set(if e.key == "ArrowLeft" then "queue" else "heard")
				return true
			end
			return nil
		end,
		ui.text { words, text_size = "$type.13", weight = 650 },
		ui.show(on, function()
			return ui.div { absolute = true, left = 4, right = 4, bottom = 0, h = 2, rounded = 1, bg = "$accent" }
		end),
	}
end

function M.head(close: Node): Node
	return ui.row {
		w_full = true,
		h = 52,
		shrink = 0,
		pl = 12,
		pr = 10,
		gap = 10,
		items = "center",
		ui.row {
			role = "tablist",
			label = "Queue",
			grow = 1,
			basis = 0,
			min_w = 0,
			gap = 10,
			choice("queue", "Queue"),
			choice("heard", "Recently played"),
		},
		close,
	}
end

function M.pane(): Node
	return ui.presence(tab, function(what)
		return ui.column { w_full = true, h_full = true, if what == "heard" then lately() else M.view() }
	end, { grow = 1, basis = 0, min_h = 0, w_full = true, enter = motion.fade_in(motion.BASE), exit = motion.fade(0, motion.FAST) })
end

return M
