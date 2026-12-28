-- The top of a page: its picture or cover, and its words. It is as tall
-- with a wide picture as with a cover, so nothing under it moves when one
-- arrives or fails.

local B = require("../bridge")
local Cover = require("../ds/cover")
local IconButton = require("../ds/icon_button")
local dialogs = require("./dialogs")
local flight = require("./flight")
local format = require("../format")
local head = require("./head")
local keeps = require("./keeps")
local TextLink = require("../ds/text_link")
local local_files = require("./local_files")
local menus = require("./menus")
local motion = require("../ds/motion")
local nav = require("./nav")
local now = require("./now")
local own = require("../ds/own")
local skeleton = require("../ds/skeleton")

local M = {}

-- How far its colour or picture reaches, under what follows it.
local function reach(): number
	return head.height:get() + 110
end

-- The page this header was built for. While another takes its place, it
-- keeps showing its own.
local function reader(): () -> B.Page
	local page = B.page:peek() :: B.Page
	local uri = page.uri
	return function()
		local latest = B.page:get()
		if latest and latest.uri == uri then
			page = latest
		end
		return page
	end
end
M.reader = reader

function M.play_button(size: number, id: string?): Node
	return IconButton {
		id = id,
		icon = function()
			return if now.here:get() and now.playing:get() then "pause" else "play"
		end,
		label = function()
			return if now.here:get() and now.playing:get() then "Pause" else "Play"
		end,
		tone = "primary",
		size = size,
		glyph = math.round(size * 0.46),
		disabled = function()
			local page = B.page:get()
			return page == nil or (page.total == 0 and not page.is_dj) or page.error ~= nil
		end,
		on_click = now.toggle_page,
	}
end

-- The wide picture. It drifts slower than the page and melts into it.
local function picture(src: string, offset: State<number>, failed: State<boolean>): Node
	local loaded = ui.use_state(false)
	local drift = not motion.reduced_now()
	return ui.div {
		id = "header-picture",
		absolute = true,
		left = 0,
		right = 0,
		top = 0,
		h = reach,
		overflow = "hidden",
		pointer_events = "none",
		mask_gradient = {
			angle = 180,
			stops = {
				{ 0, "#000000ff" },
				{ 0.3, "#000000f0" },
				{ 0.5, "#000000b0" },
				{ 0.7, "#00000055" },
				{ 0.87, "#00000018" },
				{ 1, "#00000000" },
			},
		},
		ui.image {
			src = src,
			aria_hidden = true,
			w_full = true,
			h_full = true,
			fit = "cover",
			y = if drift
				then ui.map(offset, { from = { 0, 300 }, to = { 0, 114 }, clamp = true })
				else 0,
			opacity = ui.tween(loaded, { from = 0, to = 1, duration = if drift then 420 else motion.FAST }),
			on_load = function()
				loaded:set(true)
			end,
			on_error = function()
				failed:set(true)
			end,
		},
		-- Keeps the title readable over any picture, pale or dark.
		ui.div {
			absolute = true,
			top = 0,
			left = 0,
			right = 0,
			bottom = 0,
			bg = "$app.wash",
			mask_gradient = {
				angle = 180,
				stops = { { 0.12, "#00000000" }, { 0.44, "#000000a0" }, { 0.7, "#000000ff" } },
			},
		},
	}
end

local LABELS: { [string]: string } = {
	playlist = "Playlist",
	liked = "Playlist",
	["local"] = "Playlist",
	album = "Album",
	artist = "Artist",
	show = "Podcast",
}

-- What the page is. The app may know it closer: a single, a public playlist.
local function kind_of(page: B.Page): string?
	return page.kind_label or if page.is_dj then nil else LABELS[page.kind]
end

-- A name of no letters says nobody's: it takes a face beside it.
local function nameless(name: string?): boolean
	return name ~= nil and not name:find("[%w\128-\255]")
end

local function dot(): Node
	return ui.text { "•", text_size = "$type.13", color = "$text.tertiary" }
end

local function meta(read: () -> B.Page): Node
	return ui.row {
		h = 22,
		gap = 6,
		w_full = true,
		items = "center",
		text_size = "$type.13",
		ui.show(function()
			return read().owner ~= nil and read().kind ~= "artist"
		end, function()
			return ui.row {
				gap = 7,
				items = "center",
				min_w = 0,
				ui.show(function()
					return read().owner_image ~= nil or nameless(read().owner)
				end, function()
					return Cover {
						src = function()
							return read().owner_image
						end,
						size = 20,
						rounded = 10,
						icon = "person",
					}
				end),
				TextLink {
					id = "page-owner",
					read = function()
						return read().owner or ""
					end,
					weight = 600,
					color = "$text.primary",
					-- An album leads to its artist.
					go = function()
						local uri = read().artist_uri
						return if uri
							then function()
								nav.open(uri)
							end
							else nil
					end,
				},
				if read().is_dj then nil else dot(),
			}
		end),
		ui.text {
			function()
				local page = read()
				if page.is_dj then
					return ""
				elseif page.kind == "artist" then
					local artist = B.artist:get()
					local many = if artist and artist.uri == page.uri then artist.listeners else nil
					return if many then `{format.count(many)} monthly listeners` else ""
				end
				local text = if page.kind == "show"
					then (if page.total == 1 then "1 episode" else `{format.count(page.total)} episodes`)
					else format.songs(page.total)
				if page.year then
					text = `{page.year} • {text}`
				end
				-- The length is the whole page's, so not of what a filter leaves.
				return if page.duration_ms and page.duration_ms > 0 and page.filter == ""
					then `{text}, {format.length(page.duration_ms)}`
					else text
			end,
			id = "page-count",
			literal = true,
			shrink = 0,
			color = "$text.secondary",
		},
		if read().kind == "local"
			then ui.show(function()
				return local_files.hours() ~= nil
			end, function()
				return ui.row {
					gap = 6,
					min_w = 0,
					shrink = 1,
					items = "center",
					dot(),
					ui.text {
						function()
							return local_files.hours() or ""
						end,
						id = "local-hours",
						literal = true,
						min_w = 0,
						truncate = true,
						color = "$text.secondary",
					},
				}
			end)
			else nil,
	}
