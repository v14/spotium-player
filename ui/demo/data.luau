-- Invented playlists and songs for the demo. No song, artist or album here
-- is real, and every picture is made up.

local B = require("../bridge")

local M = {}

local FIRST = { "Amber", "Quiet", "Paper", "Northern", "Slow", "Velvet", "Hollow", "Golden", "Distant", "Silver", "Midnight", "Open", "Winter", "Glass", "Summer", "Little", "Electric", "Salt", "Faded", "Second", "Low", "Lucky", "Broken", "Morning" }
local LAST = { "Harbour", "Lanterns", "Letters", "Signals", "Rivers", "Gardens", "Machines", "Weather", "Mirrors", "Satellites", "Avenue", "Orchard", "Tides", "Static", "Postcards", "Horizon", "Ladders", "Windows", "Engines", "Fields", "Echoes", "Bridges", "Kites", "Embers" }
local NAMES = { "Hold the Light", "Where We Left It", "Ninety Miles Out", "Say It Slower", "All the Small Hours", "Leave the Radio On", "Nobody Told the Moon", "Half a World", "Come Round Again", "One More Before the Rain" }
local ARTISTS = {
	"Marlow Finch", "The Paper Tigers Club", "Isolde Vane", "Kestrel & Oak", "Nadia Orlova-Reyes", "Low Harbour",
	"Tomas Eklund", "Velour Static", "June Abernathy", "Blue Hour Society", "Oskar Lindqvist Trio", "Mina Sato-Bell",
	"The Night Ferries", "Cassius Wren", "Halcyon Drive", "Ada Moreau", "Glasshouse", "Pilar Ocampo", "Soft Machinery Co.",
	"Ruben Achterberg", "Lune et l’Autre", "Saffron Kid", "Orchard Street", "Ines Valadares",
}
local ADDED = { "Today", "Yesterday", "3 days ago", "6 days ago", "2 weeks ago", "3 weeks ago" }
local AGES = { 0, 1, 3, 6, 14, 21 }
local MONTHS = { "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec" }

M.FIRST, M.LAST, M.ARTISTS = FIRST, LAST, ARTISTS

local COVERS = 24

function M.cover(n: number): string
	return string.format("demo/covers/cover-%02d.jpg", (n - 1) % COVERS + 1)
end

-- A small generator of its own, so the demo is the same every time.
local function dice(seed: number): (n: number) -> number
	local x = seed * 7919 + 17
	return function(n)
		x = (x * 48271) % 2147483647
		return x % n + 1
	end
end
M.dice = dice

-- Odd ones to try the layout with.
local ODD: { { name: string, artists: string, album: string } } = {
	{ name = "A Song With a Very Long Name That Goes On Well Past the Edge of Any Column (Extended Late Night Version, Remastered)", artists = "The Paper Tigers Club, Nadia Orlova-Reyes, Oskar Lindqvist Trio, Soft Machinery Co., Blue Hour Society", album = "The Complete Recordings, Volume Two: Everything We Could Find in the Attic" },
	{ name = "ليل طويل على الشاطئ", artists = "نور الصحراء", album = "أغاني المساء" },
	{ name = "אור ראשון", artists = "תמר ים, Marlow Finch", album = "בוקר" },
	{ name = "夜明けの電車", artists = "Mina Sato-Bell", album = "海辺の部屋" },
	{ name = "I", artists = "-", album = "a" },
	{ name = "🌊🌊🌊", artists = "Saffron Kid", album = "💿" },
}

-- Each of the artists in a line of several, from the first one's page on.
local function each(line: string, first: number): { B.By }?
	local out: { B.By } = {}
	for i, name in line:split(", ") do
		out[i] = { name = name, uri = `spotify:artist:demo{(first + i - 2) % #ARTISTS + 1}` }
	end
	return if #out > 1 then out else nil
end

-- How many days ago a song was added, by its row's id, to sort by.
M.age = {} :: { [string]: number }

