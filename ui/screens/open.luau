-- What a press on a card does, by what the card is, wherever it stands.

local B = require("../bridge")
local flight = require("./flight")
local nav = require("./nav")
local now = require("./now")

local M = {}

local SONGS: { [string]: boolean } = { song = true, episode = true }
-- What plays as one: its card has a play button.
local WHOLE: { [string]: boolean } = { playlist = true, album = true, artist = true, show = true, liked = true, ["local"] = true, song = true, episode = true }

function M.plays(card: B.Card): boolean
	return WHOLE[card.kind] == true and card.uri ~= nil and card.uri ~= ""
end

-- An episode goes on where it was left.
function M.play(uri: string, kind: string)
	local p = B.player:peek()
	if kind == "episode" and not (p and p.uri == uri) then
		B.send("episode_play", { uri = uri })
	else
		now.toggle(uri, if SONGS[kind] then "song" else kind)
	end
end

-- Whether a press on it does anything: a name in the credits may have no page.
function M.opens(card: B.Card): boolean
	return card.seek_to ~= nil or card.url ~= nil or (card.uri ~= nil and card.uri ~= "")
end

function M.card(card: B.Card, art: any)
	local uri = card.uri
	if card.seek_to then
		B.send("episode_play", { uri = uri, ms = card.seek_to })
	elseif card.url and (uri == nil or uri == "") then
		B.send("open_link", { url = card.url })
	elseif not M.opens(card) then
		return
	elseif card.kind == "song" then
		now.toggle(uri, "song")
	else
		local to = if card.kind == "episode" then `{uri}:page` else uri
		flight.leave(to, card.image, art, card.round)
		nav.open(to)
	end
end

return M
