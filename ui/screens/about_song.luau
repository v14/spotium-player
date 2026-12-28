-- What Now Playing says about the song: a few words on its artist and who
-- made it, as docs/bridge/pages.md has it. The app reads that while the
-- panel is open, and each card leads to the page that has all of it.

local B = require("../bridge")
local TextLink = require("../ds/text_link")
local nav = require("./nav")
local quiet = require("./quiet")
local shown = require("./shown")
local skeleton = require("../ds/skeleton")

local M = {}

local PICTURE = 184
-- As many people as one takes in at a glance.
local MOST = 4

local function is_song(): boolean
	local p = B.player:get()
	return p ~= nil and p.uri:find("^spotify:track:[^:]+$") ~= nil
end

-- What is known of this song, not of the one before.
local function known(): B.About?
	local about, p = B.about:get(), B.player:get()
	return if about and p and about.uri == p.uri then about else nil
end

type Artist = { uri: string, name: string?, image: string?, text: string?, listeners: string? }

local function artist(): Artist?
	local about = known()
	return if about then about.artist else nil
end

type Person = { name: string, line: string, uri: string? }

-- Everybody once, with all they did.
local function people(): { Person }
	local about = known()
	local out: { Person } = {}
	local at: { [string]: Person } = {}
	for _, group in if about then about.credits else {} do
		for _, one in group.people do
			local key, did = one.uri or one.name, one.roles or group.title or ""
			local had = at[key]
			if not had then
				had = { name = one.name, line = did, uri = one.uri }
				at[key] = had
				table.insert(out, had)
			elseif did ~= "" and not had.line:find(did, 1, true) then
				had.line = if had.line == "" then did else `{had.line}, {did}`
			end
		end
	end
	return out
end

-- A part shows once it is there, its bones while it is on its way, and
-- nothing when it could not be read.
local function state(has: () -> boolean): () -> string
	return function()
		if not is_song() or B.about:get() == nil then
			return "none"
		elseif has() then
			return "card"
		end
		local about = known()
		return if about == nil or about.loading then "bones" else "none"
	end
end

local function none(): Node
	return ui.div {}
end

local function box(props: any): Node
	props.w_full = true
	props.mt = 16
	props.rounded = 10
	props.bg = "$app.field"
	props.overflow = "hidden"
	return ui.column(props)
end

local TITLE = "About the artist"

local function artist_bones(): Node
	return box {
		opacity = skeleton.breath(),
		ui.div { w_full = true, h = PICTURE, bg = "$app.well" },
		ui.column {
			w_full = true,
			p = 14,
			gap = 14,
			skeleton.bar { w = 120, h = 12 },
			skeleton.bar { w = 160, h = 8 },
			skeleton.bar { w = "94%", h = 8 },
			skeleton.bar { w = "88%", h = 8 },
			skeleton.bar { w = "72%", h = 8 },
		},
	}
end

