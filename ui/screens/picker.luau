-- Adding songs to several playlists at once: tick them, then add.

local B = require("../bridge")
local Button = require("../ds/button")
local Cover = require("../ds/cover")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local dialogs = require("./dialogs")
local finder = require("./finder")
local mine = require("./mine")
local songs = require("./songs")

local M = {}

type Ask = { songs: songs.Songs }
local ask = ui.state("add-to", nil :: Ask?)

local stop: (() -> ())? = nil

function M.open(picked: songs.Songs)
	stop = songs.look(picked)
	ask:set { songs = picked }
end

function M.is_open(): boolean
	return ask:peek() ~= nil
end

local function close()
	ask:set(nil)
	if stop then
		stop()
		stop = nil
	end
end

local List = ui.component(function(props: { songs: songs.Songs }): Node
	local text = ui.use_state("")
	local ticked = ui.use_state({} :: { [string]: boolean })
	local picked = props.songs
	local shown = ui.computed(function(): { finder.Item }
		local _ = B.playlists:get()
		local find = text:get():lower()
		local out: { finder.Item } = {}
		for _, item in mine.playlists() do
			if find == "" or item.name:lower():find(find, 1, true) then
				out[#out + 1] = { id = item.id, label = item.name, uri = item.uri, image = item.image } :: any
			end
		end
		return out
	end)
	local function count(): number
		local n = 0
		for _ in ticked:get() do
			n += 1
		end
		return n
	end
	local function add()
		-- In the library's order.
		local into = {}
		for _, item in mine.playlists() do
			if ticked:peek()[item.uri] then
				table.insert(into, item.uri)
			end
		end
		if #into > 0 then
			songs.send("playlist_add", picked, { playlists = into })
		end
		close()
	end
	-- What a playlist has of them already.
	local many = songs.count(picked)
	local function has(uri: string): string
		local n = songs.held(uri)
		return if n == 0 then "" elseif many == 1 then "Already added" elseif n >= many then "Has all of them" else `Has {n} of {many}`
	end
	local out: any = {
		w_full = true,
		on_key = function(e: any): boolean?
			if e.key == "Enter" and e.cmd and count() > 0 then
				add()
				return true
			end
			return nil
		end,
	}
	local parts = finder.view({
			id = "add-to",
			label = "Find a playlist",
			text = text,
			items = shown,
			height = 48,
			most = 7,
			around = 122,
			none = function()
				return if text:get() == "" then "You have no playlists of your own yet" else `No playlists match “{text:get()}”`
			end,
			checked = function(item: any)
				return ticked:get()[item.uri] == true
			end,
			choose = function(item: any, held)
				if held.cmd and count() > 0 then
					add()
					return
				end
				local now = table.clone(ticked:peek())
				now[item.uri] = if now[item.uri] then nil else true
				ticked:set(now)
			end,
			row = function(item: any, live: any)
				local function on(): boolean
					return ticked:get()[item.uri] == true
				end
				return ui.row {
					w_full = true,
					gap = 12,
					items = "center",
					Cover {
						src = function()
							return live:get().image
						end,
						size = 34,
					},
					ui.column {
						grow = 1,
						basis = 0,
						min_w = 0,
						gap = 2,
						items = "start",
						ui.text {
							item.label,
							literal = true,
							w_full = true,
							truncate = true,
							align = "left",
							text_size = "$type.14",
							weight = 500,
						},
						ui.show(function()
							return has(item.uri) ~= ""
						end, function()
							return ui.text {
								function()
									return has(item.uri)
								end,
								text_size = "$type.12",
								color = "$text.secondary",
							}
						end),
					},
					ui.row {
						w = 20,
						h = 20,
						shrink = 0,
						items = "center",
						justify = "center",
						rounded = 10,
						border = function()
							return if on() then 0 else 1.5
						end,
						border_color = "$border.strong",
						bg = function()
							return if on() then "$app.primary" else "transparent"
						end,
						ui.show(on, function()
							return Icon { "check", size = 13, color = "$app.primary.text" }
						end),
					},
				}
			end,
		} :: finder.Props)
	for i, node in parts do
		out[i] = node
	end
	table.insert(out, ui.div { w_full = true, h = 1, shrink = 0, bg = "$border.subtle" })
	table.insert(out, ui.row {
		w_full = true,
		p = 12,
		gap = 8,
		items = "center",
		-- A new one takes only songs whose addresses are known.
		if picked.uris
			then Button {
				id = "add-to-new",
				label = "New playlist",
				on_click = function()
					close()
					dialogs.create(picked.uris)
				end,
			}
			else nil,
		ui.div { grow = 1 },
		Button { id = "add-to-cancel", label = "Cancel", on_click = close },
		Button {
			id = "add-to-done",
			label = "Add",
			tone = "primary",
			disabled = function()
				return count() == 0
			end,
			on_click = add,
		},
	})
	return ui.column(out)
end)

function M.view(): Node
	return ui.modal {
		open = function()
			return ask:get() ~= nil
		end,
		on_close = close,
		label = "Add to playlists",
		w = 440,
		p = 0,
		rounded = 16,
		bg = "$app.menu",
		border = 1,
		border_color = "$border",
		shadow = "$shadow.lg",
		build = function()
			local now = ask:peek() :: Ask
			return ui.column {
				w_full = true,
				ui.column {
					px = 18,
					pt = 16,
					gap = 2,
					ui.text { "Add to playlists", heading = 2, text_size = "$type.16", weight = 700, letter_spacing = -0.2 },
					ui.text {
						if songs.count(now.songs) == 1 then "1 song" else `{songs.count(now.songs)} songs`,
						text_size = "$type.12.5",
						color = "$text.secondary",
					},
				},
				List { songs = now.songs },
			}
		end,
	}
end

-- The plus beside a heart.
function M.button(id: string, read: () -> string?): Node
	return IconButton {
		id = id,
		icon = "add-circle",
		label = "Add to playlists",
		size = 32,
		glyph = 17,
		invisible = function()
			return read() == nil
		end,
		on_click = function()
			local uri = read()
			if uri then
				M.open { uris = { uri } }
			end
		end,
	}
end

return M
