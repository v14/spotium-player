-- A picture that fills the box it is put in, with an effect over it and as
-- much of the theme's own background as text needs. The window's background
-- is one (screens/backdrop.luau), and so may a full screen player's be:
--
--     Background { look = function() return { src = …, light = …, dark = … } end }
--
-- A picture that changes fades over the one before. It costs nothing at
-- rest: the picture is blurred once and then kept as it is, and nothing here
-- reads the time.

local effects = require("./background_effects")
local ink = require("./ink")
local legible = require("./legible")
local motion = require("./motion")

export type Look = {
	src: string,
	-- Its lightest and darkest parts, as greys from 0 to 1.
	light: number,
	dark: number,
	-- One of `background_effects`.
	effect: string?,
	-- In points.
	blur: number?,
	-- Which part shows, 0 to 1 each way, and how much larger than it has to
	-- be to cover the box.
	x: number?,
	y: number?,
	zoom: number?,
}

export type Props = {
	look: () -> Look?,
	-- The token laid over the picture.
	ground: string?,
	-- The see-through token of the panels all text stands on, where none
	-- stands on the picture itself: they do their part of holding it back.
	panels: string?,
	-- 0 to 1: how far past what reading needs it is dimmed.
	dim: (() -> number)?,
	-- The picture with nothing of the theme over it: a preview.
	bare: boolean?,
	-- A picture that could not be drawn.
	on_fail: ((look: Look) -> ())?,
	id: string?,
	hidden: any?,
	queries: any?,
}

local M = {}

local FADE = 400
-- A large file says its size before it has been decoded: this much later it
-- is there to fade in. If not, the frame that shows it waits for it, as a
-- blur keeps what it was first drawn with, be it nothing.
local READ = 120
-- A picture is decoded a little larger than it lies, so that a window drawn
-- wider does not have it decoded again at every point.
local STEP = 480
-- Even a picture that needs none is held back a little, so that panels and
-- text stand off it.
local LEAST, BESIDE = 0.45, 0.12
-- The most that lights and darks may differ under text, as greys: more is
-- readable by numbers and tiring to read.
local CALM = 0.14

-- What each kind of text has to reach: 4.5 for the small ones, and a little
-- for colours, which are reckoned as greys here.
local READ_AS: { [string]: number } = { ["text.primary"] = 7, ["text.secondary"] = 4.7, ["text.tertiary"] = 5.2, accent = 4.7 }

type Layers = {
	-- What lies over the picture already: a token, and how much of it.
	under: { token: string, covers: number }?,
	-- The see-through token the text stands on, over the ground.
	panel: string?,
}

-- What is left to do under a panel, or on it, that covers so much.
local function rest(need: number, covers: number): number
	return math.clamp(1 - (1 - need) / math.max(1 - covers, 0.001), 0, 1)
end

-- How much of a ground's colour has to lie between a picture and text, 0
-- to 1. Follows the theme.
function M.need(look: Look, ground: string, layers: Layers?): number
	local own = legible.token(ground)
	if not own then
		return 1
	end
	local goals: { legible.Goal } = {}
	for token, contrast in READ_AS do
		local text = legible.token(token)
		if text then
			table.insert(goals, { text = text, contrast = contrast, least = if token == "accent" then nil else 4.5 })
		end
	end
	local under = if layers then layers.under else nil
	local below = if under then legible.token(under.token) else nil
	local covers = if under then under.covers else 0
	local panel = if layers and layers.panel then legible.token(layers.panel) else nil
	local effect = effects.get(look.effect)
	local dark, light = effect.dark(look.dark), effect.light(look.light)
	local ends: { ink.Color } = {}
	for i, grey in { dark, light } do
		local bare: ink.Color = { grey * 255, grey * 255, grey * 255 }
		ends[i] = if below then ink.mix(bare, below.color, covers) else bare
	end
	local soft = 1 + (look.blur or 0) / 12
	local calm = rest(1 - CALM * soft / math.max(light - dark, 0.01), covers)
	-- As it is, and in a row that is chosen.
	local above: { legible.Text } = {}
	if panel then
		calm = rest(calm, panel.alpha)
		table.insert(above, panel)
	end
	local still = legible.cover(own.color, ends, goals, above)
	local wash = legible.token("app.selected")
	if wash then
		table.insert(above, wash)
	end
	return math.max(still, legible.cover(own.color, ends, goals, above), calm)
end

-- How much of its ground a layer lays over a picture.
function M.cover(look: Look, ground: string, panels: string?, dim: number): number
	local need = math.max(M.need(look, ground, { panel = panels }), if panels then BESIDE else LEAST)
	return need + (1 - need) * math.clamp(dim, 0, 1) * 0.9
end

-- `state`: "loading", then "up", and "going" once there is no picture.
type Entry = { key: number, look: Look, state: string }

local function percent(x: number): string
	return string.format("%.3f%%", x * 100)
end

-- The picture alone, placed and enlarged.
local function placed(look: () -> Look, decode: ("sync" | "async")?): Node
	local function zoom(): number
		return math.max(look().zoom or 1, 1)
	end
	return ui.div {
		absolute = true,
		w = function()
			return percent(zoom())
		end,
		h = function()
			return percent(zoom())
		end,
		left = function()
			return percent(-(look().x or 0.5) * (zoom() - 1))
		end,
		top = function()
			return percent(-(look().y or 0.5) * (zoom() - 1))
		end,
		ui.image {
			w_full = true,
			h_full = true,
			fit = "cover",
			label = "",
			object_position = function()
				return { look().x or 0.5, look().y or 0.5 }
			end,
			src = function()
				return look().src
			end,
			decode = decode,
		},
	}
end