local function artist_card(): Node
	local function read(): Artist
		return artist() or { uri = "" }
	end
	local failed = ui.use_state(nil :: string?)
	local function image(): string?
		local src = read().image
		return if src ~= failed:get() then src else nil
	end
	local function go()
		local one = artist()
		if one then
			nav.open(`{one.uri}:about`)
		end
	end
	return box {
		id = "about-artist",
		role = "link",
		label = function()
			return `{TITLE}, {read().name or ""}`
		end,
		focusable = true,
		focus_on_press = false,
		hover = { bg = "$app.field.hover" },
		on_click = go,
		on_key = function(e: any): boolean?
			if e.key == "Enter" then
				go()
				return true
			end
			return nil
		end,
		ui.show(function()
			return image() ~= nil
		end, function()
			return ui.overlay {
				w_full = true,
				h = PICTURE,
				ui.image {
					src = function()
						return image() or ""
					end,
					aria_hidden = true,
					w_full = true,
					h_full = true,
					fit = "cover",
					on_error = function()
						failed:set(read().image)
					end,
				},
				-- Keeps the words readable over any picture.
				ui.column {
					w_full = true,
					h_full = true,
					p = 14,
					gradient = { angle = 180, stops = { { 0, "#00000099" }, { 0.5, "#00000000" } } },
					color = "#ffffff",
					ui.text { TITLE, heading = 3, text_size = "$type.13", weight = 600 },
				},
			}
		end, function()
			return ui.text { TITLE, heading = 3, px = 14, pt = 14, text_size = "$type.13", weight = 600 }
		end),
		ui.column {
			w_full = true,
			p = 14,
			gap = 4,
			ui.text {
				function()
					return read().name or ""
				end,
				id = "about-name",
				literal = true,
				w_full = true,
				truncate = true,
				align = "left",
				text_size = "$type.15",
				weight = 700,
			},
			ui.show(function()
				return read().listeners ~= nil
			end, function()
				return ui.text {
					function()
						return `{read().listeners or ""} monthly listeners`
					end,
					id = "about-listeners",
					text_size = "$type.12.5",
					color = "$text.secondary",
				}
			end),
			ui.show(function()
				return (read().text or "") ~= ""
			end, function()
				return ui.text {
					function()
						return read().text or ""
					end,
					id = "about-text",
					literal = true,
					w_full = true,
					pt = 4,
					lines = 3,
					truncate = true,
					align = "left",
					text_size = "$type.12.5",
					line_height = "$line.18",
					color = "$text.secondary",
				}
			end),
		},
	}
end

local function credits_bones(): Node
	local out: any = { p = 14, gap = 22, opacity = skeleton.breath(), skeleton.bar { w = 56, h = 11 } }
	for i = 1, 3 do
		table.insert(out, ui.column {
			w_full = true,
			gap = 8,
			skeleton.bar { w = 96 + i * 14, h = 9 },
			skeleton.bar { w = 160 - i * 16, h = 8 },
		})
	end
	return box(out)
end

local function person(one: Person): Node
	return ui.column {
		role = "listitem",
		w_full = true,
		min_w = 0,
		py = 6,
		gap = 2,
		items = "start",
		TextLink {
			read = function()
				return one.name
			end,
			go = function()
				local uri = one.uri
				return if uri
					then function()
						nav.open(uri)
					end
					else nil
			end,
			size = 13.5,
			weight = 500,
			color = "$text.primary",
		},
		if one.line ~= ""
			then ui.text {
				one.line,
				literal = true,
				w_full = true,
				truncate = true,
				align = "left",
				text_size = "$type.12",
				color = "$text.secondary",
			}
			else nil,
	}
end

local function credits_card(): Node
	local first = ui.computed(function(): { Person }
		local all = people()
		return table.move(all, 1, math.min(#all, MOST), 1, {})
	end)
	return box {
		id = "credits",
		px = 14,
		pt = 6,
		pb = 8,
		ui.row {
			w_full = true,
			h = 34,
			mr = -8,
			items = "center",
			ui.text { "Credits", heading = 3, grow = 1, basis = 0, truncate = true, align = "left", text_size = "$type.13", weight = 600 },
			quiet {
				id = "see-credits",
				words = "Show all",
				label = "Show all credits",
				link = true,
				act = function()
					local p = B.player:peek()
					if p then
						nav.open(`{p.uri}:credits`)
					end
				end,
			},
		},
		ui.each(first, person, {
			w_full = true,
			role = "list",
			key = function(one: Person)
				return `{one.uri or one.name} {one.line}`
			end,
		}),
	}
end

M.view = ui.component(function(): Node
	ui.on_cleanup(shown("now_shown"))
	return ui.column {
		w_full = true,
		ui.switch(state(function()
			return artist() ~= nil
		end), { none = none, bones = artist_bones, card = artist_card }),
		ui.switch(state(function()
			return #people() > 0
		end), { none = none, bones = credits_bones, card = credits_card }),
	}
end)

return M