function M.songs(seed: number, count: number): { B.Row }
	local roll = dice(seed)
	local out: { B.Row } = table.create(count) :: any
	for i = 1, count do
		local artist = roll(#ARTISTS)
		local record = roll(#LAST)
		local odd = if i % 9 == 4 then ODD[(i // 9) % #ODD + 1] else nil
		local uri = `spotify:track:demo{seed}x{i}`
		local artists = ARTISTS[artist]
		if roll(5) == 1 then
			artists ..= ", " .. ARTISTS[artist % #ARTISTS + 1]
		end
		local pick = roll(if count > 1000 then 160 else #ADDED + 6)
		local day, month, year = roll(28), roll(12), 2019 + roll(6)
		M.age[`{seed}-{i}`] = AGES[pick] or (2027 - year) * 372 - month * 31 - day
		out[i] = {
			id = `{seed}-{i}`,
			position = i - 1,
			loaded = true,
			uri = uri,
			name = if odd then odd.name elseif roll(4) == 1 then NAMES[roll(#NAMES)] else `{FIRST[roll(#FIRST)]} {LAST[roll(#LAST)]}`,
			artists = if odd then odd.artists else artists,
			artist_uri = `spotify:artist:demo{artist}`,
			by = each(if odd then odd.artists else artists, artist),
			album = if odd then odd.album else `{FIRST[artist]} {LAST[record]}`,
			album_uri = `spotify:album:demo{artist}x{record}`,
			image = if i % 23 == 7 then nil else M.cover(artist + record),
			duration_ms = 95000 + roll(210) * 1000,
			added = ADDED[pick] or `{day} {MONTHS[month]} {year}`,
			explicit = roll(6) == 1,
			playable = i % 31 ~= 12,
			liked = roll(4) == 1,
		}
	end
	return out
end

export type Source = {
	page: B.Page,
	seed: number,
	count: number,
	chips: B.Chips?,
	dj: boolean?,
	-- It fails the first time it is opened.
	fails: boolean?,
	-- Others add songs to it too.
	shared: boolean?,
	-- Its songs, from when it was first opened.
	rows: { B.Row }?,
	artist: B.Artist?,
}

M.sources = {} :: { [string]: Source }
M.playlists = {} :: { B.Playlist }

local OWNER = "Robin"

local function add(item: {
	key: string,
	title: string,
	count: number,
	cover: number?,
	color: string?,
	description: string?,
	owner: string?,
	depth: number?,
	header: string?,
	chips: B.Chips?,
	dj: boolean?,
	fails: boolean?,
	saved: boolean?,
	shared: boolean?,
})
	local uri = `spotify:playlist:{item.key}`
	table.insert(M.playlists, {
		id = item.key,
		uri = uri,
		name = item.title,
		image = if item.cover then M.cover(item.cover) else nil,
		owner = item.owner or OWNER,
		mine = item.owner == nil,
		can_edit = item.owner == nil,
		depth = item.depth or 0,
		folder = false,
	})
	M.sources[uri] = {
		seed = #M.playlists + 1,
		count = item.count,
		chips = item.chips,
		dj = item.dj,
		fails = item.fails,
		shared = item.shared,
		page = {
			uri = uri,
			kind = "playlist",
			title = item.title,
			description = item.description,
			owner = item.owner or OWNER,
			owner_image = if item.owner then nil else M.cover(9),
			image = if item.cover then M.cover(item.cover) else nil,
			header_image = item.header,
			color = item.color,
			total = item.count,
			loading = true,
			saved = item.saved,
			can_edit = item.owner == nil,
			mine = item.owner == nil,
			filter = "",
			sort = "custom",
			descending = false,
		},
	}
end

local function folder(key: string, title: string, depth: number?)
	table.insert(M.playlists, { id = `folder:{key}`, uri = `folder:{key}`, name = title, depth = depth or 0, folder = true })
end

add {
	key = "dunes",
	title = "Slow Dunes",
	count = 60,
	cover = 3,
	color = "#467c8f",
	header = "demo/covers/header-01.jpg",
	owner = "Spotium demo",
	description = "Warm, unhurried songs for the end of the day. Pick a mood and it changes to suit.",
	saved = true,
	chips = {
		kind = "tuning",
		items = {
			{ id = "calm", label = "Calmer" },
			{ id = "bright", label = "Brighter" },
			{ id = "new", label = "New to me" },
			{ id = "voice", label = "No vocals" },
			{ id = "video", label = "With video", icon = "video" },
		},
	},
}
add {
	key = "everything",
	title = "Everything, ever",
	count = 10000,
	cover = 7,
	color = "#747261",
	description = "Ten thousand songs in no particular order.",
}
add {
	key = "dj",
	title = "Your DJ",
	count = 40,
	cover = 12,
	color = "#41946f",
	owner = "Spotium demo",
	description = "Songs you like, with someone to introduce them.",
	dj = true,
	saved = false,
}
folder("seasons", "Seasons")
add { key = "winter", title = "Winter mornings", count = 84, cover = 5, color = "#924d43", depth = 1 }
add { key = "summer", title = "Windows down", count = 132, cover = 16, color = "#b3274d", depth = 1 }
folder("trips", "Road trips", 1)
add { key = "coast", title = "Coast road", count = 48, cover = 19, color = "#cb7d0a", depth = 2, shared = true }
add { key = "north", title = "Nine hours north", count = 156, cover = 21, color = "#9fb264", depth = 2 }
add { key = "focus", title = "Deep focus", count = 210, cover = 10, color = "#d4952f", description = "No words, few surprises." }
add {
	key = "long",
	title = "Songs we played on the way back from the lake in the summer of the broken car radio",
	count = 37,
	cover = 14,
	color = "#ab393c",
	description = "Someone wrote a description far longer than it needed to be, with every turn in the road, every stop for coffee, and who was asleep in the back seat for each of them, so it has to stop somewhere.",
	owner = "Alexandria Montgomery-Featherstonehaugh",
}
add { key = "evening", title = "أغاني المساء", count = 64, cover = 17, color = "#5f6f82", owner = "نور", description = "أغانٍ هادئة لنهاية اليوم" }
add { key = "plain", title = "No cover yet", count = 12 }
add { key = "someday", title = "Someday", count = 0, cover = 2, color = "#ae18be" }
add { key = "gym", title = "Heavy things", count = 75, cover = 23, color = "#ad7d3c" }
add { key = "kitchen", title = "Kitchen radio", count = 118, cover = 8, color = "#d33c5d" }
add { key = "broken", title = "Lost in the post", count = 20, cover = 6, color = "#297aac", fails = true }
add { key = "a", title = "a", count = 1, owner = "-" }
add { key = "party", title = "🪩 Party, but in the kitchen", count = 1731, cover = 13, color = "#8f2f7a", owner = "-", saved = true }
add { key = "sunday", title = "Sunday, late", count = 91, cover = 11, color = "#7d6591" }

M.sources[B.LIKED] = {
	seed = 77,
	count = 1284,
	page = {
		uri = B.LIKED,
		kind = "liked",
		title = "Liked Songs",
		owner = OWNER,
		owner_image = M.cover(9),
		color = "#5f55c9",
		total = 1284,
		loading = true,
		filter = "",
		sort = "added",
		descending = true,
	},
	chips = {
		kind = "filter",
		items = {
			{ id = "indie", label = "Indie" },
			{ id = "ambient", label = "Ambient" },
			{ id = "soul", label = "Soul" },
			{ id = "folk", label = "Folk" },
			{ id = "jazz", label = "Late jazz" },
			{ id = "electronic", label = "Electronic" },
			{ id = "piano", label = "Piano" },
			{ id = "dance", label = "Dance" },
		},
	},
}

M.WORDS = {
	"Hey. That last one always makes me want to drive somewhere with no plan. Here is something slower, from an artist you keep coming back to.",
	"You had this next song on a lot last winter. I thought it was time to hear it again.",
}

return M
