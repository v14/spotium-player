-- The song that plays, as every player shows it: its cover, its title and
-- who made it. Each is one node whose picture or words change, so a song
-- that comes right after another takes its place at once, and nothing
-- fades, blinks or moves however fast one skips.

local B = require("../bridge")
local Cover = require("../ds/cover")
local TextLink = require("../ds/text_link")
local artists = require("./artists")
local menus = require("./menus")
local nav = require("./nav")

local M = {}

local function read(): B.Player?
	return B.player:get()
end

-- A right click on the cover or the title is for the song, and one on who
-- made it is for them.
local function song_menu(): { Node }?
	local p = B.player:peek()
	return if p
		then menus.song {
			uri = p.uri,
			name = p.name,
			liked = p.liked,
			artist_uri = p.artist_uri,
			by = p.by,
			album_uri = p.album_uri,
		}
		else nil
end

local function artist_menu(uri: string?, name: string): { Node }?
	local p = B.player:peek()
	if p and uri then
		return menus.place(uri, name, if p.episode then "show" else "artist")
	end
	return song_menu()
end

export type Picture = {
	id: string?,
	size: number,
	fluid: boolean?,
	rounded: number?,
	shadow: any?,
	-- The large picture, over the small one until it is there.
	large: boolean?,
}

M.cover = ui.component(function(props: Picture): Node
	local size = props.size
	local small = ui.computed(function(): string?
		local p = read()
		return if p then p.image or p.large_image else nil
	end)
	local base = Cover {
		-- The whole has the name when there are two.
		id = if props.large then nil else props.id,
		src = function()
			return small:get()
		end,
		size = size,
		fluid = props.fluid,
		boxed = props.fluid,
		rounded = props.rounded,
		shadow = props.shadow,
	}
	if not props.large then
		return ui.div {
			w = if props.fluid then nil else size,
			h = if props.fluid then nil else size,
			w_full = props.fluid,
			h_full = props.fluid,
			shrink = 0,
			context_menu_style = menus.style,
			context_menu = song_menu,
			base,
		}
	end
	local large = ui.computed(function(): string?
		local p = read()
		return if p and p.large_image ~= p.image then p.large_image else nil
	end)
	-- The large picture that is there. The one before stays up until then,
	-- or until the small one of the new song shows beneath it.
	local there = ui.use_state(nil :: string?)
	return ui.overlay {
		id = props.id,
		relative = true,
		w = if props.fluid then nil else size,
		h = if props.fluid then nil else size,
		w_full = props.fluid,
		h_full = props.fluid,
		shrink = 0,
		context_menu_style = menus.style,
		context_menu = song_menu,
		base,
		ui.image {
			absolute = true,
			top = 0,
			left = 0,
			w = "100%",
			h = "100%",
			rounded = props.rounded,
			fit = "cover",
			label = "",
			pointer_events = "none",
			src = function()
				return large:get() or ""
			end,
			opacity = function()
				local src = large:get()
				return if src ~= nil and there:get() == src then 1 else 0
			end,
			on_load = function()
				there:set(large:peek())
			end,
		},
	}
end)

-- Where the title leads: the album or the episode's page.
local function album(): (() -> ())?
	local p = read()
	local uri = if p == nil
		then nil
		elseif p.episode then (if p.uri:find("^spotify:episode:") then `{p.uri}:page` else nil)
		else p.album_uri
	return if uri
		then function()
			nav.open(uri)
		end
		else nil
end

export type Words = { id: string?, size: number, weight: number?, color: any? }

function M.title(props: Words): Node
	return TextLink {
		id = props.id,
		size = props.size,
		weight = props.weight or 600,
		color = props.color or "$text.primary",
		read = function()
			local p = read()
			return if p then p.name else ""
		end,
		go = album,
		menu = song_menu,
	}
end

function M.artists(props: Words): Node
	return artists.line {
		id = props.id,
		size = props.size,
		weight = props.weight,
		color = props.color,
		read = read,
		menu = artist_menu,
	}
end

return M
