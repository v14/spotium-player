-- Songs as an action takes them (docs/bridge/many.md): their addresses, or
-- rows of the open page, of which the app reads first what has not come yet.

local B = require("../bridge")

local M = {}

export type Songs = { uris: { string }?, ids: { string }? }

function M.ids(rows: { B.Row }): { string }
	local out = {}
	for i, item in rows do
		out[i] = item.id
	end
	return out
end

-- The songs of these rows, or nil for none. `fits` leaves out rows, which
-- the app does itself for those it still has to read.
function M.of(rows: { B.Row }, fits: ((item: B.Row) -> boolean)?): Songs?
	local uris = {}
	for _, item in rows do
		if not item.loaded then
			return { ids = M.ids(rows) }
		elseif item.uri and (fits == nil or fits(item)) then
			table.insert(uris, item.uri)
		end
	end
	return if #uris > 0 then { uris = uris } else nil
end

function M.count(songs: Songs): number
	return #(songs.uris or songs.ids or {})
end

-- An action on songs, with what else it takes.
function M.send(name: string, songs: Songs, more: { [string]: any }?)
	local arg: { [string]: any } = { uris = songs.uris, ids = songs.ids }
	for key, value in more or {} do
		arg[key] = value
	end
	B.send(name, arg)
end

local looks = 0

-- Has the app say which playlists have these songs, until what this returns
-- is called. A later look takes the place of the one before.
function M.look(songs: Songs): () -> ()
	looks += 1
	local mine = looks
	M.send("add_shown", songs)
	return function()
		if mine == looks then
			looks += 1
			B.send("add_shown")
		end
	end
end

-- How many of the songs looked for a playlist has, as far as known.
function M.held(uri: string): number
	local holding = B.holding:get()
	return if holding then holding[uri] or 0 else 0
end

return M