end

-- `beside` says whether a cover stands there too.
local function words(read: () -> B.Page, beside: () -> boolean): Node
	return ui.column {
		grow = 1,
		basis = 0,
		min_w = 0,
		gap = 6,
		justify = "end",
		h = head.cover,
		layout = "position",
		layout_duration = motion.ms(motion.SLOW),
		layout_ease = motion.OUT,
		head.kind(function()
			return if read().title ~= "" then kind_of(read()) else nil
		end, "page-kind"),
		ui.show(function()
			return read().title ~= ""
		end, function()
			return ui.presence(function()
				return read().title
			end, function(title)
				local function edits(): boolean
					return read().mine == true
				end
				return head.title(title, function()
					return head.room(beside())
				end, function()
					-- The kind over it, the count under it, and the words between.
					local told = (read().description or "") ~= ""
					return head.cover:get() + 14 - 54 - (if told then 24 else 0)
				end, {
					id = "page-title",
					cursor = function()
						return if edits() then "pointer" else "default"
					end,
					on_click = function()
						local page = read()
						if edits() then
							dialogs.edit(page.uri, page.title, page.image)
						end
					end,
				})
			end, { w_full = true, min_w = 0 })
		end, skeleton.bar { w = 260, h = 34, rounded = 8 }),
		ui.show(function()
			return (read().description or "") ~= ""
		end, function()
			return ui.text {
				function()
					return read().description or ""
				end,
				id = "page-description",
				literal = true,
				w_full = true,
				max_w = 640,
				lines = function()
					return if head.cover:get() < 190 then 1 else 2
				end,
				truncate = true,
				align = "left",
				text_size = "$type.13",
				line_height = "$line.18",
				color = "$text.secondary",
			}
		end),
		ui.show(function()
			return read().loading
		end, function()
			return ui.row {
				h = 22,
				items = "center",
				opacity = skeleton.breath(),
				skeleton.bar { w = 170, h = 10 },
			}
		end, function()
			return meta(read)
		end),
	}
end

M.view = ui.component(function(props: { offset: State<number> }): Node
	local read = reader()
	local failed = ui.use_state(false)
	local wide = ui.computed(function(): string?
		return if failed:get() then nil else read().header_image
	end)
	return ui.overlay {
		id = "page-header",
		context_menu_style = menus.style,
		context_menu = function(): { Node }?
			local page = read()
			return if page.title ~= "" and not page.is_dj then menus.place(page.uri, page.title, page.kind, page.image, page.saved) else nil
		end,
		w_full = true,
		h = head.height,
		overflow = "visible",
		ui.show(function()
			return wide:get() == nil
		end, function()
			return head.tint(function()
				local page = read()
				local ours = own[page.kind]
				return if ours then ours.color else page.color
			end, reach)
		end),
		ui.presence(wide, function(src)
			return picture(src, props.offset, failed)
		end, {
			absolute = true,
			left = 0,
			right = 0,
			top = 0,
			h = reach,
			pointer_events = "none",
			exit = motion.fade(0),
		}),
		ui.column {
			w_full = true,
			h = head.height,
			pt = head.TOP,
			px = head.SIDE,
			ui.row {
				w_full = true,
				h = head.cover,
				gap = head.GAP,
				items = "end",
				ui.show(function()
					return wide:get() == nil
				end, function()
					return ui.div {
						w = head.cover,
						h = head.cover,
						shrink = 0,
						on_mount = function()
							flight.land(read().uri)
						end,
						-- The one in the air stands for it until it lands.
						invisible = function()
							return flight.on_its_way(read().uri)
						end,
						Cover {
						id = "page-cover",
						src = function()
							return keeps.image(read().uri, read().image) or flight.picture(read().uri)
						end,
						size = 188,
						fluid = true,
						rounded = if read().kind == "artist" then 116 else 8,
						shadow = "$shadow.lg",
						icon = if read().kind == "artist" then "person" elseif read().kind == "show" then "podcast" else "note",
						own = read().kind,
						},
					}
				end),
				words(read, function()
					return wide:get() == nil
				end),
			},
		},
	}
end)

return M
