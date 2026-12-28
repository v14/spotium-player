-- A Jam: friends in one room and one queue. The pane over the player starts
-- one or joins one, then shows who is there and what they may do.

local B = require("../bridge")
local Button = require("../ds/button")
local Cover = require("../ds/cover")
local IconButton = require("../ds/icon_button")
local Menu = require("../ds/menu")
local Option = require("./option")
local account = require("./account")
local pane = require("../ds/pane")
local scrollbar = require("../ds/scrollbar")
local sheet = require("./sheet")

local M = {}

local WIDTH = 320
-- The player under it and the row along its foot, which stay clear of it.
local UNDER = 88 + 60

local open = ui.state("jam-open", false)
local ending = ui.state("jam-ending", false)

function M.can(): boolean
	return account.can("jam")
end

function M.start()
	open:set(true)
	if B.jam:peek() == nil then
		B.send("jam_start")
	end
end

-- Shows the Jam's pane, whether one is on or not.
function M.open()
	open:set(true)
end

function M.join(link: string)
	open:set(true)
	B.send("jam_join", { link = link })
end

local function read(): B.Jam?
	return B.jam:get()
end

local function host(): boolean
	local jam = read()
	return jam ~= nil and jam.host
end

local function pending(): boolean
	local jam = read()
	return jam ~= nil and jam.pending
end

-- The host's first name for the title is theirs to give: it says whose it is.
local function title(): string
	local jam = read()
	if not jam or jam.host then
		return "Your Jam"
	end
	for _, one in jam.people do
		if one.host then
			return `{one.name}’s Jam`
		end
	end
	return "A Jam"
end

local function heading(text: string | () -> string): Node
	return ui.text { text :: any, heading = 2, literal = true, w_full = true, truncate = true, align = "left", text_size = "$type.14.5", weight = 650 }
end

local function small(text: string | () -> string): Node
	return ui.text { text :: any, literal = true, w_full = true, wrap = true, text_size = "$type.12.5", line_height = "$line.18", color = "$text.secondary" }
end

-- In none: start one, or join one with its link.
local Before = ui.component(function(): Node
	local text = ui.use_state("")
	local function link(): string?
		local now = sheet.trim(text:get())
		return if now:find("^https://open%.spotify%.com/socialsession/") then now else nil
	end
	local function join()
		local now = link()
		if now then
			B.send("jam_join", { link = now })
		end
	end
	return ui.column {
		w_full = true,
		gap = 12,
		heading("Jam"),
		small("Listen together. Friends join with a link and add songs to one queue."),
		ui.row { w_full = true, Button { id = "jam-start", label = "Start a Jam", tone = "primary", on_click = M.start } },
		ui.div { w_full = true, h = 1, my = 2, bg = "$border" },
		ui.text { "Join a friend’s", text_size = "$type.12", weight = 600, color = "$text.secondary" },
		ui.row {
			w_full = true,
			gap = 8,
			items = "center",
			ui.input {
				id = "jam-link",
				label = "Link to a Jam",
				placeholder = "Paste its link",
				value = text,
				grow = 1,
				basis = 0,
				min_w = 0,
				h = 36,
				px = 12,
				rounded = 9,
				bg = "$app.field",
				border = 1,
				border_color = "$border",
				text_size = "$type.13",
				on_submit = join,
			},
			Button {
				id = "jam-join",
				label = "Join",
				disabled = function()
					return link() == nil
				end,
				on_click = join,
			},
		},
		small(function()
			local now = sheet.trim(text:get())
			if now:find("^https://spotify%.") then
				return "Open this short link in a browser first, then paste the address it leads to."
			end
			return "The music plays on the host's speaker."
		end),
	}
end)

