-- What comes under a page's songs: more by the artist, albums like it, the
-- merch. It is asked for once the end of the page nears.

local B = require("../bridge")
local nav = require("./nav")
local press = require("./press")
local section = require("./section")
local shelf = require("./shelf")

local ENDS: { [string]: boolean } = { album = true, artist = true, show = true }

local PLACES = {
	{ id = "discography", label = "Discography" },
	{ id = "about", label = "About the artist" },
	{ id = "liked", label = "Songs you like" },
	{ id = "concerts", label = "Concerts" },
}

-- An artist's other pages.
local function pages(uri: string): Node
	local row: any = { id = "artist-pages", w_full = true, px = section.INSET, gap = 8, flex_wrap = true }
	for _, one in PLACES do
		local function go()
			nav.open(`{uri}:{one.id}`)
		end
		table.insert(row, ui.row {
			id = `artist-{one.id}`,
			role = "link",
			label = one.label,
			focusable = true,
			focus_on_press = false,
			h = 34,
			px = 15,
			shrink = 0,
			items = "center",
			rounded = 17,
			bg = "$app.quiet",
			hover = { bg = "$app.quiet.hover" },
			active = { bg = "$app.quiet.pressed" },
			on_click = go,
			on_key = press(go),
			ui.text { one.label, text_size = "$type.13", weight = 500 },
		})
	end
	return ui.row(row)
end

local End = ui.component(function(props: { read: () -> B.Page }): Node
	local read = props.read
	local uri, kind = read().uri, read().kind
	local last: B.More? = nil
	local more = ui.computed(function(): B.More?
		local now = B.more:get()
		if now and now.uri == uri then
			last = now
		end
		return last
	end)
	local sections = ui.computed(function(): { B.Section }
		local out = {}
		local it = more:get()
		for _, one in if it then it.sections else {} do
			if #one.items > 0 or #(one.rows or {}) > 0 then
				table.insert(out, one)
			end
		end
		return out
	end)
	local asked = false
	return ui.column {
		id = "page-end",
		w_full = true,
		pt = 28,
		gap = 24,
		ui.div {
			absolute = true,
			top = 0,
			left = 0,
			w = 1,
			h = 1,
			visible_margin = 500,
			on_visible = function(seen)
				if seen and not asked then
					asked = true
					B.send("more_shown", {})
				end
			end,
		},
		if kind == "artist" then pages(uri) else nil,
		ui.each(sections, function(_one: B.Section, _index: any, live: State<any>)
			return section.Section {
				place = uri,
				read = function(): B.Section
					return live:get()
				end,
				more = function() end,
			}
		end, {
			w_full = true,
			gap = 24,
			key = function(one: B.Section)
				return `{one.id}:{one.style}`
			end,
		}),
		ui.show(function()
			local it = more:get()
			return it ~= nil and it.loading and #sections:get() == 0
		end, function()
			return shelf.bones(section.INSET)
		end),
	}
end)

-- For the pages that have such an end, once their songs are there.
return function(read: () -> B.Page, there: () -> boolean): Node?
	if not ENDS[read().kind] then
		return nil
	end
	return ui.show(there, function()
		return End { read = read }
	end)
end
