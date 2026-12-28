-- Every page that isn't one of songs: genres, an artist's story, concerts,
-- charts, one's own listening. They are drawn from the same few parts, and
-- `LOOKS` says for each kind which head it has and what it is made of while
-- it is on its way.

local B = require("../bridge")
local Note = require("../ds/note")
local Transcript = require("./transcript")
local actions = require("./place_actions")
local choices = require("./choices")
local head = require("./place_head")
local menus = require("./menus")
local motion = require("../ds/motion")
local nav = require("./nav")
local parts = require("./place_parts")
local scrollbar = require("../ds/scrollbar")
local section = require("./section")

local BAR = 56

type Bone = { style: string, count: number?, round: boolean? }
type Look = {
	head: head.Shape?,
	bones: { Bone },
	-- Its icon where there is nothing, and what to do about that.
	icon: string?,
	hint: string?,
	go: { label: string, uri: string }?,
	-- Its songs have an order that means something.
	ranked: boolean?,
}

local BROWSE = { label = "Browse all", uri = "spotify:browse" }

local LOOKS: { [string]: Look } = {
	browse = { bones = { { style = "tiles" } }, icon = "compass", hint = "Look for something in the search field above." },
	genre = { head = "colour", bones = { { style = "shelf" }, { style = "shelf" }, { style = "shelf" } }, icon = "compass" },
	section = { bones = { { style = "grid", count = 18 } } },
	charts = { bones = { { style = "grid", count = 18 } }, icon = "chart", ranked = true },
	whats_new = {
		bones = { { style = "list", count = 9 } },
		icon = "bell",
		hint = "Follow artists and podcasts, and what they bring out stands here.",
		go = BROWSE,
	},
	recents = { bones = { { style = "songs", count = 10 } }, icon = "clock", go = BROWSE },
	top = {
		bones = { { style = "shelf", round = true }, { style = "songs", count = 8 } },
		icon = "chart",
		hint = "Come back after a few weeks of music.",
		ranked = true,
	},
	stats = { bones = { { style = "shelf", round = true }, { style = "songs", count = 6 } }, icon = "chart", ranked = true },
	episodes = {
		bones = { { style = "list", count = 9 } },
		icon = "podcast",
		go = { label = "Podcast charts", uri = "spotify:podcastcharts" },
	},
	discography = { bones = { { style = "grid", count = 18 } }, icon = "disc", hint = "Another kind may have some." },
	about = { head = "picture", bones = {}, icon = "person" },
	liked_songs = { bones = { { style = "songs", count = 8 } }, icon = "heart", hint = "The heart on a song puts it here." },
	concerts = { bones = { { style = "list", count = 8 } }, icon = "calendar" },
	song = { head = "cover", bones = { { style = "shelf", round = true }, { style = "songs", count = 5 } }, icon = "note" },
	credits = { bones = { { style = "list", count = 7 } }, icon = "person" },
	episode = { head = "cover", bones = { { style = "list", count = 5 } }, icon = "podcast" },
	profile = { head = "cover", bones = { { style = "shelf" }, { style = "shelf", round = true } }, icon = "person" },
	people = { bones = { { style = "list", count = 9, round = true } }, icon = "friends" },
	concert = { head = "cover", bones = { { style = "shelf", round = true }, { style = "list", count = 1 } }, icon = "calendar" },
	venue = { head = "cover", bones = { { style = "list", count = 6 } }, icon = "map-pin" },
	radio = { head = "cover", bones = { { style = "songs", count = 9 } }, icon = "radio", ranked = true },
	new_songs = {
		bones = { { style = "songs", count = 10 } },
		icon = "note",
		hint = "Follow artists, and their new songs stand here.",
		go = BROWSE,
		ranked = true,
	},
}

local PLAIN: Look = { bones = { { style = "grid" } } }

local ABOUT: { [string]: boolean } = { ["Monthly listeners"] = true, Followers = true, ["In the world"] = true }

-- How far each page was scrolled, for when one comes back to it.
local scrolled: { [string]: number } = {}

-- The page as it was last known. While it gives way to the next one, `place`
-- is already that one's.
local function reader(): () -> B.Place
	local last = B.place:peek() :: B.Place
	local uri = last.uri
	return ui.computed(function(): B.Place
		local now = B.place:get()
		if now and now.uri == uri then
			last = now
		end
		return last
	end) :: any
