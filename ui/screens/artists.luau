-- Who a song is by. One artist is a plain link. Of several, each name leads
-- to its own page, and the line is still cut off as one.

local B = require("../bridge")
local Menu = require("../ds/menu")
local TextLink = require("../ds/text_link")
local nav = require("./nav")

local M = {}

-- A song of a list, the one that plays, or one that waits.
export type Song = B.Row | B.Player | B.Queued

export type Props = {
	read: () -> Song?,
	id: string?,
	size: number?,
	weight: number?,
	color: any?,
	-- What a right click opens on one of them, or on the whole line while it
	-- leads nowhere.
	menu: ((uri: string?, name: string) -> { Node }?)?,
}

-- Those with a page, in order, for a song by more than one.
function M.pages(by: { B.By }?): { B.By }
	local out = {}
	for _, artist in by or {} do
		if artist.uri then
			table.insert(out, artist)
		end
	end
	return out
end

local function opens(uri: string?): (() -> ())?
	return if uri
		then function()
			nav.open(uri)
		end
		else nil
end

-- The names of several, each a link of its own in one line of text.
local function names(props: Props, by: { B.By }): Node
	local menu = props.menu
	local line: any = {
		id = props.id,
		literal = true,
		-- Stretched, or the line ends at a word's width and is cut too early.
		w_full = true,
		min_w = 0,
		items = "stretch",
		truncate = true,
		align = "left",
		text_size = props.size or 13,
		weight = props.weight,
		color = props.color or "$text.secondary",
		context_menu_style = if menu then Menu.style else nil,
	}
	for i, artist in by do
		if i > 1 then
			table.insert(line, ", ")
		end
		local uri = artist.uri
		table.insert(
			line,
			if uri
				then ui.span {
					artist.name,
					literal = true,
					underline = false,
					hover = { underline = true },
					-- Read out as a link, which the press has followed already.
					href = uri,
					on_click = function(): boolean
						nav.open(uri)
						return true
					end,
					-- Without a menu of its own, the one around the line opens.
					context_menu = function(): { Node }?
						return if menu then menu(uri, artist.name) else nil
					end,
				}
				else artist.name
		)
	end
	return ui.rich(line)
end

function M.line(props: Props): Node
	local read, menu = props.read, props.menu
	local function several(): { B.By }?
		local song = read()
		local by = if song then song.by else nil
		return if by and #by > 1 then by else nil
	end
	-- The same artists keep their line, whatever else of the song changes.
	local lines = ui.computed(function(): { string }
		local out = {}
		for _, artist in several() or {} do
			table.insert(out, `{artist.name}\n{artist.uri or ""}`)
		end
		return if #out > 0 then { table.concat(out, "\n") } else {}
	end)
	return ui.show(function()
		return several() ~= nil
	end, function()
		return ui.each(lines, function(): Node
			local song = read()
			return names(props, if song and song.by then song.by else {})
		end, {
			w_full = true,
			min_w = 0,
			items = "start",
			key = function(line: string)
				return line
			end,
		})
	end, function()
		return TextLink {
			id = props.id,
			size = props.size,
			weight = props.weight,
			color = props.color,
			read = function()
				local song = read()
				return if song then song.artists or "" else ""
			end,
			go = function()
				local song = read()
				return opens(if song then song.artist_uri else nil)
			end,
			menu = if menu
				then function()
					local song = read()
					return if song and menu then menu(song.artist_uri, song.artists or "") else nil
				end
				else nil,
		}
	end)
end

return M