-- The link to be scanned: black on white everywhere, with room around it, or
-- a phone does not read it.
local function code(qr: B.Qr): Node
	local size = qr.size + 8
	local path = {}
	for _, run in qr.runs do
		table.insert(path, `M{run.x + 4} {run.y + 4}h{run.w}v1h-{run.w}z`)
	end
	-- Whole points to a module keep its edges sharp.
	local px = size * math.max(2, 156 // size)
	return ui.div {
		id = "jam-code",
		role = "img",
		label = "A code to scan and join",
		w = px,
		h = px,
		shrink = 0,
		rounded = 10,
		overflow = "hidden",
		bg = "#ffffff",
		ui.svg {
			src = `code:<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}" shape-rendering="crispEdges" fill="currentColor"><path d="{table.concat(path)}"/></svg>`,
			w = px,
			h = px,
			tint = "#000000",
			aria_hidden = true,
		},
	}
end

local function person(id: string): Node
	local function find(jam: B.Jam?): B.Guest?
		for _, one in if jam then jam.people else {} do
			if one.id == id then
				return one
			end
		end
		return nil
	end
	local first = find(B.jam:peek()) :: B.Guest
	return ui.row {
		role = "listitem",
		label = first.name,
		w_full = true,
		h = 44,
		gap = 10,
		items = "center",
		Cover {
			src = function()
				local one = find(read()) or first
				return one.image
			end,
			size = 32,
			rounded = 16,
			icon = "person",
		},
		ui.column {
			grow = 1,
			basis = 0,
			min_w = 0,
			ui.text {
				if first.me then `{first.name} (you)` else first.name,
				literal = true,
				w_full = true,
				truncate = true,
				align = "left",
				text_size = "$type.13",
				weight = 500,
			},
			if first.host then ui.text { "Host", text_size = 11.5, color = "$text.secondary" } else nil,
		},
		if first.me or first.host
			then nil
			else ui.show(function()
				local jam = read()
				return jam ~= nil and jam.can_remove
			end, function()
				return IconButton {
					id = `jam-remove-{id}`,
					icon = "close",
					label = `Remove {first.name} from the Jam`,
					size = 28,
					glyph = 14,
					on_click = function()
						B.send("jam_remove", { id = id })
					end,
				}
			end),
	}
end

local function Inside(): Node
	local ids = ui.computed(function(): { string }
		local jam, out = read(), {}
		for i, one in if jam then jam.people else {} do
			out[i] = one.id
		end
		return out
	end)
	local qr = ui.computed(function(): B.Qr?
		local jam = read()
		return if jam then jam.qr else nil
	end)
	return ui.column {
		w_full = true,
		gap = 12,
		ui.column {
			w_full = true,
			gap = 2,
			heading(title),
			small(function()
				local jam = read()
				if not jam then
					return ""
				elseif not jam.host then
					return "The music plays on the host's speaker."
				elseif jam.here then
					return "Playing on this computer"
				end
				return if jam.device then `Playing on {jam.device}` else "Friends can join now."
			end),
		},
		ui.show(function()
			local jam = read()
			return jam ~= nil and jam.link ~= nil
		end, function()
			return ui.row {
				w_full = true,
				gap = 14,
				items = "center",
				ui.show(function()
					return qr:get() ~= nil
				end, function()
					return code(qr:peek() :: B.Qr)
				end),
				ui.column {
					grow = 1,
					basis = 0,
					min_w = 0,
					gap = 10,
					items = "start",
					small("Scan the code, or send the link."),
					Button {
						id = "jam-copy",
						label = "Copy link",
						on_click = function()
							B.send("jam_copy")
						end,
					},
				},
			}
		end),
		ui.column {
			role = "list",
			label = "In this Jam",
			w_full = true,
			ui.each(ids, person, { w_full = true, key = function(id: string)
				return id
			end }),
		},
		ui.show(function()
			local jam = read()
			return jam ~= nil and jam.host and (jam.queue_only ~= nil or jam.guest_volume ~= nil)
		end, function()
			return ui.column {
				relative = true,
				w_full = true,
				gap = 4,
				pt = 8,
				ui.div { absolute = true, top = 0, left = 0, right = 0, h = 1, bg = "$border" },
				ui.show(function()
					local jam = read()
					return jam ~= nil and jam.queue_only ~= nil
				end, function()
					return Option {
						id = "jam-queue-only",
						label = "Guests only add songs",
						text = "They can't pause or skip.",
						on = function()
							local jam = read()
							return jam ~= nil and jam.queue_only == true
						end,
						act = function(on)
							B.send("jam_queue_only", { on = on })
						end,
					}
				end),
				ui.show(function()
					local jam = read()
					return jam ~= nil and jam.guest_volume ~= nil
				end, function()
					return Option {
						id = "jam-guest-volume",
						label = "Guests change the volume",
						on = function()
							local jam = read()
							return jam ~= nil and jam.guest_volume == true
						end,
						act = function(on)
							B.send("jam_guest_volume", { on = on })
						end,
					}
				end),
			}
		end),
	}
end

local function state(): string
	local jam = read()
	if jam == nil then
		return "none"
	end
	return if jam.pending and #jam.people == 0 then "coming" else "in"
end

-- Under what scrolls: leaving is always in sight.
local function Foot(): Node
	return ui.row {
		relative = true,
		w_full = true,
		shrink = 0,
		px = 16,
		py = 12,
		justify = "end",
		ui.div { absolute = true, top = 0, left = 0, right = 0, h = 1, bg = "$border" },
		ui.show(pending, function()
			return sheet.busy("One moment")
		end, function()
			return Button {
				id = "jam-leave",
				label = if host() then "End Jam" else "Leave",
				tone = "danger",
				on_click = function()
					ending:set(true)
				end,
			}
		end),
	}
end

-- In the player bar, while a Jam can be had.
M.button = ui.component(function(): Node
	local there = ui.computed(function(): boolean
		return read() ~= nil or M.can()
	end)
	ui.effect(function()
		if not there:get() then
			open:set(false)
		end
	end)
	return ui.show(there, function()
		return ui.popover(pane.look {
			open = open,
			label = "Jam",
			placement = { side = "top", align = "end", offset = 14 },
			w = WIDTH,
			anchor = IconButton {
				id = "open-jam",
				icon = "jam",
				label = function()
					local jam = read()
					return if jam and #jam.people > 0 then `Jam, {#jam.people} here` else "Jam"
				end,
				size = 32,
				glyph = 18,
				color = function()
					return if read() then "$accent" else "$text.secondary"
				end,
				on_click = function()
					open:set(not open:peek())
				end,
			},
			build = function()
				return ui.div {
					id = "jam",
					w_full = true,
					ui.scroll {
						w_full = true,
						max_h = function()
							return Menu.room(460, UNDER)
						end,
						p = 16,
						scrollbar = scrollbar(),
						overscroll = "contain",
						ui.switch(state, {
							none = function()
								return Before {}
							end,
							coming = function()
								return sheet.busy(if host() then "Starting the Jam" else "Joining the Jam")
							end,
							["in"] = Inside,
						}),
					},
					ui.show(function()
						return state() == "in"
					end, Foot),
				}
			end,
		})
	end)
end)

function M.view(): Node
	local function close()
		ending:set(false)
	end
	return sheet.view {
		open = function()
			return ending:get() and read() ~= nil
		end,
		on_close = close,
		label = "Leave the Jam",
		build = function()
			local own = host()
			return ui.column {
				w_full = true,
				gap = 12,
				sheet.title(if own then "End this Jam?" else "Leave this Jam?"),
				sheet.words(
					if own then "It ends for everybody in it. The music goes on for you." else "You can join again with the link while it goes on."
				),
				sheet.buttons(close, Button {
					id = "jam-end",
					label = if own then "End Jam" else "Leave",
					tone = "danger",
					on_click = function()
						close()
						B.send("jam_leave")
					end,
				}),
			}
		end,
	}
end

return M
