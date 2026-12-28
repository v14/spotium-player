-- The listener's background (docs/bridge/background.md): behind the whole
-- window, or behind Home alone.

local B = require("../bridge")
local background = require("../ds/background")
local ink = require("../ds/ink")
local legible = require("../ds/legible")
local nav = require("./nav")
local worn = require("../ds/look")

local M = {}

-- The softest a picture gets, in points. The slider's lower half is for
-- small steps.
local MOST = 60
-- A cover is small and full of words: it is never shown sharp.
local COVER = 26

function M.points(kind: string, blur: number): number
	local soft = blur * blur
	return if kind == "playing" then COVER + soft * (MOST - COVER) else soft * MOST
end

-- What the chosen background looks like, or nil while there is no picture
-- to show.
function M.look(): background.Look?
	local now = B.background:get()
	if not now then
		return nil
	end
	local blur = M.points(now.kind, now.blur)
	local picture, cover = now.picture, now.cover
	if now.kind == "image" and picture and picture.src then
		return {
			src = picture.src,
			light = picture.light,
			dark = picture.dark,
			effect = now.effect,
			blur = blur,
			x = now.x,
			y = now.y,
			zoom = now.zoom,
		}
	elseif now.kind == "playing" and cover then
		return { src = cover.src, light = cover.light, dark = cover.dark, effect = now.effect, blur = blur }
	end
	return nil
end

local function shown(where: string): () -> background.Look?
	return function()
		local now = B.background:get()
		return if now and now.where == where then M.look() else nil
	end
end

local function dim(): number
	local now = B.background:get()
	return if now then now.dim else 0
end

local function failed(look: background.Look)
	local now = B.background:peek()
	local picture = if now then now.picture else nil
	if picture and picture.src == look.src then
		B.send("background_failed", { id = picture.id })
	end
end

local PANELS = "app.panel"

-- Behind everything. Whatever is read stands on a panel.
function M.window(): Node
	return background.Layer { id = "background", look = shown("window"), panels = PANELS, dim = dim, on_fail = failed }
end

-- Behind Home, in the page's own card.
function M.home(): Node
	return ui.div {
		absolute = true,
		left = 0,
		top = 0,
		w_full = true,
		h_full = true,
		pointer_events = "none",
		hidden = function()
			return nav.current:get() ~= B.HOME
		end,
		background.Layer {
			id = "home-background",
			look = shown("home"),
			ground = "app.page",
			dim = dim,
			on_fail = failed,
		},
	}
end

-- `token`, at least `least` of it, and as much over the window's picture as
-- text on it needs. nil while there is no such picture.
local function over(token: string, least: number?): string?
	local look = shown("window")()
	local own = legible.token(token)
	if not (look and own) then
		return nil
	end
	local under = background.cover(look, "background", PANELS, dim())
	return ink.write(own.color, math.max(background.need(look, token, { under = { token = "background", covers = under } }), least or own.alpha))
end

-- The page's ground: whole, or just enough of it for a list of songs.
local page = ui.computed(function(): string
	return over("app.page", 0.4) or "$app.page"
end)

local bars = ui.computed(function(): string?
	return over("app.bars")
end)

function M.page(): string
	return page:get()
end

-- The tint of the bars of glass at the window's top and foot: the theme's
-- own, or as much as their buttons need while a picture lies behind them.
function M.bars(): any
	return bars:get() or worn.bars()
end

return M
