-- The demo's side of the players: the sleep timer, episodes, translations,
-- the visualiser, the mini player and the Spotify app.

local B = require("../bridge")
local clock = require("../screens/clock")
local data = require("./data")

local M = {}

type Later = (ms: number, run: () -> ()) -> () -> ()

local CHAPTERS = { "Welcome", "The letter that started it", "A night train north", "What the archive had", "Questions from listeners", "Next week" }
local SAID = {
	"Welcome back. Today we follow a letter that took eleven years to arrive.",
	"I found it in a drawer, under the maps, and the stamp was still bright.",
	"So who sent it?",
	"That is the odd part. Nobody had signed it, and the address was only a first name and a town.",
	"We asked at the station, and at the bakery beside it, and then we asked the woman who runs the archive.",
	"She laughed, and said that people have been asking for that letter since before she was born.",
	"The train was late, as it always is, and we had the whole carriage to ourselves.",
	"You could hear the snow against the window.",
}
local SPANISH = {
	"Otra vez la misma luz en la ventana",
	"Y la calle que no sabe esperar",
	"Me acuerdo de tu voz en la cocina",
	"Aunque sé que ya no hay nadie allí",
	"Deja la radio encendida",
	"Hay una canción que nadie terminó",
}

local speed = 1
local language: string? = nil

function M.episode(uri: string?): boolean?
	return if uri and uri:find("^spotify:episode:") then true else nil
end

-- How fast it plays: only episodes heed the speed.
function M.rate(): number
	local p = B.player:peek()
	return if p and p.episode then speed else 1
end

