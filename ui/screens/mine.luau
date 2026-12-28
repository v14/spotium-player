-- The playlists that take songs from the listener, and the ones that are
-- their own to rename and delete.

local B = require("../bridge")

local M = {}

function M.playlists(): { B.Playlist }
	local out = {}
	for _, item in B.playlists:peek() do
		if item.can_edit == true then
			table.insert(out, item)
		end
	end
	return out
end

function M.has(uri: string): boolean
	local page = B.page:peek()
	if page and page.uri == uri and page.can_edit ~= nil then
		return page.can_edit == true
	end
	for _, item in B.playlists:peek() do
		if item.uri == uri then
			return item.can_edit == true
		end
	end
	return false
end

-- Whether a playlist is the listener's own, and not only shared with them.
function M.owns(uri: string): boolean
	local page = B.page:peek()
	if page and page.uri == uri and page.mine ~= nil then
		return page.mine == true
	end
	for _, item in B.playlists:peek() do
		if item.uri == uri then
			return item.mine == true
		end
	end
	return false
end

-- Whether the library holds a playlist, album, artist or podcast; nil while
-- that isn't known.
function M.saved(uri: string): boolean?
	local page = B.page:peek()
	if page and page.uri == uri then
		return page.saved
	end
	for _, item in B.playlists:peek() do
		if item.uri == uri then
			return true
		end
	end
	local kind = uri:match("^spotify:(%a+):")
	local all: B.Library = B.library:peek() or {}
	local list: { B.Card }? = nil
	if kind == "album" then
		list = all.albums
	elseif kind == "artist" then
		list = all.artists
	elseif kind == "show" then
		list = all.shows
	elseif kind == "playlist" then
		return false
	end
	if list == nil then
		return nil
	end
	for _, item in list do
		if item.uri == uri then
			return true
		end
	end
	return false
end

return M
