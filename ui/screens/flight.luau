-- A cover on its way from the card it was pressed on to the page it opens:
-- it leaves as the page comes in and lands where the page's own cover is.

local B = require("../bridge")
local Cover = require("../ds/cover")
local head = require("./head")
local motion = require("../ds/motion")

local M = {}

local TIME = 360

type Box = { x: number, y: number, w: number, h: number }
type Flight = { uri: string, image: string?, from: Box, round: boolean, to: Box? }

local flight = ui.state("flight", nil :: Flight?)
local way = ui.state("flight-way", 0)

-- Pictures of what was pressed, for a page that has none yet.
local pictures: { [string]: string } = {}

function M.picture(uri: string?): string?
	return if uri then pictures[uri] else nil
end

-- A card was pressed: `node` is its cover.
function M.leave(uri: string, image: string?, node: any, round: boolean)
	if image then
		pictures[uri] = image
	elseif uri ~= B.LIKED and uri ~= B.LOCAL then
		return
	end
	if motion.reduced_now() or node == nil then
		return
	end
	local box = ui.window_rect(node)
	if not box then
		return
	end
	way:set(0)
	local mine: Flight = { uri = uri, image = image, round = round, from = { x = box.x, y = box.y, w = box.width, h = box.height } }
	flight:set(mine)
	-- A page that is long in coming is not waited for.
	ui.after(700, function()
		local now = flight:peek()
		if now and now.uri == uri and now.to == nil then
			flight:set(nil)
		end
	end)
end

-- What the pages stand in. It keeps still while they come and go.
M.ground = ui.ref()

-- The page's own cover is up.
function M.land(uri: string)
	local now = flight:peek()
	if not now or now.uri ~= uri or now.to then
		return
	end
	local node: any = M.ground:peek()
	local box = if node then ui.window_rect(node) else nil
	if not box or box.width == 0 then
		flight:set(nil)
		return
	end
	local on = table.clone(now)
	local size = head.cover:peek()
	on.to = { x = box.x + head.SIDE, y = box.y + head.TOP, w = size, h = size }
	flight:set(on)
	anime.animate(way, {
		value = 1,
		duration = TIME,
		ease = motion.OUT,
		onComplete = function()
			local last = flight:peek()
			if last and last.uri == uri then
				flight:set(nil)
			end
		end,
	})
end

-- Whether a page's own cover waits for the one in the air.
function M.on_its_way(uri: string?): boolean
	local now = flight:get()
	return now ~= nil and now.uri == uri
end

function M.view(): Node
	return ui.show(function()
		local now = flight:get()
		return now ~= nil and now.to ~= nil
	end, function()
		local now = flight:peek() :: Flight
		local from, to = now.from, now.to :: Box
		local size = to.w
		local small = from.w / to.w
		return ui.div {
			absolute = true,
			left = to.x,
			top = to.y,
			w = size,
			h = size,
			pointer_events = "none",
			aria_hidden = true,
			origin = { 0, 0 },
			scale = ui.map(way, { from = { 0, 1 }, to = { small, 1 }, clamp = true }),
			x = ui.map(way, { from = { 0, 1 }, to = { from.x - to.x, 0 }, clamp = true }),
			y = ui.map(way, { from = { 0, 1 }, to = { from.y - to.y, 0 }, clamp = true }),
			Cover {
				src = function()
					return now.image
				end,
				own = if now.uri == B.LIKED then "liked" elseif now.uri == B.LOCAL then "local" else nil,
				size = size,
				rounded = if now.round then size / 2 else 8,
				shadow = "$shadow.lg",
			},
		}
	end)
end

return M
