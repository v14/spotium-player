-- The duplicate finder: what stands twice in the open playlist, and what
-- can't be played any more, each with a button that takes it out.

local B = require("../bridge")
local Button = require("../ds/button")
local Cover = require("../ds/cover")
local IconButton = require("../ds/icon_button")
local Menu = require("../ds/menu")
local Note = require("../ds/note")
local format = require("../format")
local scrollbar = require("../ds/scrollbar")

local M = {}

local shown = ui.state("check-open", false)

function M.open()
	shown:set(true)
	B.send("check_shown", { on = true })
end

local function close()
	if shown:peek() then
		shown:set(false)
		B.send("check_shown", { on = false })
	end
end

-- It is of the page one had open.
ui.effect(function()
	local at = B.nav:get()
	local check = B.check:peek()
	if at and check and at.uri ~= check.uri then
		close()
	end
end)

local TALL, HEAD = 52, 34

type Line = { id: string, title: string?, item: B.Row? }

local function lines(): { Line }
	local check = B.check:get()
	local out: { Line } = {}
	if not check then
		return out
	end
	local function group(id: string, title: string, rows: { B.Row })
		if #rows > 0 then
			table.insert(out, { id = id, title = `{title} · {format.count(#rows)}` })
			for _, item in rows do
				table.insert(out, { id = `{id}:{item.id}`, item = item })
			end
		end
	end
	group("twice", "In here more than once", check.twice)
	group("missing", "Can't be played any more", check.missing)
	return out
end

local function row(line: Line): Node
	local item = line.item
	if not item then
		return ui.div {
			w_full = true,
			h = HEAD,
			px = 20,
			pt = 10,
			ui.text { line.title or "", literal = true, heading = 3, align = "left", text_size = "$type.12.5", weight = 600, color = "$text.secondary" },
		}
	end
	return ui.row {
		role = "listitem",
		label = `{item.name or ""}, {item.artists or ""}`,
		w_full = true,
		h = TALL,
		pl = 20,
		pr = 14,
		gap = 12,
		items = "center",
		Cover {
			src = function()
				return item.image
			end,
			size = 38,
			rounded = 5,
		},
		ui.column {
			grow = 1,
			basis = 0,
			min_w = 0,
			gap = 1,
			ui.text { item.name or "", literal = true, w_full = true, truncate = true, align = "left", text_size = "$type.13.5", weight = 500 },
			ui.text {
				if item.album and item.album ~= "" then `{item.artists or ""} · {item.album}` else item.artists or "",
				literal = true,
				w_full = true,
				truncate = true,
				align = "left",
				text_size = "$type.12.5",
				color = "$text.secondary",
			},
		},
		IconButton {
			id = `check-remove-{item.id}`,
			icon = "trash",
			label = `Remove {item.name or "this song"} from the playlist`,
			tooltip = false,
			size = 32,
			glyph = 16,
			on_click = function()
				B.send("playlist_remove", { id = item.id })
			end,
		},
	}
end

local function body(): Node
	local all = ui.computed(lines)
	local function reading(): boolean
		local check = B.check:get()
		return check == nil or check.loading
	end
	return ui.column {
		id = "check",
		w_full = true,
		ui.column {
			w_full = true,
			px = 20,
			pt = 20,
			pb = 12,
			gap = 5,
			ui.text { "Find duplicates", heading = 2, text_size = "$type.18", weight = 700 },
			ui.text {
				function()
					local check = B.check:get()
					if reading() then
						return if check and check.total > 0
							then `Looked through {format.count(check.read)} of {format.songs(check.total)}`
							else "Looking through this playlist"
					end
					return if #all:get() == 0
						then "Every song is in here once, and all of them play."
						else "The first of each stays. Take out the ones you don't want."
				end,
				live = "polite",
				w_full = true,
				wrap = true,
				align = "left",
				text_size = "$type.13",
				line_height = "$line.19",
				color = "$text.secondary",
			},
			ui.div {
				mt = 6,
				w_full = true,
				h = 3,
				rounded = 2,
				bg = "$app.groove",
				overflow = "hidden",
				invisible = function()
					return not reading()
				end,
				ui.div {
					h_full = true,
					rounded = 2,
					bg = "$accent",
					w = function()
						local check = B.check:get()
						local part = if check and check.total > 0 then check.read / check.total else 0
						return `{math.clamp(part, 0.02, 1) * 100}%`
					end,
				},
			},
		},
		ui.div {
			w_full = true,
			h = function()
				return Menu.room(340, 175)
			end,
			ui.show(function()
				return #all:get() > 0
			end, function()
				return ui.list {
					role = "list",
					label = "Songs to take out",
					w_full = true,
					h_full = true,
					scrollbar = scrollbar(8),
					overscroll = "contain",
					data = all,
					key = "id",
					heights = function()
						local out: { number } = {}
						for i, line in all:get() do
							out[i] = if line.item then TALL else HEAD
						end
						return out
					end,
					row = row,
				} :: any
			end, function()
				return ui.show(function()
					return not reading()
				end, function()
					return Note { id = "check-clean", icon = "check-circle", title = "Nothing to clean up" }
				end)
			end),
		},
		ui.row {
			w_full = true,
			px = 20,
			py = 14,
			gap = 8,
			justify = "end",
			ui.show(function()
				local check = B.check:get()
				return check ~= nil and not check.loading and #check.twice > 0
			end, function()
				return Button {
					id = "check-remove-all",
					label = "Remove all copies",
					on_click = function()
						local check, ids = B.check:peek(), {}
						for i, item in if check then check.twice else {} do
							ids[i] = item.id
						end
						if #ids > 0 then
							B.send("playlist_remove", { ids = ids })
						end
					end,
				}
			end),
			Button { id = "check-done", label = "Done", tone = "primary", on_click = close },
		},
	}
end

function M.view(): Node
	return ui.modal {
		open = function()
			return shown:get()
		end,
		on_close = close,
		label = "Find duplicates",
		w = 520,
		p = 0,
		rounded = 16,
		bg = "$app.menu",
		border = 1,
		border_color = "$border",
		shadow = "$shadow.lg",
		overflow = "hidden",
		build = body,
	} :: any
end

return M
