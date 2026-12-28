-- A podcast's rating, beside what one does with its page, and the stars to
-- give it.

local B = require("../bridge")
local Button = require("../ds/button")
local Icon = require("../ds/icon")
local format = require("../format")
local sheet = require("./sheet")

local M = {}

local asking = ui.state("rating-open", nil :: string?)

local function about(uri: string): B.Rating?
	local rating: B.Rating? = B.rating:get()
	return if rating and rating.uri == uri then rating else nil
end

local function average(rating: B.Rating): string
	return if rating.average and rating.total > 0 then string.format("%.1f", rating.average) else "Rate"
end

function M.pill(uri: string): Node
	return ui.show(function()
		return about(uri) ~= nil
	end, function()
		local function can(): boolean
			local rating = about(uri)
			return rating ~= nil and rating.can_rate
		end
		local function press()
			if can() then
				asking:set(uri)
			end
		end
		return ui.row {
			id = "rating",
			role = "button",
			label = function()
				local rating = about(uri)
				if not rating then
					return "Rating"
				elseif rating.total == 0 or not rating.average then
					return "Rate this podcast"
				end
				return `Rated {average(rating)} out of 5 by {format.count(rating.total)}`
			end,
			disabled = function()
				return not can()
			end,
			focusable = true,
			focus_on_press = false,
			h = 34,
			px = 12,
			gap = 7,
			shrink = 0,
			items = "center",
			rounded = 17,
			hover = { bg = "$hover" },
			active = { bg = "$pressed", scale = 0.97 },
			on_click = press,
			on_key = function(e)
				if e.key == "Enter" or e.key == " " then
					press()
					return true
				end
				return nil
			end,
			Icon {
				function()
					local rating = about(uri)
					return if rating and (rating.mine or (rating.average and rating.total > 0)) then "star-solid" else "star"
				end,
				size = 16,
				color = function()
					local rating = about(uri)
					return if rating and rating.mine then "$accent" else "$text.secondary"
				end,
			},
			ui.text {
				function()
					local rating = about(uri)
					return if rating then average(rating) else ""
				end,
				text_size = "$type.13",
				weight = 600,
				tabular = true,
			},
			ui.text {
				function()
					local rating = about(uri)
					return if rating and rating.total > 0 then `({format.count(rating.total)})` else ""
				end,
				text_size = "$type.12.5",
				color = "$text.secondary",
				hidden = false,
				queries = { { max_width = 720, style = { hidden = true } } },
			},
		}
	end)
end

local Ask = ui.component(function(props: { uri: string, close: () -> () }): Node
	local rating = about(props.uri)
	local chosen = ui.use_state(if rating and rating.mine then rating.mine else 0)
	local over = ui.use_state(0)
	local stars: any = {
		role = "radiogroup",
		label = "Stars",
		w_full = true,
		justify = "center",
		py = 6,
		on_hover = function(inside: boolean)
			if not inside then
				over:set(0)
			end
		end,
	}
	for i = 1, 5 do
		local function choose()
			chosen:set(i)
		end
		local function lit(): boolean
			return i <= (if over:get() > 0 then over:get() else chosen:get())
		end
		stars[i] = ui.row {
			id = `star-{i}`,
			role = "radio",
			label = if i == 1 then "1 star" else `{i} stars`,
			checked = function()
				return chosen:get() == i
			end,
			focusable = true,
			focus_on_press = false,
			w = 48,
			h = 48,
			items = "center",
			justify = "center",
			rounded = 10,
			active = { scale = 0.92 },
			on_hover = function(inside: boolean)
				if inside then
					over:set(i)
				end
			end,
			on_click = choose,
			on_key = function(e)
				if e.key == "Enter" or e.key == " " then
					choose()
					return true
				end
				return nil
			end,
			Icon {
				function()
					return if lit() then "star-solid" else "star"
				end,
				size = 30,
				color = function()
					return if lit() then "$accent" else "$text.tertiary"
				end,
			},
		}
	end
	return ui.column {
		w_full = true,
		gap = 12,
		sheet.title("Rate this podcast"),
		ui.row(stars),
		sheet.buttons(props.close, Button {
			id = "rate-send",
			label = "Rate",
			tone = "primary",
			disabled = function()
				local now = about(props.uri)
				return chosen:get() == 0 or (now ~= nil and now.pending)
			end,
			on_click = function()
				if chosen:peek() > 0 then
					B.send("rate", { stars = chosen:peek() })
					props.close()
				end
			end,
		}),
	}
end)

function M.view(): Node
	local function close()
		asking:set(nil)
	end
	return sheet.view {
		open = function()
			local uri = asking:get()
			return uri ~= nil and about(uri) ~= nil
		end,
		on_close = close,
		label = "Rate this podcast",
		w = 340,
		build = function()
			return Ask { uri = asking:peek() :: string, close = close }
		end,
	}
end

return M