-- The words with what languages there are, and the chosen one's.
function M.words(lyrics: B.Lyrics): B.Lyrics
	if lyrics.status ~= "ready" then
		return lyrics
	end
	local out = table.clone(lyrics)
	out.languages = { { id = "es", label = "Español" }, { id = "fr", label = "Français" } }
	out.language = language
	out.lines = {}
	for i, line in lyrics.lines do
		local translation = if language and line.text ~= "" then SPANISH[(i - 1) % #SPANISH + 1] else nil
		out.lines[i] = { ms = line.ms, text = line.text, translation = translation }
	end
	return out
end

local function chapters()
	local p = B.player:peek()
	if p == nil or not p.episode then
		B.chapters:set(nil)
		return
	end
	local items: { B.Chapter } = {}
	for i, title in CHAPTERS do
		items[i] = { ms = (i - 1) * p.duration_ms // #CHAPTERS, title = title }
	end
	B.chapters:set({ uri = p.uri, items = items })
end

local function transcript()
	local p = B.player:peek()
	if p == nil then
		return
	end
	local lines = {}
	local each = 6000
	for i = 1, p.duration_ms // each do
		local n = (i - 1) // 20
		if (i - 1) % 20 == 0 and n < #CHAPTERS then
			table.insert(lines, { ms = (i - 1) * each, text = CHAPTERS[n + 1], heading = true })
		end
		table.insert(lines, { ms = (i - 1) * each, text = SAID[(i - 1) % #SAID + 1], heading = false })
	end
	B.spoken:set({ uri = p.uri, status = "ready", language = "en", lines = lines })
end

function M.hook(answers: { [string]: (arg: any) -> () }, later: Later)
	local stamp = 0
	local ends: (() -> ())? = nil
	answers.sleep = function(arg)
		stamp += 1
		if ends then
			ends()
			ends = nil
		end
		if arg.minutes then
			local ms = (arg.minutes :: number) * 60000
			B.sleep:set({ mode = "time", left_ms = ms, counting = true, stamp = stamp })
			ends = later(ms, function()
				ends = nil
				B.sleep:set(nil)
				local p = B.player:peek()
				if p and p.playing then
					answers.toggle({})
				end
			end)
		elseif arg.end_of_song then
			local p = B.player:peek()
			B.sleep:set({
				mode = "end",
				left_ms = math.max(clock.length:peek() - clock.ms(), 0) / M.rate(),
				counting = p ~= nil and p.playing,
				stamp = stamp,
			})
		else
			B.sleep:set(nil)
		end
	end

	-- The end of a song waits while the song does.
	local plays = ui.computed(function(): boolean
		local p = B.player:get()
		return p ~= nil and p.playing
	end)
	ui.effect(function()
		local _ = plays:get()
		local sleep = B.sleep:peek()
		if sleep and sleep.mode == "end" then
			answers.sleep({ end_of_song = true })
		end
	end)

	-- The interface has moved already.
	answers.skip = function()
		answers.seek({ ms = clock.ms() })
	end
	answers.set = function(arg)
		local settings: any = table.clone(B.settings:peek() :: any)
		settings[arg.name] = arg.value
		B.settings:set(settings)
		if arg.name == "speed" then
			local place = clock.ms()
			speed = arg.value
			answers.seek({ ms = place })
		end
	end

	local measuring, beating, moving = false, false, false
	local beat: number = 0
	local peaks = table.create(24, 0)
	local function measure()
		moving = measuring or beating
		if not moving then
			return
		end
		beat += 1
		local p = B.player:peek()
		local bars = {}
		for i = 1, 24 do
			local wave = 0.5 + 0.28 * math.sin(i * 0.7 + beat * 0.21) + 0.2 * math.sin(i * 2.3 - beat * 0.37)
			local level = if p and p.playing then math.clamp(wave * (1.05 - i * 0.02), 0, 1) else 0
			bars[i] = level
			peaks[i] = math.max(level, peaks[i] - 0.02)
		end
		if beating then
			local function of(i: number): number
				return if p and p.playing then math.round(math.clamp(bars[i] * 1.6 - 0.3, 0, 1) * 24) / 24 else 0
			end
			B.beat:set({ of(3), of(9), of(16) })
		end
		if measuring then
			B.visualiser:set({ bars = bars, peaks = table.clone(peaks) })
		end
		later(40, measure)
	end
	answers.visualiser_shown = function(arg)
		if arg.on and not measuring then
			measuring = true
			if not moving then
				measure()
			end
		elseif not arg.on then
			measuring = false
			B.visualiser:set(nil)
		end
	end
	answers.beat_shown = function(arg)
		if arg.on and not beating then
			beating = true
			if not moving then
				measure()
			end
		elseif not arg.on then
			beating = false
			B.beat:set(nil)
		end
	end
	answers.mini_player = function(arg)
		local on = arg.on
		B.mini:set(if on == nil then not B.mini:peek() else on)
	end
	answers.spotify_app = function(arg)
		B.spotify_app:set({ installed = true, on = arg.on, status = if arg.on then "starting" else "off" })
		if arg.on then
			later(1600, function()
				local app = B.spotify_app:peek()
				if app and app.on then
					B.spotify_app:set({ installed = true, on = true, status = "on" })
				end
			end)
		end
	end
	answers.lyrics_language = function(arg)
		language = arg.id
		local words = B.lyrics:peek()
		if words then
			B.lyrics:set(M.words(words))
		end
	end

	-- What Now Playing says about the song, while it is open.
	local looking = false
	local function about()
		local p = B.player:peek()
		if not looking or p == nil or p.episode then
			B.about:set(nil)
			return
		end
		local uri, artist_uri, artist = p.uri, p.artist_uri, p.artists
		B.about:set({ uri = uri, loading = true, credits = {} })
		later(700, function()
			local now = B.player:peek()
			if not looking or now == nil or now.uri ~= uri then
				return
			end
			B.about:set({
				uri = uri,
				loading = false,
				artist = if artist_uri
					then {
						uri = artist_uri,
						name = artist,
						image = data.cover(5),
						text = "Four friends from a town with one bridge and two ferries. They recorded their first songs in the boathouse, between departures.",
						listeners = "1,204,331",
					}
					else nil,
				credits = {
					{ title = "Performers", people = { { name = artist, roles = "Vocals, Guitar", uri = artist_uri } } },
					{ title = "Writers", people = { { name = artist, roles = "Composer", uri = artist_uri }, { name = "Ada Marsh", roles = "Lyricist" } } },
					{ title = "Production", people = { { name = "Tom Reyes", roles = "Producer, Mixing Engineer" } } },
				},
				source = "Boathouse Records",
			})
		end)
	end
	answers.now_shown = function(arg)
		looking = arg.on
		about()
	end

	local reading = false
	-- An episode's own page asks by its address (places.luau).
	local page = answers.transcript_shown
	answers.transcript_shown = function(arg)
		if arg.uri then
			page(arg)
			return
		end
		reading = arg.on
		if not arg.on then
			B.spoken:set(nil)
			return
		end
		local p, said = B.player:peek(), B.spoken:peek()
		if p and not (said and said.uri == p.uri) then
			later(500, function()
				if reading then
					transcript()
				end
			end)
		end
	end
	local last: string? = nil
	ui.effect(function()
		local p = B.player:get()
		local uri = if p then p.uri else nil
		if uri ~= last then
			last = uri
			later(1, chapters)
			if reading then
				later(500, transcript)
			end
			about()
		end
	end)
end

return M
