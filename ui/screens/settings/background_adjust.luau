-- Placing the listener's picture: the frame has the window's shape, and
-- what shows in it is what shows behind the window. Dragging moves the
-- picture, the slider and the wheel enlarge it. Only "Done" keeps it.

local B = require("../../bridge")
local Button = require("../../ds/button")
local Slider = require("../../ds/slider")
local background = require("../../ds/background")

local M = {}

local MOST = 4
-- The largest the frame gets, in points.
local WIDE, HIGH = 480, 340

type Place = { x: number, y: number, zoom: number }
type Picture = { id: string, src: string, width: number, height: number }

local open = ui.state("background-adjust", false)

function M.open()
	open:set(true)
end

local function close()
	open:set(false)
end

-- A length that fits `WIDE` by `HIGH` in the window's shape.
function M.frame(width: number, height: number): (number, number)
	local shape = math.max(width, 1) / math.max(height, 1)
	local w = math.min(WIDE, HIGH * shape)
	return math.round(w), math.round(w / shape)
end

-- How far a picture sticks out of the frame at a zoom, each way.
local function spare(picture: Picture, w: number, h: number, zoom: number): (number, number)
	local by = math.max(w / math.max(picture.width, 1), h / math.max(picture.height, 1)) * zoom
	return picture.width * by - w, picture.height * by - h
end

-- Moved by so many points of the frame.
function M.moved(place: Place, picture: Picture, w: number, h: number, dx: number, dy: number): Place
	local over_x, over_y = spare(picture, w, h, place.zoom)
	return {
		x = if over_x > 0.5 then math.clamp(place.x - dx / over_x, 0, 1) else place.x,
		y = if over_y > 0.5 then math.clamp(place.y - dy / over_y, 0, 1) else place.y,
		zoom = place.zoom,
	}
end

-- Enlarged about the frame's middle: what is there stays there.
function M.zoomed(place: Place, picture: Picture, w: number, h: number, zoom: number): Place
	zoom = math.clamp(zoom, 1, MOST)
	local was_x, was_y = spare(picture, w, h, place.zoom)
	local is_x, is_y = spare(picture, w, h, zoom)
	local function kept(at: number, was: number, is: number, size: number): number
		if is <= 0.5 then
			return at
		end
		local middle = (at * was + size / 2) / (was + size)
		return math.clamp((middle * (is + size) - size / 2) / is, 0, 1)
	end
	return { x = kept(place.x, was_x, is_x, w), y = kept(place.y, was_y, is_y, h), zoom = zoom }
end

local Adjust = ui.component(function(props: { picture: Picture, start: Place }): Node
	local picture = props.picture
	local size = ui.window.size:peek()
	local w, h = M.frame(size.width, size.height)
	local place = ui.use_state(props.start)
	local at = ui.use_state((props.start.zoom - 1) / (MOST - 1))
	local held = ui.use_state(false)

	local function zoom(to: number)
		place:set(M.zoomed(place:peek(), picture, w, h, to))
		at:set((place:peek().zoom - 1) / (MOST - 1))
	end
	local function move(dx: number, dy: number)
		place:set(M.moved(place:peek(), picture, w, h, dx, dy))
	end
	local NUDGE: { [string]: { number } } = {
		ArrowLeft = { 1, 0 },
		ArrowRight = { -1, 0 },
		ArrowUp = { 0, 1 },
		ArrowDown = { 0, -1 },
	}

	return ui.column {
		w_full = true,
		gap = 16,
		ui.column {
			gap = 4,
			ui.text { "Adjust image", heading = 2, text_size = "$type.18", weight = 700, letter_spacing = -0.2, align = "left" },
			ui.text {
				"Drag to move it, scroll to zoom.",
				text_size = "$type.12.5",
				color = "$text.secondary",
				align = "left",
			},
		},
		ui.row {
			w_full = true,
			justify = "center",
			ui.overlay {
				id = "background-frame",
				role = "group",
				label = "The image. The arrow keys move it, plus and minus zoom.",
				focusable = true,
				focus_on_press = false,
				w = w,
				h = h,
				shrink = 0,
				rounded = 10,
				overflow = "hidden",
				bg = "$app.well",
				border = 1,
				border_over = true,
				border_color = "$border.strong",
				cursor = function()
					return if held:get() then "grabbing" else "grab"
				end,
				on_press = function(_)
					held:set(true)
				end,
				on_pointer_move = function(e)
					if held:peek() then
						move(e.dx or 0, e.dy or 0)
					end
				end,
				on_release = function(_)
					held:set(false)
				end,
				on_wheel = function(e)
					-- Down the page is away from the picture.
					zoom(place:peek().zoom * math.exp(-e.dy / 240))
					return true
				end,
				on_key = function(e)
					local by = NUDGE[e.key]
					if by then
						move(by[1] * 16, by[2] * 16)
						return true
					elseif e.key == "+" or e.key == "=" or e.key == "-" then
						zoom(place:peek().zoom + if e.key == "-" then -0.2 else 0.2)
						return true
					end
					return nil
				end,
				background.whole(function()
					return { src = picture.src, light = 1, dark = 0 }
				end),
				background.placed(function()
					local now = place:get()
					return { src = picture.src, light = 1, dark = 0, x = now.x, y = now.y, zoom = now.zoom }
				end),
			},
		},
		ui.row {
			w_full = true,
			gap = 12,
			items = "center",
			ui.text { "Zoom", text_size = "$type.13", color = "$text.secondary" },
			Slider {
				id = "background-zoom",
				label = "Zoom",
				at = at,
				value = function()
					return at:get()
				end,
				value_text = function()
					return string.format("%.1f times", place:get().zoom)
				end,
				on_drag = function(to)
					zoom(1 + to * (MOST - 1))
				end,
			},
		},
		ui.row {
			w_full = true,
			pt = 4,
			gap = 8,
			justify = "end",
			Button { id = "background-adjust-cancel", label = "Cancel", on_click = close },
			Button {
				id = "background-adjust-done",
				label = "Done",
				tone = "primary",
				on_click = function()
					local now = place:peek()
					B.send("background_place", { x = now.x, y = now.y, zoom = now.zoom })
					close()
				end,
			},
		},
	}
end)

function M.view(): Node
	return ui.div {
		absolute = true,
		w = 0,
		h = 0,
		ui.modal {
			open = open,
			on_close = close,
			label = "Adjust image",
			w = WIDE + 40,
			p = 20,
			rounded = 16,
			bg = "$app.menu",
			border = 1,
			border_color = "$border",
			shadow = "$shadow.lg",
			build = function()
				local now = B.background:peek()
				local picture = if now then now.picture else nil
				if not (now and picture and picture.src) then
					return ui.div {}
				end
				return Adjust {
					picture = { id = picture.id, src = picture.src, width = picture.width, height = picture.height },
					start = { x = now.x, y = now.y, zoom = now.zoom },
				}
			end,
		},
	}
end

return M