-- One corner of the picture at a size no other here goes past: it has the
-- file decoded once, off the main thread, for all of them.
local function reader(look: () -> Look, side: () -> (number, number), on_load: (() -> ())?, on_error: (() -> ())?): Node
	return ui.div {
		absolute = true,
		left = 0,
		top = 0,
		w = 1,
		h = 1,
		overflow = "hidden",
		ui.image {
			absolute = true,
			left = 0,
			top = 0,
			w = function()
				return (side())
			end,
			h = function()
				return (select(2, side()))
			end,
			fit = "cover",
			label = "",
			decode = "async",
			src = function()
				return look().src
			end,
			on_load = function(_: any)
				if on_load then
					on_load()
				end
			end,
			on_error = function(_: any)
				if on_error then
					on_error()
				end
			end,
		},
	}
end

local function picture(row: State<any>, fade: number, on_load: (() -> ())?, on_error: (() -> ())?): Node
	local function look(): Look
		return row:get().look
	end
	local function blur(): number
		return look().blur or 0
	end
	local function past(): number
		return -2 * blur()
	end
	local function up(): boolean
		return row:get().state ~= "loading"
	end
	local function side(): (number, number)
		local size, zoom = ui.window.size:get(), math.max(look().zoom or 1, 1)
		local function step(x: number): number
			return math.ceil((x + 4 * blur()) * zoom / STEP) * STEP
		end
		return step(size.width), step(size.height)
	end
	local shader = effects.get(row:peek().look.effect).shader
	return ui.div {
		absolute = true,
		left = 0,
		top = 0,
		w_full = true,
		h_full = true,
		overflow = "hidden",
		opacity = ui.tween(
			ui.computed(function()
				return row:get().state == "up"
			end),
			-- Just enough to be drawn, and so decoded, before it is seen.
			{ from = 0.003, to = 1, duration = fade }
		),
		reader(look, side, on_load, on_error),
		ui.show(up, function()
			return ui.div {
				absolute = true,
				left = 0,
				top = 0,
				w_full = true,
				h_full = true,
				overflow = "hidden",
				layer_shader = shader,
				-- Past the edges, where a blur runs out of picture.
				ui.div {
					absolute = true,
					left = past,
					top = past,
					right = past,
					bottom = past,
					blur = blur,
					placed(look, "sync"),
				},
			}
		end),
	}
end

M.Layer = ui.component(function(props: Props): Node
	local entries = ui.use_state({} :: { Entry })
	local fade = if motion.reduced_now() then motion.FAST else FADE
	local made = 0

	-- Once the top one is there, what lies under it goes.
	local function sweep()
		local now = entries:peek() :: { Entry }
		local top = 0
		for i, entry in now do
			if entry.state == "up" then
				top = i
			end
		end
		local kept = {}
		for i, entry in now do
			if i >= top and entry.state ~= "going" then
				table.insert(kept, entry)
			end
		end
		if #kept ~= #now then
			entries:set(kept)
		end
	end

	local function put(key: number, state: string)
		local now = table.clone(entries:peek() :: { Entry })
		for i, entry in now do
			if entry.key == key and entry.state == "loading" then
				now[i] = { key = key, look = entry.look, state = state }
				entries:set(now)
				ui.after(fade + 60, sweep)
			end
		end
	end

	ui.effect(function()
		local look = props.look()
		local was = entries:peek() :: { Entry }
		local last = was[#was]
		local now: { Entry } = {}
		if look and last and last.look.src == look.src and last.look.effect == look.effect then
			for i = 1, #was - 1 do
				now[i] = was[i]
			end
			table.insert(now, { key = last.key, look = look, state = if last.state == "going" then "up" else last.state })
		else
			for _, entry in was do
				-- One that never came to show is passed over.
				if entry.state ~= "loading" then
					table.insert(now, if look then entry else { key = entry.key, look = entry.look, state = "going" })
				end
			end
			if look then
				made += 1
				table.insert(now, { key = made, look = look, state = "loading" })
			end
		end
		entries:set(now)
		for _, entry in now do
			if entry.state == "going" then
				ui.after(fade + 60, sweep)
				break
			end
		end
	end)

	local ground = props.ground or "background"
	local dim = props.dim or function()
		return 0
	end
	local cover = ui.computed(function(): number
		if props.bare then
			return 0
		end
		local now = entries:get() :: { Entry }
		for i = #now, 1, -1 do
			if now[i].state == "up" then
				return M.cover(now[i].look, ground, props.panels, dim())
			end
		end
		return 0
	end)

	return ui.overlay {
		id = props.id,
		absolute = true,
		left = 0,
		top = 0,
		w_full = true,
		h_full = true,
		overflow = "hidden",
		pointer_events = "none",
		aria_hidden = true,
		hidden = props.hidden,
		queries = props.queries,
		ui.each(entries, function(entry: Entry, _: number, row: State<any>): Node
			return picture(row, fade, function()
				ui.after(READ, function()
					put(entry.key, "up")
				end)
			end, function()
				if props.on_fail then
					props.on_fail(entry.look)
				end
			end)
		end, {
			key = function(entry: Entry)
				return entry.key
			end,
			absolute = true,
			left = 0,
			top = 0,
			w_full = true,
			h_full = true,
		}),
		ui.div {
			absolute = true,
			left = 0,
			top = 0,
			w_full = true,
			h_full = true,
			bg = function()
				local own = legible.token(ground)
				return if own then ink.write(own.color) else `${ground}`
			end,
			opacity = ui.tween(cover, { duration = fade }),
		},
	}
end)

-- The picture as it lies in a box, with nothing over it: for placing it.
M.placed = placed

-- Beside `placed`, where it is enlarged by hand: the whole picture is decoded
-- at once, so that no step of it waits.
function M.whole(look: () -> Look): Node
	return reader(look, function()
		return 4096, 4096
	end)
end

return M