end

local function has(section: B.Section): boolean
	return #section.items > 0 or #(section.rows or {}) > 0
end

return ui.component(function(): Node
	local source = reader()
	local function read(): B.Place
		return (source :: any):get()
	end
	local first = read()
	local uri, kind = first.uri, first.kind
	local look = LOOKS[kind] or PLAIN
	local shape: head.Shape = look.head or "plain"
	-- Clear of the round buttons over it.
	local under = if shape == "cover" then 14 else 6
	local offset = ui.use_state(if nav.returning() then scrolled[uri] or 0 else 0)
	local want: number? = if offset:peek() > 0 then offset:peek() else nil
	local view = ui.ref()
	local slim_on = ui.use_state(false)
	local function slim(): number
		return (head.slim(shape))
	end
	local function full(): number
		local _, at = head.slim(shape)
		return at
	end
	ui.on_cleanup(function()
		scrolled[uri] = want or offset:peek()
	end)

	local function come_back()
		local node = view:peek()
		local info = if want and node then node:scroll_info() else nil
		if not want or not info then
			return
		end
		if info.range >= want then
			offset:set(want)
			want = nil
		elseif offset:peek() < info.range then
			offset:set(info.range)
		end
	end

	local sections = ui.computed(function(): { B.Section }
		local out = {}
		for _, one in read().sections or {} do
			-- The page of a song is that song.
			local own = kind == "song" and one.id == "song"
			if not own and (has(one) or one.loading or one.rest) then
				table.insert(out, one)
			end
		end
		return out
	end)
	local facts = ui.computed(function(): { { label: string, value: string } }
		local all = read().facts or {}
		if head.counted(read()) then
			return {}
		elseif kind ~= "about" then
			return all
		end
		local out: { { label: string, value: string } } = {}
		for _, fact in all do
			if ABOUT[fact.label] then
				table.insert(out, fact)
			end
		end
		return out
	end)
	local towns = ui.computed(function(): { { label: string, value: string } }
		local out: { { label: string, value: string } } = {}
		if kind == "about" then
			for _, fact in read().facts or {} do
				if not ABOUT[fact.label] then
					table.insert(out, fact)
				end
			end
		end
		return out
	end)
	local links = ui.computed(function(): { B.Link }
		return read().links or {}
	end)
	local pictures = ui.computed(function(): { string }
		local all = read().pictures or {}
		-- The first is the head of the page.
		return if kind == "about" then table.move(all, 2, #all, 1, {}) else all
	end)

	local state = ui.computed(function(): string
		local place = read()
		if #sections:get() > 0 or (place.text or "") ~= "" or #facts:get() > 0 or #links:get() > 0 then
			return "ready"
		elseif place.error then
			return "error"
		end
		return if place.loading then "loading" else "empty"
	end)

	local function retry()
		B.send("place_retry", {})
	end

	local function block(when: () -> boolean, build: () -> Node): Node
		return ui.show(when, build)
	end

	local function text_block(): Node
		return block(function()
			return (read().text or "") ~= ""
		end, function()
			return parts.Words {
				read = function()
					return read().text or ""
				end,
			}
		end)
	end

	local function ready(): Node
		return ui.column {
			w_full = true,
			pt = under,
			gap = 28,
			-- Another choice is on its way: what was there steps back.
			opacity = ui.tween(
				ui.computed(function()
					return read().loading and #sections:get() > 0
				end),
				{ from = 1, to = 0.5, duration = motion.ms(motion.BASE), ease = motion.OUT }
			),
			if kind == "concert"
				then block(function()
					return #links:get() > 0
				end, function()
					return parts.links(links, true)
				end)
				else nil,
			block(function()
				return #facts:get() > 0
			end, function()
				if kind == "stats" then
					return ui.column {
						w_full = true,
						gap = 12,
						parts.numbers(facts),
						-- What is counted, and where.
						ui.text {
							function()
								return read().text or ""
							end,
							id = "stats-since",
							literal = true,
							px = section.INSET,
							align = "left",
							text_size = "$type.12.5",
							color = "$text.tertiary",
						},
					}
				end
				return parts.facts(facts)
			end),
			if kind == "stats" then nil else text_block(),
			if kind == "episode" then Transcript { uri = actions.of(uri) or uri } else nil,
			if kind ~= "concert"
				then block(function()
					return #links:get() > 0
				end, function()
					return parts.links(links, false)
				end)
				else nil,
			block(function()
				return #pictures:get() > 0
			end, function()
				return parts.pictures(pictures)
			end),
			block(function()
				return #towns:get() > 0
			end, function()
				return parts.table("Where people listen", towns)
			end),
			ui.each(sections, function(_one: B.Section, _index: any, live: State<any>)
				return section.Section {
					place = uri,
					read = function(): B.Section
						return live:get()
					end,
					playable = function()
						return read().playable == true
					end,
					ranked = look.ranked,
					more = function(id)
						B.send("place_more", { id = id })
					end,
				}
			end, {
				w_full = true,
				gap = 28,
				key = function(one: B.Section)
					return `{one.id}:{one.style}`
				end,
			}),
			-- It was read in part.
			block(function()
				return read().error ~= nil
			end, function()
				return Note {
					id = "place-error",
					icon = "warning",
					small = true,
					title = "The rest could not be loaded",
					text = read().error,
					button = { id = "place-retry", label = "Try again", on_click = retry },
				}
			end),
		}
	end

	local function loading(): Node
		local out: any = { id = "place-loading", w_full = true, pt = under, gap = 28 }
		if kind == "stats" then
			table.insert(out, parts.number_bones(4))
		elseif kind == "about" then
			table.insert(out, parts.text_bones(9))
		elseif kind == "episode" then
			table.insert(out, parts.text_bones(4))
		end
		for _, bone in look.bones do
			table.insert(out, section.bones(bone.style, bone.count, bone.round))
		end
		return ui.column(out)
	end

	local go = look.go
	return ui.overlay {
		w_full = true,
		h_full = true,
		ui.scroll {
			id = "place",
			ref = view,
			w_full = true,
			h_full = true,
			offset = offset,
			scrollbar = scrollbar(8),
			scroll_padding = { top = BAR + 6, bottom = 24 } :: any,
			on_wheel = function()
				want = nil
				return nil
			end,
			ui.column {
				w_full = true,
				pb = 28,
				on_resize = come_back,
				ui.div {
					absolute = true,
					left = 0,
					top = slim,
					w = 1,
					h = 1,
					on_visible = function(visible)
						slim_on:set(not visible)
					end,
				},
				ui.div {
					w_full = true,
					context_menu_style = menus.style,
					context_menu = function()
						return actions.menu(read)
					end,
					head.view(shape, read, offset),
				},
				actions.view(read),
				choices(read),
				ui.switch(state, {
					ready = ready,
					loading = loading,
					empty = function()
						return Note {
							id = "place-empty",
							icon = look.icon or "note",
							title = function()
								return read().empty or "There is nothing here"
							end,
							text = look.hint,
							button = if go
								then {
									id = "place-go",
									label = go.label,
									on_click = function()
										nav.open((go :: any).uri)
									end,
								}
								else nil,
						}
					end,
					error = function()
						return Note {
							id = "place-error",
							icon = "warning",
							title = "This page could not be loaded",
							text = function()
								return read().error or ""
							end,
							button = { id = "place-retry", label = "Try again", on_click = retry },
						}
					end,
				}),
			},
		},
		ui.row {
			id = "place-bar",
			absolute = true,
			left = 0,
			right = 0,
			top = 0,
			h = BAR,
			px = section.INSET,
			gap = 12,
			items = "center",
			overflow = "hidden",
			invisible = function()
				return not slim_on:get()
			end,
			opacity = ui.map(offset, { from = { slim, full }, to = { 0, 1 }, clamp = true }),
			ui.div { absolute = true, left = 0, right = 0, top = 0, bottom = 0, bg = "$app.bar", backdrop_blur = 28 },
			ui.show(function()
				return actions.plays(read())
			end, function()
				return actions.play_button(read, 34, "place-bar-play")
			end),
			ui.text {
				function()
					return read().title
				end,
				literal = true,
				grow = 1,
				basis = 0,
				min_w = 0,
				truncate = true,
				align = "left",
				text_size = "$type.16",
				weight = 650,
			},
		},
	}
end)
