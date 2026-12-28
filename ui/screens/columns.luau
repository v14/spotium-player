-- The songs' columns: the header and the rows share these.

local B = require("../bridge")

local M = {}

-- Whether rows are one line high; the app keeps it.
function M.compact(): boolean
	return B.look:get().compact
end

-- The same, asked at a press.
function M.is_compact(): boolean
	return B.look:peek().compact
end

M.INSET = 8
M.GAP = 14
M.NUMBER = 36
M.COVER = 40
M.TITLE = 5
M.ARTIST = 3
M.ALBUM = 3.4
M.ADDED = 104
M.PLAYS = 110
M.HEART = 30
M.LENGTH = 46

-- What goes as the page narrows.
M.HIDE_ALBUM = ({ { max_width = 560, style = { hidden = true } } } :: any) :: { Query }
M.HIDE_ADDED = ({ { max_width = 740, style = { hidden = true } } } :: any) :: { Query }
M.HIDE_PLAYS = ({ { max_width = 500, style = { hidden = true } } } :: any) :: { Query }

-- What the rows of a kind of page show.
export type Look = {
	number: boolean,
	cover: boolean,
	-- The artists under the name, or in a column of their own.
	artists: boolean,
	artist: boolean?,
	album: boolean,
	added: boolean,
	plays: boolean,
	heart: boolean,
	tall: number,
}

local LOOKS: { [string]: Look } = {
	playlist = { number = true, cover = true, artists = true, album = true, added = true, plays = false, heart = true, tall = 54 },
	album = { number = true, cover = false, artists = true, album = false, added = false, plays = true, heart = true, tall = 54 },
	artist = { number = true, cover = true, artists = false, album = false, added = false, plays = true, heart = true, tall = 54 },
	show = { number = false, cover = true, artists = false, album = false, added = true, plays = false, heart = false, tall = 64 },
	found = { number = false, cover = true, artists = true, album = false, added = false, plays = false, heart = true, tall = 54 },
}
LOOKS.liked = LOOKS.playlist
-- Files of one's own cannot be liked.
LOOKS["local"] = table.clone(LOOKS.playlist)
LOOKS["local"].heart = false

-- One line a song, without its cover. Episodes and what a search finds keep
-- theirs.
local LINE = 36
local SLIM: { [string]: Look } = {
	playlist = { number = true, cover = false, artists = false, artist = true, album = true, added = true, plays = false, heart = true, tall = LINE },
	album = { number = true, cover = false, artists = false, artist = true, album = false, added = false, plays = true, heart = true, tall = LINE },
	artist = { number = true, cover = false, artists = false, album = false, added = false, plays = true, heart = true, tall = LINE },
}
SLIM.liked = SLIM.playlist
SLIM["local"] = table.clone(SLIM.playlist)
SLIM["local"].heart = false

function M.look(kind: string?): Look
	local what = kind or "playlist"
	return if B.look:peek().compact and SLIM[what] then SLIM[what] else LOOKS[what] or LOOKS.playlist
end

-- Whether a row of this look is one line high.
function M.slim(look: Look): boolean
	return look.tall == LINE
end

-- `build` anew when the rows change their height.
function M.fresh(build: () -> Node): Node
	return ui.presence(function()
		return if M.compact() then "slim" else "tall"
	end, build, { w_full = true, h_full = true })
end

return M
