-- The lines this part of the app adds to the menus of songs, episodes and
-- what else has pages, for menus.luau to put among its own.

local B = require("../bridge")
local check = require("./check")
local nav = require("./nav")
local open = require("./open")

local M = {}

type Add = (label: string, icon: string, act: () -> ()) -> ()

local function go(add: Add, label: string, icon: string, uri: string)
	if nav.current:peek() ~= uri then
		add(label, icon, function()
			nav.open(uri)
		end)
	end
end

-- A song's or an episode's own pages.
function M.song(add: Add, uri: string)
	if uri:find("^spotify:episode:") then
		go(add, "Go to episode", "note", `{uri}:page`)
	elseif uri:find("^spotify:track:") then
		go(add, "Go to song", "note", `{uri}:page`)
		go(add, "Show credits", "person", `{uri}:credits`)
	end
end

function M.radio(add: Add, uri: string)
	local what = uri:match("^spotify:(%a+:%w+)$")
	if what then
		go(add, "Go to radio", "queue", `spotify:radio:{what}`)
	end
end

-- Of an artist, or of one's own open playlist.
function M.place(add: Add, uri: string, kind: string, own: boolean)
	if kind == "artist" then
		go(add, "Discography", "disc", `{uri}:discography`)
		go(add, "About the artist", "person", `{uri}:about`)
		go(add, "Concerts", "calendar", `{uri}:concerts`)
	elseif own and nav.current:peek() == uri then
		add("Find duplicates", "search", check.open)
	end
end

local ELSE: { [string]: boolean } = {
	genre = true,
	person = true,
	concert = true,
	venue = true,
	link = true,
	credit = true,
	chapter = true,
}

-- Whether a card is of a kind that neither plays nor can be saved.
function M.simple(card: B.Card): boolean
	return ELSE[card.kind] == true
end

function M.card(add: Add, card: B.Card)
	if card.seek_to then
		add("Play from here", "play", function()
			open.card(card, nil)
		end)
	elseif open.opens(card) then
		add(if card.url and not card.uri then "Open in the browser" else "Open", if card.url and not card.uri then "out" else "chevron", function()
			open.card(card, nil)
		end)
	end
	if card.uri and card.uri:find("^spotify:user:[^:]+$") then
		add("Copy link", "copy", function()
			B.send("copy_link", { uri = card.uri })
		end)
	end
end

return M
