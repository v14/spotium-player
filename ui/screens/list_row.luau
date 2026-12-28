-- A card as a line: what a list is made of. A concert leads with its date, a
-- chapter with its time.

local B = require("../bridge")
local Cover = require("../ds/cover")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local format = require("../format")
local menus = require("./menus")
local now = require("./now")
local open = require("./open")
local press = require("./press")
local progress = require("./progress")
local skeleton = require("../ds/skeleton")
local when = require("./when")

local M = {}

M.TALL = 64
local ART = 48

local ICONS: { [string]: string } = {
	artist = "person",
	person = "person",
	credit = "person",
	show = "podcast",
	episode = "podcast",
	album = "disc",
	venue = "map-pin",
	concert = "calendar",
	link = "out",
}

-- The month over the day, as a leaf of a calendar.
local function date(read: () -> B.Card): Node
	local function of(which: number): string
		local month, day = when.date(read().detail, read().at)
		return (if which == 1 then month else day) or ""
	end
	return ui.column {
		w = ART,
		h = ART,
		shrink = 0,
		items = "center",
		justify = "center",
		rounded = 8,
		bg = "$app.quiet",
		ui.text {
			function()
				return of(1)
			end,
			literal = true,
			text_size = "$type.11",
			line_height = "$line.14",
			weight = 600,
			color = "$text.secondary",
		},
		ui.text {
			function()
				return of(2)
			end,
			literal = true,
			text_size = "$type.18",
			line_height = "$line.22",
			weight = 700,
		},
	}
end

local function lead(first: B.Card, read: () -> B.Card, over: State<boolean>, art: any): Node?
	if first.kind == "chapter" then
		return ui.row {
			w = 58,
			shrink = 0,
			ui.text { format.clock(first.seek_to or 0), literal = true, text_size = "$type.13", weight = 600, color = "$accent" },
		}
	elseif first.kind == "concert" and when.date(first.detail, first.at) then
		return date(read)
	end
	return ui.overlay {
		w = ART,
		h = ART,
		shrink = 0,
		ui.div {
			ref = art,
			Cover {
				src = function()
					return read().image
				end,
				size = ART,
				rounded = if first.round or first.kind == "credit" then ART / 2 else 6,
				icon = ICONS[first.kind],
				own = first.kind,
			},
		},
		if first.kind == "episode" or first.kind == "song"
			then ui.show(function()
				return over:get() or (now.playing:get() and now.is(read().uri))
			end, function()
				local function going(): boolean
					return now.playing:get() and now.is(read().uri)
				end
				return ui.div {
					absolute = true,
					left = (ART - 32) / 2,
					top = (ART - 32) / 2,
					IconButton {
						icon = function()
							return if going() then "pause" else "play"
						end,
						label = function()
							return if going() then `Pause {read().title}` else `Play {read().title}`
						end,
						tone = "primary",
						size = 32,
						glyph = 15,
						focusable = false,
						on_click = function()
							open.play(read().uri, first.kind)
						end,
					},
				}
			end)
			else nil,
	}
end

-- What stands at the end of the line.
local function tail(card: B.Card): string?
	if card.kind == "concert" then
		return card.detail or (if card.at then when.day(card.at) else nil)
	elseif card.kind == "episode" then
		return if card.at then when.day(card.at) else nil
	elseif card.kind == "chapter" then
		return nil
	end
	return card.detail or (if card.at then when.day(card.at) else nil)
end

local function under(card: B.Card): string
	if card.kind == "episode" then
		local done = progress.done(card)
		local left = if done or (card.progress_ms or 0) > 0 then when.left(card.duration_ms, card.progress_ms, done) else nil
		-- How long it is may be in its own words already.
		if left then
			return if card.subtitle and card.subtitle ~= "" then `{left} · {card.subtitle}` else left
		end
	end
	return card.subtitle or ""
end

-- `forget` takes the line out of its list.
function M.view(first: B.Card, live: State<any>, forget: (() -> ())?): Node
	local over = ui.use_state(false)
	local art = ui.ref()
	local leads = open.opens(first)
	local function read(): B.Card
		return live:get()
	end
	local function go()
		open.card(live:peek(), art:peek())
	end
	local has_menu = first.kind ~= "credit" and first.kind ~= "chapter" and leads
	return ui.row {
		role = if leads then "button" else "listitem",
		label = function()
			local it = read()
			local out = it.title
			for _, more in { it.subtitle or "", tail(it) or "" } do
				if more ~= "" then
					out ..= `, {more}`
				end
			end
			return if it.fresh then `New, {out}` else out
		end,
		focusable = leads,
		focus_on_press = false,
		w_full = true,
		h = M.TALL,
		px = 8,
		gap = 14,
		items = "center",
		rounded = 8,
		hover = if leads then { bg = "$hover" } else nil,
		active = if leads then { bg = "$pressed" } else nil,
		on_hover = function(inside)
			over:set(inside)
		end,
		on_click = if leads then go else nil,
		on_key = if leads then press(go) else nil,
		context_menu_style = if has_menu then menus.style else nil,
		context_menu = if has_menu
			then function()
				return menus.card(live:peek())
			end
			else nil,
		lead(first, read, over, art),
		ui.column {
			grow = 1,
			basis = 0,
			min_w = 0,
			gap = 2,
			ui.row {
				w_full = true,
				gap = 8,
				items = "center",
				ui.show(function()
					return read().fresh == true
				end, function()
					return ui.div { w = 7, h = 7, shrink = 0, rounded = 3.5, bg = "$accent", aria_hidden = true }
				end),
				ui.text {
					function()
						return read().title
					end,
					literal = true,
					min_w = 0,
					shrink = 1,
					truncate = true,
					align = "left",
					text_size = "$type.14",
					line_height = "$line.19",
					weight = 500,
					color = function()
						return if leads and read().uri ~= "" and now.is(read().uri) then "$accent" else "$text.primary"
					end,
				},
			},
			ui.show(function()
				return under(read()) ~= "" or (read().progress_ms or 0) > 0
			end, function()
				return ui.row {
					w_full = true,
					gap = 10,
					items = "center",
					progress.view(read, 56),
					ui.text {
						function()
							return under(read())
						end,
						literal = true,
						min_w = 0,
						grow = 1,
						basis = 0,
						truncate = true,
						align = "left",
						text_size = "$type.12.5",
						line_height = "$line.17",
						color = "$text.secondary",
					},
				}
			end),
		},
		if tail(first)
			then ui.text {
				function()
					return tail(read()) or ""
				end,
				literal = true,
				shrink = 0,
				max_w = 240,
				truncate = true,
				text_size = "$type.12.5",
				color = "$text.secondary",
				queries = { { max_width = 520, style = { hidden = true } } },
			}
			else nil,
		if first.url and (first.uri == nil or first.uri == "") then Icon { "out", size = 16, color = "$text.tertiary" } else nil,
		if forget
			then IconButton {
				icon = "close",
				label = function()
					return `Remove {read().title}`
				end,
				tooltip = false,
				size = 28,
				glyph = 15,
				on_click = forget,
			}
			else nil,
	}
end

function M.bones(round: boolean?): Node
	return ui.row {
		w_full = true,
		h = M.TALL,
		px = 8,
		gap = 14,
		items = "center",
		opacity = skeleton.breath(),
		skeleton.bar { w = ART, h = ART, rounded = if round then ART / 2 else 6 },
		ui.column { gap = 9, skeleton.bar { w = 210, h = 10 }, skeleton.bar { w = 130, h = 8 } },
	}
end

return M
