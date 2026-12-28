-- A picture that fades in once it is there. One that is already in memory
-- shows at once, so scrolling back never blinks. With no picture, or one
-- that fails, a quiet note stands in its place.

local format = require("../format")
local Icon = require("./icon")
local motion = require("./motion")
local own = require("./own")

export type Props = {
	src: (() -> string?)?,
	size: number,
	-- As wide as what holds it, and square; `size` is then about how wide.
	fluid: boolean?,
	-- As high as what holds it too, which is square itself.
	boxed: boolean?,
	rounded: number?,
	-- What stands in for a missing picture.
	icon: string?,
	-- Its ground, a colour, in place of the plain one.
	fill: string?,
	-- The kind of a place that has a picture of our own (own.luau), which
	-- then stands in place of any other. Other kinds change nothing.
	own: string?,
	shadow: any?,
	label: string?,
	id: string?,
	hidden: any?,
	queries: any?,
}

-- Pictures shown before in this session: they don't fade a second time.
local seen: { [string]: boolean } = {}

return function(props: Props): Node
	local ours = if props.own then own[props.own] else nil
	-- An empty address is no picture either.
	local function source(): string?
		local src = if props.src and not ours then props.src() else nil
		return if src ~= "" then src else nil
	end
	local first = source()
	local at_once = first ~= nil and seen[first] == true
	local shown = ui.use_state(at_once)
	local failed = ui.use_state(false)
	local size = props.size
	local w: any = if props.fluid then nil else size
	local fill = if ours then ours.color else props.fill
	local deep, pale = format.alpha(fill, 1), format.alpha(fill, 0.5)
	return ui.overlay {
		id = props.id,
		class = if ours then `{props.own}-cover` else nil,
		w = w,
		h = w,
		w_full = props.fluid,
		h_full = props.boxed,
		aspect = if props.fluid and not props.boxed then 1 else nil,
		shrink = 0,
		rounded = props.rounded or 5,
		overflow = "hidden",
		bg = if deep then nil else "$app.well",
		gradient = if fill and deep and pale
			then { angle = 135, stops = { { 0, deep }, { 1, pale } } }
			else nil,
		shadow = props.shadow,
		hidden = props.hidden,
		queries = props.queries,
		ui.show(function()
			return source() == nil or failed:get()
		end, function()
			return ui.row {
				w_full = true,
				h_full = true,
				items = "center",
				justify = "center",
				color = if fill then "#ffffff" else "$text.primary",
				opacity = if fill then 0.95 else 0.4,
				Icon { if ours then ours.icon else props.icon or "note", size = math.round(math.min(size * 0.46, 64)) },
			}
		end),
		ui.image {
			w = w,
			h = w,
			w_full = props.fluid,
			h_full = props.fluid,
			fit = "cover",
			label = props.label,
			-- What it stands beside says its name already.
			aria_hidden = props.label == nil,
			src = function()
				return source() or ""
			end,
			opacity = if at_once
				then 1
				else ui.tween(shown, { from = 0, to = 1, duration = if motion.reduced_now() then motion.FAST else 220 }),
			on_load = function()
				local src = source()
				if src then
					seen[src] = true
				end
				failed:set(false)
				shown:set(true)
			end,
			on_error = function()
				failed:set(true)
			end,
		},
	}
end
