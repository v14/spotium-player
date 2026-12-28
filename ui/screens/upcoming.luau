-- An album that is not out yet: a sheet over the page, with the day it comes
-- and a button that keeps it for then.

local B = require("../bridge")
local Button = require("../ds/button")
local Cover = require("../ds/cover")
local Icon = require("../ds/icon")
local Menu = require("../ds/menu")
local Note = require("../ds/note")
local TextLink = require("../ds/text_link")
local format = require("../format")
local nav = require("./nav")
local scrollbar = require("../ds/scrollbar")
local skeleton = require("../ds/skeleton")
local when = require("./when")

local M = {}

local COVER, SONG, MOST = 148, 44, 6
-- What stands over and under the songs.
local AROUND = COVER + 40 + 78

local function close()
	-- Gone already when the album came out and its page opened instead.
	if B.upcoming:peek() ~= nil then
		B.send("upcoming_close")
	end
end

-- "Out 12 Mar · 11 songs", and "Out tomorrow".
local function about(album: B.Upcoming): string
	local out = {}
	if album.release then
		local day = when.day(album.release * 1000)
		table.insert(out, `Out {if day:find("^%d") then day else day:lower()}`)
	end
	if #album.songs > 0 then
		table.insert(out, format.songs(#album.songs))
	end
	return table.concat(out, " · ")
end

local function save(read: () -> B.Upcoming): Node
	local function on(): boolean
		return read().saved == true
	end
	local function words(): string
		return if on() then "Pre-saved" else "Pre-save"
	end
	local function press()
		local album = read()
		B.send("pre_save", { uri = album.uri, on = not on() })
	end
	return ui.row {
		id = "pre-save",
		role = "button",
		label = words,
		pressed = on,
		focusable = true,
		focus_on_press = false,
		h = 36,
		px = 18,
		gap = 8,
		shrink = 0,
		items = "center",
		justify = "center",
		rounded = 18,
		bg = function()
			return if on() then "$app.quiet" else "$app.primary"
		end,
		color = function()
			return if on() then "$text.primary" else "$app.primary.text"
		end,
		active = { scale = 0.97 },
		on_click = press,
		on_key = function(e)
			if e.key == "Enter" or e.key == " " then
				press()
				return true
			end
			return nil
		end,
		ui.show(on, function()
			return Icon { "check", size = 16, color = "$accent" }
		end),
		ui.text { words, text_size = "$type.13", weight = 600 },
	}
end

local function line(): Node
	return ui.div { w_full = true, h = 1, bg = "$border.subtle" }
end

local function head(read: () -> B.Upcoming): Node
	return ui.row {
		w_full = true,
		p = 20,
		gap = 18,
		items = "center",
		Cover {
			id = "upcoming-cover",
			src = function()
				return read().image
			end,
			size = COVER,
			rounded = 10,
			icon = "disc",
			shadow = "$shadow.md",
		},
		ui.show(function()
			return read().loading
		end, function()
			return ui.column {
				id = "upcoming-loading",
				role = "status",
				label = "Loading",
				grow = 1,
				basis = 0,
				gap = 12,
				opacity = skeleton.breath(),
				skeleton.bar { w = 84, h = 10 },
				skeleton.bar { w = 200, h = 22, rounded = 6 },
				skeleton.bar { w = 120, h = 10 },
				skeleton.bar { w = 150, h = 10 },
			}
		end, function()
			return ui.column {
				grow = 1,
				basis = 0,
				min_w = 0,
				gap = 5,
				ui.text { "Coming soon", text_size = "$type.12.5", weight = 500, color = "$text.secondary" },
				ui.text {
					function()
						return read().name or ""
					end,
					id = "upcoming-name",
					literal = true,
					heading = 2,
					w_full = true,
					lines = 3,
					truncate = true,
					align = "left",
					text_size = "$type.22",
					line_height = "$line.27",
					weight = 700,
					letter_spacing = -0.3,
				},
				TextLink {
					id = "upcoming-artist",
					read = function()
						return read().artists or ""
					end,
					size = 13.5,
					weight = 600,
					color = "$text.primary",
					go = function()
						local uri = read().artist_uri
						return if uri
							then function()
								close()
								nav.open(uri)
							end
							else nil
					end,
				},
				ui.text {
					function()
						return about(read())
					end,
					id = "upcoming-about",
					literal = true,
					w_full = true,
					truncate = true,
					align = "left",
					text_size = "$type.13",
					color = "$text.secondary",
				},
			}
		end),
	}
end

local function song(album: B.Upcoming, at: number): Node
	local one = album.songs[at]
	local by = if one.artists and one.artists ~= "" and one.artists ~= album.artists then one.artists else nil
	return ui.row {
		role = "listitem",
		w_full = true,
		h = SONG,
		px = 20,
		gap = 14,
		items = "center",
		ui.text { tostring(at), w = 20, shrink = 0, align = "center", text_size = "$type.13", color = "$text.tertiary" },
		ui.column {
			grow = 1,
			basis = 0,
			min_w = 0,
			gap = 1,
			ui.text {
				one.name or "Name not known yet",
				literal = true,
				w_full = true,
				truncate = true,
				align = "left",
				text_size = "$type.13.5",
				weight = if one.name then 500 else nil,
				color = if one.name then "$text.primary" else "$text.tertiary",
			},
			if by
				then ui.text { by, literal = true, w_full = true, truncate = true, align = "left", text_size = "$type.12", color = "$text.secondary" }
				else nil,
		},
	}
end

-- The songs, once one of them has a name.
local function songs(read: () -> B.Upcoming): Node
	return ui.show(function()
		for _, one in read().songs do
			if one.name then
				return true
			end
		end
		return false
	end, function()
		local album = read()
		local list: any = { role = "list", label = "Songs", w_full = true, py = 6 }
		for at in album.songs do
			table.insert(list, song(album, at))
		end
		return ui.scroll {
			id = "upcoming-songs",
			w_full = true,
			h = function()
				return Menu.room(math.min(#album.songs, MOST + 0.5) * SONG + 12, AROUND)
			end,
			scrollbar = scrollbar(8),
			overscroll = "contain",
			ui.column(list),
		}
	end)
end

local function sheet(): Node
	-- It keeps what it showed while it leaves.
	local last = B.upcoming:peek() :: B.Upcoming
	local function read(): B.Upcoming
		last = B.upcoming:get() or last
		return last
	end
	return ui.column {
		id = "upcoming",
		w_full = true,
		ui.show(function()
			return read().problem ~= nil
		end, function()
			return Note {
				id = "upcoming-problem",
				icon = "warning",
				title = "This album did not load",
				text = function()
					return read().problem or ""
				end,
				button = {
					id = "upcoming-retry",
					label = "Try again",
					on_click = function()
						B.send("open", { uri = read().uri })
					end,
				},
			}
		end, function()
			return ui.column { w_full = true, head(read), line(), songs(read) }
		end),
		line(),
		ui.row {
			w_full = true,
			px = 20,
			py = 14,
			gap = 8,
			justify = "end",
			Button { id = "upcoming-close", label = "Close", on_click = close },
			ui.show(function()
				local album = read()
				return album.saved ~= nil and album.problem == nil
			end, function()
				return save(read)
			end),
		},
	}
end

function M.view(): Node
	return ui.modal {
		open = function()
			return B.upcoming:get() ~= nil
		end,
		on_close = close,
		label = "Album to come",
		w = 480,
		p = 0,
		rounded = 16,
		bg = "$app.menu",
		border = 1,
		border_color = "$border",
		shadow = "$shadow.lg",
		overflow = "hidden",
		build = function()
			-- One link may follow another.
			return ui.presence(function()
				local album = B.upcoming:get()
				return if album then album.uri else nil
			end, sheet, { w_full = true })
		end,
	} :: any
end

return M
