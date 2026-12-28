-- What friends play, newest first, as the app tells it.

local B = require("../bridge")
local Bars = require("../ds/bars")
local Cover = require("../ds/cover")
local Icon = require("../ds/icon")
local Note = require("../ds/note")
local TextLink = require("../ds/text_link")
local library = require("./library")
local menus = require("./menus")
local nav = require("./nav")
local now = require("./now")
local scrollbar = require("../ds/scrollbar")

local M = {}

local function ago(seconds: number): string
	local minutes = seconds // 60
	if minutes < 60 then
		return `{math.max(minutes, 1)} min`
	elseif minutes < 60 * 24 then
		return `{minutes // 60} hr`
	end
	return `{minutes // (60 * 24)} d`
end

local function find(id: string): B.Friend?
	for _, one in B.friends:get() or {} do
		if one.id == id then
			return one
		end
	end
	return nil
end

local List = ui.component(function(): Node
	-- The app reads them more often while they can be seen.
	B.send("friends_shown", { on = true })
	ui.on_cleanup(function()
		B.send("friends_shown", { on = false })
	end)
	local time = ui.use_state(os.time())
	ui.every(30000, function()
		time:set(os.time())
	end)
	local ids = ui.computed(function(): { string }
		local out = {}
		for i, one in B.friends:get() or {} do
			out[i] = one.id
		end
		return out
	end)

	local function friend(id: string): Node
		local over = ui.use_state(false)
		local last = find(id) :: B.Friend
		-- What it showed last stays while its row leaves.
		local function one(): B.Friend
			return find(id) or last
		end
		local function since(): number
			return math.max(time:get() - one().at // 1000, 0)
		end
		local function live(): boolean
			return one().playing == true
		end
		local function play()
			B.send("play_song", { uri = one().uri })
		end
		return ui.row {
			id = id,
			role = "listitem",
			label = function()
				local it = one()
				return `{it.name}: {it.song}, {it.artists}`
			end,
			focusable = true,
			focus_on_press = false,
			w_full = true,
			px = 8,
			py = 9,
			gap = 12,
			items = "start",
			rounded = 8,
			hover = { bg = "$hover" },
			on_hover = function(on)
				over:set(on)
			end,
			on_double_click = play,
			on_key = function(e)
				if e.key == "Enter" then
					play()
					return true
				end
				return nil
			end,
			context_menu_style = menus.style,
			context_menu = function()
				local it = one()
				return menus.song {
					uri = it.uri,
					play = play,
					album_uri = if it.context and it.context:find("^spotify:album:") then it.context else nil,
				}
			end,
			ui.overlay {
				w = 40,
				h = 40,
				shrink = 0,
				Cover {
					src = function()
						return one().image
					end,
					size = 40,
					rounded = 20,
					icon = "person",
				},
				ui.show(over, function()
					local function sounds(): boolean
						return now.is(one().uri) and now.playing:get()
					end
					return ui.row {
						role = "button",
						label = function()
							return `{if sounds() then "Pause" else "Play"} {one().song}`
						end,
						-- With the keyboard the row itself plays.
						focusable = false,
						w = 40,
						h = 40,
						items = "center",
						justify = "center",
						rounded = 20,
						bg = "#00000080",
						on_click = function()
							now.toggle(one().uri, "song")
						end,
						Icon {
							function(): string
								return if sounds() then "pause" else "play"
							end,
							size = 18,
							color = "#ffffff",
						},
					}
				end),
			},
			ui.column {
				grow = 1,
				basis = 0,
				min_w = 0,
				gap = 2,
				ui.row {
					w_full = true,
					gap = 8,
					h = 18,
					items = "center",
					ui.div {
						grow = 1,
						basis = 0,
						min_w = 0,
						TextLink {
							size = "$type.13.5" :: any,
							weight = 600,
							color = "$text.primary",
							read = function()
								return one().name
							end,
							go = function()
								return if id:find("^spotify:user:")
									then function()
										nav.open(id)
									end
									else nil
							end,
						},
					},
					ui.show(live, function()
						return Bars {
							size = 12,
							playing = function()
								return true
							end,
						}
					end, function()
						return ui.text {
							function()
								return ago(since())
							end,
							shrink = 0,
							text_size = "$type.12",
							color = "$text.secondary",
						}
					end),
				},
				ui.text {
					function()
						local it = one()
						return `{it.song} · {it.artists}`
					end,
					literal = true,
					w_full = true,
					truncate = true,
					align = "left",
					text_size = "$type.12.5",
					color = function()
						return if now.is(one().uri) then "$accent" else "$text.secondary"
					end,
				},
				ui.show(function()
					return one().context ~= nil
				end, function()
					return ui.row {
						w_full = true,
						gap = 5,
						items = "center",
						ui.div {
							shrink = 0,
							Icon {
								function(): string
									local kind = (one().context or ""):match("^spotify:(%a+):")
									return if kind == "album" then "disc" elseif kind == "artist" then "person" elseif kind == "show" then "podcast" else "note"
								end,
								size = 12,
								color = "$text.tertiary",
							},
						},
						TextLink {
							size = 12,
							color = "$text.tertiary",
							read = function()
								local context = one().context or ""
								local name = one().context_name or library.name(context)
								local kind = context:match("^spotify:(%a+):")
								return if name then name elseif kind == "album" then "Open album" elseif kind == "artist" then "Open artist" else "Open playlist"
							end,
							go = function()
								local context = one().context
								return if context
									then function()
										nav.open(context)
									end
									else nil
							end,
						},
					}
				end),
			},
		}
	end

	return ui.scroll {
		id = "friends",
		grow = 1,
		basis = 0,
		w_full = true,
		scrollbar = scrollbar(),
		ui.column {
			w_full = true,
			px = 8,
			pb = 16,
			ui.each(ids, friend, { w_full = true, role = "list", key = function(id: string)
				return id
			end }),
			ui.show(function()
				return #ids:get() == 0
			end, function()
				return Note {
					icon = "friends",
					title = "No friend activity",
					text = "What your friends play shows up here.",
					small = true,
				}
			end),
		},
	}
end)

function M.view(): Node
	return List {}
end

return M
