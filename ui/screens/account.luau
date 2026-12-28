-- What the listener's account says of a playlist, an artist or an episode,
-- and what it lets them do. Every answer is nil while it isn't known.

local B = require("../bridge")

local M = {}

type List = "pins" | "hidden_artists" | "left_out" | "finished"

-- Whether `uri` is on one of the account's lists. Read where it is drawn, it
-- follows the list.
function M.on(list: List, uri: string): boolean?
	local account: any = B.account:get()
	local uris: { string }? = if account then account[list] else nil
	return if uris then table.find(uris, uri) ~= nil else nil
end

-- What of the account can be used: folders to change, a Jam to start,
-- playlists to make from words.
function M.can(what: "folders" | "jam" | "prompted"): boolean
	local account: any = B.account:get()
	return account ~= nil and account[what] == true
end

-- Where a playlist or a folder stands in the sidebar: the folder it is in, if
-- any, and what is in that place.
function M.inside(id: string): B.Playlist?
	local open: { B.Playlist } = {}
	for _, item in B.playlists:peek() do
		while #open > item.depth do
			table.remove(open)
		end
		if item.id == id or item.uri == id then
			return open[#open]
		end
		if item.folder then
			table.insert(open, item)
		end
	end
	return nil
end

-- Whether it can be pinned: Spotify takes no pin for a playlist in a folder.
function M.pinnable(uri: string): boolean
	if B.account:peek() == nil or (B.account:peek() :: B.Account).pins == nil then
		return false
	end
	local kind = uri:match("^spotify:(%a+)") or uri:match("^(%a+):")
	if kind == "playlist" or kind == "folder" then
		return M.inside(uri) == nil
	end
	return kind == "collection" or kind == "album" or kind == "artist" or kind == "show"
end

return M
