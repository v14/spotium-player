-- The background in the demo: three pictures drawn for it, and the covers
-- of the invented songs.
--
--     zgx run demo.luau dunes busy ascii home

local B = require("../bridge")

local M = {}

type Kept = { width: number, height: number, light: number, dark: number }
local PICTURES: { [string]: Kept } = {
	dark = { width = 1920, height = 1200, light = 0.263, dark = 0.054 },
	bright = { width = 1920, height = 1200, light = 1, dark = 0.527 },
	busy = { width = 1920, height = 1200, light = 0.96, dark = 0.089 },
}

local kept = 0

local function change(changes: { [string]: any })
	local now: any = table.clone(B.background:peek() or {})
	for key, value in changes do
		now[key] = value
	end
	B.background:set(now)
end

-- A picture as the app would have kept it.
function M.picture(path: string): any
	local known = PICTURES[path:match("backgrounds/(%a+)%.jpg$") or ""] or { width = 1600, height = 1200, light = 1, dark = 0 }
	kept += 1
	return { id = tostring(kept), src = path, width = known.width, height = known.height, light = known.light, dark = known.dark }
end

local function known(path: string): boolean
	local kind = (path:match("%.(%a+)$") or ""):lower()
	return table.find({ "png", "jpg", "jpeg", "gif" }, kind) ~= nil
end

function M.answers(later: (ms: number, run: () -> ()) -> any): { [string]: (arg: any) -> () }
	return {
		background_set = change,
		background_place = change,
		background_keep = function(arg)
			change { keeping = true }
			later(700, function()
				if known(arg.path) then
					local now: any = table.clone(B.background:peek() or {})
					now.kind, now.picture, now.error, now.keeping = "image", M.picture(arg.path), nil, false
					now.x, now.y, now.zoom = 0.5, 0.5, 1
					B.background:set(now)
				else
					change { keeping = false, error = "That file isn't an image Spotium can use. Choose a PNG, JPEG, GIF, WebP, BMP or TIFF." }
				end
			end)
		end,
		background_remove = function()
			local now: any = table.clone(B.background:peek() or {})
			now.picture, now.kind, now.error = nil, "none", nil
			B.background:set(now)
		end,
		background_failed = function()
			local now: any = B.background:peek()
			if now and now.picture then
				local picture = table.clone(now.picture)
				picture.src = nil
				picture.problem = "Image unavailable. Choose a replacement or remove it."
				change { picture = picture }
			end
		end,
	}
end

-- `name`: one of the pictures, "playing", or nothing.
function M.start(name: string?, effect: string?, where: string?)
	local own = PICTURES[name or ""] ~= nil
	B.background:set {
		kind = if own then "image" elseif name == "playing" then "playing" else "none",
		where = where or "window",
		effect = effect or "none",
		dim = 0.15,
		blur = 0,
		x = 0.5,
		y = 0.5,
		zoom = 1,
		picture = if own then M.picture(`demo/backgrounds/{name}.jpg`) else nil,
		keeping = false,
	}
	ui.effect(function()
		local player = B.player:get()
		local image = if player then player.image else nil
		local now = B.background:peek()
		if now and (if now.cover then now.cover.src else nil) ~= image then
			local next: any = table.clone(now)
			next.cover = if image then { src = image, light = 0.9, dark = 0.1 } else nil
			B.background:set(next)
		end
	end)
end

return M
